//! The paged Settings window (re693), painted with the same owned window
//! skin, glyphs and selection hand as the other game windows. The lobby
//! paints it through [`panel_model`] over its own backdrop.
use super::*;

/// A model holding only `modal`, for painting one window on its own.
pub fn panel_model(modal: Modal) -> Model {
    Model {
        gil: None,
        modal: Some(modal),
        name: String::new(),
        job: String::new(),
        hp: (0, 0),
        mp: (0, 0),
        tp: 0,
        exp: None,
        status: String::new(),
        message: None,
        target: None,
        objective: String::new(),
        objective_detail: String::new(),
        chat: Vec::new(),
    }
}

// re841: 640 x 480 (was 620 x 470), the largest the 640x480 floor holds, so
// the key-help line and three note rows fit in the client's own text font.
// re910: 496 tall, so the note's three rows take the font's own line
// pitch (1.25 of its 16 px line) instead of nearly touching; a screen under
// 496 rows scales the window down as before.
const W: f32 = 640.;
const H: f32 = 496.;
/// re910: the note band below the rows, then the key-help line and Close.
const NOTE_TOP: f32 = 384.;
const NOTE_H: f32 = 60.;
const STATUS_TOP: f32 = NOTE_TOP + NOTE_H + 4.;
const CLOSE_TOP: f32 = STATUS_TOP + 20.;
const ROW_TOP: f32 = 84.;
const ROW_STEP: f32 = 30.;

