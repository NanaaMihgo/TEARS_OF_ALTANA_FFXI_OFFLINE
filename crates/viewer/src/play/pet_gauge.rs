//! The pet gauge (`ui::pet`): the player's pet as the host holds it, read
//! from the snapshot each frame. The host owns the pet; this only shows
//! it.
use super::*;
use ui::pet::PetGauge;
use world_core::pets::{self, Owner};

/// The gauge for the player's pet `pet` (its HP, MP and TP as the pet
/// command panel reads them, against `caps`), named `name`; or, with no
/// pet out, for a luopan placed in this scene. `None`: neither.
pub(super) fn gauge(
    pet: pets::State,
    caps: pets::Caps,
    name: Option<String>,
    luopan: Option<world_core::expansion_runtime::Luopan>,
    scene: u64,
) -> Option<PetGauge> {
    // While the pet is in this area (the client's line shows while the
    // pet exists where the player is).
    let here = pet.scene() == 0 || pet.scene() == scene;
    if pet.present() && pet.owner() == Some(Owner::Player) && here {
        let name = name.unwrap_or_else(|| {
            pet.profile().map_or_else(
                |_| pet.kind().map_or("Pet", |k| k.label()).to_owned(),
                |d| d.label.to_owned(),
            )
        });
        return Some(PetGauge {
            name,
            hp: (pet.hp().into(), caps.hp.into()),
            mp: (pet.mp().into(), caps.mp.into()),
            tp: Some(pet.tp().into()),
        });
    }
    // A Geomancer's luopan (the client's pet line shows it without TP).
    let luopan = luopan.filter(|l| l.scene == scene)?;
    Some(PetGauge {
        name: "Luopan".into(),
        hp: (luopan.hp.into(), luopan.max_hp.into()),
        mp: (0, 0),
        tp: None,
    })
}

/// How many pets' names the log keeps.
const REMEMBERED_PETS: usize = 8;

