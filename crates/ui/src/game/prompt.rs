//! Questions and engine menus on the client's own windows (Classic, owned
//! field art).
//!
//! Yes/No questions (return to title, the Holla retreat, exit without
//! saving) on `comyn`: its place, frame, own Yes and No labels and the hand
//! on the focused one. Engine-authored: the question on the window's text
//! rows above the choices, then the engine's notice in gold when there is
//! one, else a short explanation (the window holds three rows; the Holla
//! explanation is a shorter wording of the engine window's); a Yes the
//! engine refuses dimmed, the hand on a choice that answers.
//!
//! Engine menus (Config, the game menu) on the client's event choice window
//! (`evitem`: eight rows on their bars, the hand). Retail's own config and
//! system windows carry pre-drawn labels for settings and commands the
//! engine does not have, so the rows are the engine's labels in the owned
//! font. Engine-authored: the menu's name over the window, Close in its
//! lower right (the help window covers the strip's right end), the status
//! and the chosen row's notice on the help line.
use super::retail::{RetailRow, GOLD, GREY, WHITE};
use super::*;

/// The question's rows above the choices, and their inset.
const QUESTION_ROWS: usize = 3;
const TEXT_X: i32 = 8;

/// A Yes/No question.
struct Question<'a> {
    text: &'a str,
    more: &'a str,
    notice: Option<&'a str>,
    /// 1 Yes, 2 No.
    focus: usize,
    yes: (Hit, bool),
    no: (Hit, bool),
}

/// A row of an engine menu: label, hit, answers.
type MenuRow = (String, Hit, bool);

impl GameHud {
    pub(super) fn retail_prompt_ready(&self, m: &Model) -> bool {
        let question = matches!(
            &m.modal,
            Some(Modal::ReturnTitle { .. } | Modal::HollaRetreat { .. })
        ) || matches!(
            &m.modal,
            Some(Modal::Pause {
                confirm_exit: true,
                ..
            })
        );
        question && self.has_records(&["comyn", "helpwind"])
    }

    pub(super) fn retail_prompt(&mut self, m: &Model, screen: (u32, u32)) {
        let q = match &m.modal {
            Some(Modal::ReturnTitle {
                blocker,
                busy,
                message,
            }) => Question {
                text: "Save and return to title?",
                more: message
                    .as_deref()
                    .unwrap_or("Your journey stays open until saving succeeds."),
                notice: blocker.as_deref(),
                focus: 1,
                yes: (Hit::ReturnTitleConfirm, !busy && blocker.is_none()),
                no: (Hit::ReturnTitleCancel, !busy),
            },
            Some(Modal::HollaRetreat { offer, busy, yes }) => Question {
                text: "Withdraw from Holla?",
                more: "You return beside the Memory Flux: no victory, healing or refunds.",
                notice: offer.blocker.as_deref(),
                focus: if *yes { 1 } else { 2 },
                yes: (Hit::HollaRetreatConfirm, !busy && offer.blocker.is_none()),
                no: (Hit::HollaRetreatCancel, !busy),
            },
            Some(Modal::Pause { busy, .. }) => Question {
                text: "Exit without saving?",
                more: "Unsaved progress will be discarded.",
                notice: busy.then_some("Saving journey... please wait."),
                focus: 2,
                yes: (Hit::PauseConfirmExit, !busy),
                no: (Hit::PauseCancelExit, !busy),
            },
            _ => return,
        };
        self.retail_yes_no(screen, q);
    }

