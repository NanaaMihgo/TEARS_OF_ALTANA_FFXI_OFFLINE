//! The journal window in the Classic interface: one list at a time on the
//! client's own quest page.
//!
//! Retail record: `quset` (the 366x248 quest and mission page, fifteen
//! 356x16 text rows), with `helpwind` above it. Engine-authored: what
//! stands on the rows. The first row holds the tabs (Missions, Quests,
//! Titles) over the groups, the group's name over its entries, and the
//! entry's title over its text; the client's hand is on the chosen row and
//! its `numctrl` marks turn a long list or text. The help line holds Back,
//! the count, Track (or Open) and Close. Without the records the same
//! lists stand in an engine window.
use super::retail::{GOLD, GREY, WHITE};
use super::*;
use crate::field::FieldArt;
use crate::journal_view::{Pane, Row, View, TABS};
use crate::layout::{Look, Transform};

/// Text inset inside a row, and the room of the marks at its right end
/// (authored).
const TEXT_X: i32 = 8;
const MARKS: i32 = 20;
/// How far an entry stands in under its heading, clear of the hand.
const INSET: i32 = 18;

/// The words of a list's line, left and right, and what it answers.
struct Line {
    left: String,
    right: String,
    /// A section's heading, or a completed entry.
    heading: bool,
    done: bool,
    hit: Option<Hit>,
}

/// The lines of the list `v` shows, the first one shown with `shown` lines
/// of room, and the chosen line.
fn lines(
    v: &View,
    scroll: &mut crate::journal_view::Scroll,
    shown: usize,
) -> (Vec<Line>, usize, usize) {
    if v.pane == Pane::Groups {
        let first = scroll.groups(v, shown);
        let lines = v
            .groups
            .iter()
            .enumerate()
            .map(|(i, g)| Line {
                left: g.label.clone(),
                right: View::count_line(g),
                heading: false,
                done: false,
                hit: Some(Hit::JournalGroup(i as u16)),
            })
            .collect();
        return (lines, first, v.group);
    }
    let rows = v.rows();
    let first = scroll.entries(v, &rows, shown);
    let lines = rows
        .iter()
        .map(|r| match *r {
            Row::Section(name) => Line {
                left: format!(
                    "{name} ({})",
                    v.entries.iter().filter(|e| e.section == name).count()
                ),
                right: String::new(),
                heading: true,
                done: false,
                hit: None,
            },
            Row::Entry(i) => {
                let e = &v.entries[i];
                Line {
                    left: e.label.clone(),
                    right: if e.tracked { "tracked" } else { "" }.into(),
                    heading: false,
                    done: e.section == "Completed",
                    hit: Some(Hit::JournalEntry(i as u16)),
                }
            }
        })
        .collect();
    (lines, first, v.row(&rows))
}

impl GameHud {
    pub(super) fn retail_quest_log_ready(&self, m: &Model) -> bool {
        matches!(&m.modal, Some(Modal::QuestLog(_))) && self.has_records(&["quset", "helpwind"])
    }

    /// The text shown, by its own pages; any list forgets them.
    fn quest_text(&mut self, v: &View) {
        let identity = (u32::MAX, v.title.clone(), v.body.clone());
        if v.pane != Pane::Text {
            self.dialogue = None;
            self.page = 0;
            self.pages = 1;
        } else if self.dialogue.as_ref() != Some(&identity) {
            self.page = 0;
            self.dialogue = Some(identity);
        }
    }