impl PlayState {
    /// The display name of the pet `r` names while it is out (a charmed
    /// pet by its own name, with the article; else its profile's name), or
    /// `None` when that pet is not out.
    fn live_pet_name(&self, r: pets::Recipient) -> Option<(String, bool)> {
        let (pet, generation, owner) = match r {
            pets::Recipient::PlayerPet { generation } => {
                (self.pets.player(), generation, Owner::Player)
            }
            pets::Recipient::HostilePet { owner, generation } => {
                (self.pets.hostile(), generation, Owner::Hostile(owner))
            }
            _ => return None,
        };
        if !pet.present() || pet.generation() != generation || pet.owner() != Some(owner) {
            return None;
        }
        let charmed = pet
            .source_actor()
            .filter(|_| pet.kind() == Some(pets::Kind::Charmed))
            .and_then(|id| self.npcs.iter().find(|n| n.id == id))
            .map(|n| n.name.clone())
            .filter(|n| !n.is_empty());
        Some(match charmed {
            Some(name) => (name, true),
            None => (
                pet.profile().map_or_else(
                    |_| pet.kind().map_or("pet", |k| k.label()).to_owned(),
                    |d| d.label.to_owned(),
                ),
                false,
            ),
        })
    }
    /// The display name of pet `r` for the log: while it is out, as
    /// [`Self::live_pet_name`]; after, as it was last seen; a pet never
    /// seen is "the pet" ([`crate::battle_log::generic_pet`]).
    pub(super) fn pet_name(&self, r: pets::Recipient) -> (String, bool) {
        self.live_pet_name(r)
            .or_else(|| {
                self.pet_names
                    .iter()
                    .rev()
                    .find(|(seen, _)| *seen == r)
                    .map(|(_, name)| name.clone())
            })
            .unwrap_or_else(|| crate::battle_log::generic_pet(r))
    }
    /// Keeps the names of the pets out now (the log names a pet's hits
    /// by them after the pet is gone).
    pub(super) fn remember_pet_names(&mut self) {
        for pet in [self.pets.player(), self.pets.hostile()] {
            let Some(r) = pet.owner().filter(|_| pet.present()).map(|o| match o {
                Owner::Player => pets::Recipient::PlayerPet {
                    generation: pet.generation(),
                },
                Owner::Hostile(owner) => pets::Recipient::HostilePet {
                    owner,
                    generation: pet.generation(),
                },
            }) else {
                continue;
            };
            let Some(name) = self.live_pet_name(r) else {
                continue;
            };
            if self
                .pet_names
                .iter()
                .any(|(seen, n)| *seen == r && *n == name)
            {
                continue;
            }
            self.pet_names.retain(|(seen, _)| *seen != r);
            self.pet_names.push((r, name));
            if self.pet_names.len() > REMEMBERED_PETS {
                self.pet_names.remove(0);
            }
        }
    }
    /// The pet gauge to show this frame (`None`: no pet out).
    pub fn pet_gauge(&self) -> Option<PetGauge> {
        let pet = self.pets.player();
        let scene = self.area.as_ref().map_or(0, |a| a.binding().scene);
        // A charmed pet keeps its own name.
        let name = pet
            .source_actor()
            .filter(|_| pet.kind() == Some(pets::Kind::Charmed))
            .and_then(|id| self.npcs.iter().find(|n| n.id == id))
            .map(|n| n.name.clone())
            .filter(|n| !n.is_empty());
        gauge(
            pet,
            self.puppetmaster_pet_caps(pet),
            name,
            self.expansion.luopan,
            scene,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::pets::{Admission, Kind};

    const SCENE: u64 = 42;

    fn called(profile: u16) -> pets::State {
        let mut pet = pets::State::default();
        assert!(pet
            .admit(Admission::called(Owner::Player, profile, 30, SCENE, 43).unwrap())
            .unwrap());
        assert!(pet.place(SCENE, 43, Vec3::new(1., 0., 0.), 0.));
        pet
    }

    fn charmed() -> pets::State {
        let n = world_core::enemies::builtin()
            .unwrap()
            .actor(0x01064006)
            .unwrap();
        let mut pet = pets::State::default();
        pet.admit(Admission {
            owner: Owner::Player,
            kind: Kind::Charmed,
            profile: pets::profile(1).unwrap().reference,
            level: n.level,
            hp: n.hp - 1,
            mp: 0,
            tp: 200,
            scene: SCENE,
            population: 20,
            source_actor: 0x01064006,
            native: Some(n.reference),
            lifetime: 3,
            position: Vec3::new(1., 0., 2.),
            heading: 0.,
            placed: true,
        })
        .unwrap();
        pet
    }

    /// Every pet kind the host has shows with its values as the host
    /// holds them; none, a hostile one or one left in another area does
    /// not; a fallen pet shows until the host releases it.
    #[test]
    fn the_gauge_follows_the_host_pet_of_every_kind() {
        let mut seen = Vec::new();
        let mut pets: Vec<pets::State> = (2..=11)
            .filter_map(|id| pets::profile(id).ok().map(|_| called(id)))
            .collect();
        pets.push(charmed());
        for mut pet in pets {
            assert_eq!(pet.grant_tp(1000), 1000);
            let caps = pet.caps();
            let g = gauge(pet, caps, None, None, SCENE).expect("a pet out shows");
            assert_eq!(g.name, pet.profile().unwrap().label);
            assert_eq!(g.hp, (u32::from(pet.hp()), u32::from(caps.hp)));
            assert_eq!(g.mp, (u32::from(pet.mp()), u32::from(caps.mp)));
            assert_eq!(g.tp, Some(u32::from(pet.tp())));
            seen.push(pet.kind().unwrap());
            // Another area's pet does not show here.
            assert_eq!(gauge(pet, caps, None, None, SCENE + 1), None);
            // A charmed pet's own name.
            let named = gauge(pet, caps, Some("Mad Sheep".into()), None, SCENE).unwrap();
            assert_eq!(named.name, "Mad Sheep");
            // Fallen: still shown (empty HP) until released.
            pet.receive_damage(u16::MAX);
            let down = gauge(pet, caps, None, None, SCENE).unwrap();
            assert_eq!(down.hp.0, 0);
            pet.release();
            assert_eq!(gauge(pet, caps, None, None, SCENE), None);
        }
        for kind in [
            Kind::Charmed,
            Kind::Jug,
            Kind::Wyvern,
            Kind::Avatar,
            Kind::Automaton,
        ] {
            assert!(seen.contains(&kind), "{kind:?}");
        }
        // No pet; a hostile pet is not the player's.
        let none = pets::State::default();
        assert_eq!(gauge(none, none.caps(), None, None, SCENE), None);
        let mut hostile = pets::State::default();
        assert!(hostile
            .admit(Admission::called(Owner::Hostile(0x0107801d), 4, 1, SCENE, 43).unwrap())
            .unwrap());
        assert_eq!(gauge(hostile, hostile.caps(), None, None, SCENE), None);
    }

    /// A luopan placed here shows with its HP and no TP.
    #[test]
    fn a_luopan_shows_without_tp() {
        let none = pets::State::default();
        assert_eq!(gauge(none, none.caps(), None, None, SCENE), None);
        let luopan = Some(world_core::expansion_runtime::Luopan {
            aura: world_core::expansion_runtime::Aura {
                spell: 0,
                potency_tenths: 0,
                until: 0,
            },
            hp: 900,
            max_hp: 1650,
            level: 99,
            position: Vec3::ZERO,
            drain: 24,
            ecliptic: false,
            lasting: false,
            dematerialized_until: 0,
            mp_cost: 100,
            bolstered: false,
            scene: SCENE,
        });
        let g = gauge(none, none.caps(), None, luopan, SCENE).unwrap();
        assert_eq!((g.name.as_str(), g.hp, g.tp), ("Luopan", (900, 1650), None));
        assert_eq!(gauge(none, none.caps(), None, luopan, SCENE + 1), None);
    }

    #[test]
    fn an_empty_session_has_no_pet_gauge() {
        let authority = Authority::new(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
        )
        .unwrap();
        let play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        assert_eq!(play.pet_gauge(), None);
    }
}