    fn retail_yes_no(&mut self, screen: (u32, u32), q: Question<'_>) {
        let Some(art) = self.field_art.clone() else {
            return;
        };
        let Some(menu) = art.menu("comyn") else {
            return;
        };
        // The hand rests on a choice that answers.
        let focus = match (q.focus, q.yes.1, q.no.1) {
            (1, false, true) => 2,
            (2, true, false) => 1,
            (f, ..) => f,
        };
        let mut disabled = Vec::new();
        if !q.yes.1 {
            disabled.push(1);
        }
        if !q.no.1 {
            disabled.push(2);
        }
        self.retail_choices(
            &art,
            "comyn",
            screen,
            (0, 0),
            focus,
            &disabled,
            &[q.yes.0, q.no.0],
            0,
        );
        let t = art.place("comyn", screen);
        let (x, y, w, _) = menu.rect(0);
        let width = w - 2 * TEXT_X;
        let (more, tint) = match q.notice {
            Some(n) => (n, GOLD),
            None => (q.more, WHITE),
        };
        let rows: Vec<(String, [f32; 4])> = art
            .wrap(q.text, width)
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

    /// The engine's Config (session commands) on `evitem`.
    pub(super) fn retail_config_ready(&self, m: &Model) -> bool {
        matches!(&m.modal, Some(Modal::Config { .. }))
            && self.field.actions.is_none()
            && self.has_records(&["evitem", "helpwind"])
    }

    pub(super) fn retail_config(&mut self, m: &Model, screen: (u32, u32)) {
        let Some(Modal::Config {
            selected,
            status,
            rows,
        }) = &m.modal
        else {
            return;
        };
        let list: Vec<MenuRow> = rows
            .iter()
            .map(|r| {
                (
                    r.label.clone(),
                    Hit::ConfigChoice(r.id),
                    r.blocker.is_none(),
                )
            })
            .collect();
        let current = rows.iter().position(|r| r.id == *selected);
        let notice = current
            .and_then(|i| rows[i].blocker.as_deref())
            .filter(|n| n != status);
        self.retail_menu(
            screen,
            "Config",
            &list,
            current,
            (status, notice),
            Some(("Close", Hit::ConfigClose)),
            &[],
        );
    }

    /// The game menu (Pause, not its exit question) on `evitem`.
    pub(super) fn retail_pause_ready(&self, m: &Model) -> bool {
        matches!(
            &m.modal,
            Some(Modal::Pause {
                confirm_exit: false,
                ..
            })
        ) && self.field.actions.is_none()
            && self.has_records(&["evitem", "helpwind"])
    }

    pub(super) fn retail_pause(&mut self, m: &Model, screen: (u32, u32)) {
        let Some(Modal::Pause {
            selected,
            busy,
            online,
            message,
            error_detail,
            retreat,
            ..
        }) = &m.modal
        else {
            return;
        };
        // The engine window's rows and readiness (menus.rs).
        let title_row = 4 + usize::from(retreat.is_some());
        let list: Vec<MenuRow> = ["Resume", "Save", "Save & Exit", "Exit without saving"]
            .into_iter()
            .chain(retreat.iter().map(|_| "Withdraw from Holla"))
            .chain(["Return to Title"])
            .enumerate()
            .map(|(i, label)| {
                let ready = !busy
                    && (*online || i == 0 || i == 3)
                    && (i != 4
                        || i == title_row
                        || retreat.as_ref().is_some_and(|o| o.blocker.is_none()));
                (label.to_string(), Hit::PauseChoice(i as u8), ready)
            })
            .collect();
        let status = if *busy {
            "Saving journey... please wait."
        } else if *selected == 4 && retreat.as_ref().is_some_and(|o| o.blocker.is_some()) {
            retreat.as_ref().and_then(|o| o.blocker.as_deref()).unwrap()
        } else {
            message
                .as_deref()
                .unwrap_or("World time is paused until this menu closes.")
        };
        self.retail_menu(
            screen,
            "Game Menu",
            &list,
            Some(usize::from(*selected)),
            (status, error_detail.as_deref()),
            None,
            &[],
        );
    }

    /// An engine menu on `evitem`: `title` over it, its rows (a row that
    /// does not answer is grey and has no target), `lines` of explanation
    /// in the rows left free below them (a row's gap first), `close` in its
    /// lower right, `status` and `notice` on the help line.
    #[allow(clippy::too_many_arguments)]
    fn retail_menu(
        &mut self,
        screen: (u32, u32),
        title: &str,
        rows: &[MenuRow],
        selected: Option<usize>,
        (status, notice): (&str, Option<&str>),
        close: Option<(&str, Hit)>,
        lines: &[String],
    ) {
        let Some(art) = self.field_art.clone() else {
            return;
        };
        let list: Vec<RetailRow> = rows
            .iter()
            .map(|(label, hit, ready)| RetailRow {
                item: None,
                label: label.clone(),
                value: None,
                tint: if *ready { WHITE } else { GREY },
                hit: *hit,
            })
            .collect();
        let b = self.hits.len();
        if let (Some(t), Some(menu)) = (
            self.retail_rows(&art, "evitem", screen, &list, selected),
            art.menu("evitem"),
        ) {
            let (x, y) = menu.anchor(0);
            let (_, _, w, h) = menu.rect(0);
            let name = art.fit_ellipsis(title, 110);
            self.owned_text(&art, t, &name, (x + 4, y - 18), WHITE, 110);
            // The explanation in the free rows below the choices.
            let n = menu.elements.len().saturating_sub(1);
            let used = rows.len().min(n);
            if !lines.is_empty() && used + 1 < n {
                let (_, _, rw, _) = menu.rect(1);
                let wrapped: Vec<String> =
                    lines.iter().flat_map(|l| art.wrap(l, rw - 12)).collect();
                let room = n - used - 1;
                for (k, line) in wrapped.iter().take(room).enumerate() {
                    let (rx, ry, _, rh) = menu.rect(used + 2 + k);
                    let line = if k + 1 == room && wrapped.len() > room {
                        art.fit_ellipsis(&format!("{line} {}", wrapped[room]), rw - 12)
                    } else {
                        line.clone()
                    };
                    self.owned_text(&art, t, &line, (rx + 6, ry + (rh - 16) / 2), WHITE, rw - 12);
                }
            }
            if let Some((label, hit)) = close {
                let label = art.fit_ellipsis(label, 120);
                let cw = art.text_width(&label);
                let cy = y + h - 22;
                self.owned_text(&art, t, &label, (x + w - 10 - cw, cy), GOLD, cw);
                let r = self.rect_px(t, (x + w - cw - 14, cy - 2, cw + 8, 18));
                self.hits.push((r, hit));
            }
        }
        // Rows that do not answer have no target (as the engine window's).
        let refused: Vec<Hit> = rows
            .iter()
            .filter(|(_, _, ready)| !ready)
            .map(|(_, hit, _)| *hit)
            .collect();
        let mut k = b;
        while k < self.hits.len() {
            if refused.contains(&self.hits[k].1) {
                self.hits.remove(k);
            } else {
                k += 1;
            }
        }
        self.retail_help(&art, screen, status, notice, None);
    }
}

impl GameHud {
    /// Warp lists (home points, outposts...) and passages (boats, gates)
    /// on `evitem`: the engine's lines in the free rows, a blocked row's
    /// reason after its label, Close in the window.
    pub(super) fn retail_service_ready(&self, m: &Model) -> bool {
        matches!(&m.modal, Some(Modal::Warp { .. } | Modal::Passage { .. }))
            && self.has_records(&["evitem", "helpwind"])
    }

