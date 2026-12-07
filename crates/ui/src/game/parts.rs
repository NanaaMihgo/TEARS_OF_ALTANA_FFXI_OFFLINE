//! Retail parts for the engine's own windows (Classic, with the owned field
//! art): the windows retail has no counterpart for keep their layout, but
//! draw with the client's pieces.
//!
//! From the client: the text glyphs and their advances (the HUD sheet, or
//! the engine text face where the player picked it, as every owned window),
//! the hand (`anc_s`), the window theme. Engine-authored: the layouts
//! themselves; a choice drawn as its label on the window (retail's command
//! rows) in place of a boxed button; no inset panels inside a window; one
//! text size for titles and body, the glyphs drawn at [`GLYPH_SCALE`] of
//! the window's scale so they stand as tall as the text face these
//! layouts were made for (the windows are in screen units, not retail's
//! 512x448 space), a one-row text too wide for its box narrowed to fit;
//! the client's hand in place of the selected-row band;
//! dashes the sheet lacks drawn as '-', and the more
//! above/below triangles as the client's page arrows (`numctrl`).
use super::*;
use crate::field::FieldArt;
use crate::layout::Transform;
use std::sync::Arc;

/// The client's text baseline below its glyph cell's top (of its 16-unit
/// line; measured on the owned sheet's capitals).
const BASELINE: f32 = 13.;
/// The owned glyphs' scale over the window's: their capitals (8 of the
/// 16-unit line) as tall as the 13-unit text face's (10).
const GLYPH_SCALE: f32 = 1.25;

impl GameHud {
    /// Paint through `f` with the retail parts when the owned field art is
    /// loaded; `unit` is the window's scale (pixels per Classic unit).
    pub(super) fn with_parts<T>(&mut self, unit: f32, f: impl FnOnce(&mut Self) -> T) -> T {
        let previous = self.parts.take();
        self.parts = (!self.engine_windows)
            .then(|| self.field_art.clone())
            .flatten()
            .map(|a| (a, unit.max(0.01)));
        let out = f(self);
        self.parts = previous;
        out
    }

    /// [`Self::text_step`] in the owned glyphs: wrapped to `r`'s width, on
    /// the same baselines the text face would use.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn parts_text(
        &mut self,
        art: &Arc<FieldArt>,
        unit: f32,
        text: &str,
        r: Rect,
        color: [u8; 3],
        rows: usize,
        step: f32,
    ) {
        let ascent = self.font.scaled(13. * unit).ascent();
        // A lone more-above/below triangle (the sheet has none): the
        // client's page arrows.
        if let Some(sprite) = match text.trim() {
            "\u{25b2}" => Some(4),
            "\u{25bc}" => Some(3),
            _ => None,
        } {
            if art
                .layout
                .sheets
                .get("numctrl")
                .is_some_and(|s| s.len() > 4)
            {
                let t = Transform {
                    sx: unit,
                    sy: unit,
                    ox: 0.,
                    oy: 0.,
                };
                let at = (
                    (r.x as f32 / unit).round() as i32,
                    ((r.y as f32 + ascent) / unit).round() as i32 - 10,
                );
                art.layout
                    .paint_turned_sprite(&mut self.canvas, t, "numctrl", sprite, at);
                return;
            }
        }
        let text = text.replace(['\u{2014}', '\u{2013}'], "-");
        let mut unit = unit * GLYPH_SCALE;
        // One row that does not fit narrows to fit, down to a little under
        // the window's own scale (the engine face's size); with a margin,
        // as the outline face's pens run a little past the whole-pixel
        // measure.
        if rows == 1 {
            let room = r.w as f32 * 0.94;
            let wide = art.text_width(&text) as f32 * unit;
            if wide > room {
                unit = (unit * room / wide).max(unit / GLYPH_SCALE * 0.75);
            }
        }
        let advance = |c: char| art.text_width(&c.to_string()) as f32 * unit;
        let lines = wrap_text(&text, r.w as f32, advance);
        if lines.len() > rows {
            self.clip(&text, r);
        }
        let tint = color.map(|v| f32::from(v) / 255.);
        let tint = [tint[0], tint[1], tint[2], 1.];
        let max = (r.w as f32 / unit).floor() as i32;
        for (row, line) in lines.iter().take(rows).enumerate() {
            let baseline = r.y as f32 + ascent + row as f32 * step;
            let top = baseline - BASELINE * unit;
            if top + 16. * unit > (r.y + r.h) as f32 + 3. * unit {
                self.clip(&text, r);
                break;
            }
            self.visible.push(line.clone());
            let t = Transform {
                sx: unit,
                sy: unit,
                ox: r.x as f32,
                oy: top,
            };
            art.paint_text(&mut self.canvas, t, line, (0, 0), tint, max);
        }
    }

    /// The engine's selected-row band; with the retail parts the client's
    /// hand at the row's left edge instead.
    pub(super) fn selection_fill(&mut self, r: Rect) {
        if self.parts.is_none() {
            self.fill(r, [45, 58, 106, 240]);
            return;
        }
        let side = r.h.min(24);
        let square = Rect {
            x: (r.x + 6).saturating_sub(side),
            y: r.y + (r.h - side) / 2,
            w: side,
            h: side,
        };
        self.parts_hand(square);
    }

    /// The band alone, for a row that draws its own hand: none with the
    /// retail parts.
    pub(super) fn selection_band(&mut self, r: Rect) {
        if self.parts.is_none() {
            self.fill(r, [45, 58, 106, 240]);
        }
    }

    /// The client's hand (`anc_s`) pointing at the right edge of `r` (the
    /// square the engine's pointer would fill). False without the parts.
    pub(super) fn parts_hand(&mut self, r: Rect) -> bool {
        let Some((art, unit)) = self.parts.clone() else {
            return false;
        };
        if art.layout.sheets.get("anc_s").is_none_or(|s| s.is_empty()) {
            return false;
        }
        let t = Transform {
            sx: unit,
            sy: unit,
            ox: 0.,
            oy: 0.,
        };
        // The hand's quad spans x -32..0 and y -2..18 of its anchor.
        let anchor = (
            ((r.x + r.w) as f32 / unit).round() as i32,
            ((r.y as f32 + r.h as f32 / 2.) / unit).round() as i32 - 8,
        );
        art.layout
            .paint_sprite(&mut self.canvas, t, "anc_s", 0, anchor);
        true
    }
}
