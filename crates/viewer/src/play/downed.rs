//! The window shown while the player is down: a button (and R, or Enter /
//! the gamepad's confirm) returns to the home point. ENGINE window: the
//! original client asks the same question in its own menu.
//!
//! The original's server tells the client which of its revival menus to
//! open (the home point, a raise, or a tractor). Here the host's state
//! already says: while the player holds Reraise, the same intent revives
//! the player in place instead of returning them (the host consumes the
//! Reraise first), so the window names that choice and the HP it restores.
use super::{KeyAction, PlayState};
use ui::game::{Hit, Modal, ServiceChoice};
use winit::keyboard::KeyCode;

/// The choice id of the return button.
const RETURN: u8 = 0;

/// The effect slot Reraise holds in the complete-magic effects
/// (`world_core::complete_magic::slot`).
const RERAISE_SLOT: u16 = 4;

/// The down window for a campaign (home point) or free character, and the
/// HP share in percent that a held Reraise restores (`None`: no Reraise).
pub(super) fn downed_window(campaign: bool, reraise: Option<u16>) -> Modal {
    let (status, label) = match reraise {
        Some(share) => (
            format!("Reraise is in effect: rise here with {share}% of your HP."),
            "Reraise".to_owned(),
        ),
        None if campaign => (
            "Return to your home point, or wait to be raised.".to_owned(),
            "Return to home point".to_owned(),
        ),
        None => (
            "Return to the starting point, or wait to be raised.".to_owned(),
            "Return".to_owned(),
        ),
    };
    let close = if reraise.is_some() {
        "R or Enter rises"
    } else {
        "R or Enter returns"
    };
    Modal::Passage {
        title: "Knocked out".into(),
        status: vec!["You have been knocked out.".into(), status],
        choices: vec![ServiceChoice {
            item: None,
            id: RETURN,
            label,
            blocker: None,
        }],
        close: close.into(),
    }
}

impl PlayState {
    pub(super) fn downed_modal(&self) -> Option<Modal> {
        if self.health.hp > 0 || self.pause_menu.is_some() {
            return None;
        }
        let reraise = self
            .real_magic
            .complete_effects()
            .at(0, RERAISE_SLOT)
            .map(|effect| effect.strength);
        Some(downed_window(self.career.campaign().is_some(), reraise))
    }
    /// A click on the down window.
    pub(super) fn downed_hit(&mut self, hit: Hit) -> bool {
        match hit {
            Hit::PassageAction(RETURN) | Hit::PassageClose => {
                self.respawn();
                true
            }
            _ => false,
        }
    }
    /// Enter (the gamepad's confirm) returns, like R, while down.
    pub(super) fn downed_key(&mut self, key: KeyCode) -> Option<KeyAction> {
        if self.downed_modal().is_none() || !matches!(key, KeyCode::Enter | KeyCode::NumpadEnter) {
            return None;
        }
        self.respawn();
        Some(KeyAction::Handled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label_and_lines(modal: Modal) -> (String, Vec<String>, String) {
        match modal {
            Modal::Passage {
                status,
                choices,
                close,
                ..
            } => (choices[0].label.clone(), status, close),
            other => panic!("not the down window: {other:?}"),
        }
    }

    /// Without Reraise the window returns home (campaign) or to the start;
    /// with it, the one button is the Reraise and says what it restores.
    #[test]
    fn the_down_window_names_a_held_reraise() {
        let (label, lines, close) = label_and_lines(downed_window(true, None));
        assert_eq!(label, "Return to home point");
        assert!(lines[1].contains("home point"));
        assert_eq!(close, "R or Enter returns");
        let (label, lines, _) = label_and_lines(downed_window(false, None));
        assert_eq!(label, "Return");
        assert!(lines[1].contains("starting point"));
        for campaign in [false, true] {
            let (label, lines, close) = label_and_lines(downed_window(campaign, Some(25)));
            assert_eq!(label, "Reraise");
            assert!(lines[1].contains("25%"), "{lines:?}");
            assert_eq!(close, "R or Enter rises");
        }
    }

    /// The slot this window reads is the one Reraise I-III fill.
    #[test]
    fn the_reraise_slot_is_the_reraise_spells_slot() {
        use world_core::complete_magic::slot;
        use world_core::spellbook::Spell;
        for spell in [Spell::Reraise, Spell::ReraiseII, Spell::ReraiseIII] {
            assert_eq!(slot(spell), RERAISE_SLOT);
        }
    }
}