    pub(super) fn retail_quest_log(&mut self, m: &Model, screen: (u32, u32)) {
        let (Some(Modal::QuestLog(v)), Some(art)) = (&m.modal, self.field_art.clone()) else {
            return;
        };
        self.quest_text(v);
        let Some(menu) = art.menu("quset") else {
            return;
        };
        let count = menu.elements.len().saturating_sub(1);
        if count < 2 {
            return;
        }
        let shown = count - 1;
        let Some(t) = self.retail_window(&art, "quset", screen, (0, 0), |_| Look::default()) else {
            return;
        };
        let (x1, y1, rw, _) = menu.rect(1);
        let width = rw - 2 * TEXT_X - MARKS;
        match v.pane {
            Pane::Groups => {
                let mut at = x1 + TEXT_X;
                for (i, tab) in TABS.iter().enumerate() {
                    let tw = art.text_width(tab);
                    let tint = if usize::from(v.tab) == i { GOLD } else { GREY };
                    self.owned_text(&art, t, tab, (at, y1 + 1), tint, tw);
                    let r = self.rect_px(t, (at - 8, y1, tw + 16, 16));
                    self.hits.push((r, Hit::JournalTab(i as u8)));
                    at += tw + 28;
                }
            }
            Pane::Entries => {
                let name = v.groups.get(v.group).map_or("", |g| g.label.as_str());
                let name = art.fit_ellipsis(name, width);
                self.owned_text(&art, t, &name, (x1 + TEXT_X, y1 + 1), GOLD, width);
            }
            Pane::Text => {
                let name = art.fit_ellipsis(&v.title, width);
                self.owned_text(&art, t, &name, (x1 + TEXT_X, y1 + 1), GOLD, width);
            }
        }
        let (marks, counter) = if v.pane == Pane::Text || v.groups.is_empty() {
            let paragraphs: Vec<String> = v.body.split('\n').map(str::to_string).collect();
            let text =
                crate::items::wrap_lines(&paragraphs, width, |c| art.text_width(&c.to_string()));
            self.pages = text.len().div_ceil(shown).max(1);
            self.page = self.page.min(self.pages - 1);
            for (k, line) in text.iter().skip(self.page * shown).take(shown).enumerate() {
                let (rx, ry, _, _) = menu.rect(k + 2);
                self.owned_text(&art, t, line, (rx + TEXT_X, ry + 1), WHITE, width);
            }
            let marks = (
                (self.page > 0).then_some(Hit::DialoguePage(false)),
                (self.page + 1 < self.pages).then_some(Hit::DialoguePage(true)),
            );
            let counter = if self.pages > 1 {
                format!("Page {}/{}", self.page + 1, self.pages)
            } else {
                String::new()
            };
            (marks, counter)
        } else {
            let (lines, first, at) = lines(v, &mut self.journal_scroll, shown);
            for (k, line) in lines.iter().skip(first).take(shown).enumerate() {
                self.quest_row(&art, t, menu.rect(k + 2), line);
            }
            if let Some(k) = at.checked_sub(first).filter(|k| *k < shown) {
                // The hand stands in the rows' own margin: left of this
                // record there is no screen.
                let mut inside = t;
                inside.ox += INSET as f32 * t.sx;
                art.layout
                    .paint_cursor(&mut self.canvas, menu, inside, k + 2, 0);
            }
            let marks = (
                (first > 0).then_some(Hit::JournalScroll(v.pane, false)),
                (first + shown < lines.len()).then_some(Hit::JournalScroll(v.pane, true)),
            );
            let counter = match v.pane {
                Pane::Groups => format!("{}/{}", v.group + 1, v.groups.len()),
                _ => format!("{}/{}", v.entry + 1, v.entries.len()),
            };
            (marks, counter)
        };
        let (x, y, w, h) = menu.rect(0);
        let sheet = art
            .layout
            .sheets
            .get("numctrl")
            .is_some_and(|s| s.len() > 4);
        for (hit, sprite, at) in [
            (marks.0, 4, (x + w - 18, y + 22)),
            (marks.1, 3, (x + w - 18, y + h - 13)),
        ] {
            let Some(hit) = hit else { continue };
            if sheet {
                art.layout
                    .paint_turned_sprite(&mut self.canvas, t, "numctrl", sprite, at);
            }
            let r = self.rect_px(t, (at.0 - 4, at.1 - 4, 18, 18));
            self.hits.push((r, hit));
        }
        let r = self.rect_px(t, menu.rect(0));
        self.hits.push((r, Hit::JournalPane(v.pane)));
        self.quest_log_help(&art, screen, v, &counter);
    }

