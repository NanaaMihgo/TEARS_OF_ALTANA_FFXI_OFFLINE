//! Exploration HUD, using a caller-supplied font and CPU text rasterization.
//! No game assets or fonts are embedded. RGBA output is straight alpha.
use crate::font::{Face, Style};

#[derive(Clone)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

pub struct ExplorationHud {
    skin: Option<std::sync::Arc<crate::skin::WindowSkin>>,
    nameplate: Option<bool>,
    /// Owned name colour and glyph size (physical px) for a world label.
    nameplate_look: (Option<[u8; 3]>, Option<f32>),
    /// A notorious monster's emblem stands before the label.
    nameplate_emblem: bool,
    game_theme: bool,
    gameplay: bool,
    art: Option<std::sync::Arc<crate::art::UiArt>>,
    font: Face,
    key: Option<(Vec<String>, u32, u32, u32)>,
    /// re868: [`crate::font::generation`] at the last repaint.
    font_generation: u64,
    canvas: Canvas,
    interaction: Vec<String>,
    visible: Vec<String>,
    talking: bool,
    page: usize,
    pages: usize,
    shift_paging: bool,
}

impl ExplorationHud {
    pub fn new(font_bytes: Vec<u8>) -> Result<Self, String> {
        Ok(Self {
            skin: None,
            gameplay: false,
            game_theme: false,
            nameplate: None,
            nameplate_look: (None, None),
            nameplate_emblem: false,
            art: None,
            font: Face::from_bytes(font_bytes).map_err(|e| format!("HUD font: {e}"))?,
            key: None,
            font_generation: crate::font::generation(),
            interaction: Vec::new(),
            visible: Vec::new(),
            talking: false,
            page: 0,
            pages: 1,
            shift_paging: false,
            canvas: Canvas {
                width: 0,
                height: 0,
                pixels: Vec::new(),
            },
        })
    }

    pub fn set_interaction(&mut self, lines: Vec<String>, talking: bool) {
        self.talking = talking;
        self.interaction = lines;
    }
    pub fn set_shift_paging(&mut self, shifted: bool) {
        if self.shift_paging != shifted {
            self.shift_paging = shifted;
            self.key = None;
        }
    }
    pub fn page(&mut self, forward: bool) {
        let next = if forward {
            (self.page + 1).min(self.pages.saturating_sub(1))
        } else {
            self.page.saturating_sub(1)
        };
        if self.page != next {
            self.page = next;
            self.key = None;
        }
    }
    pub fn first_page(&mut self) {
        if self.page != 0 {
            self.page = 0;
            self.key = None;
        }
    }
    pub fn page_info(&self) -> (usize, usize) {
        (self.page + 1, self.pages)
    }

    /// Text on the last rasterized status page, after wrapping and pagination.
    pub fn visible_lines(&self) -> &[String] {
        &self.visible
    }

    /// Returns pixels only when displayed content, size or DPI changes.
    pub fn update(
        &mut self,
        position: [f32; 3],
        distance: f32,
        paused: bool,
        screen: (u32, u32),
        dpi: f32,
    ) -> Option<&Canvas> {
        let mut text = if self.gameplay {
            vec![if paused {
                "Paused | F1 Controls"
            } else if self.talking {
                "Conversation | E/Enter Continue"
            } else {
                "F1 Controls | F2 Map | F3 Battle/Chat"
            }
            .into()]
        } else {
            vec![
                if paused {
                    "Paused | F1 Controls"
                } else if self.talking {
                    "Conversation | F1 Controls"
                } else {
                    "Exploration | F1 Controls"
                }
                .into(),
                format!(
                    "X {:.1}  Y {:.1}  Z {:.1}  |  Walked {:.1}",
                    position[0], position[1], position[2], distance
                ),
                if self.talking {
                    "Arrows/Right-drag Camera   Wheel Zoom"
                } else {
                    "WASD Move   Arrows/Right-drag Camera   Wheel Zoom"
                }
                .into(),
                if self.talking {
                    "R Respawn   P Pause/Resume   F5 Save   F9 Load"
                } else {
                    "R Respawn   P Pause/Resume   F5 Save   F9 Load   Esc Menu"
                }
                .into(),
            ]
        };
        text.splice(1..1, self.interaction.iter().cloned());
        self.update_lines(text, screen, dpi)
    }
    pub fn set_gameplay_mode(&mut self, gameplay: bool) {
        self.gameplay = gameplay;
    }

    pub fn set_nameplate_style(&mut self, enabled: bool, selected: bool) {
        let next = if enabled { Some(selected) } else { None };
        if self.nameplate != next {
            self.nameplate = next;
            self.key = None;
        }
    }
    /// A world label's text colour and glyph size in physical pixels; `None`
    /// keeps the default label colour and the 14 px DPI-scaled size.
    pub fn set_nameplate_look(&mut self, color: Option<[u8; 3]>, size: Option<f32>) {
        let size = size.filter(|s| s.is_finite()).map(|s| s.clamp(4., 96.));
        if self.nameplate_look != (color, size) {
            self.nameplate_look = (color, size);
            self.key = None;
        }
    }
    /// Whether a world label carries the notorious monster's emblem.
    pub fn set_nameplate_emblem(&mut self, on: bool) {
        if self.nameplate_emblem != on {
            self.nameplate_emblem = on;
            self.key = None;
        }
    }
    pub fn set_window_skin(&mut self, skin: Option<std::sync::Arc<crate::skin::WindowSkin>>) {
        self.skin = skin;
        self.key = None;
    }
    pub fn set_game_theme(&mut self, enabled: bool) {
        if self.game_theme != enabled {
            self.game_theme = enabled;
            self.key = None;
        }
    }