    pub(super) fn retail_service(&mut self, m: &Model, screen: (u32, u32)) {
        let label = |c: &ServiceChoice| match &c.blocker {
            Some(b) => format!("{} - {b}", c.label),
            None => c.label.clone(),
        };
        let (title, lines, rows, selected, close) = match &m.modal {
            Some(Modal::Warp {
                title,
                lines,
                rows,
                selected,
            }) => (
                title,
                lines,
                rows,
                Some(usize::from(*selected).min(rows.len().saturating_sub(1))),
                "Close",
            ),
            Some(Modal::Passage {
                title,
                status,
                choices,
                close,
            }) => (title, status, choices, None, close.as_str()),
            _ => return,
        };
        let list: Vec<MenuRow> = rows
            .iter()
            .map(|c| (label(c), Hit::PassageAction(c.id), c.blocker.is_none()))
            .collect();
        let count = match selected {
            Some(i) if rows.len() > 8 => format!("{} of {}", i + 1, rows.len()),
            _ => String::new(),
        };
        // A long list pages by the window's rows: no room for the lines.
        let lines: &[String] = if rows.len() > 6 { &[] } else { lines };
        self.retail_menu(
            screen,
            title,
            &list,
            selected,
            (&count, None),
            Some((close, Hit::PassageClose)),
            lines,
        );
    }
}

impl GameHud {
    /// Travel during a journey on `evitem`: a row per destination (the
    /// current one marked), the chosen row travels on a second click,
    /// Back (Cancel while travelling) in the window, the engine's message
    /// and error on the help line. Before play (no field) it keeps the
    /// engine window.
    pub(super) fn retail_travel_ready(&self, m: &Model) -> bool {
        matches!(&m.modal, Some(Modal::Travel { journey: true, .. }))
            && self.has_records(&["evitem", "helpwind"])
    }

    pub(super) fn retail_travel(&mut self, m: &Model, screen: (u32, u32)) {
        let Some(Modal::Travel {
            destinations,
            current,
            selected,
            progress,
            cancellable,
            error,
            ..
        }) = &m.modal
        else {
            return;
        };
        self.dialogue = None;
        self.page = 0;
        self.pages = 1;
        let idle = progress.is_none();
        let list: Vec<MenuRow> = destinations
            .iter()
            .take(8)
            .enumerate()
            .map(|(i, name)| {
                let label = if i == *current {
                    format!("{name} - Current")
                } else {
                    name.clone()
                };
                let hit = if i == *selected {
                    Hit::TravelOpen
                } else {
                    Hit::TravelChoose(i)
                };
                (label, hit, idle)
            })
            .collect();
        let status = progress
            .as_deref()
            .unwrap_or("Finish combat and close dialogue before travelling.");
        let notice = error.as_deref().filter(|_| idle);
        let close = if idle { "Back" } else { "Cancel" };
        self.retail_menu(
            screen,
            "Travel",
            &list,
            Some(*selected),
            (status, notice),
            (idle || *cancellable).then_some((close, Hit::TravelClose)),
            &[],
        );
    }
}