    fn quest_row(
        &mut self,
        art: &FieldArt,
        t: Transform,
        (x, y, w, h): (i32, i32, i32, i32),
        line: &Line,
    ) {
        let width = w - 2 * TEXT_X - MARKS;
        // Under its heading an entry stands in, clear of the hand.
        let inset = if line.heading { 0 } else { INSET };
        let right = art.text_width(&line.right);
        let room = width - inset - if right > 0 { right + 10 } else { 0 };
        let left = art.fit_ellipsis(&line.left, room);
        let tint = match (line.heading, line.done) {
            (true, _) => GOLD,
            (_, true) => [0.78, 0.78, 0.78, 1.],
            _ => WHITE,
        };
        self.owned_text(art, t, &left, (x + TEXT_X + inset, y + 1), tint, room);
        if right > 0 {
            let at = (x + TEXT_X + width - right, y + 1);
            self.owned_text(art, t, &line.right, at, GOLD, right);
        }
        if let Some(hit) = line.hit {
            let r = self.rect_px(t, (x, y, w - MARKS, h));
            self.hits.push((r, hit));
        }
    }

    /// `helpwind`: Back, the count, Track or Open, and Close (authored).
    fn quest_log_help(&mut self, art: &FieldArt, screen: (u32, u32), v: &View, counter: &str) {
        let Some(menu) = art.menu("helpwind") else {
            return;
        };
        let Some(t) = self.retail_window(art, "helpwind", screen, (0, 0), |_| Look::default())
        else {
            return;
        };
        let (x, y, w, h) = menu.rect(0);
        let mut at = x + 6;
        let back = v.pane != Pane::Groups;
        // The list names what it chose: only a page of its own is tracked.
        let track = v
            .kind
            .track_label()
            .filter(|l| v.pane != Pane::Groups || *l == "Open");
        let items = [
            (if back { "Back" } else { "" }, Some(Hit::JournalBack)),
            (track.unwrap_or_default(), Some(Hit::JournalTrack)),
            (counter, None),
        ];
        for (text, hit) in items {
            if text.is_empty() {
                continue;
            }
            let tw = art.text_width(text);
            let tint = if hit.is_some() { GOLD } else { WHITE };
            self.owned_text(art, t, text, (at, y + 9), tint, tw);
            if let Some(hit) = hit {
                let r = self.rect_px(t, (at - 3, y, tw + 6, h));
                self.hits.push((r, hit));
            }
            at += tw + 14;
        }
        let cw = art.text_width("Close");
        self.owned_text(art, t, "Close", (x + w - 6 - cw, y + 9), GOLD, cw);
        let r = self.rect_px(t, (x + w - cw - 10, y, cw + 10, h));
        self.hits.push((r, Hit::JournalClose));
    }

