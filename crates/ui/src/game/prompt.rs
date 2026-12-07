//! Yes/No prompts on the client's `comyn` window (Classic, owned field
//! art): return to title and the Holla retreat.
//!
//! Retail: `comyn`'s place, frame, its own Yes and No labels and the hand
//! on the focused one. Engine-authored: the question on the window's text
//! rows above the choices, then the engine's notice in gold when there is
//! one, else a short explanation (the window holds three rows; the Holla
//! explanation is a shorter wording of the engine window's); a Yes the
//! engine refuses dimmed, the hand on a choice that answers.
use super::retail::{GOLD, WHITE};
use super::*;

/// The question's rows above the choices, and their inset.
const QUESTION_ROWS: usize = 3;
const TEXT_X: i32 = 8;

impl GameHud {
    pub(super) fn retail_prompt_ready(&self, m: &Model) -> bool {
        matches!(
            &m.modal,
            Some(Modal::ReturnTitle { .. } | Modal::HollaRetreat { .. })
        ) && self.has_records(&["comyn", "helpwind"])
    }

    pub(super) fn retail_prompt(&mut self, m: &Model, screen: (u32, u32)) {
        let Some(art) = self.field_art.clone() else {
            return;
        };
        // (question, help, notice, focus, yes, no)
        let (question, help, notice, focus, yes, no) = match &m.modal {
            Some(Modal::ReturnTitle {
                blocker,
                busy,
                message,
            }) => (
                "Save and return to title?",
                message
                    .as_deref()
                    .unwrap_or("Your journey stays open until saving succeeds."),
                blocker.as_deref(),
                1,
                (Hit::ReturnTitleConfirm, !busy && blocker.is_none()),
                (Hit::ReturnTitleCancel, !busy),
            ),
            Some(Modal::HollaRetreat { offer, busy, yes }) => (
                "Withdraw from Holla?",
                "You return beside the Memory Flux: no victory, healing or refunds.",
                offer.blocker.as_deref(),
                if *yes { 1 } else { 2 },
                (Hit::HollaRetreatConfirm, !busy && offer.blocker.is_none()),
                (Hit::HollaRetreatCancel, !busy),
            ),
            _ => return,
        };
        let Some(menu) = art.menu("comyn") else {
            return;
        };
        // The hand rests on a choice that answers.
        let focus = match (focus, yes.1, no.1) {
            (1, false, true) => 2,
            (2, true, false) => 1,
            (f, ..) => f,
        };
        let mut disabled = Vec::new();
        if !yes.1 {
            disabled.push(1);
        }
        if !no.1 {
            disabled.push(2);
        }
        self.retail_choices(
            &art,
            "comyn",
            screen,
            (0, 0),
            focus,
            &disabled,
            &[yes.0, no.0],
            0,
        );
        let t = art.place("comyn", screen);
        let (x, y, w, _) = menu.rect(0);
        let width = w - 2 * TEXT_X;
        let (more, tint) = match notice {
            Some(n) => (n, GOLD),
            None => (help, WHITE),
        };
        let rows: Vec<(String, [f32; 4])> = art
            .wrap(question, width)
            .into_iter()
            .map(|l| (l, WHITE))
            .chain(art.wrap(more, width).into_iter().map(|l| (l, tint)))
            .collect();
        let shown = rows.len().min(QUESTION_ROWS);
        for (k, (line, tint)) in rows.iter().take(shown).enumerate() {
            let line = if k + 1 == shown && rows.len() > shown {
                art.fit_ellipsis(&format!("{line} {}", rows[shown].0), width)
            } else {
                line.clone()
            };
            let ty = y + 8 + 16 * k as i32;
            self.owned_text(&art, t, &line, (x + TEXT_X, ty), *tint, width);
        }
    }
}