    /// Height needed to show every wrapped row at the normal HUD font size.
    pub fn set_ui_art(&mut self, art: Option<std::sync::Arc<crate::art::UiArt>>) {
        self.art = art;
        self.page = 0;
        self.pages = 1;
        self.key = None;
    }
    fn advance(&self, c: char, size: f32) -> f32 {
        self.art
            .as_ref()
            .filter(|_| self.game_theme && self.nameplate.is_none())
            .filter(|_| !self.font.is_owned())
            .and_then(|a| a.advance(c, size))
            .unwrap_or_else(|| self.face().scaled(size).advance(c))
    }
    /// re840: name plates draw with the owned name face.
    fn face(&self) -> Face {
        if self.nameplate.is_some() {
            self.font.styled(Style::Name)
        } else {
            self.font.clone()
        }
    }
    /// Small non-pageable controls can reserve this before placing their panels.
    pub fn required_height(&self, text: &[String], width: u32, dpi: f32) -> u32 {
        let dpi = if dpi.is_finite() {
            dpi.clamp(0.5, 4.0)
        } else {
            1.0
        };
        let width = width.min((640.0 * dpi).ceil() as u32);
        let available = (width as f32 - if self.game_theme { 24. } else { 32. } * dpi).max(1.0);
        let rows: usize = text
            .iter()
            .map(|line| {
                wrap_text(line, available, |c| {
                    self.advance(
                        c,
                        if self.game_theme {
                            15. * dpi
                        } else {
                            18. * dpi
                        },
                    )
                })
                .len()
            })
            .sum();
        // An extra pixel protects the row count from fractional DPI rounding.
        ((if self.game_theme { 24. } else { 32. }) * dpi
            + rows as f32 * (if self.game_theme { 22. } else { 26. }) * dpi)
            .ceil() as u32
            + 1
    }

