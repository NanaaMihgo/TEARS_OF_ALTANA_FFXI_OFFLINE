//! Equipment panel using the same owned frames, glyphs and pointer as inventory.
use super::*;
impl GameHud {
    pub(super) fn equipment(&mut self, m: &Model, screen: (u32, u32), d: f32) {
        let Some(Modal::Equipment {
            slots,
            slot,
            choices,
            selected,
            details,
            defense,
            status,
            equip_enabled,
            owner,
        }) = &m.modal
        else {
            return;
        };
        self.dialogue = None;
        self.page = 0;
        self.pages = 1;
        let x = (screen.0 as f32 / d - 616.) / 2.;
        let y = (screen.1 as f32 / d - 436.) / 2.;
        let window = rect(x, y, 616., 436., d, screen);
        self.bounds.push(window);
        self.frame(window, d);
        let gold = [236, 216, 149];
        let white = [235, 239, 251];
        let muted = [168, 185, 214];
        self.text(
            &owner
                .as_ref()
                .map_or_else(|| "Equipment".into(), |o| format!("Equipment: {o}")),
            rect(x + 16., y + 12., 584., 27., d, screen),
            20. * d,
            gold,
            1,
        );
        // re875: a companion's screen names its owner and its own save.
        let who = match owner {
            Some(_) => "Companion | its own save".to_string(),
            None => format!("{} | {}", m.name, m.job),
        };
        self.text(
            &format!("{who} | Equipment DEF +{defense}"),
            rect(x + 16., y + 44., 584., 23., d, screen),
            13. * d,
            white,
            1,
        );
        self.frame(rect(x + 12., y + 80., 286., 260., d, screen), d);
        self.frame(rect(x + 308., y + 80., 296., 260., d, screen), d);
        self.text(
            "Slot / Equipped",
            rect(x + 24., y + 88., 268., 22., d, screen),
            14. * d,
            gold,
            1,
        );
        let start = *slot as usize / 8 * 8;
        for (i, s) in slots.iter().skip(start).take(8).enumerate() {
            let row = rect(x + 20., y + 114. + i as f32 * 24., 270., 23., d, screen);
            if s.id == *slot {
                self.fill(row, [45, 58, 106, 240]);
            }
            self.text(
                &format!("{}: {}", s.label, s.item),
                rect(x + 26., y + 115. + i as f32 * 24., 260., 22., d, screen),
                12. * d,
                if s.id == *slot { gold } else { white },
                1,
            );
            self.hits.push((row, Hit::GearSlot(s.id)));
        }
        self.button(
            "Slots 1-8",
            rect(x + 20., y + 312., 126., 24., d, screen),
            Hit::GearSlot(0),
            start > 0,
            d,
        );
        self.button(
            "Slots 9-16",
            rect(x + 154., y + 312., 136., 24., d, screen),
            Hit::GearSlot(8),
            start == 0,
            d,
        );
        self.text(
            "Owned choices",
            rect(x + 320., y + 88., 270., 22., d, screen),
            14. * d,
            gold,
            1,
        );
        let index = choices.iter().position(|i| i.id == *selected).unwrap_or(0);
        let begin = index / 5 * 5;
        for (i, c) in choices.iter().skip(begin).take(5).enumerate() {
            let row = rect(x + 316., y + 114. + i as f32 * 24., 280., 23., d, screen);
            if c.id == *selected {
                self.fill(row, [45, 58, 106, 240]);
            }
            self.text(
                &format!("{}{}", c.label, if c.equipped { " *" } else { "" }),
                rect(x + 324., y + 115. + i as f32 * 24., 266., 22., d, screen),
                12. * d,
                white,
                1,
            );
            self.hits.push((row, Hit::ChooseWeapon(c.id)));
        }
        if choices.len() > 5 {
            self.button(
                "Prev",
                rect(x + 320., y + 238., 100., 24., d, screen),
                Hit::ChooseWeapon(choices[begin.saturating_sub(5)].id),
                begin > 0,
                d,
            );
            self.button(
                "Next",
                rect(x + 482., y + 238., 110., 24., d, screen),
                Hit::ChooseWeapon(choices[(begin + 5).min(choices.len() - 1)].id),
                begin + 5 < choices.len(),
                d,
            );
        }
        for (i, line) in details.iter().take(2).enumerate() {
            self.text(
                line,
                rect(x + 320., y + 272. + i as f32 * 28., 270., 28., d, screen),
                12. * d,
                muted,
                1,
            );
        }
        self.text(
            m.message.as_deref().unwrap_or(status),
            rect(x + 16., y + 350., 584., 36., d, screen),
            13. * d,
            white,
            2,
        );
        for (label, left, width, hit, enabled) in [
            ("Equip", 16., 100., Hit::Equip(*selected), *equip_enabled),
            ("Items", 128., 100., Hit::InventoryItems, true),
            ("Storage", 240., 110., Hit::InventoryStorage, true),
            ("Details (H)", 362., 126., Hit::EquipmentHelp, true),
            ("Close", 500., 100., Hit::InventoryClose, true),
        ] {
            self.button(
                label,
                rect(x + left, y + 394., width, 30., d, screen),
                hit,
                enabled,
                d,
            );
        }
    }
}

