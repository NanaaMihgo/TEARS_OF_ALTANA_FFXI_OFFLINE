//! The Modern interface's macro palette (ENGINE-AUTHORED, in the Modern
//! windows' own style): shown while Alt (the Alt row) or Ctrl+Shift (the
//! Ctrl row) is held, the keys that run them in Modern. A Modern window of
//! two rows of five cells, each with its key and the macro's title, under a
//! heading with the row's keys, the book and the set; centred over the
//! hotbar's own place. A click on a cell runs that macro
//! ([`Pick::Macro`]); the HUD layout editor moves it ("Macro palette").
use super::draw::*;
use super::*;
use crate::field::MacroPalette;

/// Cells in a row, a cell's size and the gap between cells.
const PER_ROW: usize = 5;
const CELL: (f32, f32) = (72., 26.);
const GAP: f32 = 4.;
/// The padding inside the window and the heading's height.
const PAD: f32 = 8.;
const HEADING: f32 = 20.;
/// The gap kept over the hotbar's own place.
const OVER_HOTBAR: f32 = 6.;

impl Painter<'_> {
    /// The palette's own rect: centred over the hotbar's default place.
    pub(super) fn macros_rect(&self, state: &ModernState) -> R {
        let w = PAD * 2. + PER_ROW as f32 * CELL.0 + (PER_ROW - 1) as f32 * GAP;
        let h = PAD * 2. + HEADING + 2. * CELL.1 + GAP;
        let bar = self.hotbar_rect(state);
        let x = bar.x + bar.w / 2. - w / 2.;
        R::new(x, bar.y - OVER_HOTBAR - h, w, h)
    }

    pub(super) fn macro_palette(&mut self, palette: &MacroPalette, state: &ModernState) {
        let r = self.macros_rect(state);
        let s = self.s;
        let px = self.r(r.x, r.y, r.w, r.h);
        panel(self.canvas(), px, s);
        self.bound(px);
        let heading = palette.heading();
        self.text(
            &heading,
            r.x + PAD + 2.,
            r.y + PAD + 13.,
            13.,
            TEXT_GOLD,
            true,
        );
        for i in 0..10 {
            let (row, col) = (i / PER_ROW, i % PER_ROW);
            let x = r.x + PAD + col as f32 * (CELL.0 + GAP);
            let y = r.y + PAD + HEADING + row as f32 * (CELL.1 + GAP);
            let cell = self.r(x, y, CELL.0, CELL.1);
            fill_round(
                self.canvas(),
                cell,
                3. * s,
                [44, 46, 60, 220],
                [16, 16, 22, 230],
            );
            stroke_round(self.canvas(), cell, 3. * s, s.max(1.), GOLD_DARK);
            self.pick(x, y, CELL.0, CELL.1, Pick::Macro(palette.slot(i)));
            let title = palette.titles.get(i).map_or("", String::as_str);
            let key = ((i + 1) % 10).to_string();
            let tint = if title.is_empty() {
                TEXT_DIM
            } else {
                TEXT_GOLD
            };
            self.text(&key, x + 4., y + 17., 11., tint, false);
            if title.is_empty() {
                continue;
            }
            // The title, smaller when long (at most eight characters).
            let room = CELL.0 - 18.;
            let size = if self.width(title, 13., false) > room {
                11.
            } else {
                13.
            };
            self.text(title, x + 14., y + 18., size, TEXT, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::placement::Element;

    fn font() -> Option<Vec<u8>> {
        [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok())
    }

    fn palette(alt: bool) -> MacroPalette {
        let mut titles = vec![String::new(); 10];
        titles[0] = "Cure".into();
        titles[7] = "Utsusemi".into();
        MacroPalette {
            book: 0,
            set: 1,
            alt,
            keys: if alt { "Alt" } else { "Ctrl+Shift" }.into(),
            titles,
        }
    }

    fn overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
        a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
    }

    /// Shown only when set, with the held row's titles and its cells
    /// picking that row's slots; clear of the other default elements.
    #[test]
    fn the_modern_palette_shows_the_held_row_clear_of_the_hud() {
        let Some(font) = font() else {
            return;
        };
        let full_party = || FieldState {
            party: (0..6)
                .map(|i| crate::field::Member {
                    name: format!("Member {i}"),
                    statuses: (0..8).collect(),
                    ..crate::field::Member::default()
                })
                .collect(),
            log: (0..9).map(|i| format!("Line {i}")).collect(),
            ..FieldState::default()
        };
        // At a HUD scale above 1 the design screen narrows and the default
        // elements crowd each other (the hotbar and the party list too):
        // there only the hotbar is checked.
        for (screen, scale) in [
            ((1280, 720), 1.),
            ((1920, 1080), 1.),
            ((1024, 768), 1.),
            ((2560, 1440), 1.5),
        ] {
            let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
            hud.set_modern_fonts(font.clone(), None).unwrap();
            hud.set_modern(Some(ModernState {
                scale,
                ..super::super::tests::state()
            }));
            hud.set_field(full_party());
            hud.update_game(super::super::tests::model(), screen, 1.)
                .unwrap();
            assert!(hud.modern_pick_center(Pick::Macro(0)).is_none());
            assert!(!hud
                .layout_rects()
                .iter()
                .any(|r| r.element == Element::ModernMacros));
            for alt in [false, true] {
                hud.set_modern(Some(ModernState {
                    scale,
                    macros: Some(palette(alt)),
                    ..super::super::tests::state()
                }));
                hud.update_game(super::super::tests::model(), screen, 1.)
                    .unwrap();
                let base = if alt { 10 } else { 0 };
                for i in 0..10u8 {
                    let c = hud
                        .modern_pick_center(Pick::Macro(base + i))
                        .unwrap_or_else(|| panic!("cell {i}"));
                    assert_eq!(hud.modern_pick(c), Some(Pick::Macro(base + i)));
                }
                let lines = hud.visible_lines();
                for want in ["Cure", "Utsusemi", "Book 1  Set 2"] {
                    assert!(lines.iter().any(|l| l.contains(want)), "{lines:?}");
                }
                let rects = hud.layout_rects().to_vec();
                let mine = rects
                    .iter()
                    .find(|r| r.element == Element::ModernMacros)
                    .expect("the palette is a layout element")
                    .rect;
                assert!(mine.0 >= 0. && mine.0 + mine.2 <= screen.0 as f32);
                for other in rects.iter().filter(|r| {
                    r.element != Element::ModernMacros
                        && (scale == 1. || matches!(r.element, Element::ModernHotbar(_)))
                }) {
                    assert!(
                        !overlap(mine, other.rect),
                        "{:?} {:?} under the palette {mine:?} at {screen:?}",
                        other.element,
                        other.rect
                    );
                }
            }
        }
    }
}
