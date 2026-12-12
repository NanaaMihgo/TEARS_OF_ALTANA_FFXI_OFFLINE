//! The native Emote List projects the already implemented finite gestures.
//! Parameterised emotes always resolve through the current character's state.
use super::*;
use ui::game::{AbilityChoice, Hit, Modal};
use world_core::emote::{Kind, Request};

fn menu_kind(id: u16) -> Option<Kind> {
    Kind::ALL.get(usize::from(id).checked_sub(1)?).copied()
}
impl PlayState {
    pub(super) fn emote_rows(&self) -> Vec<AbilityChoice> {
        Kind::ALL
            .into_iter()
            .enumerate()
            .filter(|(_, kind)| {
                !(kind.routine() || kind.body_show())
                    || self.emote_for(Request::of(*kind)) == Ok(*kind)
            })
            .map(|(i, kind)| AbilityChoice {
                id: i as u16 + 1,
                label: kind.label().into(),
                details: vec!["Untargeted gesture | movement cancels".into()],
                blocker: if self.online() {
                    world_core::emote::menu_blocker(self, kind).map(str::to_owned)
                } else {
                    Some("Connection unavailable".into())
                },
                cancel_blocker: Some("Movement cancels the gesture".into()),
            })
            .collect()
    }
    pub(super) fn emote_hit(&mut self, shown: &Modal, hit: Hit) -> bool {
        let Modal::Emotes { selected, rows } = shown else {
            return false;
        };
        if self.hud_nav.emote_choice != Some(*selected) {
            return false;
        }
        match hit {
            Hit::ChooseEmote(id) if rows.iter().any(|r| r.id == id) => {
                self.hud_nav.emote_choice = Some(id);
                true
            }
            Hit::UseEmote(id)
                if *selected == id && rows.iter().any(|r| r.id == id && r.blocker.is_none()) =>
            {
                let Some(kind) = menu_kind(id) else {
                    return false;
                };
                if kind.routine() && self.emote_for(Request::of(kind)) != Ok(kind) {
                    return false;
                }
                self.command(Command::Emote(kind))
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::field::MenuKind;
    use world_core::jobs::Job;
    #[test]
    fn native_emote_list_preserves_untargeted_commands_and_rejects_forged_job_variants() {
        let mut play = super::super::tests::menu_play(Job::Warrior);
        play.set_field_art(Some(super::super::tests::field_art()));
        let before = play.snapshot(42);
        let wave = play
            .emote_rows()
            .into_iter()
            .find(|r| r.label == "Wave")
            .unwrap();
        assert_eq!(play.snapshot(42), before, "row projection changes nothing");
        let wrong = Kind::job_emote(Job::Monk).unwrap();
        let wrong_id = Kind::ALL.iter().position(|kind| *kind == wrong).unwrap() as u16 + 1;
        assert!(!play.emote_rows().iter().any(|r| r.id == wrong_id));
        play.key(KeyCode::NumpadSubtract, false);
        play.key(KeyCode::ArrowRight, false);
        for _ in 0..8 {
            play.key(KeyCode::ArrowDown, false);
        }
        assert_eq!(play.hud_menu(), Some((MenuKind::Social, 9)));
        play.key(KeyCode::Enter, false);
        let list = play.field_hud("Tester").actions.unwrap();
        assert_eq!(list.title, "Emotes");
        assert!(list.target.is_none(), "emotes do not introduce a target");
        let shown = play.game_modal().unwrap();
        assert!(!play.modal_input(&shown, Hit::ChooseEmote(wrong_id)));
        play.hud_nav.emote_choice = Some(wrong_id);
        let forged = Modal::Emotes {
            selected: wrong_id,
            rows: vec![AbilityChoice {
                id: wrong_id,
                label: "forged".into(),
                details: vec![],
                blocker: None,
                cancel_blocker: None,
            }],
        };
        assert!(!play.emote_hit(&forged, Hit::UseEmote(wrong_id)));
        assert!(play.emote.is_none());
        play.hud_nav.emote_choice = Some(wave.id);
        let shown = play.game_modal().unwrap();
        let target = play.selected_target;
        assert!(play.modal_input(&shown, Hit::UseEmote(wave.id)));
        assert_eq!(play.emote.unwrap().kind, Kind::Wave);
        assert_eq!(play.selected_target, target);
        assert!(
            !play.modal_input(&shown, Hit::UseEmote(wave.id)),
            "stale row cannot restart a gesture"
        );
        play.key(KeyCode::Escape, false);
        assert_eq!(play.hud_menu(), Some((MenuKind::Social, 9)));
    }

    #[test]
    fn the_wheel_reaches_every_row_of_a_long_list() {
        let mut play = super::super::tests::menu_play(Job::Warrior);
        play.set_field_art(Some(super::super::tests::field_art()));
        assert!(
            !play.list_wheel(-1.),
            "no list open: the camera keeps the wheel"
        );
        play.key(KeyCode::NumpadSubtract, false);
        play.key(KeyCode::ArrowRight, false);
        for _ in 0..8 {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        let rows = play.field_hud("Tester").actions.unwrap().rows.len();
        assert!(rows > 12, "the list is longer than one window ({rows})");
        // Half notches add up; a whole notch steps one row.
        assert!(play.list_wheel(-0.5));
        assert_eq!(play.field_hud("Tester").actions.unwrap().selected, 0);
        assert!(play.list_wheel(-0.5));
        assert_eq!(play.field_hud("Tester").actions.unwrap().selected, 1);
        assert!(play.list_wheel(-(rows as f32) * 2.));
        assert_eq!(play.field_hud("Tester").actions.unwrap().selected, rows - 1);
        assert!(play.list_wheel(3.));
        assert_eq!(play.field_hud("Tester").actions.unwrap().selected, rows - 4);
    }
}