    /// Render menu or scene text through the same cached DPI-aware layout.
    pub fn update_lines(
        &mut self,
        text: Vec<String>,
        screen: (u32, u32),
        dpi: f32,
    ) -> Option<&Canvas> {
        let dpi = if dpi.is_finite() {
            dpi.clamp(0.5, 4.0)
        } else {
            1.0
        };
        let mut width = screen.0.min((640.0 * dpi).ceil() as u32);
        // A label's glyph size; margins and rows scale with it.
        let label = self.nameplate_look.1.unwrap_or(14. * dpi) / 14.;
        // The room the emblem takes before the text.
        let lead = if self.nameplate.is_some() && self.nameplate_emblem {
            22. * label
        } else {
            0.
        };
        if self.nameplate.is_some() {
            let face = self.face();
            let font = face.scaled(14. * label);
            let extent = text
                .iter()
                .map(|s| s.chars().map(|c| font.advance(c)).sum::<f32>())
                .fold(0., f32::max);
            // The whole of a name, however large it is drawn.
            width = screen.0.min((extent + lead + 16. * label).ceil() as u32);
        }
        let height_limit = screen.1.min((300.0 * dpi).ceil() as u32);
        let key = (text, width, height_limit, dpi.to_bits());
        if width == 0 || height_limit == 0 {
            self.visible.clear();
            self.key = None;
            return None;
        }
        if self.key.as_ref() == Some(&key) && self.font_generation == crate::font::generation() {
            return None;
        }
        let size = if self.nameplate.is_some() {
            14. * label
        } else if self.game_theme {
            15. * dpi
        } else {
            18. * dpi
        };
        let margin = if self.nameplate.is_some() {
            8. * label
        } else if self.game_theme {
            12. * dpi
        } else {
            16. * dpi
        };
        let face = self.face();
        let font = face.scaled(size);
        let art = self
            .art
            .as_deref()
            .filter(|_| self.game_theme && self.nameplate.is_none() && !face.is_owned());
        let advance = |c| {
            art.and_then(|a| a.advance(c, size))
                .unwrap_or_else(|| font.advance(c))
        };

        let available = (width as f32 - 2.0 * margin - lead).max(1.0);
        let mut lines = Vec::new();
        for text in &key.0 {
            if self.nameplate.is_some() {
                // A name stays on its row: "Thunder Elemental Lv. 35".
                lines.push(text.clone());
            } else {
                lines.extend(wrap_text(text, available, advance));
            }
        }
        let line_height = if self.nameplate.is_some() {
            20. * label
        } else if self.game_theme {
            22. * dpi
        } else {
            26. * dpi
        };
        let rows = ((height_limit as f32 - 2.0 * margin).max(0.) / line_height) as usize;
        let (mut visible, page, pages) = paginate(&lines, rows, self.page);
        if pages > 1 && rows > 1 {
            let footer = visible.last_mut().unwrap();
            let modifier = if self.shift_paging { "Shift+" } else { "" };
            for candidate in [
                format!("Page {}/{} | {modifier}PgUp/PgDn", page + 1, pages),
                format!("{}/{} {modifier}PgUp/PgDn", page + 1, pages),
                format!("{}/{} {modifier}PgDn", page + 1, pages),
                format!("{}/{}", page + 1, pages),
                String::new(),
            ] {
                if candidate.chars().map(advance).sum::<f32>() <= available {
                    *footer = candidate;
                    break;
                }
            }
        }
        self.page = page;
        self.pages = pages;
        let lines = visible;
        let height = (2.0 * margin + lines.len() as f32 * line_height).ceil() as u32;
        let height = height.min(height_limit);
        self.canvas = Canvas {
            width,
            height,
            pixels: vec![0; width as usize * height as usize * 4],
        };
        if self.nameplate.is_some() {
            // Glyphs with a dark shadow; world labels have no opaque window.
        } else if let Some(skin) = &self.skin {
            skin.paint(
                &mut self.canvas,
                crate::game::Rect {
                    x: 0,
                    y: 0,
                    w: width,
                    h: height,
                },
                dpi,
            );
        } else if self.game_theme {
            crate::game::paint_frame(
                &mut self.canvas,
                crate::game::Rect {
                    x: 0,
                    y: 0,
                    w: width,
                    h: height,
                },
            );
        } else {
            for pixel in self.canvas.pixels.as_chunks_mut::<4>().0 {
                pixel.copy_from_slice(&[12, 18, 28, 210]);
            }
        }
        if self.nameplate.is_some() {
            // re915: a world label stands on a dark outline all round its
            // glyphs (in either face), so it reads on white snow as on
            // dark ground; the old one-pixel drop shadow did not.
            let mut mask = vec![0f32; width as usize * height as usize];
            for (row, line) in lines.iter().enumerate() {
                let baseline = margin + font.ascent() + row as f32 * line_height;
                let mut x = margin + lead;
                let mut previous = None;
                for c in line.chars() {
                    x += font.kern(previous, c);
                    font.draw(c, x, baseline, |px, py, coverage, _| {
                        if px >= 0 && py >= 0 && (px as u32) < width && (py as u32) < height {
                            let m = &mut mask[py as usize * width as usize + px as usize];
                            *m = m.max(coverage.clamp(0., 1.));
                        }
                    });
                    x += font.advance(c);
                    previous = Some(c);
                }
            }
            paint_outline(&mut self.canvas, &mask, outline_radius(size));
            if lead > 0. {
                crate::emblem::paint(
                    &mut self.canvas,
                    margin + size * 0.6,
                    margin + font.ascent() - size * 0.36,
                    size * 1.5,
                );
            }
        }
        // re924: a plate's glyphs opaque where they cover: the game font's
        // Name face carries the client's D3D alpha (0x80 = opaque), which
        // drew the plate's letters at half strength over their outline.
        let gain = if self.nameplate.is_some() {
            font.ink_gain()
        } else {
            1.
        };
        for (row, line) in lines.iter().enumerate() {
            let baseline = margin + font.ascent() + row as f32 * line_height;
            let mut x = margin + lead;
            let mut previous = None;
            for c in line.chars() {
                if let Some(art) = art.filter(|a| a.glyph(c).is_some()) {
                    art.paint_glyph(
                        &mut self.canvas,
                        c,
                        (x, margin + size * 14. / 16. + row as f32 * line_height),
                        size,
                        [235, 242, 255],
                        crate::game::Rect {
                            x: 0,
                            y: 0,
                            w: width,
                            h: height,
                        },
                    );
                    x += advance(c);
                    previous = None;
                    continue;
                }
                x += font.kern(previous, c);
                // re915: world labels stand on their outline (above), which
                // replaced the one-pixel drop shadow.
                {
                    font.draw(c, x, baseline, |px, py, coverage, ink| {
                        if px >= 0 && py >= 0 && (px as u32) < width && (py as u32) < height {
                            let at = (py as usize * width as usize + px as usize) * 4;
                            blend(
                                &mut self.canvas.pixels[at..at + 4],
                                ink.on(
                                    if let (Some(_), Some(c)) =
                                        (self.nameplate, self.nameplate_look.0)
                                    {
                                        c
                                    } else if self.nameplate == Some(true) {
                                        [255, 220, 130]
                                    } else {
                                        [235, 242, 255]
                                    },
                                ),
                                (coverage * gain).min(1.),
                            );
                        }
                    });
                }
                x += font.advance(c);
                previous = Some(c);
            }
        }
        self.visible = lines;
        self.key = Some(key);
        self.font_generation = crate::font::generation();
        Some(&self.canvas)
    }
}

/// re915: the opacity of a world label's outline at full glyph coverage.
/// re920: opaque (Kamihr Drifts captures: at 0.85 and a one-pixel reach
/// the ring read mid-grey on white snow and the names stayed faint).
const OUTLINE_ALPHA: f32 = 1.0;

/// re915: a world label's outline reach in pixels for a glyph size: about
/// one twelfth of the size, between 1.5 (re920: the diagonal neighbours
/// too, a closed ring at plate sizes) and three pixels.
pub(crate) fn outline_radius(size: f32) -> f32 {
    if size.is_finite() {
        (size / 12.).clamp(1.5, 3.)
    } else {
        1.5
    }
}