    /// The same lists in an engine window, where the client's records are
    /// not there.
    pub(super) fn quest_log_panel(&mut self, m: &Model, screen: (u32, u32), d: f32) {
        let Some(Modal::QuestLog(v)) = &m.modal else {
            return;
        };
        self.quest_text(v);
        const PITCH: f32 = 21.;
        const SHOWN: usize = 14;
        let (sw, sh) = (screen.0 as f32 / d, screen.1 as f32 / d);
        let w = 616f32.min(sw - 8.);
        let x = (sw - w) / 2.;
        let y = ((sh - 436.) / 2.).max(0.);
        let window = rect(x, y, w, 436., d, screen);
        self.bounds.push(window);
        self.frame(window, d);
        let (gold, white, muted) = ([236, 216, 149], [235, 239, 251], [168, 185, 214]);
        let head = match v.pane {
            Pane::Groups => "Journal",
            Pane::Entries => v.groups.get(v.group).map_or("", |g| g.label.as_str()),
            Pane::Text => v.title.as_str(),
        };
        let tabs = v.pane == Pane::Groups;
        self.text(
            head,
            rect(
                x + 16.,
                y + 12.,
                if tabs { 130. } else { w - 32. },
                27.,
                d,
                screen,
            ),
            18. * d,
            gold,
            1,
        );
        if tabs {
            for (i, tab) in TABS.iter().enumerate() {
                let r = rect(x + 150. + i as f32 * 134., y + 10., 126., 26., d, screen);
                if usize::from(v.tab) == i {
                    self.selection_band(r);
                }
                let name = if usize::from(v.tab) == i {
                    format!("> {tab}")
                } else {
                    (*tab).to_string()
                };
                self.button(&name, r, Hit::JournalTab(i as u8), true, d);
            }
        }
        let top = y + 50.;
        let (up, down);
        if v.pane == Pane::Text || v.groups.is_empty() {
            let size = 14. * d;
            let text: Vec<String> = v
                .body
                .split('\n')
                .flat_map(|p| {
                    if p.trim().is_empty() {
                        vec![String::new()]
                    } else {
                        wrap_text(p, (w - 52.) * d, |c| self.advance(c, size))
                    }
                })
                .collect();
            self.pages = text.len().div_ceil(SHOWN).max(1);
            self.page = self.page.min(self.pages - 1);
            for (k, line) in text.iter().skip(self.page * SHOWN).take(SHOWN).enumerate() {
                if line.is_empty() {
                    continue;
                }
                let r = rect(x + 16., top + k as f32 * PITCH, w - 48., PITCH, d, screen);
                self.text(line, r, size, white, 1);
            }
            up = (self.page > 0).then_some(Hit::DialoguePage(false));
            down = (self.page + 1 < self.pages).then_some(Hit::DialoguePage(true));
        } else {
            let (lines, first, at) = lines(v, &mut self.journal_scroll, SHOWN);
            for (k, line) in lines.iter().enumerate().skip(first).take(SHOWN) {
                let ry = top + (k - first) as f32 * PITCH;
                let bar = rect(x + 30., ry - 2., w - 66., PITCH - 1., d, screen);
                if k == at {
                    self.selection_fill(bar);
                }
                let inset = if line.heading { 16. } else { 38. };
                let right = if line.right.is_empty() { 0. } else { 110. };
                let rgb = match (line.heading, line.done) {
                    (true, _) => gold,
                    (_, true) => muted,
                    _ => white,
                };
                self.text(
                    &line.left,
                    rect(x + inset, ry, w - inset - 42. - right, PITCH, d, screen),
                    13. * d,
                    rgb,
                    1,
                );
                if right > 0. {
                    self.text(
                        &line.right,
                        rect(x + w - 42. - 104., ry, 104., PITCH, d, screen),
                        13. * d,
                        gold,
                        1,
                    );
                }
                if let Some(hit) = line.hit {
                    self.hits.push((bar, hit));
                }
            }
            up = (first > 0).then_some(Hit::JournalScroll(v.pane, false));
            down = (first + SHOWN < lines.len()).then_some(Hit::JournalScroll(v.pane, true));
        }
        let by = y + 436. - 48.;
        let back = (v.pane != Pane::Groups).then_some(Hit::JournalBack);
        let track = v
            .kind
            .track_label()
            .filter(|l| v.pane != Pane::Groups || *l == "Open");
        let buttons = [
            ("Back", back, 90.),
            ("Up", up, 70.),
            ("Down", down, 70.),
            (
                track.unwrap_or("Track"),
                track.map(|_| Hit::JournalTrack),
                100.,
            ),
            ("Close", Some(Hit::JournalClose), 100.),
        ];
        let mut bx = x + 16.;
        for (label, hit, bw) in buttons {
            self.button(
                label,
                rect(bx, by, bw, 32., d, screen),
                hit.unwrap_or(Hit::JournalClose),
                hit.is_some(),
                d,
            );
            bx += bw + 8.;
        }
        self.hits.push((window, Hit::JournalPane(v.pane)));
    }
}

#[cfg(test)]
mod tests {
    use super::super::retail::tests::{font, hud_with_window_records, shop};
    use super::*;
    use crate::journal_view::tests::full;

    fn shown(pane: Pane) -> Model {
        Model {
            modal: Some(Modal::QuestLog(View { pane, ..full() })),
            ..shop(0, None, false)
        }
    }
    fn hits(hud: &GameHud) -> Vec<Hit> {
        hud.hit_regions().into_iter().map(|(_, h)| h).collect()
    }

