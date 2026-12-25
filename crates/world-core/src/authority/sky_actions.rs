//! The Sky gods in play (`crate::sky`): the ??? of Ru'Aun Gardens,
//! Ve'Lugannon Palace and The Shrine of Ru'Avitau (undrawn markers at
//! LandSandBoat's spots), the monsters they call (quest monsters,
//! `crate::quest_spawns`, caller `sky`) and the Ollas' chain. The calls are
//! session state (`State::sky`): an arrival or a restore sends the called
//! monsters away. A called monster's loot is its LandSandBoat drop list,
//! paid as any field monster's (`field_drop_actions::defeat`).
use super::*;
use crate::sky::{self, Examined, Log};

fn zone(state: &State) -> Option<u16> {
    state.area.as_ref().map(|a| a.binding().area_ordinal)
}

pub(super) fn log(state: &mut State, line: Log) {
    state
        .battle
        .push(state.clock.ticks(), crate::battle::Kind::Sky(line));
}

/// The ??? of `zone` where their spot stands on this collision.
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    sky::markers(zone)
        .filter_map(|(id, at)| {
            let at = Vec3::new(at[0], -at[1], at[2]);
            let g = collision.ground(Vec2::new(at.x, at.z), at.y + 2.)?;
            ((g.height - at.y).abs() <= sky::FLOOR_REACH).then(|| Npc {
                id,
                name: "???".into(),
                position: Vec3::new(at.x, g.height, at.z),
                pages: vec!["Nothing out of the ordinary.".into()],
            })
        })
        .collect()
}

/// Examine `actor`: a ??? of the Sky. `true` when it answered.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = zone(state) else {
        return false;
    };
    if !sky::actor(zone, actor) {
        return false;
    }
    let now = state.clock.ticks();
    let draw = (now ^ u64::from(actor).rotate_left(21)).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 33;
    let mut session = state.sky;
    let examined = session.examine(zone, actor, |item| state.craft_held(item), now, draw);
    match examined {
        Examined::Nothing => false,
        Examined::AlreadyHeld(item) => {
            log(state, Log::AlreadyHeld(item));
            true
        }
        Examined::Gives { item, back } => {
            if state.craft_give(item, 1) {
                session.hide_curtana(back);
                state.sky = session;
                log(state, Log::Obtained(item));
            } else {
                log(state, Log::NoRoom(item));
            }
            true
        }
        Examined::Calls(altar) => {
            // No trade window: the items are handed over as the ??? is
            // examined.
            for item in altar.takes {
                state.craft_take(*item, 1);
                log(state, Log::Handed(*item));
            }
            state.sky = session;
            log(state, Log::Called(altar.calls));
            true
        }
    }
}

/// Whether the Sky's called monster `id` stands (called, not yet
/// defeated).
pub(super) fn up(state: &State, id: u32) -> bool {
    state.sky.up(id)
}