/// re915: blend a dark outline under glyph coverage `mask` (one value per
/// canvas pixel): each pixel takes the strongest coverage within `radius`
/// (re920: half coverage or more counts as whole), fading over the last
/// pixel of the reach.
pub(crate) fn paint_outline(canvas: &mut Canvas, mask: &[f32], radius: f32) {
    let (w, h) = (canvas.width as i32, canvas.height as i32);
    if mask.len() != (w * h) as usize {
        return;
    }
    let reach = radius.ceil() as i32 + 1;
    for y in 0..h {
        for x in 0..w {
            let mut o = 0f32;
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    let (sx, sy) = (x + dx, y + dy);
                    if sx < 0 || sy < 0 || sx >= w || sy >= h {
                        continue;
                    }
                    let d = ((dx * dx + dy * dy) as f32).sqrt();
                    let weight = (radius + 1. - d).clamp(0., 1.);
                    // re920: half coverage counts as whole: a small
                    // plate's thin, smoothed strokes rarely reach full
                    // coverage, and their ring read grey on snow.
                    let m = (mask[(sy * w + sx) as usize] * 2.).min(1.);
                    o = o.max(m * weight);
                }
            }
            if o > 0. {
                let at = ((y * w + x) * 4) as usize;
                blend(&mut canvas.pixels[at..at + 4], [0, 0, 0], o * OUTLINE_ALPHA);
            }
        }
    }
}

/// `text` across the upper middle of `canvas`, large, gold on a dark edge.
fn banner(canvas: &mut Canvas, face: &Face, text: &str) {
    let (w, h) = (canvas.width as f32, canvas.height as f32);
    let measure = |size: f32| -> f32 {
        let font = face.scaled(size);
        text.chars().map(|c| font.advance(c)).sum()
    };
    let size = (h / 9.)
        .min(h / 9. * w * 0.9 / measure(h / 9.).max(1.))
        .max(1.);
    let font = face.scaled(size);
    let (x, y) = ((w - measure(size)) / 2., h * 0.4);
    let edge = (size / 24.).max(1.);
    let around = [-1., 0., 1.].map(|dx| [-1., 0., 1.].map(|dy| (dx * edge, dy * edge)));
    let passes = around.into_iter().flatten().map(|o| (o, [20, 14, 6]));
    for ((dx, dy), colour) in passes.chain([((0., 0.), [255, 226, 150])]) {
        let mut x = x + dx;
        for c in text.chars() {
            font.draw(c, x, y + dy, |px, py, coverage, _| {
                if px >= 0 && py >= 0 && px < w as i32 && py < h as i32 {
                    let i = (py as usize * w as usize + px as usize) * 4;
                    blend(&mut canvas.pixels[i..i + 4], colour, coverage);
                }
            });
            x += font.advance(c);
        }
    }
}

pub(crate) fn blend(destination: &mut [u8], color: [u8; 3], coverage: f32) {
    let source_alpha = coverage.clamp(0.0, 1.0);
    let old_alpha = f32::from(destination[3]) / 255.0;
    let alpha = source_alpha + old_alpha * (1.0 - source_alpha);
    if alpha <= 0.0 {
        return;
    }
    for i in 0..3 {
        destination[i] = ((f32::from(color[i]) * source_alpha
            + f32::from(destination[i]) * old_alpha * (1.0 - source_alpha))
            / alpha)
            .round() as u8;
    }
    destination[3] = (alpha * 255.0).round() as u8;
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Testers saw "Thunder Elemental Lv." without its number: a large label
    /// met the panels' width limit, wrapped and lost its second row.
    #[test]
    fn a_name_stays_on_one_row_at_any_size() {
        let font = include_bytes!("../fonts/FiraSansCondensed-Regular.otf").to_vec();
        let height = |size: f32, name: &str| {
            let mut hud = ExplorationHud::new(font.clone()).unwrap();
            hud.set_nameplate_style(true, false);
            hud.set_nameplate_look(None, Some(size));
            let canvas = hud.update_lines(vec![name.into()], (2560, 1440), 1.);
            let canvas = canvas.unwrap();
            (canvas.width, canvas.height)
        };
        for size in [14., 33., 47.3, 96.] {
            let (short, row) = height(size, "Thunder Elemental Lv.");
            let (long, same) = height(size, "Thunder Elemental Lv. 35");
            assert_eq!(row, same, "{size}");
            assert!(long > short, "{size}: {short} {long}");
        }
    }
    #[test]
    fn label_outlines_surround_the_glyphs() {
        let mut canvas = Canvas {
            width: 9,
            height: 9,
            pixels: vec![0; 9 * 9 * 4],
        };
        let mut mask = vec![0.; 81];
        mask[4 * 9 + 4] = 1.;
        paint_outline(&mut canvas, &mask, 1.);
        let alpha = |x: usize, y: usize| canvas.pixels[(y * 9 + x) * 4 + 3];
        // Dark all round within the reach, on every side.
        for (x, y) in [(4, 4), (3, 4), (5, 4), (4, 3), (4, 5)] {
            assert_eq!(alpha(x, y), (OUTLINE_ALPHA * 255.).round() as u8, "{x},{y}");
            assert_eq!(&canvas.pixels[(y * 9 + x) * 4..][..3], &[0, 0, 0]);
        }
        assert!(alpha(3, 3) > 0);
        assert_eq!(alpha(1, 4), 0);
        assert_eq!(alpha(4, 7), 0);
        // re920: a half-covered stroke pixel rings as darkly as a full one.
        let mut half = Canvas {
            width: 9,
            height: 9,
            pixels: vec![0; 9 * 9 * 4],
        };
        mask[4 * 9 + 4] = 0.5;
        paint_outline(&mut half, &mask, 1.);
        assert_eq!(half.pixels, canvas.pixels);
        assert_eq!(outline_radius(14.), 1.5);
        assert_eq!(outline_radius(24.), 2.);
        assert_eq!(outline_radius(6.), 1.5);
        assert_eq!(outline_radius(96.), 3.);
    }
    #[test]
    fn text_compositing_retains_straight_alpha() {
        let mut pixel = [0; 4];
        blend(&mut pixel, [200, 100, 50], 0.5);
        assert_eq!(pixel, [200, 100, 50, 128]);
        blend(&mut pixel, [50, 150, 200], 1.0);
        assert_eq!(pixel, [50, 150, 200, 255]);
    }
}