    /// Each page on `quset`, with its first and last rows inside the page
    /// and every control of it answering.
    fn pages(hud: &mut GameHud, screen: (u32, u32), dpi: f32) {
        hud.update(shown(Pane::Groups), screen, dpi).unwrap();
        let h = hits(hud);
        for want in [
            Hit::JournalTab(0),
            Hit::JournalTab(1),
            Hit::JournalTab(2),
            Hit::JournalGroup(0),
            Hit::JournalGroup(12),
            Hit::JournalClose,
            Hit::JournalPane(Pane::Groups),
        ] {
            assert!(h.contains(&want), "{want:?}");
        }
        assert!(!h.contains(&Hit::JournalBack) && !h.contains(&Hit::JournalTrack));
        assert!(hud.visible.iter().any(|l| l.contains("San d'Oria")));
        assert!(hud.visible.iter().any(|l| l == "7 under way"));
        hud.update(shown(Pane::Entries), screen, dpi).unwrap();
        let h = hits(hud);
        for want in [
            Hit::JournalEntry(0),
            Hit::JournalEntry(3),
            Hit::JournalBack,
            Hit::JournalTrack,
            Hit::JournalScroll(Pane::Entries, true),
        ] {
            assert!(h.contains(&want), "{want:?}");
        }
        assert!(hud.visible.iter().any(|l| l.contains("Under way (22)")));
        assert!(hud.visible.iter().any(|l| l == "tracked"));
        hud.update(shown(Pane::Text), screen, dpi).unwrap();
        let h = hits(hud);
        assert!(h.contains(&Hit::DialoguePage(true)) && !h.contains(&Hit::DialoguePage(false)));
        assert!(h.contains(&Hit::JournalTrack) && h.contains(&Hit::JournalBack));
        assert!(hud.visible.iter().any(|l| l.contains("Line 0")));
        assert!(hud.page_info().1 > 1);
        hud.page(true);
        hud.update(shown(Pane::Text), screen, dpi).unwrap();
        assert!(hits(hud).contains(&Hit::DialoguePage(false)));
        assert!(!hud.visible.iter().any(|l| l.contains("Line 0")));
        // The window lies on the screen, and no row covers another.
        for pane in [Pane::Groups, Pane::Entries, Pane::Text] {
            hud.update(shown(pane), screen, dpi).unwrap();
            let all: Vec<(Rect, Hit)> = hud
                .hit_regions()
                .into_iter()
                .filter(|(_, h)| !matches!(h, Hit::JournalPane(_)))
                .collect();
            for (i, (a, ha)) in all.iter().enumerate() {
                assert!(a.w > 0 && a.h > 0, "{ha:?}");
                assert!(a.x + a.w <= screen.0 && a.y + a.h <= screen.1, "{ha:?}");
                for (b, hb) in &all[i + 1..] {
                    let apart = a.x + a.w <= b.x + 1
                        || b.x + b.w <= a.x + 1
                        || a.y + a.h <= b.y + 1
                        || b.y + b.h <= a.y + 1;
                    assert!(apart, "{pane:?}: {ha:?} {a:?} covers {hb:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn the_journal_stands_on_the_clients_quest_page() {
        let Some(mut hud) = hud_with_window_records(&[]) else {
            return;
        };
        assert!(hud.retail_quest_log_ready(&shown(Pane::Groups)));
        pages(&mut hud, (1280, 720), 1.);
    }

    #[test]
    fn the_journal_stands_in_an_engine_window_without_the_records() {
        let Some(font) = font() else {
            return;
        };
        let mut hud = GameHud::new(font).unwrap();
        for (screen, dpi) in [
            ((1280, 720), 1.),
            ((800, 600), 1.),
            ((1920, 1080), 1.),
            ((1920, 1080), 2.),
            ((640, 480), 1.),
            ((320, 240), 2.),
        ] {
            pages(&mut hud, screen, dpi);
        }
    }

    /// An empty tab says why on its first page.
    #[test]
    fn an_empty_tab_says_so() {
        let Some(font) = font() else {
            return;
        };
        let mut hud = GameHud::new(font).unwrap();
        let mut m = shown(Pane::Groups);
        if let Some(Modal::QuestLog(v)) = &mut m.modal {
            v.groups.clear();
            v.entries.clear();
            v.title.clear();
            v.kind = Default::default();
            v.body = "No titles earned yet.".into();
        }
        hud.update(m, (1280, 720), 1.).unwrap();
        assert!(hud
            .visible
            .iter()
            .any(|l| l.contains("No titles earned yet.")));
        assert!(hits(&hud).contains(&Hit::JournalTab(0)));
    }
}
