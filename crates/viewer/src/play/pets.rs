//! Pet commands project the independent host-owned pet slot and real recipients.
use super::*;
use world_core::pets::{self, Command as PetCommand, Kind, Order, Owner};

pub(super) const COMMANDS: [(u16, PetCommand); 4] = [
    (400, PetCommand::Follow),
    (401, PetCommand::Stay),
    (402, PetCommand::Attack),
    (403, PetCommand::Dismiss),
];
pub(super) const HOSTILE_PET_ID: u16 = 404;

pub(super) fn menu_command(id: u16) -> Option<Command> {
    COMMANDS
        .into_iter()
        .find(|(menu, _)| *menu == id)
        .map(|(_, order)| Command::PetOrder(order))
}
fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Charmed => "Charmed pet",
        Kind::Jug => "Called pet",
        Kind::Wyvern => "Wyvern",
        Kind::Avatar => "Avatar",
        Kind::Automaton => "Automaton",
    }
}
fn order_label(order: Order) -> &'static str {
    match order {
        Order::Follow => "Follow",
        Order::Stay => "Stay",
        Order::Attack => "Attack",
    }
}
fn summary(pet: pets::State, caps: pets::Caps) -> Vec<String> {
    if !pet.present() {
        return vec!["No pet is present".into()];
    }
    let label = pet.profile().map_or("Pet", |definition| definition.label);
    vec![
        format!(
            "{} | {} | Level {}",
            label,
            kind_label(pet.kind().unwrap()),
            pet.level()
        ),
        format!(
            "HP {}/{} | MP {}/{} | TP {}/3000 | {}",
            pet.hp(),
            caps.hp,
            pet.mp(),
            caps.mp,
            pet.tp(),
            if pet.alive() {
                order_label(pet.order())
            } else {
                "Down"
            }
        ),
        if let Some(action) = pet.pending() {
            format!(
                "Acting: {:.1}s | Paid MP {} | TP {}",
                f32::from(action.remaining) / 60.,
                action.paid_mp,
                action.paid_tp
            )
        } else if pet.target().is_some() {
            "Attack target selected".into()
        } else {
            "No attack target selected".into()
        },
        match pet.owner() {
            Some(Owner::Player) => "Owner: You".into(),
            Some(Owner::Hostile(_)) => "Owner: Hostile enemy".into(),
            None => "Owner unavailable".into(),
        },
    ]
}
impl PlayState {
    pub(super) fn pet_menu_command(&self, id: u16) -> Option<Command> {
        menu_command(id).or_else(|| {
            let pet = self.pets.hostile();
            let Owner::Hostile(owner) = pet.owner()? else {
                return None;
            };
            (id == HOSTILE_PET_ID && pet.present()).then_some(Command::SelectHostilePet {
                owner,
                generation: pet.generation(),
            })
        })
    }
    pub(super) fn pet_ability_rows(&self) -> Vec<ui::game::AbilityChoice> {
        if !self.pets.player().present() && !self.pets.hostile().present() {
            return Vec::new();
        }
        let mut rows: Vec<_> = COMMANDS
            .into_iter()
            .map(|(id, order)| {
                let mut details = summary(
                    self.pets.player(),
                    self.puppetmaster_pet_caps(self.pets.player()),
                );
                details.push(
                    match order {
                        PetCommand::Follow => "Follow the owner and stop attacking",
                        PetCommand::Stay => "Wait at the current position and stop attacking",
                        PetCommand::Attack => {
                            "Attack the selected living enemy within range and sight"
                        }
                        PetCommand::Dismiss => "Release this pet; paid resources remain spent",
                    }
                    .into(),
                );
                ui::game::AbilityChoice {
                    id,
                    label: format!("Pet: {}", order.label()),
                    details,
                    blocker: if self.online() {
                        self.pet_order_blocker(order).map(str::to_owned)
                    } else {
                        Some("Connection unavailable".into())
                    },
                    cancel_blocker: None,
                }
            })
            .collect();
        let hostile = self.pets.hostile();
        if let Some(Owner::Hostile(owner)) = hostile.owner().filter(|_| hostile.present()) {
            let mut details = summary(hostile, self.puppetmaster_pet_caps(hostile));
            details.push("Target this enemy's current pet".into());
            rows.push(ui::game::AbilityChoice {
                id: HOSTILE_PET_ID,
                label: "Target hostile pet".into(),
                details,
                blocker: if self.online() {
                    self.hostile_pet_selection_blocker(owner, hostile.generation())
                        .map(str::to_owned)
                } else {
                    Some("Connection unavailable".into())
                },
                cancel_blocker: None,
            });
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn empty() -> PlayState {
        let authority = Authority::new(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
        )
        .unwrap();
        PlayState::from_client(Client::diagnostic(authority).unwrap(), None)
    }
    #[test]
    fn pet_menu_routes_only_exact_wide_typed_commands() {
        for (id, order) in COMMANDS {
            assert_eq!(menu_command(id), Some(Command::PetOrder(order)));
            let bytes = world_core::authority::Request {
                sequence: 17,
                command: menu_command(id).unwrap(),
            }
            .encode()
            .unwrap();
            let decoded = world_core::authority::Request::decode(&bytes).unwrap();
            assert_eq!(decoded.command, Command::PetOrder(order));
        }
        for id in [0, 144, 255, 399, 404, 405, u16::MAX] {
            assert_eq!(menu_command(id), None);
        }
    }
    #[test]
    fn pet_panel_reads_real_source_caps_paid_pending_order_and_owner() {
        let mut pet = pets::State::default();
        assert!(pet
            .admit(pets::Admission::called(Owner::Hostile(0x0107801d), 4, 1, 42, 43).unwrap())
            .unwrap());
        assert!(pet.place(42, 43, Vec3::new(1., 0., 0.), 0.));
        assert_eq!(pet.grant_tp(1000), 1000);
        assert!(pet.begin_action(
            1,
            pets::Target::Friendly(pets::Recipient::Player),
            30,
            240,
            10,
            500
        ));
        let lines = summary(pet, pet.caps()).join(" ");
        assert!(lines.contains(pet.profile().unwrap().label));
        assert!(lines.contains("MP 40/50"));
        assert!(lines.contains("TP 500/3000"));
        assert!(lines.contains("Acting: 0.5s | Paid MP 10 | TP 500"));
        assert!(lines.contains("Owner: Hostile enemy"));
        pet.receive_damage(u16::MAX);
        assert!(summary(pet, pet.caps()).join(" ").contains("Down"));
        assert!(pet.pending().is_none());
    }
    #[test]
    fn pet_empty_panel_and_untrusted_ui_cannot_admit_a_pet_or_select_a_fake_actor() {
        let mut play = empty();
        assert!(play.pet_ability_rows().is_empty());
        assert_eq!(play.pet_menu_command(HOSTILE_PET_ID), None);
        let before = play.snapshot(42);
        for (_, order) in COMMANDS {
            assert!(play.pet_order_blocker(order).is_some());
            assert!(!play.command(Command::PetOrder(order)));
            assert_eq!(play.snapshot(42), before);
        }
        assert!(!play.command(Command::SelectHostilePet {
            owner: 0x0108b019,
            generation: 1
        }));
        assert_eq!(play.snapshot(42), before);
        let modal = ui::game::Modal::Abilities {
            selected: 402,
            rows: vec![ui::game::AbilityChoice {
                id: 402,
                label: "Untrusted free pet attack".into(),
                details: Vec::new(),
                blocker: None,
                cancel_blocker: None,
            }],
        };
        assert!(!play.modal_input(&modal, ui::game::Hit::UseAbility(402)));
        assert_eq!(play.snapshot(42), before);
        assert!(world_core::job_access::enabled(world_core::jobs::Job::Bard));
    }
    #[test]
    fn shared_slow_status_is_distinct_from_gravity_and_clears_from_native_hud() {
        let make = |active: bool| {
            let mut authority = Authority::new(
                CollisionWorld::new([
                    [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                    [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
                ]),
                Vec2::ZERO,
            )
            .unwrap();
            let mut saved = authority.checkpoint();
            assert!(saved.pet_effects.apply_slow(0, 300));
            if !active {
                assert!(saved.pet_effects.clear_slow(0));
            }
            authority.restore(saved.clone()).unwrap();
            PlayState::from_client(Client::diagnostic(authority).unwrap(), None)
        };
        let status = make(true).game_ui_model("Slow").status;
        assert!(status.contains("Slow"));
        assert!(!status.contains("Gravity"));
        assert!(!make(false)
            .game_ui_model("Slow")
            .status
            .contains("melee recovery increased"));
    }
}