/// Independently cached status and bottom chat panels, composited into one overlay.
pub struct SceneHud {
    game: crate::game::GameHud,
    game_active: bool,
    status: ExplorationHud,
    chat: ExplorationHud,
    chat_lines: Vec<String>,
    canvas: Canvas,
    screen: (u32, u32),
    /// re820: the Modern interface; drawn instead of the Classic field HUD
    /// while it has a state and handles the frame.
    modern: Option<Box<crate::modern::ModernHud>>,
    modern_active: bool,
    modern_field: crate::field::FieldState,
    /// The banner to show, and the last one shown with its picture.
    banner: Option<String>,
    bannered: Option<(String, Canvas)>,
}
impl SceneHud {
    /// re820: the Modern interface's fonts (regular and optional italic);
    /// without them it uses the HUD font.
    pub fn set_modern_fonts(
        &mut self,
        regular: Vec<u8>,
        italic: Option<Vec<u8>>,
    ) -> Result<(), String> {
        self.modern = Some(Box::new(crate::modern::ModernHud::new(regular, italic)?));
        Ok(())
    }
    /// re820: `Some` selects the Modern interface with this frame's extras;
    /// `None` is Classic.
    pub fn set_modern(&mut self, state: Option<crate::modern::ModernState>) {
        if let Some(modern) = self.modern.as_mut() {
            modern.set_state(state);
        }
    }
    fn modern_shown(&self) -> Option<&crate::modern::ModernHud> {
        self.modern
            .as_deref()
            .filter(|_| self.modern_active && self.game_active)
    }
    pub fn set_ui_art(&mut self, art: Option<std::sync::Arc<crate::art::UiArt>>) {
        self.game.set_ui_art(art.clone());
        self.status.set_ui_art(art.clone());
        self.chat.set_ui_art(art);
    }
    pub fn set_window_skin(&mut self, skin: Option<std::sync::Arc<crate::skin::WindowSkin>>) {
        self.game.set_window_skin(skin.clone());
        self.status.set_window_skin(skin.clone());
        self.chat.set_window_skin(skin);
    }
    /// Front end S4f: the owned field HUD records; `None` keeps the authored HUD.
    pub fn set_field_art(&mut self, art: Option<std::sync::Arc<crate::field::FieldArt>>) {
        self.game.set_field_art(art);
    }
    pub fn field_art_active(&self) -> bool {
        self.game.field_art_active()
    }
    pub fn field_art(&self) -> Option<std::sync::Arc<crate::field::FieldArt>> {
        self.game.field_art()
    }
    /// re732: the owned item records for the item windows.
    pub fn set_item_art(&mut self, art: Option<std::sync::Arc<crate::items::ItemArt>>) {
        self.game.set_item_art(art);
    }
    pub fn item_art(&self) -> Option<std::sync::Arc<crate::items::ItemArt>> {
        self.game.item_art()
    }
    /// The engine state the owned field HUD shows this frame.
    pub fn set_field(&mut self, state: crate::field::FieldState) {
        if self.modern.as_ref().is_some_and(|m| m.enabled()) {
            self.modern_field = state.clone();
        }
        self.game.set_field(state);
    }
    /// re837: the retail Classic field (`None`: the development panels).
    pub fn set_retail_field(&mut self, retail: Option<crate::field::RetailField>) {
        self.game.set_retail_field(retail);
    }
    /// The Classic windows in the engine's own layouts.
    pub fn set_engine_windows(&mut self, engine: bool) {
        self.game.set_engine_windows(engine);
    }
    /// The Classic hotbar over the owned field (`None`: none drawn).
    pub fn set_classic_hotbar(&mut self, hotbar: Option<crate::field::ClassicHotbar>) {
        self.game.set_hotbar(hotbar);
    }
    /// The Classic macro palette to draw while Ctrl or Alt is held
    /// (Modern takes its own with its state).
    pub fn set_classic_macro_palette(&mut self, palette: Option<crate::field::MacroPalette>) {
        self.game.set_macro_palette(palette);
    }
    /// The Classic battlefield countdown while a time limit runs (Modern
    /// takes its own with its state).
    pub fn set_classic_countdown(&mut self, countdown: Option<crate::countdown::Countdown>) {
        self.game.set_countdown(countdown);
    }
    /// The enemy gauge (`None`: no fight), for both interfaces.
    pub fn set_enemy_gauge(&mut self, enemy: Option<crate::enemy::EnemyGauge>) {
        if let Some(modern) = &mut self.modern {
            modern.set_enemy(enemy.clone());
        }
        self.game.set_enemy_gauge(enemy);
    }
    /// The pet gauge (`None`: no pet out), for both interfaces.
    pub fn set_pet_gauge(&mut self, pet: Option<crate::pet::PetGauge>) {
        if let Some(modern) = self.modern.as_mut() {
            modern.set_pet(pet.clone());
        }
        self.game.set_pet_gauge(pet);
    }
    /// The quest tracker (`None`: nothing is followed), for both
    /// interfaces.
    pub fn set_tracker(&mut self, tracker: Option<crate::tracker::Tracker>) {
        if let Some(modern) = self.modern.as_mut() {
            modern.set_tracker(tracker.clone());
        }
        self.game.set_tracker(tracker);
    }
    /// A Classic field target under the pointer (the hotbar's slots and
    /// set arrows, an action list's rows), modal or not; `None` while the
    /// Modern layer draws.
    pub fn classic_field_hit(
        &self,
        point: (f32, f32),
        screen: (u32, u32),
        dpi: f32,
    ) -> Option<crate::game::Hit> {
        if !self.game_active || self.modern_shown().is_some() {
            return None;
        }
        self.game.field_hit(point, screen, dpi)
    }
    /// re843: the player's HUD layout for the Classic field and, in edit
    /// mode, its overlay (Modern takes both with its state).
    pub fn set_layout(
        &mut self,
        layout: crate::placement::Layout,
        edit: Option<crate::placement::EditOverlay>,
    ) {
        self.game.set_layout(layout, edit);
    }
    /// re843: where the shown HUD's movable elements were drawn.
    pub fn layout_rects(&self) -> Vec<crate::placement::LayoutRect> {
        if let Some(m) = self.modern_shown() {
            return m.layout_rects().to_vec();
        }
        if self.game_active {
            return self.game.layout_rects().to_vec();
        }
        Vec::new()
    }
    /// re843: whether the Modern layer drew the last frame.
    pub fn modern_drawn(&self) -> bool {
        self.modern_shown().is_some()
    }
    /// The owned HP number colours for the game windows.
    pub fn set_hp_colours(&mut self, colours: [[u8; 3]; 4]) {
        self.game.set_hp_colours(colours);
    }
    pub fn set_gameplay_mode(&mut self, gameplay: bool) {
        self.status.set_gameplay_mode(gameplay);
        self.status.set_game_theme(gameplay);
        self.chat.set_game_theme(gameplay);
    }
    pub fn new(font: Vec<u8>) -> Result<Self, String> {
        Ok(Self {
            game: crate::game::GameHud::new(font.clone())?,
            game_active: false,
            status: ExplorationHud::new(font.clone())?,
            chat: ExplorationHud::new(font)?,
            chat_lines: Vec::new(),
            canvas: Canvas {
                width: 0,
                height: 0,
                pixels: Vec::new(),
            },
            screen: (0, 0),
            modern: None,
            modern_active: false,
            modern_field: Default::default(),
            banner: None,
            bannered: None,
        })
    }
    /// A short text across the middle of the picture, over everything the
    /// game interface draws (`None`: none), for both interfaces.
    pub fn set_banner(&mut self, text: Option<String>) {
        self.banner = text;
    }
    pub fn set_interaction(&mut self, lines: Vec<String>, talking: bool) {
        self.status.set_interaction(lines, talking);
    }
    pub fn set_shift_paging(&mut self, shifted: bool) {
        self.status.set_shift_paging(shifted);
    }
    pub fn page(&mut self, forward: bool) {
        if self.modern_shown().is_some() {
            if let Some(m) = self.modern.as_mut() {
                m.page(forward);
            }
            return;
        }
        if self.game_active {
            self.game.page(forward);
            return;
        }
        self.status.page(forward);
    }
    pub fn first_page(&mut self) {
        if let Some(m) = self.modern.as_mut() {
            m.first_page();
        }
        self.game.first_page();
        self.status.first_page();
    }
    /// Advance the game window's gauge catch-up by `dt` seconds.
    pub fn advance_gauges(&mut self, dt: f32) {
        self.game.advance_gauges(dt);
    }
    pub fn page_info(&self) -> (usize, usize) {
        if let Some(m) = self.modern_shown() {
            return m.page_info();
        }
        if self.game_active {
            return self.game.page_info();
        }
        self.status.page_info()
    }
    pub fn modal_hit(
        &self,
        point: (f32, f32),
        screen: (u32, u32),
        dpi: f32,
    ) -> Option<(crate::game::Modal, crate::game::Hit)> {
        if !self.game_active {
            return None;
        }
        if let Some(m) = self.modern_shown() {
            return m.modal_hit(point);
        }
        self.game.modal_hit(point, screen, dpi)
    }
    /// re826: the Modern layer's field target under the pointer (hotbar
    /// slots, quick buttons, command menu rows, list rows); `None` in
    /// Classic or where the Modern layer has none.
    pub fn modern_pick(&self, point: (f32, f32)) -> Option<crate::modern::Pick> {
        self.modern_shown()?.pick(point)
    }
    pub fn modern_pick_center(&self, pick: crate::modern::Pick) -> Option<(f32, f32)> {
        self.modern_shown()?.pick_center(pick)
    }
    pub fn dialogue_more(&self, modal: &crate::game::Modal) -> bool {
        if let Some(m) = self.modern_shown() {
            return m.dialogue_more(modal);
        }
        self.game_active && self.game.dialogue_more(modal)
    }
    pub fn modal_hit_center(&self, hit: crate::game::Hit) -> Option<(f32, f32)> {
        if !self.game_active {
            return None;
        }
        if let Some(m) = self.modern_shown() {
            return m.hit_center(hit);
        }
        self.game.hit_center(hit)
    }
    pub fn visible_lines(&self) -> &[String] {
        if let Some(m) = self.modern_shown() {
            return m.visible_lines();
        }
        if self.game_active {
            self.game.visible_lines()
        } else {
            self.status.visible_lines()
        }
    }
    /// The Classic interface's texts that did not fit their boxes in its
    /// last paint (empty for the Modern one).
    pub fn clipped_texts(&self) -> &[String] {
        if self.modern_shown().is_some() || !self.game_active {
            return &[];
        }
        self.game.clipped_texts()
    }
    pub fn set_chat(&mut self, lines: Vec<String>) {
        if lines.is_empty() && !self.chat_lines.is_empty() {
            self.status.key = None;
        }
        if !lines.is_empty() && self.chat_lines.is_empty() {
            self.screen = (0, 0);
        }
        self.chat_lines = lines;
    }
    pub fn panel_heights(&self) -> (u32, u32) {
        if let Some(m) = self.modern_shown() {
            return (0, m.bottom_band());
        }
        if self.game_active {
            return self.game.panel_heights();
        }
        (
            self.status.canvas.height,
            if self.chat_lines.is_empty() {
                0
            } else {
                self.chat
                    .canvas
                    .height
                    .min(self.screen.1.saturating_sub(self.status.canvas.height))
            },
        )
    }
    /// The bottom band the local map must keep clear.
    pub fn map_bottom(&self) -> u32 {
        if let Some(m) = self.modern_shown() {
            return m.bottom_band();
        }
        if self.game_active {
            self.game.map_bottom()
        } else {
            self.panel_heights().1
        }
    }
    /// Only opaque panel bounds consume pointer input; the scene gap stays usable.
    pub fn covers_point(&self, point: (f32, f32)) -> bool {
        if let Some(m) = self.modern_shown() {
            return m.covers(point);
        }
        if self.game_active {
            return self.game.covers(point);
        }
        let (x, y) = point;
        if !x.is_finite() || !y.is_finite() || x < 0. || y < 0. {
            return false;
        }
        if x < self.status.canvas.width as f32 && y < self.status.canvas.height as f32 {
            return true;
        }
        let height = self
            .chat
            .canvas
            .height
            .min(self.screen.1.saturating_sub(self.status.canvas.height));
        !self.chat_lines.is_empty()
            && x < self.chat.canvas.width as f32
            && y >= self.screen.1.saturating_sub(height) as f32
            && y < self.screen.1 as f32
    }
    pub fn update_lines(
        &mut self,
        lines: Vec<String>,
        screen: (u32, u32),
        dpi: f32,
    ) -> Option<&Canvas> {
        self.leave_game();
        self.status.update_lines(lines, screen, dpi)
    }
    fn leave_game(&mut self) {
        self.modern_active = false;
        if self.game_active {
            // The renderer currently holds the game canvas. Even unchanged
            // frozen text must upload its own canvas when that modal closes.
            self.status.key = None;
            self.chat.key = None;
            self.screen = (0, 0);
        }
        self.game_active = false;
    }
    pub fn update_game(
        &mut self,
        model: crate::game::Model,
        screen: (u32, u32),
        dpi: f32,
    ) -> Option<&Canvas> {
        let changed = self.update_windows(model, screen, dpi).is_some();
        let turned = self.banner != self.bannered.as_ref().map(|(t, _)| t.clone());
        if screen.0 == 0 || screen.1 == 0 || !(changed || turned) {
            return None;
        }
        let windows = match &self.modern {
            Some(modern) if self.modern_active => modern.canvas(),
            _ => self.game.canvas(),
        };
        let Some(text) = self.banner.clone() else {
            self.bannered = None;
            return Some(windows);
        };
        let mut canvas = windows.clone();
        banner(&mut canvas, &self.status.face(), &text);
        Some(&self.bannered.insert((text, canvas)).1)
    }
    /// The game windows of [`Self::update_game`], without the banner.
    fn update_windows(
        &mut self,
        model: crate::game::Model,
        screen: (u32, u32),
        dpi: f32,
    ) -> Option<&Canvas> {
        if screen.0 == 0 || screen.1 == 0 {
            self.game_active = true;
            self.modern_active = false;
            self.game.update(model, screen, dpi);
            return None;
        }
        let switching = !self.game_active;
        self.game_active = true;
        self.screen = screen;
        // re820: the Modern interface draws the frames it handles; the
        // Classic drawing below is unchanged for everything else.
        let was_modern = self.modern_active;
        if let Some(modern) = self
            .modern
            .as_mut()
            .filter(|m| m.enabled())
            .filter(|_| crate::modern::ModernHud::handles(&model, &self.modern_field))
        {
            let items = self.game.item_art();
            let field = self.game.field_art();
            let art = crate::modern::Art {
                items: items.as_deref(),
                field: field.as_deref(),
            };
            self.modern_active = true;
            let changed = modern
                .update(&model, &self.modern_field, art, screen)
                .is_some();
            return (changed || switching || !was_modern).then(|| modern.canvas());
        }
        self.modern_active = false;
        let changed = self.game.update(model, screen, dpi).is_some();
        if changed || switching || was_modern {
            Some(self.game.canvas())
        } else {
            None
        }
    }
    pub fn update(
        &mut self,
        position: [f32; 3],
        distance: f32,
        paused: bool,
        screen: (u32, u32),
        dpi: f32,
    ) -> Option<&Canvas> {
        self.leave_game();
        if screen.0 == 0 || screen.1 == 0 {
            return None;
        }
        if self.chat_lines.is_empty() {
            return self.status.update(position, distance, paused, screen, dpi);
        }
        let status_changed = self
            .status
            .update(position, distance, paused, screen, dpi)
            .is_some();
        let available = screen.1.saturating_sub(self.status.canvas.height);
        let chat_changed = self
            .chat
            .update_lines(self.chat_lines.clone(), (screen.0, available), dpi)
            .is_some();
        if !status_changed && !chat_changed && screen == self.screen {
            return None;
        }
        self.screen = screen;
        let width = self
            .status
            .canvas
            .width
            .max(self.chat.canvas.width)
            .min(screen.0);
        // Full height allows a bottom anchor without changing the renderer's origin.
        self.canvas = Canvas {
            width,
            height: screen.1,
            pixels: vec![0; width as usize * screen.1 as usize * 4],
        };
        copy_panel(&mut self.canvas, &self.status.canvas, 0, screen.1);
        if available > 0 {
            let height = self.chat.canvas.height.min(available);
            copy_panel(
                &mut self.canvas,
                &self.chat.canvas,
                screen.1 - height,
                height,
            );
        }
        Some(&self.canvas)
    }
}
/// Reserve a complete footer row instead of silently cutting off wrapped text.
fn paginate(lines: &[String], rows: usize, requested: usize) -> (Vec<String>, usize, usize) {
    if rows == 0 {
        return (Vec::new(), 0, 1);
    }
    if lines.len() <= rows {
        return (lines.to_vec(), 0, 1);
    }
    let capacity = rows.saturating_sub(1).max(1);
    let pages = lines.len().div_ceil(capacity);
    let page = requested.min(pages - 1);
    let start = page * capacity;
    let mut visible = lines[start..(start + capacity).min(lines.len())].to_vec();
    if rows > 1 {
        visible.push(format!("Page {}/{} | PgUp/PgDn", page + 1, pages));
    }
    (visible, page, pages)
}
fn copy_panel(target: &mut Canvas, panel: &Canvas, y: u32, height: u32) {
    let width = target.width.min(panel.width) as usize;
    for row in 0..height
        .min(panel.height)
        .min(target.height.saturating_sub(y)) as usize
    {
        let from = row * panel.width as usize * 4;
        let to = (row + y as usize) * target.width as usize * 4;
        target.pixels[to..to + width * 4].copy_from_slice(&panel.pixels[from..from + width * 4]);
    }
}