const HELP_ROWS: usize = 16;
const HELP_TEXT_SIZE: f32 = 14.;
const HELP_ROW_HEIGHT: f32 = 20.;

pub(super) fn help_identity(title: &str, details: &[String]) -> (u32, String, String) {
    // A private full-value identity, including row boundaries and embedded
    // newlines. The sentinel cannot alias an owned world actor. Reuse the HUD's
    // existing pagination owner, without adding any gameplay/modal state.
    (u32::MAX, title.to_owned(), format!("{details:?}"))
}
fn help_lines(
    title: &str,
    details: &[String],
    available: f32,
    advance: impl Fn(char) -> f32,
) -> Vec<String> {
    // Title is part of the complete paged copy too: a long equipment name must
    // not become an unreachable clipped heading. Preserve explicit line breaks.
    std::iter::once(title)
        .chain(details.iter().map(String::as_str))
        .flat_map(|text| text.split('\n'))
        .flat_map(|paragraph| wrap_text(paragraph, available, &advance))
        .collect()
}

impl GameHud {
    /// Equipment help on the client's item-info windows (`iteminfo`,
    /// `item4inf`..`item12in`, the one whose height fits the page's
    /// lines), at `iteminfo`'s place as the item window shows them.
    /// Engine-authored: the name and details as text (the engine's gear
    /// has no owned record here), pages of eleven detail lines turned with
    /// the owned `numctrl` marks, the page count and a Close mark on the
    /// help line.
    pub(super) fn retail_equipment_help_ready(&self, m: &Model) -> bool {
        matches!(&m.modal, Some(Modal::EquipmentHelp { .. }))
            && self.has_records(&["iteminfo", "helpwind"])
    }