/// A uniform draw for `id` at this tick and win count.
fn draw(state: &State, id: u32) -> u64 {
    let mut x = state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(state.progression.wins).rotate_left(29)
        ^ u64::from(id).rotate_left(41);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Where a monster a fall called stands (engine frame): Steam Cleaner at
/// the Detector's spot; `None` for the others.
pub(super) fn spot(state: &State, id: u32) -> Option<Vec3> {
    state.sky.spot(id)
}

/// A defeated monster: one of the eight Detectors may call Steam Cleaner;
/// a called monster is no longer called; an Olla's fall calls the next.
pub(super) fn defeated(state: &mut State, id: u32) {
    let now = state.clock.ticks();
    let d = draw(state, id);
    let mut session = state.sky;
    if let Some(m) = zone(state).and_then(|z| session.rose(z, id, now, d)) {
        state.sky = session;
        log(state, Log::Called(m));
        return;
    }
    if let Some(next) = session.defeated(id, now, d) {
        log(state, Log::Called(next));
    }
    state.sky = session;
}

/// Arriving in an area: the called monsters are gone.
pub(super) fn arrive(state: &mut State) {
    state.sky.arrive();
}

impl Authority {
    /// The Sky's calls settle once nothing fights: the fallen leave the
    /// population (the released population comes back, so a monster can be
    /// called again and the next Olla can stand where the last fell), and a
    /// called monster not yet standing (an Olla's fall called the next)
    /// joins it.
    pub(super) fn settle_sky(&mut self) {
        let state = self.state.as_ref();
        let Some(zone) = zone(state) else {
            return;
        };
        if ![
            sky::RUAUN_GARDENS,
            sky::VELUGANNON_PALACE,
            sky::SHRINE_OF_RUAVITAU,
        ]
        .contains(&zone)
            || super::bcnm_actions::fighting(state)
            || state.conversation.is_open()
        {
            return;
        }
        let fallen = sky::CALLED
            .iter()
            .any(|m| state.quest_spawn_present(*m) && !state.sky.up(*m));
        if fallen && self.dismiss_quest_spawns().is_err() {
            return;
        }
        let state = self.state.as_ref();
        let called: Vec<u32> = state.sky.called().collect();
        // No owned floor bears a monster that does not join: its call is
        // lost.
        if called.iter().any(|m| !state.quest_spawn_present(*m))
            && self.summon_quest_spawns().is_err()
        {
            let state = self.state.as_mut();
            for m in called {
                if !state.quest_spawn_present(m) {
                    let mut session = state.sky;
                    session.forget(m);
                    state.sky = session;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::Authority;
    use crate::collision::CollisionWorld;
    use crate::inventory::Item;
    use glam::{Vec2, Vec3};

    /// A host in `zone` on a floor under every ??? and called monster of the
    /// zone (engine frame), the character beside the first ???.
    fn host(zone: u16) -> Authority {
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|l| l.area == zone)
            .unwrap_or_else(|| panic!("zone {zone} is built"))
            .scene;
        let mut floors: Vec<Vec3> = sky::markers(zone)
            .map(|(_, a)| Vec3::new(a[0], -a[1], a[2]))
            .collect();
        // Steam Cleaner stands at a Detector's spot.
        if zone == sky::VELUGANNON_PALACE {
            floors.extend(sky::DETECTORS.map(|d| crate::field_spawns::spawn(d).unwrap().home));
        }
        // A called monster near a ??? stands on the ???'s floor.
        let near = floors.clone();
        floors.extend(
            crate::quest_spawns::zone_spawns(zone)
                .map(|s| s.at)
                .filter(|at| {
                    near.iter()
                        .all(|m| Vec2::new(m.x - at.x, m.z - at.z).length() > 30.)
                }),
        );
        let spawn = floors[0] + Vec3::new(0., 0., 3.);
        let area = std::sync::Arc::new(
            crate::area::Definition::new_with_spawn(
                crate::area::Binding {
                    scene,
                    area_ordinal: zone,
                    entity_slot: 6964,
                    entity_source: 91,
                    area_source: 92,
                },
                Vec::new(),
                spawn,
            )
            .unwrap(),
        );
        let mut triangles = Vec::new();
        for f in &floors {
            let (x, y, z, d) = (f.x, f.y, f.z, 14.);
            triangles.push([[x - d, y, z - d], [x + d, y, z + d], [x + d, y, z - d]]);
            triangles.push([[x - d, y, z - d], [x - d, y, z + d], [x + d, y, z + d]]);
        }
        let mut h = Authority::new_area(
            CollisionWorld::new(triangles),
            Vec2::new(spawn.x, spawn.z),
            scene,
            area,
        )
        .unwrap();
        arrive(h.state.as_mut());
        h
    }

    fn give(h: &mut Authority, item: u16) {
        assert!(h.state.as_mut().craft_give(item, 1), "{item}");
    }

    fn held(h: &Authority, item: u16) -> u16 {
        h.state.craft_held(item)
    }

    fn placed(h: &Authority, id: u32) -> bool {
        h.state.npcs.iter().any(|n| n.id == id)
    }

    /// Defeat called monster `id` the way a won round does: its drop list
    /// is paid, then the Sky's chain moves on and settles.
    fn defeat(h: &mut Authority, id: u32) {
        assert!(h.state.quest_spawn_present(id), "{id}");
        assert!(up(&h.state, id));
        let state = h.state.as_mut();
        super::super::field_drop_actions::defeat(state, 1, id);
        defeated(state, id);
        h.settle_sky();
        // The gear goes, so the bag has room for the next fall.
        for item in crate::drop_gear::items() {
            let n = h.state.inventory.count(*item);
            if n > 0 {
                assert!(h.state.inventory.remove(*item, n));
            }
        }
    }

    fn career() -> crate::jobs::Career {
        crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap()
    }

    /// Campaign play (outside it nothing drops).
    fn certain(h: &mut Authority) {
        h.state.as_mut().career = career();
    }

    #[test]
    fn genbu_byakko_and_suzaku_are_called_with_their_gem_and_stone_and_pay_their_loot() {
        let mut h = host(sky::RUAUN_GARDENS);
        certain(&mut h);
        for (altar, god, seal) in [
            (&sky::ALTARS[0], sky::GENBU, sky::SEAL_OF_GENBU),
            (&sky::ALTARS[1], sky::BYAKKO, sky::SEAL_OF_BYAKKO),
            (&sky::ALTARS[2], sky::SUZAKU, sky::SEAL_OF_SUZAKU),
        ] {
            assert!(placed(&h, altar.id), "{}", altar.id);
            // Without both items nothing happens.
            assert!(!talk(h.state.as_mut(), altar.id));
            give(&mut h, altar.takes[0]);
            assert!(!talk(h.state.as_mut(), altar.id));
            give(&mut h, altar.takes[1]);
            assert!(talk(h.state.as_mut(), altar.id));
            for item in altar.takes {
                assert_eq!(held(&h, *item), 0, "{item}");
            }
            assert!(up(&h.state, god));
            h.summon_quest_spawns().unwrap();
            assert!(h.state.quest_spawn_present(god));
            // It answers nothing while the god stands.
            give(&mut h, altar.takes[0]);
            give(&mut h, altar.takes[1]);
            assert!(!talk(h.state.as_mut(), altar.id));
            defeat(&mut h, god);
            assert!(!up(&h.state, god));
            // The god's seal ("always").
            assert_eq!(held(&h, seal), 1, "{god}");
            // Its fall sends it away once nothing is called.
            assert!(!h.state.quest_spawn_present(god));
            // And it can be called again with the items still held.
            assert!(talk(h.state.as_mut(), altar.id));
            h.summon_quest_spawns().unwrap();
            defeat(&mut h, god);
        }
        // The gods' gear is carried like any other drop.
        assert!(!h
            .state
            .battle
            .entries()
            .iter()
            .any(|e| matches!(e.kind, crate::battle::Kind::Sky(Log::LeftOut(_)))));
    }

    #[test]
    fn the_ollas_call_each_other_and_the_last_drops_the_winterstone() {
        let mut h = host(sky::SHRINE_OF_RUAVITAU);
        certain(&mut h);
        let qm = sky::ALTARS[4].id;
        assert!(placed(&h, qm));
        assert!(!talk(h.state.as_mut(), qm));
        give(&mut h, sky::ROMAEVE_WATER);
        assert!(talk(h.state.as_mut(), qm));
        assert_eq!(held(&h, sky::ROMAEVE_WATER), 0);
        h.summon_quest_spawns().unwrap();
        defeat(&mut h, sky::OLLA_PEQUENA);
        // Olla Media stands where the settle put it; Olla Pequena is down.
        assert!(h.state.quest_spawn_present(sky::OLLA_MEDIA));
        assert!(!up(&h.state, sky::OLLA_PEQUENA));
        give(&mut h, sky::ROMAEVE_WATER);
        assert!(!talk(h.state.as_mut(), qm));
        defeat(&mut h, sky::OLLA_MEDIA);
        assert!(h.state.quest_spawn_present(sky::OLLA_GRANDE));
        defeat(&mut h, sky::OLLA_GRANDE);
        assert_eq!(held(&h, sky::WINTERSTONE), 1);
        assert_eq!(h.state.sky.called().count(), 0);
        for m in sky::OLLAS {
            assert!(!h.state.quest_spawn_present(m));
        }
    }

    #[test]
    fn diorite_calls_ullikummi_who_drops_the_autumnstone() {
        let mut h = host(sky::SHRINE_OF_RUAVITAU);
        certain(&mut h);
        let qm = sky::ALTARS[5].id;
        assert!(placed(&h, qm));
        give(&mut h, sky::DIORITE);
        assert!(talk(h.state.as_mut(), qm));
        assert_eq!(held(&h, sky::DIORITE), 0);
        h.summon_quest_spawns().unwrap();
        defeat(&mut h, sky::ULLIKUMMI);
        assert_eq!(held(&h, sky::AUTUMNSTONE), 1);
    }

    #[test]
    fn curtana_calls_brigandish_blade_who_drops_the_gem_of_the_south() {
        let mut h = host(sky::VELUGANNON_PALACE);
        certain(&mut h);
        assert!(placed(&h, sky::CURTANA_QM));
        assert!(talk(h.state.as_mut(), sky::CURTANA_QM));
        assert_eq!(held(&h, sky::CURTANA), 1);
        assert!(h.state.inventory.count(Item::Curtana) == 1);
        // Hidden now: it answers nothing.
        assert!(!talk(h.state.as_mut(), sky::CURTANA_QM));
        let qm = sky::ALTARS[3].id;
        assert!(talk(h.state.as_mut(), qm));
        assert_eq!(held(&h, sky::CURTANA), 0);
        h.summon_quest_spawns().unwrap();
        defeat(&mut h, sky::BRIGANDISH_BLADE);
        assert_eq!(held(&h, sky::GEM_OF_THE_SOUTH), 1);
        // Back after its hiding time (two or three hours).
        let back = h.state.sky;
        let mut s = back;
        assert_eq!(
            s.examine(
                sky::VELUGANNON_PALACE,
                sky::CURTANA_QM,
                |_| 0,
                h.state.clock.ticks() + 3 * sky::HOUR_TICKS + 1,
                0
            ),
            Examined::Gives {
                item: sky::CURTANA,
                back: h.state.clock.ticks() + 5 * sky::HOUR_TICKS + 1
            }
        );
    }

    /// The field drops that feed the chains reach the bag: Zipacna's gem,
    /// Faust's Summerstone, Despot's gem (certain), an Aura Pot's flask and
    /// an Aura Statue's Diorite (rare: some draw yields them).
    #[test]
    fn the_field_monsters_drops_reach_the_bag() {
        use crate::field_drops::{roll, rolls};
        let rules = crate::session_rules::Rules::new(100, 1000, 100, 100, 100, 100, 100);
        for (zone, template, item) in [
            (177, "Zipacna", sky::GEM_OF_THE_NORTH),
            (178, "Faust", sky::SUMMERSTONE),
            (178, "Aura_Pot", sky::ROMAEVE_WATER),
            (178, "Aura_Statue", sky::DIORITE),
            (130, "Despot", sky::GEM_OF_THE_WEST),
        ] {
            let item = Item::decode(u32::from(item)).unwrap();
            assert!(
                (0..2000u64).any(|seed| roll(rolls(zone, template), rules, seed).contains(&item)),
                "{template}"
            );
        }
        let usual = crate::session_rules::Rules::DEFAULT;
        for seed in 0..50 {
            assert!(roll(rolls(177, "Zipacna"), usual, seed).contains(&Item::GemOfTheNorth));
        }
    }

    /// A field monster of `zone` named `name` (its first field spawn row).
    fn field(zone: u16, name: &str) -> u32 {
        crate::field_spawns::zone_spawns(zone)
            .find(|s| s.name == name)
            .unwrap_or_else(|| panic!("{zone} {name}"))
            .id
    }

    /// Defeat field monster `id` until `item` drops (each defeat a new
    /// draw: the session's win count moves on).
    fn hunt(h: &mut Authority, id: u32, item: u16) {
        for wins in 0..20_000u32 {
            let state = h.state.as_mut();
            state.progression.wins = wins;
            super::super::field_drop_actions::defeat(state, 1, id);
            if h.state.craft_held(item) > 0 {
                return;
            }
        }
        panic!("{id:#010x} never dropped {item}");
    }

    /// Carry `from`'s bag into `to` (the character walked over).
    fn walk(from: &Authority, to: &mut Authority) {
        to.state.as_mut().inventory = from.state.inventory;
    }

    /// Genbu end to end: Zipacna's Gem of the North (Ve'Lugannon Palace),
    /// an Aura Pot's flask calling the Ollas and Olla Grande's Winterstone
    /// (the Shrine), then Genbu at his ??? (Ru'Aun Gardens) and his seal.
    #[test]
    fn genbu_is_reached_from_zipacna_and_the_ollas() {
        let mut palace = host(sky::VELUGANNON_PALACE);
        certain(&mut palace);
        hunt(&mut palace, sky::ZIPACNA, sky::GEM_OF_THE_NORTH);
        let mut shrine = host(sky::SHRINE_OF_RUAVITAU);
        certain(&mut shrine);
        walk(&palace, &mut shrine);
        hunt(
            &mut shrine,
            field(sky::SHRINE_OF_RUAVITAU, "Aura Pot"),
            sky::ROMAEVE_WATER,
        );
        assert!(talk(shrine.state.as_mut(), sky::ALTARS[4].id));
        shrine.summon_quest_spawns().unwrap();
        for olla in sky::OLLAS {
            defeat(&mut shrine, olla);
        }
        assert_eq!(held(&shrine, sky::WINTERSTONE), 1);
        let mut gardens = host(sky::RUAUN_GARDENS);
        certain(&mut gardens);
        walk(&shrine, &mut gardens);
        assert!(talk(gardens.state.as_mut(), sky::ALTARS[0].id));
        assert_eq!(held(&gardens, sky::GEM_OF_THE_NORTH), 0);
        assert_eq!(held(&gardens, sky::WINTERSTONE), 0);
        gardens.summon_quest_spawns().unwrap();
        defeat(&mut gardens, sky::GENBU);
        assert_eq!(held(&gardens, sky::SEAL_OF_GENBU), 1);
    }

    /// Byakko end to end: an Aura Statue's Diorite calling Ullikummi and
    /// his Autumnstone (the Shrine), Despot's Gem of the West and Byakko
    /// (Ru'Aun Gardens).
    #[test]
    fn byakko_is_reached_from_ullikummi_and_despot() {
        let mut shrine = host(sky::SHRINE_OF_RUAVITAU);
        certain(&mut shrine);
        hunt(
            &mut shrine,
            field(sky::SHRINE_OF_RUAVITAU, "Aura Statue"),
            sky::DIORITE,
        );
        assert!(talk(shrine.state.as_mut(), sky::ALTARS[5].id));
        shrine.summon_quest_spawns().unwrap();
        defeat(&mut shrine, sky::ULLIKUMMI);
        let mut gardens = host(sky::RUAUN_GARDENS);
        certain(&mut gardens);
        walk(&shrine, &mut gardens);
        hunt(&mut gardens, sky::DESPOT, sky::GEM_OF_THE_WEST);
        assert!(talk(gardens.state.as_mut(), sky::ALTARS[1].id));
        gardens.summon_quest_spawns().unwrap();
        defeat(&mut gardens, sky::BYAKKO);
        assert_eq!(held(&gardens, sky::SEAL_OF_BYAKKO), 1);
    }

    /// Suzaku end to end: Curtana from its ??? calling Brigandish Blade and
    /// his Gem of the South (Ve'Lugannon Palace), Faust's Summerstone (the
    /// Shrine) and Suzaku (Ru'Aun Gardens).
    #[test]
    fn suzaku_is_reached_from_brigandish_blade_and_faust() {
        let mut palace = host(sky::VELUGANNON_PALACE);
        certain(&mut palace);
        assert!(talk(palace.state.as_mut(), sky::CURTANA_QM));
        assert!(talk(palace.state.as_mut(), sky::ALTARS[3].id));
        palace.summon_quest_spawns().unwrap();
        defeat(&mut palace, sky::BRIGANDISH_BLADE);
        let mut shrine = host(sky::SHRINE_OF_RUAVITAU);
        certain(&mut shrine);
        walk(&palace, &mut shrine);
        hunt(&mut shrine, sky::FAUST, sky::SUMMERSTONE);
        let mut gardens = host(sky::RUAUN_GARDENS);
        certain(&mut gardens);
        walk(&shrine, &mut gardens);
        assert!(talk(gardens.state.as_mut(), sky::ALTARS[2].id));
        gardens.summon_quest_spawns().unwrap();
        defeat(&mut gardens, sky::SUZAKU);
        assert_eq!(held(&gardens, sky::SEAL_OF_SUZAKU), 1);
    }

    /// A field monster's crafting drop the bag does not hold reaches the
    /// satchel: Genbu's Venomous Claw ("common"), over many defeats.
    #[test]
    fn a_crafting_drop_reaches_the_satchel() {
        let claw = 901;
        assert!(Item::decode(claw).is_err());
        assert!(crate::crafting::item(claw as u16).is_some());
        let mut gardens = host(sky::RUAUN_GARDENS);
        certain(&mut gardens);
        hunt(&mut gardens, sky::GENBU, claw as u16);
    }

    /// Seiryu end to end: a Detector's fall calling Steam Cleaner and his
    /// Gem of the East (Ve'Lugannon Palace), Mother Globe's Springstone (the
    /// Shrine), Seiryu at his ??? (Ru'Aun Gardens) and his seal; then Kirin
    /// at the Shrine's ??? with the four seals.
    #[test]
    fn seiryu_is_reached_from_steam_cleaner_and_mother_globe_and_kirin_from_the_seals() {
        let mut palace = host(sky::VELUGANNON_PALACE);
        certain(&mut palace);
        let detector = sky::DETECTORS[5];
        let mut wins = 0u32;
        while !up(&palace.state, sky::STEAM_CLEANER) {
            let state = palace.state.as_mut();
            wins += 1;
            state.progression.wins = wins;
            defeated(state, detector);
            assert!(wins < 100);
        }
        palace.summon_quest_spawns().unwrap();
        // He stands at the Detector's spot.
        let at = palace
            .state
            .npcs
            .iter()
            .find(|n| n.id == sky::STEAM_CLEANER)
            .unwrap()
            .position;
        let home = crate::field_spawns::spawn(detector).unwrap().home;
        assert!(
            Vec2::new(at.x - home.x, at.z - home.z).length() < 3.,
            "{at:?}"
        );
        defeat(&mut palace, sky::STEAM_CLEANER);
        assert_eq!(held(&palace, sky::GEM_OF_THE_EAST), 1);
        // He rests: another fall of the eight does not call him.
        for w in 0..50 {
            let state = palace.state.as_mut();
            state.progression.wins = 1000 + w;
            defeated(state, detector);
        }
        assert!(!up(&palace.state, sky::STEAM_CLEANER));
        let mut shrine = host(sky::SHRINE_OF_RUAVITAU);
        certain(&mut shrine);
        walk(&palace, &mut shrine);
        hunt(&mut shrine, sky::MOTHER_GLOBE, sky::SPRINGSTONE);
        let mut gardens = host(sky::RUAUN_GARDENS);
        certain(&mut gardens);
        walk(&shrine, &mut gardens);
        assert!(placed(&gardens, sky::ALTARS[6].id));
        assert!(talk(gardens.state.as_mut(), sky::ALTARS[6].id));
        assert_eq!(held(&gardens, sky::GEM_OF_THE_EAST), 0);
        assert_eq!(held(&gardens, sky::SPRINGSTONE), 0);
        gardens.summon_quest_spawns().unwrap();
        defeat(&mut gardens, sky::SEIRYU);
        assert_eq!(held(&gardens, sky::SEAL_OF_SEIRYU), 1);
        // Kirin: the other three gods' seals as their own tests win them.
        let mut shrine = host(sky::SHRINE_OF_RUAVITAU);
        certain(&mut shrine);
        walk(&gardens, &mut shrine);
        assert!(placed(&shrine, sky::ALTARS[7].id));
        assert!(!talk(shrine.state.as_mut(), sky::ALTARS[7].id));
        for seal in [sky::SEAL_OF_GENBU, sky::SEAL_OF_BYAKKO, sky::SEAL_OF_SUZAKU] {
            give(&mut shrine, seal);
        }
        assert!(talk(shrine.state.as_mut(), sky::ALTARS[7].id));
        for seal in [
            sky::SEAL_OF_GENBU,
            sky::SEAL_OF_BYAKKO,
            sky::SEAL_OF_SEIRYU,
            sky::SEAL_OF_SUZAKU,
        ] {
            assert_eq!(held(&shrine, seal), 0);
        }
        shrine.summon_quest_spawns().unwrap();
        defeat(&mut shrine, sky::KIRIN);
        assert!(!up(&shrine.state, sky::KIRIN));
    }

    #[test]
    fn an_arrival_sends_the_called_monster_away() {
        let mut h = host(sky::SHRINE_OF_RUAVITAU);
        give(&mut h, sky::DIORITE);
        assert!(talk(h.state.as_mut(), sky::ALTARS[5].id));
        assert!(up(&h.state, sky::ULLIKUMMI));
        arrive(h.state.as_mut());
        assert!(!up(&h.state, sky::ULLIKUMMI));
    }
}
