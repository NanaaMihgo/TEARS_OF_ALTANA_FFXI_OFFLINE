//! The Classic interface's macro palette, shown while Ctrl or Alt is held
//! (the viewer decides when). The original client draws its palette from
//! two window records of its in-game menu set: `mcr1pall` (the Ctrl row)
//! and `mcr2pall` (the Alt row), each a 480x42 window of ten 40x32 cells,
//! every cell with its key's label sprite. With those records (HUD cache
//! version 7) the palette is drawn on them; without them (an older cache)
//! it is an ENGINE-AUTHORED window of the same size on the client's window
//! theme, its cells recessed and numbered as the hotbar's.
//!
//! ENGINE-AUTHORED either way: the place (the record's own corner place is
//! under the engine's centred status strip, so the palette stands centred
//! over the hotbar's own place instead; the HUD layout editor moves it,
//! "Macro palette"), the tab over the window with the row's keys, book
//! and set, and the title text in the cells (the client's text, scaled to
//! fit a cell; on a record's key cap it stands above the key's label).
use super::*;
use crate::field::{FieldArt, MacroPalette};
use crate::layout::{Look, Transform};
use crate::placement::Element;

/// The palette window's size and its cells (the client's records' sizes;
/// the authored window keeps them).
pub(crate) const WINDOW: (i32, i32) = (480, 42);
const CELL: (i32, i32) = (40, 32);
const CELL_STEP: i32 = 48;
const CELL_AT: (i32, i32) = (4, 4);
/// The tab over the window (its keys, book and set).
pub(crate) const TAB: i32 = 16;
/// The gap kept over the hotbar's own place and its hint line.
const OVER_HOTBAR: i32 = 4 + 16;

const WHITE: [f32; 4] = [1., 1., 1., 1.];
const GREY: [f32; 4] = [0.72, 0.72, 0.72, 1.];
const KEY: [f32; 4] = [0.85, 0.8, 0.6, 1.];

impl GameHud {
    /// The macro palette to draw (`None`: none; Modern draws its own).
    pub fn set_macro_palette(&mut self, palette: Option<MacroPalette>) {
        self.macros = palette;
    }

    /// The client's record for the held row, when the art has it.
    fn palette_record(art: &FieldArt, alt: bool) -> Option<&crate::layout::Menu> {
        let menu = art.menu(if alt { "mcr2pall" } else { "mcr1pall" })?;
        (menu.elements.len() > 10).then_some(menu)
    }

    /// The palette's own place (UI units, its tab's top-left corner)
    /// before the player's layout: centred over the hotbar's own place,
    /// above the hotbar's hint line.
    pub(crate) fn palette_home(art: &FieldArt, screen: (u32, u32)) -> (i32, i32) {
        let (hx, hy) = Self::hotbar_home(art, screen);
        let x = hx + (super::hotbar::BAR.0 - WINDOW.0) / 2;
        let y = hy - OVER_HOTBAR - WINDOW.1 - TAB;
        (x.clamp(0, (screen.0 as i32 - WINDOW.0).max(0)), y.max(0))
    }