    pub(super) fn retail_equipment_help(&mut self, m: &Model, screen: (u32, u32)) {
        use super::retail::WHITE;
        let (Some(Modal::EquipmentHelp { title, details }), Some(art)) =
            (&m.modal, self.field_art.clone())
        else {
            return;
        };
        let identity = help_identity(title, details);
        if self.dialogue.as_ref() != Some(&identity) {
            self.page = 0;
            self.dialogue = Some(identity);
        }
        // Right of the record's icon box, as the item window's text.
        const TEXT_X: i32 = 44;
        const TEXT_W: i32 = 366 - TEXT_X - 8 - 18;
        let per_page = crate::items::INFO_LINES - 1;
        let wrapped = crate::items::wrap_lines(details, TEXT_W, |c| art.text_width(&c.to_string()));
        self.pages = wrapped.len().div_ceil(per_page).max(1);
        self.page = self.page.min(self.pages - 1);
        let page: Vec<&String> = wrapped
            .iter()
            .skip(self.page * per_page)
            .take(per_page)
            .collect();
        let record = crate::items::info_record(1 + page.len());
        let Some(menu) = art.menu(record).or_else(|| art.menu("iteminfo")) else {
            return;
        };
        let t = art.place("iteminfo", screen);
        self.theme_under(t, menu.rect(0));
        art.layout.paint_menu(&mut self.canvas, menu, t, |_| {
            crate::layout::Look::default()
        });
        let (x, y, w, h) = menu.rect(0);
        let bounds = self.rect_px(t, (x, y, w, h));
        self.bounds.push(bounds);
        let name = art.fit_ellipsis(title, TEXT_W);
        self.owned_text(&art, t, &name, (x + TEXT_X, y + 4), WHITE, TEXT_W);
        for (k, line) in page.iter().enumerate() {
            self.owned_text(
                &art,
                t,
                line,
                (x + TEXT_X, y + 20 + 16 * k as i32),
                WHITE,
                TEXT_W,
            );
        }
        let marks = art
            .layout
            .sheets
            .get("numctrl")
            .is_some_and(|s| s.len() > 4);
        for (more, sprite, at, hit) in [
            (
                self.page > 0,
                4,
                (x + w - 18, y + 3),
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
        let count = if self.pages > 1 {
            format!("Page {}/{}", self.page + 1, self.pages)
        } else {
            String::new()
        };
        self.retail_help(&art, screen, &count, None, Some(Hit::EquipmentHelpClose));
    }

    pub(super) fn equipment_help(&mut self, m: &Model, screen: (u32, u32), d: f32) {
        let Some(Modal::EquipmentHelp { title, details }) = &m.modal else {
            return;
        };
        let identity = help_identity(title, details);
        if self.dialogue.as_ref() != Some(&identity) {
            self.page = 0;
            self.dialogue = Some(identity);
        }
        let x = (screen.0 as f32 / d - 616.) / 2.;
        let y = (screen.1 as f32 / d - 436.) / 2.;
        let window = rect(x, y, 616., 436., d, screen);
        self.bounds.push(window);
        self.frame(window, d);
        self.text(
            "Equipment details",
            rect(x + 16., y + 12., 584., 27., d, screen),
            20. * d,
            [236, 216, 149],
            1,
        );
        let size = HELP_TEXT_SIZE * d;
        // Use the physical rectangle's rounded width and the exact same loaded
        // art/font advance as text(), rather than guessed character counts.
        let body = rect(
            x + 16.,
            y + 54.,
            584.,
            HELP_ROWS as f32 * HELP_ROW_HEIGHT,
            d,
            screen,
        );
        let lines = help_lines(title, details, body.w as f32, |c| self.advance(c, size));
        self.pages = lines.len().div_ceil(HELP_ROWS).max(1);
        self.page = self.page.min(self.pages - 1);
        for (i, line) in lines
            .iter()
            .skip(self.page * HELP_ROWS)
            .take(HELP_ROWS)
            .enumerate()
        {
            self.text(
                line,
                rect(
                    x + 16.,
                    y + 54. + i as f32 * HELP_ROW_HEIGHT,
                    584.,
                    HELP_ROW_HEIGHT,
                    d,
                    screen,
                ),
                size,
                [235, 239, 251],
                1,
            );
        }
        self.text(
            "PgUp/PgDn pages | H/Esc Back",
            rect(x + 16., y + 377., 584., 15., d, screen),
            11. * d,
            [168, 185, 214],
            1,
        );
        self.button(
            "Previous",
            rect(x + 16., y + 394., 110., 30., d, screen),
            Hit::DialoguePage(false),
            self.page > 0,
            d,
        );
        self.button(
            "Next",
            rect(x + 138., y + 394., 100., 30., d, screen),
            Hit::DialoguePage(true),
            self.page + 1 < self.pages,
            d,
        );
        self.text(
            &format!("Page {}/{}", self.page + 1, self.pages),
            rect(x + 252., y + 400., 230., 22., d, screen),
            13. * d,
            [168, 185, 214],
            1,
        );
        self.button(
            "Back",
            rect(x + 500., y + 394., 100., 30., d, screen),
            Hit::EquipmentHelpClose,
            true,
            d,
        );
        self.heights = (window.y + window.h, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puppetmaster_equipment_help_uses_variable_glyph_advances_and_preserves_words() {
        let title = "Title";
        let details = vec!["WW WW ii ii".to_owned(), "next detail".to_owned()];
        let advance = |c| match c {
            'W' => 14.,
            'i' => 1.,
            ' ' => 2.,
            _ => 4.,
        };
        let lines = help_lines(title, &details, 40., advance);
        assert!(lines.iter().filter(|line| line.contains("WW")).count() >= 2);
        for line in &lines {
            assert!(line.chars().map(advance).sum::<f32>() <= 40.);
        }
        let all = lines.join(" ");
        let source = format!("{title} {}", details.join(" "));
        assert_eq!(
            all.split_whitespace().collect::<Vec<_>>(),
            source.split_whitespace().collect::<Vec<_>>()
        );
    }

    #[test]
    fn puppetmaster_equipment_help_keeps_long_input_and_explicit_breaks() {
        let details: Vec<_> = (0..77)
            .map(|row| format!("line{row} named effect and earned condition"))
            .collect();
        let lines = help_lines("Puppetry equipment", &details, 100., |_| 2.);
        assert!(lines.len() > HELP_ROWS * 3);
        let mut expected = vec!["Puppetry equipment".to_owned()];
        expected.extend(details.iter().cloned());
        assert_eq!(
            lines, expected,
            "help input must never stop at the first page"
        );
        let source = format!("Puppetry equipment {}", details.join(" "));
        assert_eq!(
            lines.join(" ").split_whitespace().collect::<Vec<_>>(),
            source.split_whitespace().collect::<Vec<_>>()
        );
        assert_eq!(
            help_lines("Name", &["first\n\nlast".into()], 100., |_| 1.),
            ["Name", "first", "", "last"]
        );
    }

    #[test]
    fn puppetmaster_equipment_help_identity_distinguishes_content_and_row_boundaries() {
        let rows = vec!["first".into(), "last".into()];
        assert_eq!(
            help_identity("Name", &rows),
            help_identity("Name", &rows.clone())
        );
        assert_ne!(
            help_identity("Name", &rows),
            help_identity("Another", &rows)
        );
        assert_ne!(
            help_identity("Name", &rows),
            help_identity("Name", &["first\nlast".into()])
        );
        assert_ne!(
            help_identity("Name", &rows),
            help_identity("Name", &["first".into(), "changed".into()])
        );
    }

    #[test]
    fn puppetmaster_equipment_help_rows_and_footer_fit_both_supported_sizes() {
        for (screen, dpi) in [((640, 480), 1.), ((1280, 720), 1.5)] {
            let d = scale(screen, dpi);
            let x = (screen.0 as f32 / d - 616.) / 2.;
            let y = (screen.1 as f32 / d - 436.) / 2.;
            let window = rect(x, y, 616., 436., d, screen);
            let footer = rect(x + 16., y + 394., 584., 30., d, screen);
            assert!(window.x + window.w <= screen.0 && window.y + window.h <= screen.1);
            for row in 0..HELP_ROWS {
                let line = rect(
                    x + 16.,
                    y + 54. + row as f32 * HELP_ROW_HEIGHT,
                    584.,
                    HELP_ROW_HEIGHT,
                    d,
                    screen,
                );
                assert!(line.y + line.h < footer.y);
                assert!(line.x >= window.x && line.x + line.w <= window.x + window.w);
                assert!((HELP_TEXT_SIZE * d).ceil() as u32 <= line.h);
            }
            let details = rect(x + 362., y + 394., 126., 30., d, screen);
            let storage = rect(x + 240., y + 394., 110., 30., d, screen);
            let close = rect(x + 500., y + 394., 100., 30., d, screen);
            assert!(storage.x + storage.w < details.x && details.x + details.w < close.x);
            assert!(footer.y + footer.h <= window.y + window.h);
        }
    }
}
