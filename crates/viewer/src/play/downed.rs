//! The window shown while the player is down: a button (and R, or Enter /
//! the gamepad's confirm) returns to the home point. ENGINE window: the
//! original client asks the same question in its own menu.
use super::{KeyAction, PlayState};
use ui::game::{Hit, Modal, ServiceChoice};
use winit::keyboard::KeyCode;

/// The choice id of the return button.
const RETURN: u8 = 0;

impl PlayState {
    pub(super) fn downed_modal(&self) -> Option<Modal> {
        if self.health.hp > 0 || self.pause_menu.is_some() {
            return None;
        }
        let campaign = self.career.campaign().is_some();
        let label = if campaign {
            "Return to home point"
        } else {
            "Return"
        };
        Some(Modal::Passage {
            title: "Knocked out".into(),
            status: vec![
                "You have been knocked out.".into(),
                if campaign {
                    "Return to your home point, or wait to be raised.".into()
                } else {
                    "Return to the starting point, or wait to be raised.".into()
                },
            ],
            choices: vec![ServiceChoice {
                id: RETURN,
                label: label.into(),
                blocker: None,
            }],
            close: "R or Enter returns".into(),
        })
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