    /// Paint the palette (owned field units; `screen` is the UI viewport).
    pub(super) fn macro_palette(&mut self, art: &FieldArt, screen: (u32, u32)) {
        let Some(palette) = self.macros.clone() else {
            return;
        };
        let (hx, hy) = Self::palette_home(art, screen);
        let record = Self::palette_record(art, palette.alt);
        // The window's rect in the transform's units: the record's own
        // rect, or the authored one at the origin.
        let window = record.map_or((0, TAB, WINDOW.0, WINDOW.1), |m| m.rect(0));
        let home = Transform {
            sx: 1.,
            sy: 1.,
            ox: (hx - window.0) as f32,
            oy: (hy + TAB - window.1) as f32,
        };
        let whole = (window.0, window.1 - TAB, window.2, window.3 + TAB);
        let t = self.placed_at(Element::ClassicMacros, home, whole, screen);
        // The tab: the row's keys, the book and the set.
        let heading = palette.heading();
        let w = (art.text_width(&heading) as f32 * 0.8).ceil() as i32;
        let w = w.min(window.2 - 8);
        let strip = (window.0, window.1 - TAB, w + 8, TAB - 1);
        self.theme_under(t, strip);
        self.fitted_text(
            art,
            t,
            &heading,
            (strip.0 + 4, strip.1 + 1),
            KEY,
            w,
            (0.8, 0.5),
        );
        self.theme_under(t, window);
        let cells: Vec<(i32, i32, i32, i32)> = match record {
            Some(menu) => {
                art.layout
                    .paint_menu(&mut self.canvas, menu, t, |_| Look::default());
                (1..=10).map(|k| menu.rect(k)).collect()
            }
            None => {
                let skin = self.skin.clone();
                (0..10)
                    .map(|i| {
                        let r = (
                            window.0 + CELL_AT.0 + i * CELL_STEP,
                            window.1 + CELL_AT.1,
                            CELL.0,
                            CELL.1,
                        );
                        let px = self.rect_px(t, r);
                        if let Some(skin) = &skin {
                            skin.paint_inset(&mut self.canvas, px, t.sx);
                        }
                        r
                    })
                    .collect()
            }
        };
        let px = self.rect_px(t, window);
        self.bounds.push(px);
        for (i, cell) in cells.into_iter().enumerate() {
            let (x, y, w, h) = cell;
            let r = self.rect_px(t, cell);
            self.hits.push((r, Hit::MacroSlot(palette.slot(i))));
            let title = palette.titles.get(i).map_or("", String::as_str);
            if record.is_none() {
                // The authored cell's key, top left (the records draw
                // their own key labels).
                let key = format!("{}", (i + 1) % 10);
                let tint = if title.is_empty() { GREY } else { KEY };
                self.fitted_text(art, t, &key, (x + 2, y), tint, 10, (0.7, 0.7));
            }
            if title.is_empty() {
                continue;
            }
            // The title smaller to fit: on the key cap's face above its
            // label (the records), or along the cell's foot (authored).
            let top = if record.is_some() { y + 3 } else { y + h - 16 };
            self.fitted_text(art, t, title, (x + 3, top), WHITE, w - 6, (0.75, 0.55));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::field::RetailField;
    use crate::placement::{Layout, Placement};

    pub(crate) fn palette(alt: bool) -> MacroPalette {
        let mut titles = vec![String::new(); 10];
        titles[0] = if alt { "Provoke" } else { "Cure" }.into();
        titles[9] = "Warp".into();
        MacroPalette {
            book: 2,
            set: 4,
            alt,
            keys: if alt { "Alt" } else { "Ctrl" }.into(),
            titles,
        }
    }

    fn hits(hud: &GameHud) -> Vec<(Rect, Hit)> {
        hud.hit_regions()
            .into_iter()
            .filter(|(_, h)| matches!(h, Hit::MacroSlot(_)))
            .collect()
    }

    #[test]
    fn the_palette_draws_the_held_rows_titles_book_and_set() {
        let Some(mut hud) = super::super::field::tests::hud_with_art() else {
            return;
        };
        let screen = (1280, 720);
        hud.set_retail_field(Some(RetailField {
            log_rows: crate::field::LOG_LINES,
            ui_percent: 100,
        }));
        hud.set_macro_palette(None);
        hud.update(super::super::field::tests::model(), screen, 1.)
            .unwrap();
        assert!(hits(&hud).is_empty());
        assert!(!hud
            .layout_rects()
            .iter()
            .any(|r| r.element == Element::ClassicMacros));
        for alt in [false, true] {
            hud.set_macro_palette(Some(palette(alt)));
            hud.update(super::super::field::tests::model(), screen, 1.)
                .unwrap();
            let cells = hits(&hud);
            assert_eq!(cells.len(), 10);
            let base = if alt { 10 } else { 0 };
            for (k, (r, h)) in cells.iter().enumerate() {
                assert_eq!(*h, Hit::MacroSlot(base + k as u8));
                assert!(r.w > 0 && r.h > 0);
                let c = (r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.);
                assert_eq!(hud.field_hit(c, screen, 1.), Some(*h));
            }
            for w in cells.windows(2) {
                assert!(w[0].0.x + w[0].0.w <= w[1].0.x);
            }
            let lines = hud.visible_lines();
            let first = if alt { "Provoke" } else { "Cure" };
            assert!(lines.iter().any(|l| l.contains(first)), "{lines:?}");
            assert!(lines.iter().any(|l| l.contains("Warp")), "{lines:?}");
            let heading = if alt {
                "Alt  Book 3  Set 5"
            } else {
                "Ctrl  Book 3  Set 5"
            };
            assert!(lines.iter().any(|l| l.contains(heading)), "{lines:?}");
            assert!(hud
                .layout_rects()
                .iter()
                .any(|r| r.element == Element::ClassicMacros));
        }
    }

    /// With the client's `mcr1pall`/`mcr2pall` records the cells are the
    /// records' own cells (each record its row), at the palette's place.
    #[test]
    fn the_palette_uses_the_records_cells_for_the_held_row() {
        use crate::layout::{Element as El, Menu};
        let el = |x: i16, y: i16, w: i16, h: i16| El {
            x,
            y,
            w,
            h,
            c: 0,
            d: 0,
            nav: [0, 1, 1, 1, 1, 1, 1, 1, 0, 2, 2, 0],
            refs: vec![],
        };
        let mut art = super::super::field::tests::art();
        // The Alt row's cells drawn 2 units lower, to tell the rows apart.
        for (name, dy) in [("mcr1pall", 0), ("mcr2pall", 2)] {
            art.corners.insert(name.into(), 0);
            art.layout.menus.push(Menu {
                name: name.into(),
                space: (512, 448),
                elements: std::iter::once(el(16, 48, 480, 42))
                    .chain((0..10).map(|k| el(4 + 48 * k, 4 + dy, 40, 32)))
                    .collect(),
            });
        }
        let Some(mut hud) = super::super::field::tests::hud_with_art() else {
            return;
        };
        hud.set_field_art(Some(std::sync::Arc::new(art.clone())));
        hud.set_retail_field(Some(RetailField {
            log_rows: crate::field::LOG_LINES,
            ui_percent: 100,
        }));
        let screen = (1280, 720);
        let (x, y) = GameHud::palette_home(&art, screen);
        for (alt, dy) in [(false, 0), (true, 2)] {
            hud.set_macro_palette(Some(palette(alt)));
            hud.update(super::super::field::tests::model(), screen, 1.)
                .unwrap();
            let cells = hits(&hud);
            assert_eq!(cells.len(), 10);
            for (k, (r, _)) in cells.iter().enumerate() {
                assert_eq!(
                    (r.x as i32, r.y as i32, r.w, r.h),
                    (x + 4 + 48 * k as i32, y + TAB + 4 + dy, 40, 32),
                    "{alt} {k}"
                );
            }
        }
    }

    #[test]
    fn the_palette_stands_over_the_hotbar_and_the_layout_moves_it() {
        let Some(mut hud) = super::super::field::tests::hud_with_art() else {
            return;
        };
        let art = super::super::field::tests::art();
        for screen in [(1280, 720), (1920, 1080), (800, 600)] {
            let (x, y) = GameHud::palette_home(&art, screen);
            let (hx, hy) = GameHud::hotbar_home(&art, screen);
            assert_eq!(y + TAB + WINDOW.1 + OVER_HOTBAR, hy, "{screen:?}");
            assert!(x >= hx && x + WINDOW.0 <= hx + super::super::hotbar::BAR.0);
        }
        let screen = (1280, 720);
        hud.set_retail_field(Some(RetailField {
            log_rows: crate::field::LOG_LINES,
            ui_percent: 100,
        }));
        hud.set_macro_palette(Some(palette(false)));
        hud.update(super::super::field::tests::model(), screen, 1.)
            .unwrap();
        let home = hits(&hud)[0].0;
        let mut layout = Layout::default();
        layout.set(
            Element::ClassicMacros,
            Placement::from_rect(
                (40., 40.),
                (WINDOW.0 as f32, (WINDOW.1 + TAB) as f32),
                (1280., 720.),
                100,
            ),
        );
        hud.set_layout(layout, None);
        hud.update(super::super::field::tests::model(), screen, 1.)
            .unwrap();
        let moved = hits(&hud)[0].0;
        assert_ne!(home, moved);
        assert!(moved.y < 120, "{moved:?}");
    }
}