pub(crate) fn wrap_text(text: &str, available: f32, width: impl Fn(char) -> f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut used = 0.;
    for word in text.split_whitespace() {
        let length: f32 = word.chars().map(&width).sum();
        let space = if line.is_empty() { 0. } else { width(' ') };
        if !line.is_empty() && used + space + length > available {
            lines.push(std::mem::take(&mut line));
            used = 0.;
        }
        if !line.is_empty() {
            line.push(' ');
            used += width(' ');
        }
        for c in word.chars() {
            let advance = width(c);
            if !line.is_empty() && used + advance > available {
                lines.push(std::mem::take(&mut line));
                used = 0.;
            }
            line.push(c);
            used += advance;
        }
    }
    lines.push(line);
    // re841: a colour code keeps its colour on the wrapped rows after it.
    let mut carry = None;
    for line in &mut lines {
        if let Some(c) = carry {
            line.insert(0, c);
        }
        if let Some(c) = line.chars().rev().find(|c| crate::font::is_colour_code(*c)) {
            carry = Some(c);
        }
    }
    lines
}
#[cfg(test)]
mod scene_tests {
    use super::*;
    #[test]
    fn pages_preserve_every_wrapped_row_and_reserve_complete_footer() {
        let source: Vec<_> = (0..31).map(|n| format!("row{n}")).collect();
        for rows in 1..=40 {
            let (_, _, count) = paginate(&source, rows, 0);
            let mut visited = Vec::new();
            for page in 0..count {
                let (mut visible, current, pages) = paginate(&source, rows, page);
                assert_eq!((current, pages), (page, count));
                assert!(visible.len() <= rows);
                if count > 1 && rows > 1 {
                    assert!(visible.pop().unwrap().contains("PgUp/PgDn"));
                }
                visited.extend(visible);
            }
            assert_eq!(visited, source, "lost or repeated row at capacity{rows}");
            assert_eq!(paginate(&source, rows, usize::MAX).1, count - 1);
        }
        assert_eq!(paginate(&source, 0, 7), (Vec::new(), 0, 1));
    }
    #[test]
    fn long_chat_tokens_wrap_at_unicode_boundaries() {
        assert_eq!(
            wrap_text("Hello 世界世界", 4., |_| 1.),
            ["Hell", "o", "世界世界"]
        );
        assert_eq!(wrap_text("abcdefghij", 4., |_| 1.), ["abcd", "efgh", "ij"]);
        assert_eq!(wrap_text("a b c", 4., |_| 1.), ["a b", "c"]);
    }
    #[test]
    fn panel_copy_preserves_transparent_gap_and_clips_to_viewport() {
        let mut canvas = Canvas {
            width: 3,
            height: 6,
            pixels: vec![0; 72],
        };
        let panel = Canvas {
            width: 2,
            height: 2,
            pixels: vec![255; 16],
        };
        copy_panel(&mut canvas, &panel, 0, 6);
        copy_panel(&mut canvas, &panel, 4, 2);
        assert!(canvas.pixels[24..48].iter().all(|p| *p == 0));
        assert_eq!(canvas.pixels[0], 255);
        assert_eq!(canvas.pixels[48], 255);
        assert_eq!(canvas.pixels[8], 0);
    }
}
