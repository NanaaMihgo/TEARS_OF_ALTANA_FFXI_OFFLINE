//! The journal on the client's own quest page.
//!
//! Retail record: `quset` (the 366x248 quest and mission page, fifteen
//! 356x16 text rows), with `helpwind` above it. Engine-authored: the
//! engine's journal is one entry per page (missions and quests together),
//! so the entry's title takes the first row in gold and its text the rows
//! after it; a text longer than the page turns with the owned `numctrl`
//! marks (the HUD's own pager); the help line holds Previous, the entry
//! count, Next, Track (a quest under way) and Close.
use super::retail::{GOLD, WHITE};
use super::*;
use crate::layout::Look;

/// Text rows of `quset` after the title row.
const BODY_ROWS: usize = 14;
/// Text inset inside a row (authored).
const TEXT_X: i32 = 8;

impl GameHud {
    pub(super) fn retail_journal_ready(&self, m: &Model) -> bool {
        matches!(&m.modal, Some(Modal::Journal { .. })) && self.has_records(&["quset", "helpwind"])
    }

    pub(super) fn retail_journal(&mut self, m: &Model, screen: (u32, u32)) {
        let (
            Some(Modal::Journal {
                kind,
                page,
                pages,
                title,
                body,
            }),
            Some(art),
        ) = (&m.modal, self.field_art.clone())
        else {
            return;
        };
        let identity = super::gear::help_identity(title, std::slice::from_ref(body));
        if self.dialogue.as_ref() != Some(&identity) {
            self.page = 0;
            self.dialogue = Some(identity);
        }
        let Some(menu) = art.menu("quset") else {
            return;
        };
        let rows = menu.elements.len().saturating_sub(1);
        if rows < 2 {
            return;
        }
        let body_rows = (rows - 1).min(BODY_ROWS);
        let Some(t) = self.retail_window(&art, "quset", screen, (0, 0), |_| Look::default()) else {
            return;
        };
        let (_, _, rw, _) = menu.rect(1);
        let width = rw - 2 * TEXT_X - 18;
        let paragraphs: Vec<String> = body.split('\n').map(str::to_string).collect();
        let lines =
            crate::items::wrap_lines(&paragraphs, width, |c| art.text_width(&c.to_string()));
        self.pages = lines.len().div_ceil(body_rows).max(1);
        self.page = self.page.min(self.pages - 1);
        let (x1, y1, _, _) = menu.rect(1);
        let name = art.fit_ellipsis(title, width);
        self.owned_text(&art, t, &name, (x1 + TEXT_X, y1 + 1), GOLD, width);
        for (k, line) in lines
            .iter()
            .skip(self.page * body_rows)
            .take(body_rows)
            .enumerate()
        {
            let (rx, ry, _, _) = menu.rect(k + 2);
            self.owned_text(&art, t, line, (rx + TEXT_X, ry + 1), WHITE, width);
        }
        let (x, y, w, h) = menu.rect(0);
        let marks = art
            .layout
            .sheets
            .get("numctrl")
            .is_some_and(|s| s.len() > 4);
        for (more, sprite, at, hit) in [
            (
                self.page > 0,
                4,
                (x + w - 18, y + 22),
                Hit::DialoguePage(false),
            ),
            (
                self.page + 1 < self.pages,
                3,
                (x + w - 18, y + h - 13),
                Hit::DialoguePage(true),
            ),
        ] {
            if !more {
                continue;
            }
            if marks {
                art.layout
                    .paint_turned_sprite(&mut self.canvas, t, "numctrl", sprite, at);
            }
            let r = self.rect_px(t, (at.0 - 4, at.1 - 4, 18, 18));
            self.hits.push((r, hit));
        }
        self.journal_help(&art, screen, *kind, *page, *pages);
    }

    /// `helpwind`: Previous, "n/N", Next and Close (authored).
    fn journal_help(
        &mut self,
        art: &crate::field::FieldArt,
        screen: (u32, u32),
        kind: JournalKind,
        page: usize,
        pages: usize,
    ) {
        let Some(menu) = art.menu("helpwind") else {
            return;
        };
        let Some(t) = self.retail_window(art, "helpwind", screen, (0, 0), |_| Look::default())
        else {
            return;
        };
        let (x, y, w, h) = menu.rect(0);
        let mut at = x + 6;
        let count = format!("{}/{}", page + 1, pages.max(1));
        let track = kind.track_label();
        let items = [
            ("Previous", (page > 0).then_some(Hit::JournalPage(false))),
            (count.as_str(), None),
            ("Next", (page + 1 < pages).then_some(Hit::JournalPage(true))),
            (
                track.unwrap_or_default(),
                track.is_some().then_some(Hit::JournalTrack),
            ),
        ];
        for (text, hit) in items {
            let tw = art.text_width(text);
            let tint = match hit {
                Some(_) => GOLD,
                None if text == count => WHITE,
                None => super::retail::GREY,
            };
            self.owned_text(art, t, text, (at, y + 9), tint, tw);
            if let Some(hit) = hit {
                let r = self.rect_px(t, (at - 3, y, tw + 6, h));
                self.hits.push((r, hit));
            }
            at += tw + 12;
        }
        let cw = art.text_width("Close");
        self.owned_text(art, t, "Close", (x + w - 6 - cw, y + 9), GOLD, cw);
        let r = self.rect_px(t, (x + w - cw - 10, y, cw + 10, h));
        self.hits.push((r, Hit::JournalClose));
    }
}
