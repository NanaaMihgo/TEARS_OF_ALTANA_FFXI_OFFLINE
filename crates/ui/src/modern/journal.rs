//! The Modern journal window (ENGINE window in the engine's own Modern
//! style, no other game's art): the tabs, then the groups, the chosen
//! group's missions or quests and the chosen one's text side by side. The
//! same `Modal::QuestLog` and hits as Classic.
use super::draw::*;
use super::*;
use crate::journal_view::{Pane, Row, View, TABS};

/// A list row and a text line, in design units.
const ROW: f32 = 25.;
const LINE: f32 = 19.;

impl Painter<'_> {
    pub(super) fn quest_log(&mut self, model: &Model) {
        let Some(Modal::QuestLog(v)) = &model.modal else {
            return;
        };
        let h = 500f32.min(self.h - 16.);
        let (x, y, w) = self.place(944., h);
        self.window(x, y, w, h, "Journal");
        for (i, tab) in TABS.iter().enumerate() {
            self.button(
                tab,
                x + 14. + i as f32 * 128.,
                y + 38.,
                120.,
                28.,
                Some(Hit::JournalTab(i as u8)),
                usize::from(v.tab) == i,
            );
        }
        let hint = match (v.pane, v.kind.track_label()) {
            (_, Some("Open")) => "Enter Open   Left/Right Tabs   Esc Back   F4 Close",
            (Pane::Text, Some(_)) => "Enter Track   Up/Down Scroll   Esc Back   F4 Close",
            (Pane::Text, None) => "Up/Down Scroll   Esc Back   F4 Close",
            _ => "Up/Down Choose   Enter Open   Left/Right Tabs   F4 Close",
        };
        let hint = self.fit(hint, 11.5, true, w - 14. - 3. * 128. - 24.);
        self.text_right(&hint, x + w - 16., y + 57., 11.5, TEXT_DIM, true);
        let (top, bottom) = (y + 74., y + h - 50.);
        let inner = w - 28.;
        // The columns keep their shares on a narrow screen.
        let groups = inner * 0.28;
        let entries = inner * 0.33;
        let text = inner - groups - entries - 16.;
        let tall = bottom - top;
        let columns = [
            (Pane::Groups, x + 14., groups),
            (Pane::Entries, x + 14. + groups + 8., entries),
            (Pane::Text, x + 14. + groups + entries + 16., text),
        ];
        for (pane, cx, cw) in columns {
            let r = self.r(cx, top, cw, tall);
            let s = self.s;
            fill_round(
                self.canvas(),
                r,
                3. * s,
                [30, 27, 22, 150],
                [18, 16, 13, 150],
            );
            let edge = if v.pane == pane {
                [196, 160, 92, 200]
            } else {
                [90, 78, 56, 120]
            };
            stroke_round(self.canvas(), r, 3. * s, s.max(1.), edge);
        }
        let list = (columns[0].1, top, columns[0].2, tall);
        self.journal_groups(v, list);
        self.journal_entries(v, (columns[1].1, top, columns[1].2, tall));
        self.journal_text(v, (columns[2].1, top, columns[2].2, tall));
        let by = y + h - 42.;
        let bx = columns[2].1;
        // Both buttons and the page between them stand under the text; a
        // narrow screen keeps the buttons.
        let button = 116f32.min((text - 8.) / 2.);
        if let Some(label) = v.kind.track_label() {
            self.button(label, bx, by, button, 28., Some(Hit::JournalTrack), false);
        }
        let (page, pages) = (self.hud.page, self.hud.pages);
        if pages > 1 {
            let count = format!("Page {} of {pages}", page + 1);
            if self.width(&count, 12., true) + 24. <= text - 2. * button {
                self.text(&count, bx + button + 12., by + 18., 12., TEXT_DIM, true);
            }
        }
        self.button(
            "Close",
            bx + text - button,
            by,
            button,
            28.,
            Some(Hit::JournalClose),
            false,
        );
        // The rest of each column answers last, under its rows.
        for (pane, cx, cw) in columns {
            self.hit(cx, top, cw, tall, Hit::JournalPane(pane));
        }
    }

    /// A list row's bar: with the pointer where the keys are, else a quiet
    /// one that still shows what is chosen.
    fn journal_row(&mut self, x: f32, y: f32, w: f32, focused: bool) {
        if focused {
            self.selected_row(x, y, w, ROW - 2.);
        } else {
            let r = self.r(x, y, w, ROW - 2.);
            let s = self.s;
            fill_round(
                self.canvas(),
                r,
                3. * s,
                [74, 62, 40, 190],
                [52, 43, 28, 190],
            );
        }
    }

    /// The marks of a list with more above or below, and what they do.
    fn journal_marks(
        &mut self,
        (x, y, w, h): (f32, f32, f32, f32),
        pane: Pane,
        (above, below): (bool, bool),
    ) {
        for (more, glyph, at, forward) in [
            (above, "\u{25b2}", y + 13., false),
            (below, "\u{25bc}", y + h - 5., true),
        ] {
            if more {
                self.text_right(glyph, x + w - 4., at, 10., TEXT_GOLD, false);
                let hit = match pane {
                    Pane::Text => Hit::DialoguePage(forward),
                    _ => Hit::JournalScroll(pane, forward),
                };
                self.hit(x + w - 18., at - 13., 18., 18., hit);
            }
        }
    }

    fn journal_groups(&mut self, v: &View, (x, y, w, h): (f32, f32, f32, f32)) {
        let shown = (((h - 8.) / ROW) as usize).max(1);
        let first = self.hud.journal_scroll.groups(v, shown);
        self.journal_marks(
            (x, y, w, h),
            Pane::Groups,
            (first > 0, first + shown < v.groups.len()),
        );
        for (slot, (i, g)) in v
            .groups
            .iter()
            .enumerate()
            .skip(first)
            .take(shown)
            .enumerate()
        {
            let ry = y + 5. + slot as f32 * ROW;
            if i == v.group {
                self.journal_row(x + 20., ry, w - 38., v.pane == Pane::Groups);
            }
            self.hit(x + 4., ry, w - 22., ROW, Hit::JournalGroup(i as u16));
            let mut room = w - 48.;
            if g.under_way > 0 {
                let n = g.under_way.to_string();
                self.text_right(&n, x + w - 24., ry + 17., 13., TEXT_GOLD, false);
                room -= self.width(&n, 13., false) + 8.;
            }
            let label = self.fit(&g.label, 14., false, room);
            self.text(&label, x + 26., ry + 17., 14., TEXT, false);
        }
    }

    fn journal_entries(&mut self, v: &View, (x, y, w, h): (f32, f32, f32, f32)) {
        let rows = v.rows();
        let shown = (((h - 8.) / ROW) as usize).max(1);
        let first = self.hud.journal_scroll.entries(v, &rows, shown);
        self.journal_marks(
            (x, y, w, h),
            Pane::Entries,
            (first > 0, first + shown < rows.len()),
        );
        for (slot, row) in rows.iter().skip(first).take(shown).enumerate() {
            let ry = y + 5. + slot as f32 * ROW;
            match *row {
                Row::Section(name) => {
                    let n = v.entries.iter().filter(|e| e.section == name).count();
                    let text = format!("{name} ({n})");
                    self.text(&text, x + 10., ry + 16., 13., TEXT_GOLD, true);
                    self.rule_at(x + 8., ry + ROW - 4., w - 28.);
                }
                Row::Entry(i) => {
                    let e = &v.entries[i];
                    if i == v.entry {
                        self.journal_row(x + 20., ry, w - 38., v.pane == Pane::Entries);
                    }
                    self.hit(x + 4., ry, w - 22., ROW, Hit::JournalEntry(i as u16));
                    let mut room = w - 48.;
                    if e.tracked {
                        self.text_right("tracked", x + w - 24., ry + 17., 11., TEXT_GOLD, true);
                        room -= self.width("tracked", 11., true) + 8.;
                    }
                    let label = self.fit(&e.label, 14., false, room);
                    let rgb = if e.section == "Completed" {
                        [190, 184, 168]
                    } else {
                        TEXT
                    };
                    self.text(&label, x + 26., ry + 17., 14., rgb, false);
                }
            }
        }
    }

    fn journal_text(&mut self, v: &View, (x, y, w, h): (f32, f32, f32, f32)) {
        let identity = (u32::MAX, v.title.clone(), v.body.clone());
        if self.hud.dialogue.as_ref() != Some(&identity) {
            self.hud.page = 0;
            self.hud.dialogue = Some(identity);
        }
        let mut top = y + 8.;
        let title = self.wrap(&v.title, 16., w - 24.);
        for l in title.iter().take(2) {
            self.text(l, x + 12., top + 16., 16., TEXT_GOLD, true);
            top += 21.;
        }
        if !title.is_empty() {
            self.rule_at(x + 8., top + 4., w - 16.);
            top += 12.;
        }
        let rows = (((y + h - 6. - top) / LINE).floor() as usize).max(1);
        // An empty paragraph is a blank line; the marks keep the edge.
        let lines: Vec<String> = v
            .body
            .split('\n')
            .flat_map(|p| {
                if p.trim().is_empty() {
                    vec![String::new()]
                } else {
                    self.wrap(p, 14., w - 34.)
                }
            })
            .collect();
        self.hud.pages = lines.len().div_ceil(rows).max(1);
        self.hud.page = self.hud.page.min(self.hud.pages - 1);
        let (page, pages) = (self.hud.page, self.hud.pages);
        for (i, l) in lines.iter().skip(page * rows).take(rows).enumerate() {
            self.text(l, x + 12., top + 14. + i as f32 * LINE, 14., TEXT, false);
        }
        self.journal_marks((x, y, w, h), Pane::Text, (page > 0, page + 1 < pages));
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{model, state};
    use super::*;
    use crate::field::FieldState;
    use crate::game::JournalKind;
    use crate::journal_view::tests::full;

    fn drawn(v: View, screen: (u32, u32)) -> ModernHud {
        scaled(v, screen, 1.)
    }
    fn scaled(v: View, screen: (u32, u32), scale: f32) -> ModernHud {
        let font = crate::font::tests::full_ascii().encode().unwrap();
        let mut hud = ModernHud::new(font, None).unwrap();
        hud.set_state(Some(ModernState { scale, ..state() }));
        let mut m = model();
        m.modal = Some(Modal::QuestLog(v));
        hud.update(&m, &FieldState::default(), Art::default(), screen);
        hud
    }
    fn overlap(a: &R, b: &R) -> bool {
        a.x < b.x + b.w - 0.5
            && b.x < a.x + a.w - 0.5
            && a.y < b.y + b.h - 0.5
            && b.y < a.y + a.h - 0.5
    }

    /// At every screen size the window stays on the screen, its rows do not
    /// cover one another and every control answers.
    #[test]
    fn the_journal_fits_every_screen() {
        for (screen, scale) in [
            ((1280, 720), 1.),
            ((1920, 1080), 1.),
            ((2560, 1080), 1.),
            ((1024, 768), 1.),
            ((800, 600), 1.),
            ((1280, 720), 2.),
            ((1920, 1080), 1.5),
        ] {
            for pane in [Pane::Groups, Pane::Entries, Pane::Text] {
                let hud = scaled(View { pane, ..full() }, screen, scale);
                let (w, h) = (screen.0 as f32, screen.1 as f32);
                for (r, hit) in &hud.hits {
                    assert!(
                        r.x >= 0. && r.y >= 0. && r.x + r.w <= w && r.y + r.h <= h,
                        "{screen:?} {hit:?}"
                    );
                }
                let rows: Vec<&(R, Hit)> = hud
                    .hits
                    .iter()
                    .filter(|(_, h)| !matches!(h, Hit::JournalPane(_)))
                    .collect();
                for (i, a) in rows.iter().enumerate() {
                    for b in &rows[i + 1..] {
                        assert!(!overlap(&a.0, &b.0), "{screen:?} {:?} {:?}", a.1, b.1);
                    }
                }
                for hit in [
                    Hit::JournalTab(0),
                    Hit::JournalTab(1),
                    Hit::JournalTab(2),
                    Hit::JournalGroup(4),
                    Hit::JournalEntry(3),
                    Hit::JournalTrack,
                    Hit::JournalClose,
                    Hit::JournalScroll(Pane::Entries, true),
                    Hit::DialoguePage(true),
                    Hit::JournalPane(Pane::Text),
                ] {
                    assert!(hud.hit_center(hit).is_some(), "{screen:?} {hit:?}");
                }
                assert!(hud.page_info().1 > 1);
            }
        }
    }

    #[test]
    fn a_long_text_turns_and_another_entry_begins_at_its_top() {
        let mut hud = drawn(full(), (1280, 720));
        hud.page(true);
        let mut m = model();
        let mut v = full();
        m.modal = Some(Modal::QuestLog(v.clone()));
        hud.update(&m, &FieldState::default(), Art::default(), (1280, 720));
        assert_eq!(hud.page_info().0, 2);
        v.title = "Another".into();
        m.modal = Some(Modal::QuestLog(v));
        hud.update(&m, &FieldState::default(), Art::default(), (1280, 720));
        assert_eq!(hud.page_info().0, 1);
    }

    /// A page with one short entry has no marks and, for a title, no track
    /// button.
    #[test]
    fn a_short_list_has_no_marks() {
        let mut v = full();
        v.groups.truncate(2);
        v.group = 0;
        v.entries.truncate(1);
        v.entry = 0;
        v.entries[0].section = "";
        v.kind = JournalKind::Plain;
        v.body = "Short.".into();
        let hud = drawn(v, (1280, 720));
        for hit in [
            Hit::JournalScroll(Pane::Groups, true),
            Hit::JournalScroll(Pane::Entries, true),
            Hit::DialoguePage(true),
            Hit::JournalTrack,
        ] {
            assert!(hud.hit_center(hit).is_none(), "{hit:?}");
        }
    }
}