impl GameHud {
    pub(super) fn settings_panel(&mut self, m: &Model, screen: (u32, u32), d: f32) {
        let Some(Modal::Settings {
            tabs,
            page,
            selected,
            rows,
            more_above,
            more_below,
            note,
            status,
        }) = &m.modal
        else {
            return;
        };
        let white = [235, 239, 251];
        let gold = [236, 216, 149];
        let muted = [168, 185, 214];
        let d = d.min(screen.0 as f32 / W).min(screen.1 as f32 / H);
        let x = (screen.0 as f32 / d - W) / 2.;
        let y = (screen.1 as f32 / d - H) / 2.;
        let window = rect(x, y, W, H, d, screen);
        self.bounds.push(window);
        self.frame(window, d);
        self.text(
            "Settings",
            rect(x + 16., y + 10., 300., 26., d, screen),
            20. * d,
            gold,
            1,
        );
        // Tabs: the current page in gold behind the hand.
        let gap = 6.;
        let tab_w = (W - 32. - gap * (tabs.len().max(1) - 1) as f32) / tabs.len().max(1) as f32;
        for (i, tab) in tabs.iter().enumerate() {
            let tx = x + 16. + i as f32 * (tab_w + gap);
            let r = rect(tx, y + 40., tab_w, 28., d, screen);
            self.frame(r, d);
            let current = i == usize::from(*page);
            self.text(
                tab,
                rect(tx + 10., y + 46., tab_w - 16., 20., d, screen),
                14. * d,
                if current { gold } else { muted },
                1,
            );
            if current {
                self.fill(
                    rect(tx + 8., y + 64., tab_w - 16., 2., d, screen),
                    [236, 216, 149, 255],
                );
            }
            self.hits.push((r, Hit::SettingsTab(i as u8)));
        }
        if *more_above {
            self.text(
                "\u{25b2}",
                rect(x + W - 30., y + ROW_TOP + 5., 16., 18., d, screen),
                13. * d,
                muted,
                1,
            );
        }
        for (slot, row) in rows.iter().enumerate() {
            let top = y + ROW_TOP + slot as f32 * ROW_STEP;
            if row.id == *selected {
                self.selection_hand(rect(x + 14., top + 5., 18., 18., d, screen));
            }
            let label = rect(x + 40., top, 282., 26., d, screen);
            self.frame(label, d);
            self.text(
                &row.label,
                rect(x + 48., top + 5., 268., 20., d, screen),
                13. * d,
                if !row.enabled {
                    [151, 158, 176]
                } else if row.id == *selected {
                    gold
                } else {
                    white
                },
                1,
            );
            if row.enabled {
                self.hits.push((label, Hit::SettingsRow(row.id)));
            }
            if row.adjustable {
                self.button(
                    "<",
                    rect(x + 330., top, 26., 26., d, screen),
                    Hit::SettingsAdjust(row.id, false),
                    row.enabled,
                    d,
                );
                let value = rect(x + 360., top, 198., 26., d, screen);
                self.frame(value, d);
                self.text(
                    &row.value,
                    rect(x + 368., top + 5., 184., 20., d, screen),
                    13. * d,
                    white,
                    1,
                );
                self.button(
                    ">",
                    rect(x + 562., top, 26., 26., d, screen),
                    Hit::SettingsAdjust(row.id, true),
                    row.enabled,
                    d,
                );
            } else if !row.value.is_empty() {
                let value = rect(x + 330., top, 258., 26., d, screen);
                self.frame(value, d);
                self.text(
                    &row.value,
                    rect(x + 338., top + 5., 244., 20., d, screen),
                    13. * d,
                    white,
                    1,
                );
                if row.enabled {
                    self.hits.push((value, Hit::SettingsRow(row.id)));
                }
            }
        }
        if *more_below {
            // re841: beside the last row (the note's three rows fill the
            // band below the list).
            self.text(
                "\u{25bc}",
                rect(
                    x + W - 30.,
                    y + ROW_TOP + 9. * ROW_STEP + 5.,
                    16.,
                    18.,
                    d,
                    screen,
                ),
                13. * d,
                muted,
                1,
            );
        }
        self.text(
            note,
            rect(x + 16., y + NOTE_TOP, W - 32., NOTE_H, d, screen),
            12. * d,
            muted,
            3,
        );
        self.text(
            status,
            rect(x + 16., y + STATUS_TOP, W - 32., 16., d, screen),
            12. * d,
            white,
            1,
        );
        self.button(
            "Close (Esc)",
            rect(x + 16., y + CLOSE_TOP, W - 32., 24., d, screen),
            Hit::SettingsClose,
            true,
            d,
        );
        self.visible.push("Settings".into());
        self.heights = (window.y + window.h, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn font() -> Option<Vec<u8>> {
        ["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"]
            .iter()
            .find_map(|p| std::fs::read(p).ok())
    }
    #[test]
    fn settings_window_offers_tabs_rows_arrows_and_close() {
        let Some(font) = font() else {
            return;
        };
        let mut hud = GameHud::new(font).unwrap();
        let modal = Modal::Settings {
            tabs: ["Graphics", "Audio", "Controls", "Gameplay & UI"]
                .map(String::from)
                .to_vec(),
            page: 1,
            selected: 1,
            rows: vec![
                SettingsRow {
                    id: 0,
                    label: "Master volume".into(),
                    value: "100%".into(),
                    enabled: true,
                    adjustable: true,
                },
                SettingsRow {
                    id: 1,
                    label: "Restore Audio defaults".into(),
                    value: String::new(),
                    enabled: true,
                    adjustable: false,
                },
            ],
            more_above: false,
            more_below: false,
            note: "Applies now.".into(),
            status: "Up/Down choose".into(),
        };
        for screen in [(640, 480), (1280, 720), (2560, 1440)] {
            hud.update(panel_model(modal.clone()), screen, 1.).unwrap();
            for hit in [
                Hit::SettingsTab(0),
                Hit::SettingsTab(3),
                Hit::SettingsRow(0),
                Hit::SettingsAdjust(0, false),
                Hit::SettingsAdjust(0, true),
                Hit::SettingsRow(1),
                Hit::SettingsClose,
            ] {
                let centre = hud.hit_center(hit).expect("hit region");
                assert_eq!(
                    hud.modal_hit(centre, screen, 1.).map(|(_, h)| h),
                    Some(hit),
                    "{hit:?} at {screen:?}"
                );
            }
            assert!(hud.hit_center(Hit::SettingsAdjust(1, true)).is_none());
            assert!(hud.visible_lines().iter().any(|l| l == "Master volume"));
            assert!(hud.visible_lines().iter().any(|l| l == "100%"));
        }
    }
}
