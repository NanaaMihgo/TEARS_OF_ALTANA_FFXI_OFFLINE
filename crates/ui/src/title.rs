//! Front-end screens painted before (or instead of) the world view: the title
//! menu, the character roster, confirmations and the creation panel.
//!
//! Owned pixels are caller supplied (title key art and expansion logos from a
//! private cache, the window theme and the ASCII/hand art). Layout, scaling,
//! the brightness gain applied to the stored-dark key art and every colour
//! here are authored engine policy; no client screen program is decoded.
use crate::font::Face;
use crate::{
    art::UiArt,
    game::{paint_frame, GameHud, Hit, Modal, Rect},
    hud::{blend, Canvas},
    layout::{LayoutArt, Look, Menu, Transform},
    skin::{over_pixel, WindowSkin},
    subtitle::{self, Subtitle},
};
use std::sync::Arc;

#[path = "title_select.rs"]
pub(crate) mod select;
// re896: the busy (entering the world) screen in both styles.
#[path = "title_loading.rs"]
mod loading;
pub use select::{
    classic_stage, elide, hint_segments, select_layout, select_layout_staged, SelectLayout, SLOTS,
    STAGE_FLOOR,
};

pub const KEY_WIDTH: u32 = 1024;
pub const KEY_HEIGHT: u32 = 612;
pub const LOGO_SIZE: u32 = 256;
/// Authored crop of the expansion logo sheet: its first three rows (Rise of
/// the Zilart, Chains of Promathia, Treasures of Aht Urhgan), the expansions
/// this engine has content for.
pub const BADGE_ROWS: (u32, u32) = (0, 150);
/// Authored gain for the key art, which is stored with low RGB.
const KEY_GAIN: u32 = 19; // tenths
/// The front end's backdrop colour (sRGB), also the title scenery's fade.
pub const BACKGROUND: [u8; 4] = [10, 11, 18, 255];
const TEXT: [u8; 3] = [235, 239, 251];
const SELECTED: [u8; 3] = [255, 226, 140];
const DISABLED: [u8; 3] = [120, 124, 140];
const DETAIL: [u8; 3] = [178, 190, 214];
const WARNING: [u8; 3] = [255, 196, 120];

/// Caller-supplied owned title pixels (straight RGBA).
pub struct TitleArt {
    key: Vec<u8>,
    logos: Vec<u8>,
    /// re858: the key art's "ONLINE" band, cleared from `key`.
    subtitle: Option<Subtitle>,
}
impl TitleArt {
    pub fn new(mut key: Vec<u8>, logos: Vec<u8>) -> Result<Self, String> {
        if key.len() != (KEY_WIDTH * KEY_HEIGHT * 4) as usize
            || logos.len() != (LOGO_SIZE * LOGO_SIZE * 4) as usize
        {
            return Err("Title art needs 1024x612 key art and 256x256 logo RGBA.".into());
        }
        let subtitle = subtitle::find(&key, KEY_WIDTH, (0, 0, KEY_WIDTH, KEY_HEIGHT));
        if let Some(s) = &subtitle {
            subtitle::clear(&mut key, KEY_WIDTH, s);
        }
        Ok(Self {
            key,
            logos,
            subtitle,
        })
    }
    /// The key art's subtitle band was found (and its "ONLINE" cleared).
    pub fn has_subtitle(&self) -> bool {
        self.subtitle.is_some()
    }
}

/// re858: the owned lobby logo's subtitle band: the `loby1win` root sprite
/// quad whose texels carry it.
#[derive(Clone, Debug)]
struct LogoSubtitle {
    sheet: String,
    sprite: usize,
    quad: usize,
    /// re886: the image holding the band (other logos drawn from it, such
    /// as the character select's `bgnamese`, get the subtitle too).
    image: usize,
    band: Subtitle,
}

/// Finds the subtitle band in the owned `loby1win` logo and clears its
/// texels (in a private copy of the art when it is shared).
fn strip_lobby_subtitle(layout: &mut Arc<LayoutArt>) -> Option<LogoSubtitle> {
    let m = layout.menu("loby1win")?;
    let r = m.elements.first()?.refs.iter().find(|r| r.slot == 0)?;
    let (sheet, sprite) = (r.sheet.clone(), r.sprite as usize);
    let quads = layout.sheets.get(&sheet)?.get(sprite)?;
    let found = quads.iter().enumerate().find_map(|(i, q)| {
        let img = layout.images.get(q.image)?;
        let (w, h, u, v) = q.src;
        if w < 64 || h < 8 || u < 0 || v < 0 {
            return None;
        }
        let rect = (u as u32, v as u32, w as u32, h as u32);
        if rect.0 + rect.2 > img.width || rect.1 + rect.3 > img.height {
            return None;
        }
        subtitle::find(&img.rgba, img.width, rect).map(|band| (i, q.image, band))
    });
    let (quad, image, band) = found?;
    let img = &mut Arc::make_mut(layout).images[image];
    subtitle::clear(&mut img.rgba, img.width, &band);
    Some(LogoSubtitle {
        sheet,
        sprite,
        quad,
        image,
        band,
    })
}

/// re868: the design-space shift that puts the span `lo..hi` in the middle
/// of a record `space_w` wide. [`Transform::fit`] centres the record's 4:3
/// box in the window, so a span centred in the design space is centred on
/// the screen at every window size and aspect ratio.
pub(crate) fn centre_shift(lo: f32, hi: f32, space_w: u32) -> i16 {
    let shift = (space_w as f32 / 2. - (lo + hi) / 2.).round();
    if shift.is_finite() {
        shift.clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16
    } else {
        0
    }
}

/// re868: the first and one-past-last texel columns of `src` (w, h, u, v)
/// in `img` holding any visible texel.
fn visible_columns(img: &crate::layout::Image, src: (i16, i16, i16, i16)) -> Option<(u32, u32)> {
    let (w, h, u, v) = src;
    if w <= 0 || h <= 0 || u < 0 || v < 0 {
        return None;
    }
    let (w, h, u, v) = (w as u32, h as u32, u as u32, v as u32);
    if u + w > img.width || v + h > img.height {
        return None;
    }
    let lit = |x: u32| (v..v + h).any(|y| img.rgba[((y * img.width + x) * 4 + 3) as usize] > 8);
    let first = (u..u + w).find(|&x| lit(x))?;
    let last = (u..u + w).rev().find(|&x| lit(x))?;
    Some((first - u, last + 1 - u))
}

/// re868: centre the owned title logo on the screen. The client's
/// `loby1win` draws its logo left of centre (design x 80..744 of 1024, its
/// visible art about 412 in the middle) with the `loby2win` menu column
/// under it; the logo quad (the one holding the subtitle band, else the
/// widest non-backdrop quad of the root sprite covering at least 40% of the
/// space) is moved so its visible texels are centred in the design space,
/// and the menu column moves with it, so the layout keeps the client's
/// logo-to-menu placement. Returns the shift (design pixels).
fn centre_lobby_logo(layout: &mut Arc<LayoutArt>, sub: Option<&LogoSubtitle>) -> Option<i16> {
    let m = layout.menu("loby1win")?;
    let space = m.space;
    let anchor = m.anchor(0);
    let (sheet, sprite, quad) = match sub {
        Some(s) => (s.sheet.clone(), s.sprite, s.quad),
        None => {
            let r = m.elements.first()?.refs.iter().find(|r| r.slot == 0)?;
            let quads = layout.sheets.get(&r.sheet)?.get(r.sprite as usize)?;
            let (i, _) = quads
                .iter()
                .enumerate()
                .filter(|(_, q)| {
                    let w = i32::from(q.verts[1].0) - i32::from(q.verts[0].0);
                    w * 5 >= space.0 as i32 * 2 && w < space.0 as i32
                })
                .max_by_key(|(_, q)| i32::from(q.verts[1].0) - i32::from(q.verts[0].0))?;
            (r.sheet.clone(), r.sprite as usize, i)
        }
    };
    let q = layout.sheets.get(&sheet)?.get(sprite)?.get(quad)?;
    let (x_l, x_r) = (f32::from(q.verts[0].0), f32::from(q.verts[1].0));
    if x_r <= x_l {
        return None;
    }
    let (c0, c1) = visible_columns(layout.images.get(q.image)?, q.src)?;
    let k = (x_r - x_l) / f32::from(q.src.0);
    let lo = anchor.0 as f32 + x_l + c0 as f32 * k;
    let hi = anchor.0 as f32 + x_l + c1 as f32 * k;
    let shift = centre_shift(lo, hi, space.0);
    if shift == 0 {
        return Some(0);
    }
    let art = Arc::make_mut(layout);
    for v in &mut art
        .sheets
        .get_mut(&sheet)?
        .get_mut(sprite)?
        .get_mut(quad)?
        .verts
    {
        v.0 = v.0.saturating_add(shift);
    }
    if let Some(menu) = art.menus.iter_mut().find(|m| m.name == "loby2win") {
        if let Some(root) = menu.elements.first_mut() {
            root.x = root.x.saturating_add(shift);
        }
    }
    Some(shift)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuItem {
    pub label: String,
    pub enabled: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RosterRow {
    pub name: String,
    /// Race and gender, e.g. "Hume female".
    pub body: String,
    /// re886: face, hair and size, e.g. "Face 6B, Medium" (may be empty).
    pub look: String,
    /// Main job and level, e.g. "Warrior Lv 12".
    pub job: String,
    /// Last saved area, or a note that no journey exists yet.
    pub area: String,
    /// re886: the creation nation, e.g. "San d'Oria" (may be empty).
    pub nation: String,
    /// When the journey was last saved, when known.
    pub time: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Screen {
    Title {
        items: Vec<MenuItem>,
        /// `items.len()` is the Config entry when `config` is offered.
        cursor: usize,
        /// The lobby's Config entry (re693 Settings) is offered.
        config: bool,
    },
    /// The Settings window (a [`Modal::Settings`]) over the lobby backdrop.
    Settings(Box<Modal>),
    Roster {
        heading: String,
        rows: Vec<RosterRow>,
        cursor: usize,
    },
    Confirm {
        question: String,
        detail: Vec<String>,
        yes: bool,
        /// re886: the roster behind the confirmation and the row asked about.
        rows: Vec<RosterRow>,
        cursor: usize,
    },
    /// A plain framed panel (the character-creation editor in S1).
    Panel {
        heading: String,
        lines: Vec<String>,
    },
    Busy(String),
    /// Owned character creation (front end S2f), painted only with the owned
    /// lobby layouts; otherwise shown as a plain panel of `summary`.
    Create {
        step: CreateStep,
        /// Cursor row in the current list step.
        cursor: usize,
        /// Which rows of the current list step can be chosen.
        rows: Vec<bool>,
        /// Race row (0..8, owned order) for the banner.
        race: usize,
        /// Nation row (0..3, owned `chmktown` order) for the Nation banner.
        nation: usize,
        name: String,
        yes: bool,
        summary: Vec<String>,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreateStep {
    Race,
    Face,
    Hair,
    Size,
    Job,
    Name,
    Nation,
    Confirm,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TitleModel {
    pub screen: Screen,
    pub message: Option<String>,
    pub hint: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleHit {
    Item(usize),
    Row(usize),
    Yes,
    No,
    /// A hit inside the Settings window.
    Game(Hit),
}

pub struct TitleHud {
    font: Face,
    skin: Option<Arc<WindowSkin>>,
    art: Option<Arc<UiArt>>,
    title: Option<Arc<TitleArt>>,
    layout: Option<Arc<LayoutArt>>,
    /// re858: the lobby logo's subtitle band (cleared from `layout`).
    logo_subtitle: Option<LogoSubtitle>,
    /// re868: the logo's centring shift ([`TitleHud::logo_shift`]).
    logo_shift: Option<i16>,
    /// re858: the serif face for the subtitle (else `font`).
    serif: Option<Face>,
    canvas: Canvas,
    hits: Vec<(Rect, TitleHit)>,
    visible: Vec<String>,
    key: Option<(TitleModel, (u32, u32), u32)>,
    /// re868: [`crate::font::generation`] at the last repaint.
    font_generation: u64,
    /// The last canvas left its background transparent (owned creation).
    see_through: bool,
    /// re713: live title scenery is drawn behind the lobby screens.
    scenery: bool,
    /// The last canvas left the lobby backdrop out for the scenery.
    scenery_shown: bool,
    /// Paints the Settings window with the game windows' own painter.
    game: GameHud,
    /// re886: the Modern interface style draws the character select.
    modern: bool,
    /// re886: this repaint drew the hint / message itself.
    hint_drawn: bool,
    message_drawn: bool,
    /// re896: the busy screen's destination and stage of stages.
    loading: (Option<String>, Option<(u8, u8)>),
    /// re902: the character select leaves a stage for the selected
    /// character's model, and where the last repaint put it.
    character_stage: bool,
    stage: Option<crate::modern::draw::R>,
}
fn scale(screen: (u32, u32), dpi: f32) -> f32 {
    let requested = if dpi.is_finite() {
        dpi.clamp(0.5, 4.)
    } else {
        1.
    };
    requested
        .min(screen.0 as f32 / 640.)
        .min(screen.1 as f32 / 480.)
        .max(0.25)
}
impl TitleHud {
    pub fn new(font: Vec<u8>) -> Result<Self, String> {
        Ok(Self {
            game: GameHud::new(font.clone())?,
            font: Face::from_bytes(font).map_err(|e| format!("Title UI font: {e}"))?,
            skin: None,
            art: None,
            title: None,
            layout: None,
            logo_subtitle: None,
            logo_shift: None,
            serif: None,
            see_through: false,
            scenery: false,
            scenery_shown: false,
            canvas: Canvas {
                width: 0,
                height: 0,
                pixels: vec![],
            },
            hits: vec![],
            visible: vec![],
            key: None,
            font_generation: crate::font::generation(),
            modern: false,
            hint_drawn: false,
            message_drawn: false,
            loading: (None, None),
            character_stage: false,
            stage: None,
        })
    }
    /// re886: the interface style (Settings > Interface): Modern draws the
    /// character select and its delete confirmation in the Modern style.
    pub fn set_modern(&mut self, on: bool) {
        if self.modern != on {
            self.modern = on;
            self.key = None;
        }
    }
    pub fn set_window_skin(&mut self, skin: Option<Arc<WindowSkin>>) {
        self.game.set_window_skin(skin.clone());
        self.skin = skin;
        self.key = None;
    }
    pub fn set_ui_art(&mut self, art: Option<Arc<UiArt>>) {
        self.game.set_ui_art(art.clone());
        self.art = art;
        self.key = None;
    }
    pub fn set_title_art(&mut self, title: Option<Arc<TitleArt>>) {
        self.title = title;
        self.key = None;
    }
    /// Owned lobby layouts (front end S2e): when set, the title menu, the
    /// roster and the delete confirmation are drawn from them.
    /// re858: the logo's "ONLINE" is found and cleared here, and the
    /// subtitle painted in its place.
    pub fn set_layout_art(&mut self, layout: Option<Arc<LayoutArt>>) {
        let mut layout = layout;
        self.logo_subtitle = layout.as_mut().and_then(strip_lobby_subtitle);
        // re868: and the logo (with its subtitle and the menu) centred.
        self.logo_shift = layout
            .as_mut()
            .and_then(|l| centre_lobby_logo(l, self.logo_subtitle.as_ref()));
        self.layout = layout;
        self.key = None;
    }
    /// re868: how far the owned logo and menu were moved to centre the logo
    /// (design pixels; `None`: no owned logo found).
    pub fn logo_shift(&self) -> Option<i16> {
        self.logo_shift
    }
    /// The owned lobby logo's subtitle band was found and cleared.
    pub fn has_logo_subtitle(&self) -> bool {
        self.logo_subtitle.is_some()
    }
    /// re858: a serif font file for the logo subtitle; `None` (or an
    /// unreadable font) keeps the UI font.
    pub fn set_subtitle_font(&mut self, font: Option<Vec<u8>>) {
        self.serif = font.and_then(|bytes| Face::from_bytes(bytes).ok());
        self.key = None;
    }
    /// True when the last painted canvas is meant to show the 3D creation
    /// preview through its transparent background.
    pub fn see_through(&self) -> bool {
        self.see_through
    }
    /// re713: the viewer draws live zone scenery behind the owned lobby
    /// title and Settings screens. Their `loby1win` backdrop panel is then
    /// left out (its key art, logo and copyright stay) and the canvas is
    /// transparent around them.
    pub fn set_scenery(&mut self, on: bool) {
        if self.scenery != on {
            self.scenery = on;
            self.key = None;
        }
    }
    /// re902: the viewer can draw the selected character's model: the
    /// character select leaves a stage for it.
    pub fn set_character_stage(&mut self, on: bool) {
        if self.character_stage != on {
            self.character_stage = on;
            self.key = None;
        }
    }
    /// re902: where the last repaint left the selected character's stage
    /// (physical pixels: x, y, width, height); `None` when no character is
    /// selected on a live character select.
    pub fn stage(&self) -> Option<(f32, f32, f32, f32)> {
        self.stage.map(|r| (r.x, r.y, r.w, r.h))
    }
    /// True when the last painted canvas leaves the backdrop to the scenery.
    pub fn scenery_shown(&self) -> bool {
        self.scenery_shown
    }
    pub fn has_layout_art(&self) -> bool {
        self.layout.is_some()
    }
    /// Forget the painted model so the next update repaints (new overlay).
    pub fn invalidate(&mut self) {
        self.key = None;
    }
    pub fn has_title_art(&self) -> bool {
        self.title.is_some()
    }
    pub fn canvas(&self) -> &Canvas {
        &self.canvas
    }
    /// Text actually painted in the last update (for headless assertions).
    pub fn visible_lines(&self) -> &[String] {
        &self.visible
    }
    pub fn hit(&self, p: (f32, f32)) -> Option<TitleHit> {
        self.hits
            .iter()
            .find(|(r, _)| r.contains(p))
            .map(|(_, h)| *h)
    }
    /// Repaints only when the model, size or DPI changed; returns the new canvas.
    pub fn update(&mut self, model: &TitleModel, screen: (u32, u32), dpi: f32) -> Option<&Canvas> {
        let key = (model.clone(), screen, dpi.to_bits());
        if self.key.as_ref() == Some(&key) && self.font_generation == crate::font::generation() {
            return None;
        }
        self.key = Some(key);
        self.font_generation = crate::font::generation();
        self.hits.clear();
        self.visible.clear();
        self.see_through = false;
        self.scenery_shown = false;
        self.stage = None;
        self.hint_drawn = false;
        self.message_drawn = false;
        if screen.0 == 0 || screen.1 == 0 {
            self.canvas = Canvas {
                width: 0,
                height: 0,
                pixels: vec![],
            };
            return None;
        }
        self.canvas = Canvas {
            width: screen.0,
            height: screen.1,
            pixels: BACKGROUND.repeat((screen.0 * screen.1) as usize),
        };
        let s = scale(screen, dpi);
        let (w, h) = (screen.0 as f32, screen.1 as f32);
        if let Screen::Settings(modal) = &model.screen {
            self.paint_settings(modal, screen, dpi);
            return self.finish(model, w, h, s);
        }
        if self.modern {
            match &model.screen {
                Screen::Roster {
                    heading,
                    rows,
                    cursor,
                } => {
                    self.modern_roster(
                        heading,
                        rows,
                        *cursor,
                        &model.hint,
                        model.message.as_deref(),
                        screen,
                        true,
                    );
                    return self.finish(model, w, h, s);
                }
                Screen::Confirm {
                    question,
                    detail,
                    yes,
                    rows,
                    cursor,
                } => {
                    self.modern_confirm(question, detail, *yes, rows, *cursor, &model.hint, screen);
                    return self.finish(model, w, h, s);
                }
                // re896: entering the world: the Modern loading screen.
                Screen::Busy(label) => {
                    self.modern_busy(label, screen);
                    return self.finish(model, w, h, s);
                }
                _ => {}
            }
        }
        if let Some(layout) = self.layout.clone() {
            if self.paint_owned(&layout, &model.screen, &model.hint, screen, s) {
                return self.finish(model, w, h, s);
            }
        }
        let title_screen = matches!(model.screen, Screen::Title { .. });
        // Key art: large on the title menu, a dimmed backdrop elsewhere.
        let art_w = (w * 0.86).min(h * if title_screen { 0.70 } else { 0.62 } * 1024. / 612.);
        let art_h = art_w * 612. / 1024.;
        let art_rect = Rect {
            x: ((w - art_w) / 2.).max(0.) as u32,
            y: (h * 0.02) as u32,
            w: art_w as u32,
            h: art_h as u32,
        };
        if let Some(title) = self.title.clone() {
            let gain = if title_screen { KEY_GAIN } else { 6 };
            self.key_art(&title, art_rect, gain);
            if title_screen {
                let bw = (150. * s).min(w * 0.3);
                let bh = bw * (BADGE_ROWS.1 - BADGE_ROWS.0) as f32 / LOGO_SIZE as f32;
                blit(
                    &mut self.canvas,
                    &title.logos,
                    LOGO_SIZE,
                    (0, BADGE_ROWS.0, LOGO_SIZE, BADGE_ROWS.1 - BADGE_ROWS.0),
                    Rect {
                        x: (12. * s) as u32,
                        y: (h - bh - 26. * s).max(0.) as u32,
                        w: bw as u32,
                        h: bh as u32,
                    },
                    12,
                );
            }
        } else {
            let size = 40. * s;
            let label = "FINAL FANTASY XI";
            let width = self.measure(label, size);
            self.text(
                label,
                ((w - width) / 2.).max(0.),
                h * 0.22,
                size,
                [190, 198, 222],
            );
            // re858: the subtitle under it, in the owned band's proportions
            // (authored width: half again the title's, inside the window).
            let band = subtitle::authored();
            let k = (width * 1.5).min(w * 0.9) / band.band.2 as f32;
            let map = subtitle::Map {
                ox: (w - band.band.2 as f32 * k) / 2.,
                oy: h * 0.22 + 10. * s,
                sx: k,
                sy: k,
            };
            self.subtitle(&band, map, 10);
        }
        let line = 24. * s;
        let pad = 16. * s;
        match &model.screen {
            Screen::Title {
                items,
                cursor,
                config,
            } => {
                let ww = 230. * s;
                let rows = items.len() + usize::from(*config);
                let wh = rows as f32 * line + pad * 2.;
                // Below the logo's ONLINE rule, inside the screen.
                let top = (art_rect.y as f32 + art_h * 0.97)
                    .min(h - wh - 36. * s)
                    .max(0.);
                let win = self.window((w - ww) / 2., top, ww, wh, s);
                // Rows follow the keyboard order (re854): Config sits above
                // the last item, as on the owned lobby menu.
                let order = title_nav_order(items.len(), *config);
                let row = |i: usize| order.iter().position(|&o| o == i).unwrap_or(i);
                for (i, item) in items.iter().enumerate() {
                    let y = win.y as f32 + pad + row(i) as f32 * line;
                    let color = if !item.enabled {
                        DISABLED
                    } else if i == *cursor {
                        SELECTED
                    } else {
                        TEXT
                    };
                    self.row_hit(win, y, line, TitleHit::Item(i));
                    if i == *cursor {
                        self.pointer(win.x as f32 + 8. * s, y, s);
                    }
                    self.text(
                        &item.label,
                        win.x as f32 + 40. * s,
                        y + line * 0.75,
                        18. * s,
                        color,
                    );
                }
                if *config {
                    let i = items.len();
                    let y = win.y as f32 + pad + row(i) as f32 * line;
                    self.row_hit(win, y, line, TitleHit::Item(i));
                    if i == *cursor {
                        self.pointer(win.x as f32 + 8. * s, y, s);
                    }
                    self.text(
                        "Config",
                        win.x as f32 + 40. * s,
                        y + line * 0.75,
                        18. * s,
                        if i == *cursor { SELECTED } else { TEXT },
                    );
                }
            }
            Screen::Settings(_) => unreachable!("painted above"),
            Screen::Roster {
                heading,
                rows,
                cursor,
            } => {
                let ww = (w - 32. * s).min(620. * s);
                let row_h = 40. * s;
                let wh = pad * 2. + line * 1.4 + rows.len().max(1) as f32 * row_h;
                let top = (h * 0.26).min(h - wh - 40. * s).max(4. * s);
                let win = self.window((w - ww) / 2., top, ww, wh, s);
                let x = win.x as f32 + 40. * s;
                self.text(heading, x, win.y as f32 + pad + line * 0.7, 18. * s, TEXT);
                let first = win.y as f32 + pad + line * 1.4;
                if rows.is_empty() {
                    self.text(
                        "No characters yet. Choose New Character on the title menu.",
                        x,
                        first + line * 0.8,
                        15. * s,
                        DETAIL,
                    );
                }
                for (i, row) in rows.iter().enumerate() {
                    let y = first + i as f32 * row_h;
                    self.row_hit(win, y, row_h, TitleHit::Row(i));
                    if i == *cursor {
                        self.pointer(win.x as f32 + 8. * s, y + 2. * s, s);
                    }
                    let color = if i == *cursor { SELECTED } else { TEXT };
                    // re886: names elide before the job column; the detail
                    // line fits the window.
                    let job_x = x + ww * 0.5;
                    let name = self.fit(&row.name, 18. * s, job_x - x - 12. * s);
                    self.text(&name, x, y + 17. * s, 18. * s, color);
                    let right = win.x as f32 + ww - 16. * s;
                    let job = self.fit(&row.job, 15. * s, right - job_x);
                    self.text(&job, job_x, y + 17. * s, 15. * s, color);
                    let mut detail = format!("{} | {} | {}", row.body, row.nation, row.area);
                    if row.nation.is_empty() {
                        detail = format!("{} | {}", row.body, row.area);
                    }
                    if let Some(time) = &row.time {
                        detail.push_str(&format!(" | {time}"));
                    }
                    let detail = self.fit(&detail, 13. * s, right - x);
                    self.text(&detail, x, y + 34. * s, 13. * s, DETAIL);
                }
            }
            Screen::Confirm {
                question,
                detail,
                yes,
                ..
            } => {
                let ww = (w - 32. * s).min(460. * s);
                let wh = pad * 2. + line * (2.6 + detail.len() as f32);
                let top = (h * 0.4).min(h - wh - 40. * s).max(4. * s);
                let win = self.window((w - ww) / 2., top, ww, wh, s);
                let x = win.x as f32 + 24. * s;
                let mut y = win.y as f32 + pad + line * 0.7;
                self.text(question, x, y, 18. * s, WARNING);
                for line_text in detail {
                    y += line;
                    self.text(line_text, x, y, 14. * s, DETAIL);
                }
                y += line * 1.3;
                for (i, (label, hit)) in [("Yes", TitleHit::Yes), ("No", TitleHit::No)]
                    .into_iter()
                    .enumerate()
                {
                    let bx = win.x as f32 + ww * (0.22 + 0.36 * i as f32);
                    let chosen = (hit == TitleHit::Yes) == *yes;
                    self.hits.push((
                        Rect {
                            x: bx as u32,
                            y: (y - line * 0.8) as u32,
                            w: (90. * s) as u32,
                            h: line as u32,
                        },
                        hit,
                    ));
                    if chosen {
                        self.pointer(bx, y - line * 0.75, s);
                    }
                    self.text(
                        label,
                        bx + 32. * s,
                        y,
                        18. * s,
                        if chosen { SELECTED } else { TEXT },
                    );
                }
            }
            Screen::Panel { heading, lines } => {
                let ww = (w - 32. * s).min(600. * s);
                let wh = pad * 2. + line * (1.4 + lines.len() as f32 * 0.9);
                let top = (h * 0.3).min(h - wh - 40. * s).max(4. * s);
                let win = self.window((w - ww) / 2., top, ww, wh, s);
                let x = win.x as f32 + 24. * s;
                self.text(heading, x, win.y as f32 + pad + line * 0.7, 18. * s, TEXT);
                for (i, text) in lines.iter().enumerate() {
                    let y = win.y as f32 + pad + line * (1.6 + i as f32 * 0.9);
                    self.text(text, x, y, 15. * s, if i == 0 { SELECTED } else { DETAIL });
                }
            }
            Screen::Create { summary, .. } => {
                let ww = (w - 32. * s).min(600. * s);
                let wh = pad * 2. + line * (1.4 + summary.len() as f32 * 0.9);
                let top = (h * 0.3).min(h - wh - 40. * s).max(4. * s);
                let win = self.window((w - ww) / 2., top, ww, wh, s);
                let x = win.x as f32 + 24. * s;
                for (i, text) in summary.iter().enumerate() {
                    let y = win.y as f32 + pad + line * (0.7 + i as f32 * 0.9);
                    self.text(text, x, y, 15. * s, if i == 0 { SELECTED } else { DETAIL });
                }
            }
            // re896: with the destination and the Classic gauge.
            Screen::Busy(label) => self.classic_busy(label, w, h, s),
        }
        self.finish(model, w, h, s)
    }
    /// Message, hint and opacity shared by every screen.
    fn finish(&mut self, model: &TitleModel, w: f32, h: f32, s: f32) -> Option<&Canvas> {
        // The game's version in the title menu's top-right corner (authored).
        if matches!(model.screen, Screen::Title { .. }) {
            let version = concat!("Tears of Altana Offline ", env!("CARGO_PKG_VERSION"));
            let width = self.measure(version, 12. * s);
            self.text(
                version,
                (w - width - 10. * s).max(8. * s),
                16. * s,
                12. * s,
                DETAIL,
            );
        }
        if let Some(message) = model.message.as_ref().filter(|_| !self.message_drawn) {
            let width = self.measure(message, 15. * s);
            self.text(
                message,
                ((w - width) / 2.).max(8. * s),
                h - 30. * s,
                15. * s,
                WARNING,
            );
        }
        if !self.hint_drawn {
            let width = self.measure(&model.hint, 13. * s);
            self.text(
                &model.hint,
                (w - width - 12. * s).max(8. * s),
                h - 10. * s,
                13. * s,
                DETAIL,
            );
        }
        // The front end is a full-screen opaque layer over whatever is
        // behind, except the owned creation screens over the 3D preview.
        if !self.see_through && !self.scenery_shown {
            for pixel in self.canvas.pixels.as_chunks_mut::<4>().0 {
                pixel[3] = 255;
            }
        }
        Some(&self.canvas)
    }
    /// The Settings window over the lobby backdrop: the owned `loby1win`
    /// when present, else the dimmed key art. Its hits become
    /// [`TitleHit::Game`].
    fn paint_settings(&mut self, modal: &Modal, screen: (u32, u32), dpi: f32) {
        let owned = self
            .layout
            .clone()
            .and_then(|layout| layout.menu("loby1win").cloned().map(|m| (layout, m)));
        if let Some((layout, m)) = owned {
            self.lobby_backdrop(&layout, &m, screen);
        } else if let Some(title) = self.title.clone() {
            let (w, h) = (screen.0 as f32, screen.1 as f32);
            let art_w = (w * 0.86).min(h * 0.62 * 1024. / 612.);
            let art_h = art_w * 612. / 1024.;
            let rect = Rect {
                x: ((w - art_w) / 2.).max(0.) as u32,
                y: (h * 0.02) as u32,
                w: art_w as u32,
                h: art_h as u32,
            };
            self.key_art(&title, rect, 6);
        }
        // An unchanged window repaints nothing but keeps its canvas.
        self.game
            .update(crate::game::panel_model(modal.clone()), screen, dpi);
        let panel = self.game.canvas();
        if (panel.width, panel.height) != screen {
            return;
        }
        for (under, over) in self
            .canvas
            .pixels
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(panel.pixels.as_chunks::<4>().0)
        {
            if over[3] != 0 {
                *under = over_pixel(*under, *over);
            }
        }
        for line in self.game.visible_lines().to_vec() {
            self.visible.push(line);
        }
        for (r, hit) in self.game.hit_regions() {
            self.hits.push((r, TitleHit::Game(hit)));
        }
    }
    /// `loby1win`: whole, or (with the scenery on) without its backdrop
    /// panel over a transparent canvas.
    fn lobby_backdrop(&mut self, layout: &LayoutArt, m: &Menu, size: (u32, u32)) {
        let bare = self.scenery;
        if bare {
            self.canvas.pixels.fill(0);
            self.scenery_shown = true;
        }
        let t = Transform::fit(m.space, size);
        layout.paint_menu(&mut self.canvas, m, t, |_| Look {
            bare,
            ..Look::default()
        });
        // re858: the subtitle over the cleared band of the logo quad.
        let Some(sub) = self.logo_subtitle.clone() else {
            return;
        };
        let quad = layout
            .sheets
            .get(&sub.sheet)
            .and_then(|s| s.get(sub.sprite))
            .and_then(|q| q.get(sub.quad));
        if let Some(q) = quad {
            self.quad_subtitle(q, m.anchor(0), t, &sub.band);
        }
    }
    /// re858: the subtitle over `q`'s cleared band (`q` at `anchor`).
    fn quad_subtitle(
        &mut self,
        q: &crate::layout::Quad,
        anchor: (i32, i32),
        t: Transform,
        band: &Subtitle,
    ) {
        let corner = |i: usize| {
            t.point(
                (anchor.0 + i32::from(q.verts[i].0)) as f32,
                (anchor.1 + i32::from(q.verts[i].1)) as f32,
            )
        };
        let (tl, br) = (corner(0), corner(3));
        let (w, h, u, v) = q.src;
        if w <= 0 || h <= 0 {
            return;
        }
        let (sx, sy) = ((br.0 - tl.0) / w as f32, (br.1 - tl.1) / h as f32);
        let map = subtitle::Map {
            ox: tl.0 - u as f32 * sx,
            oy: tl.1 - v as f32 * sy,
            sx,
            sy,
        };
        self.subtitle(band, map, 10);
    }
    /// re886: the subtitle on every quad of `m`'s root sprite drawn from
    /// the logo image over the whole cleared band (the character select's
    /// smaller `bgnamese` logo shares the title logo's texels, so its
    /// "ONLINE" was cleared with it and left a gap between the rules).
    fn menu_subtitle(&mut self, layout: &LayoutArt, m: &Menu, t: Transform) {
        let Some(sub) = self.logo_subtitle.clone() else {
            return;
        };
        let Some(r) = m
            .elements
            .first()
            .and_then(|e| e.refs.iter().find(|r| r.slot == 0))
        else {
            return;
        };
        let Some(quads) = layout
            .sheets
            .get(&r.sheet)
            .and_then(|s| s.get(r.sprite as usize))
        else {
            return;
        };
        let (x0, y0, x1, y1) = sub.band.band;
        for q in quads.clone() {
            let (w, h, u, v) = q.src;
            let covers = q.image == sub.image
                && u >= 0
                && v >= 0
                && (u as u32) <= x0
                && (v as u32) <= y0
                && (u as u32 + w.max(0) as u32) >= x1
                && (v as u32 + h.max(0) as u32) >= y1;
            if covers {
                self.quad_subtitle(&q, m.anchor(0), t, &sub.band);
            }
        }
    }
    /// The owned key art, its subtitle band painted over the cleared one.
    fn key_art(&mut self, title: &TitleArt, rect: Rect, gain: u32) {
        blit(
            &mut self.canvas,
            &title.key,
            KEY_WIDTH,
            (0, 0, KEY_WIDTH, KEY_HEIGHT),
            rect,
            gain,
        );
        if let Some(band) = &title.subtitle {
            let map = subtitle::Map {
                ox: rect.x as f32,
                oy: rect.y as f32,
                sx: rect.w as f32 / KEY_WIDTH as f32,
                sy: rect.h as f32 / KEY_HEIGHT as f32,
            };
            self.subtitle(band, map, gain);
        }
    }
    fn subtitle(&mut self, band: &Subtitle, map: subtitle::Map, gain: u32) {
        let face = self.serif.clone().unwrap_or_else(|| self.font.clone());
        if subtitle::paint(&mut self.canvas, &face, band, map, gain).is_some() {
            self.visible.push(subtitle::SUBTITLE.to_owned());
        }
    }
    fn window(&mut self, x: f32, y: f32, w: f32, h: f32, s: f32) -> Rect {
        let r = Rect {
            x: x.max(0.) as u32,
            y: y.max(0.) as u32,
            w: (w as u32).min(self.canvas.width.saturating_sub(x.max(0.) as u32)),
            h: (h as u32).min(self.canvas.height.saturating_sub(y.max(0.) as u32)),
        };
        match &self.skin {
            Some(skin) => skin.clone().paint(&mut self.canvas, r, s),
            None => paint_frame(&mut self.canvas, r),
        }
        r
    }
    fn row_hit(&mut self, win: Rect, y: f32, height: f32, hit: TitleHit) {
        self.hits.push((
            Rect {
                x: win.x,
                y: y.max(0.) as u32,
                w: win.w,
                h: height as u32,
            },
            hit,
        ));
    }
    fn pointer(&mut self, x: f32, y: f32, s: f32) {
        let side = (24. * s) as u32;
        let r = Rect {
            x: x.max(0.) as u32,
            y: y.max(0.) as u32,
            w: side.min(self.canvas.width.saturating_sub(x.max(0.) as u32)),
            h: side.min(self.canvas.height.saturating_sub(y.max(0.) as u32)),
        };
        match self.art.clone() {
            Some(art) => art.paint_pointer(&mut self.canvas, r),
            None => self.text(">", x + 4. * s, y + 18. * s, 18. * s, SELECTED),
        }
    }
    fn advance(&self, c: char, size: f32) -> f32 {
        self.art
            .as_deref()
            .filter(|_| self.font.takes_cell_art())
            .and_then(|a| a.advance(c, size))
            .unwrap_or_else(|| self.font.scaled(size).advance(c))
    }
    fn measure(&self, text: &str, size: f32) -> f32 {
        text.chars().map(|c| self.advance(c, size)).sum()
    }
    /// Paints one line at a baseline; owned ASCII cells first, font fallback.
    fn text(&mut self, text: &str, x: f32, baseline: f32, size: f32, color: [u8; 3]) {
        if text.is_empty() {
            return;
        }
        self.visible.push(text.to_owned());
        self.text_quiet(text, x, baseline, size, color);
    }
    /// [`TitleHud::text`] without recording the line (a shadow pass).
    fn text_quiet(&mut self, text: &str, x: f32, baseline: f32, size: f32, color: [u8; 3]) {
        let clip = Rect {
            x: 0,
            y: 0,
            w: self.canvas.width,
            h: self.canvas.height,
        };
        let mut x = x;
        let font = self.font.clone();
        let art = self.art.clone().filter(|_| font.takes_cell_art());
        let scaled = font.scaled(size);
        let base = color;
        let mut color = color;
        for c in text.chars() {
            // re841: in-string colour codes.
            if let Some(code) = crate::font::code_colour(c) {
                color = code.unwrap_or(base);
                continue;
            }
            if let Some(art) = art.as_deref().filter(|a| a.glyph(c).is_some()) {
                art.paint_glyph(&mut self.canvas, c, (x, baseline), size, color, clip);
                x += art.advance(c, size).unwrap_or(0.);
                continue;
            }
            {
                let (cw, ch) = (self.canvas.width as i32, self.canvas.height as i32);
                let pixels = &mut self.canvas.pixels;
                scaled.draw(c, x, baseline, |px, py, coverage, ink| {
                    if px >= 0 && py >= 0 && px < cw && py < ch {
                        let i = (py as usize * cw as usize + px as usize) * 4;
                        blend(&mut pixels[i..i + 4], ink.on(color), coverage);
                    }
                });
            }
            x += scaled.advance(c);
        }
    }
}
/// Scaled source-over blit of a sub-rectangle (box-filtered when shrinking,
/// so the dithered BC2 art does not alias), with an authored RGB gain in tenths.
pub(crate) fn blit(
    canvas: &mut Canvas,
    pixels: &[u8],
    stride: u32,
    source: (u32, u32, u32, u32),
    to: Rect,
    gain: u32,
) {
    let (sx, sy, sw, sh) = source;
    if to.w == 0 || to.h == 0 || sw == 0 || sh == 0 {
        return;
    }
    let span = |d: u32, n: u32, s: u32| {
        let a = (u64::from(d) * u64::from(s) / u64::from(n)) as u32;
        let b = ((u64::from(d + 1) * u64::from(s)).div_ceil(u64::from(n)) as u32).max(a + 1);
        (a, b.min(s))
    };
    for y in 0..to.h.min(canvas.height.saturating_sub(to.y)) {
        let (r0, r1) = span(y, to.h, sh);
        for x in 0..to.w.min(canvas.width.saturating_sub(to.x)) {
            let (c0, c1) = span(x, to.w, sw);
            // Premultiplied average over the covered source texels.
            let mut sum = [0u32; 4];
            for row in r0..r1 {
                for col in c0..c1 {
                    let i = (((sy + row) * stride + sx + col) * 4) as usize;
                    let a = u32::from(pixels[i + 3]);
                    for c in 0..3 {
                        sum[c] += u32::from(pixels[i + c]) * a;
                    }
                    sum[3] += a;
                }
            }
            let count = (r1 - r0) * (c1 - c0);
            let mut over = [0u8; 4];
            for c in 0..3 {
                over[c] = sum[c]
                    .checked_div(sum[3])
                    .map_or(0, |v| (v * gain / 10).min(255)) as u8;
            }
            over[3] = (sum[3] / count) as u8;
            let at = (((to.y + y) * canvas.width + to.x + x) * 4) as usize;
            let under = canvas.pixels[at..at + 4].try_into().unwrap();
            canvas.pixels[at..at + 4].copy_from_slice(&over_pixel(under, over));
        }
    }
}
/// Owned lobby element per title item: Continue -> Select (1), New -> Create
/// (2), Delete -> Delete (3), Quit -> Back (4). Authored mapping.
pub const LOBBY_ITEMS: [usize; 4] = [1, 2, 3, 4];
/// Title cursor positions in on-screen order (re854). Cursor `items` is
/// Config; it runs before the last item (Back), as the owned `loby2win` tab
/// order 1-2-3-5-4 does: Select, Create, Delete, Config, Back.
pub fn title_nav_order(items: usize, config: bool) -> Vec<usize> {
    let mut order: Vec<usize> = (0..items).collect();
    if config {
        order.insert(items.saturating_sub(1), items);
    }
    order
}
/// The next title cursor position one step up (`down` false) or down in
/// [`title_nav_order`], wrapping at the ends.
pub fn title_nav_step(cursor: usize, items: usize, config: bool, down: bool) -> usize {
    let order = title_nav_order(items, config);
    let Some(at) = order.iter().position(|&o| o == cursor) else {
        return order.first().copied().unwrap_or(0);
    };
    let n = order.len();
    order[if down { (at + 1) % n } else { (at + n - 1) % n }]
}
/// The owned Config button (element 5): the Settings window (re693) when the
/// caller offers it, else shown dimmed.
pub const LOBBY_CONFIG: usize = 5;
/// `ptc9dele` elements: Delete (1), Cancel (2) and the warning icon (3).
const DELETE_YES: usize = 1;
const DELETE_NO: usize = 2;
const DELETE_ICON: usize = 3;
/// `ptc6yesn` elements: Yes (1), No (2) and the icon (3).
const CONFIRM_YES: usize = 1;
const CONFIRM_NO: usize = 2;
const CONFIRM_ICON: usize = 3;

fn window_rect(m: &Menu, t: Transform, i: usize) -> (f32, f32, f32, f32) {
    let (x, y, w, h) = m.rect(i);
    let (wx, wy) = t.point(x as f32, y as f32);
    (wx, wy, w as f32 * t.sx, h as f32 * t.sy)
}
fn hit_rect(r: (f32, f32, f32, f32)) -> Rect {
    Rect {
        x: r.0.max(0.) as u32,
        y: r.1.max(0.) as u32,
        w: r.2.max(0.) as u32,
        h: r.3.max(0.) as u32,
    }
}

impl TitleHud {
    /// Paints the title menu, roster or delete confirmation from the owned
    /// lobby layouts. False (nothing painted) for other screens or when a
    /// needed record is missing, so the authored screen is used instead.
    fn paint_owned(
        &mut self,
        layout: &LayoutArt,
        screen: &Screen,
        hint: &str,
        size: (u32, u32),
        s: f32,
    ) -> bool {
        let need: &[&str] = match screen {
            Screen::Title { .. } => &["loby1win", "loby2win"],
            Screen::Roster { .. } => &["bgnamese", "dbnamese", "acnamese", "lobyhelp"],
            Screen::Confirm { .. } => &["bgnamese", "dbnamese", "ptc9dele"],
            Screen::Create { .. } => &[
                "chmkrace", "chmkface", "chmkhair", "chmksize", "chmkjobs", "chmktown", "chmkname",
                "ptc6yesn", "lobyhelp",
            ],
            _ => return false,
        };
        if need.iter().any(|n| layout.menu(n).is_none()) {
            return false;
        }
        let menu = |n: &str| layout.menu(n).unwrap();
        let fit = |m: &Menu| Transform::fit(m.space, size);
        let plain = |m: &Menu, canvas: &mut Canvas| {
            layout.paint_menu(canvas, m, fit(m), |_| Look::default());
        };
        match screen {
            Screen::Title {
                items,
                cursor,
                config,
            } => {
                self.lobby_backdrop(layout, menu("loby1win"), size);
                let m = menu("loby2win");
                let t = fit(m);
                let focus = if *config && *cursor == items.len() {
                    Some(LOBBY_CONFIG)
                } else {
                    LOBBY_ITEMS.get(*cursor).copied()
                };
                let disabled = |e: usize| {
                    (e == LOBBY_CONFIG && !*config)
                        || LOBBY_ITEMS
                            .iter()
                            .position(|&x| x == e)
                            .is_some_and(|k| items.get(k).is_some_and(|it| !it.enabled))
                };
                layout.paint_menu(&mut self.canvas, m, t, |i| Look {
                    focused: Some(i) == focus,
                    dim: disabled(i),
                    ..Look::default()
                });
                if let Some(f) = focus {
                    layout.paint_cursor(&mut self.canvas, m, t, f, 0);
                }
                for (k, &e) in LOBBY_ITEMS.iter().enumerate().take(items.len()) {
                    self.hits
                        .push((hit_rect(window_rect(m, t, e)), TitleHit::Item(k)));
                    // The owned label sprites carry the words; record them
                    // for headless assertions.
                    self.visible.push(items[k].label.clone());
                }
                if *config && LOBBY_CONFIG < m.elements.len() {
                    self.hits.push((
                        hit_rect(window_rect(m, t, LOBBY_CONFIG)),
                        TitleHit::Item(items.len()),
                    ));
                    self.visible.push("Config".into());
                }
            }
            Screen::Roster {
                heading,
                rows,
                cursor,
            } => {
                self.classic_select(layout, rows, *cursor, (heading, hint), true, size);
            }
            Screen::Confirm {
                question,
                detail,
                yes,
                rows,
                cursor,
            } => {
                self.classic_select(layout, rows, *cursor, ("Delete Character", ""), false, size);
                let m = menu("ptc9dele");
                let t = fit(m);
                let focus = if *yes { DELETE_YES } else { DELETE_NO };
                layout.paint_menu(&mut self.canvas, m, t, |i| Look {
                    focused: i == focus,
                    ..Look::default()
                });
                layout.paint_cursor(&mut self.canvas, m, t, focus, 0);
                self.hits
                    .push((hit_rect(window_rect(m, t, DELETE_YES)), TitleHit::Yes));
                self.hits
                    .push((hit_rect(window_rect(m, t, DELETE_NO)), TitleHit::No));
                let icon = window_rect(m, t, DELETE_ICON);
                let x = icon.0 + icon.2 + 12. * t.sx;
                let room = window_rect(m, t, 0);
                let max = (room.0 + room.2 - x - 12. * t.sx).max(40. * t.sx);
                let mut y = icon.1 + icon.3 * 0.55;
                let q = self.fit(question, 15. * t.sy, max);
                self.text(&q, x, y, 15. * t.sy, WARNING);
                for d in detail {
                    y += 15. * t.sy;
                    let d = self.fit(d, 11. * t.sy, max);
                    self.text(&d, x, y, 11. * t.sy, DETAIL);
                }
                // re886: the hint in the help bar under the dialog.
                if let Some(help) = layout.menu("lobyhelp") {
                    let hr = window_rect(help, fit(help), 0);
                    let left = hr.0 + hr.2 * 0.4;
                    self.classic_hint(hint, hr, left);
                }
            }
            Screen::Create {
                step,
                cursor,
                rows,
                race,
                nation,
                name,
                yes,
                summary,
            } => {
                // See-through: the viewer draws the 3D creation preview
                // behind these screens. The original turns the preview off
                // for Nation and the Confirm that follows it.
                self.canvas.pixels.fill(0);
                self.see_through = !matches!(step, CreateStep::Nation | CreateStep::Confirm);
                let help = menu("lobyhelp");
                plain(help, &mut self.canvas);
                let list = match step {
                    CreateStep::Race => Some("chmkrace"),
                    CreateStep::Face => Some("chmkface"),
                    CreateStep::Hair => Some("chmkhair"),
                    CreateStep::Size => Some("chmksize"),
                    CreateStep::Job => Some("chmkjobs"),
                    CreateStep::Nation => Some("chmktown"),
                    _ => None,
                };
                let banner = if *step == CreateStep::Nation {
                    format!("nation{}", nation + 1)
                } else {
                    format!("race{}", race + 1)
                };
                if let Some(banner) = layout.menu(&banner) {
                    plain(banner, &mut self.canvas);
                }
                if let Some(list) = list {
                    let m = menu(list);
                    let t = fit(m);
                    let focus = cursor + 1;
                    layout.paint_menu(&mut self.canvas, m, t, |i| Look {
                        focused: i == focus,
                        dim: i >= 1 && rows.get(i - 1).is_some_and(|ok| !ok),
                        ..Look::default()
                    });
                    layout.paint_cursor(&mut self.canvas, m, t, focus, 0);
                    for k in 0..rows.len().min(m.elements.len().saturating_sub(1)) {
                        self.hits
                            .push((hit_rect(window_rect(m, t, k + 1)), TitleHit::Row(k)));
                    }
                }
                match step {
                    CreateStep::Name => {
                        let m = menu("chmkname");
                        let t = fit(m);
                        // Only the name frame: the owned children are the PS2
                        // pad keyboard and its random-name hint, which have
                        // no function here.
                        layout.paint_menu(&mut self.canvas, m, t, |i| Look {
                            hidden: i > 0,
                            ..Look::default()
                        });
                        let r = window_rect(m, t, 0);
                        let typed = format!("{name}_");
                        self.text(&typed, r.0 + 14. * t.sx, r.1 + r.3 * 0.86, r.3 * 0.55, TEXT);
                    }
                    CreateStep::Confirm => {
                        let m = menu("ptc6yesn");
                        let t = fit(m);
                        let focus = if *yes { CONFIRM_YES } else { CONFIRM_NO };
                        layout.paint_menu(&mut self.canvas, m, t, |i| Look {
                            focused: i == focus,
                            ..Look::default()
                        });
                        layout.paint_cursor(&mut self.canvas, m, t, focus, 0);
                        self.hits
                            .push((hit_rect(window_rect(m, t, CONFIRM_YES)), TitleHit::Yes));
                        self.hits
                            .push((hit_rect(window_rect(m, t, CONFIRM_NO)), TitleHit::No));
                        let icon = window_rect(m, t, CONFIRM_ICON);
                        let x = icon.0 + icon.2 + 12. * t.sx;
                        let mut y = icon.1 + icon.3 * 0.55;
                        for (i, line) in summary.iter().enumerate() {
                            let (size, color) = if i == 0 {
                                (15., WARNING)
                            } else {
                                (11., DETAIL)
                            };
                            self.text(line, x, y, size * t.sy, color);
                            y += 15. * t.sy;
                        }
                    }
                    _ => {}
                }
                let heading = match step {
                    CreateStep::Race => "Choose a race and gender.",
                    CreateStep::Face => "Choose a face.",
                    CreateStep::Hair => "Choose a hairstyle.",
                    CreateStep::Size => "Choose a size.",
                    CreateStep::Job => "Choose a starting job.",
                    CreateStep::Nation => "Choose a nation.",
                    CreateStep::Name => "Type a name (1 to 24 letters).",
                    CreateStep::Confirm => "Create this character?",
                };
                let hr = window_rect(help, fit(help), 0);
                self.text(
                    heading,
                    hr.0 + 24. * s,
                    hr.1 + hr.3 * 0.72,
                    hr.3 * 0.6,
                    TEXT,
                );
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn font() -> Option<Vec<u8>> {
        [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok())
    }
    fn model(screen: Screen) -> TitleModel {
        TitleModel {
            screen,
            message: None,
            hint: "Enter select".into(),
        }
    }
    #[test]
    fn title_art_bounds_and_opaque_backdrop_and_hits() {
        assert!(TitleArt::new(vec![], vec![]).is_err());
        let Some(font) = font() else {
            return;
        };
        let mut hud = TitleHud::new(font).unwrap();
        hud.set_title_art(Some(Arc::new(
            TitleArt::new(
                vec![40; (KEY_WIDTH * KEY_HEIGHT * 4) as usize],
                vec![200; (LOGO_SIZE * LOGO_SIZE * 4) as usize],
            )
            .unwrap(),
        )));
        let items = ["Continue", "New Character", "Delete Character", "Quit"]
            .map(|label| MenuItem {
                label: label.into(),
                enabled: true,
            })
            .to_vec();
        let title = model(Screen::Title {
            items,
            cursor: 1,
            config: false,
        });
        let canvas = hud.update(&title, (1280, 720), 1.).unwrap();
        assert!(canvas.pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
        assert!(hud.update(&title, (1280, 720), 1.).is_none(), "unchanged");
        let hits: Vec<_> = (0..720).filter_map(|y| hud.hit((640., y as f32))).collect();
        for i in 0..4 {
            assert!(hits.contains(&TitleHit::Item(i)));
        }
        assert!(hud.visible_lines().iter().any(|l| l == "New Character"));
        let roster = model(Screen::Roster {
            heading: "Select Character".into(),
            rows: (0..8)
                .map(|i| RosterRow {
                    name: format!("Name{i}"),
                    body: "Hume male".into(),
                    look: "Face 1A, Medium".into(),
                    job: "Warrior Lv 1".into(),
                    area: "Port San d'Oria".into(),
                    nation: "San d'Oria".into(),
                    time: None,
                })
                .collect(),
            cursor: 7,
        });
        for screen in [(640, 480), (1280, 720), (2560, 1440)] {
            hud.update(&roster, screen, 2.).unwrap();
            let rows: Vec<_> = (0..screen.1)
                .filter_map(|y| hud.hit((screen.0 as f32 / 2., y as f32)))
                .collect();
            assert!(rows.contains(&TitleHit::Row(7)), "{screen:?}");
        }
        hud.update(
            &model(Screen::Confirm {
                question: "Delete Name1?".into(),
                detail: vec!["Moved to a backup.".into()],
                yes: false,
                rows: vec![],
                cursor: 0,
            }),
            (1280, 720),
            1.,
        )
        .unwrap();
        assert!(hud.hits.iter().any(|(_, h)| *h == TitleHit::Yes));
        assert!(hud.update(&title, (0, 0), 1.).is_none());
        assert!(hud.hit((1., 1.)).is_none());
    }
    /// A minimal owned lobby: `loby1win` = a full-window backdrop quad plus
    /// a 100x50 logo quad; `loby2win` = a root and five buttons.
    fn lobby() -> LayoutArt {
        use crate::layout::{Element, Image, Quad, SpriteRef};
        let quad = |verts: [(i16, i16); 4]| Quad {
            verts,
            src: (2, 2, 0, 0),
            colors: [[0x80; 4]; 4],
            blend: crate::layout::Blend::Alpha,
            image: 0,
        };
        let el = |x, y, sheet: &str| Element {
            x,
            y,
            w: 60,
            h: 20,
            c: 0,
            d: 0,
            nav: [0; 12],
            refs: vec![SpriteRef {
                slot: 0,
                sheet: sheet.into(),
                sprite: 0,
            }],
        };
        let menu = |name: &str, elements| Menu {
            name: name.into(),
            space: (1024, 768),
            elements,
        };
        LayoutArt {
            menus: vec![
                menu("loby1win", vec![el(0, 0, "win")]),
                menu(
                    "loby2win",
                    vec![
                        el(400, 400, "button"),
                        el(0, 0, "button"),
                        el(0, 30, "button"),
                        el(0, 60, "button"),
                        el(0, 90, "button"),
                        el(0, 120, "button"),
                    ],
                ),
            ],
            sheets: std::collections::HashMap::from([
                (
                    "win".to_string(),
                    vec![vec![
                        quad([(0, 0), (1024, 0), (0, 768), (1024, 768)]),
                        quad([(100, 50), (200, 50), (100, 100), (200, 100)]),
                    ]],
                ),
                (
                    "button".to_string(),
                    vec![vec![quad([(0, 0), (60, 0), (0, 20), (60, 20)])]],
                ),
            ]),
            images: vec![Image {
                width: 2,
                height: 2,
                rgba: [200, 180, 160, 255].repeat(4),
            }],
        }
    }
    /// re858: the owned logo's band is found in the `loby1win` logo quad,
    /// cleared in a private copy of the art and the subtitle painted in
    /// its place at every size; the key art's band likewise.
    #[test]
    fn logo_subtitle_replaces_the_owned_online_band() {
        let Some(font) = font() else {
            return;
        };
        let band = crate::subtitle::tests::image();
        let mut art = lobby();
        art.images.push(crate::layout::Image {
            width: 200,
            height: 60,
            rgba: band.clone(),
        });
        // The logo quad: 200x60 texels drawn at (100, 200) to (500, 320).
        art.sheets.get_mut("win").unwrap()[0].push(crate::layout::Quad {
            verts: [(100, 200), (500, 200), (100, 320), (500, 320)],
            src: (200, 60, 0, 0),
            colors: [[0x80; 4]; 4],
            blend: crate::layout::Blend::Alpha,
            image: 1,
        });
        let shared = Arc::new(art);
        let mut hud = TitleHud::new(font).unwrap();
        hud.set_layout_art(Some(shared.clone()));
        assert!(hud.has_logo_subtitle());
        assert_eq!(shared.images[1].rgba, band, "the caller's art is untouched");
        let cleared = &hud.layout.as_ref().unwrap().images[1].rgba;
        assert!((38..49).all(|y| (10..190).all(|x| cleared[(y * 200 + x) * 4 + 3] == 0)));
        let title = model(Screen::Title {
            items: vec![MenuItem {
                label: "Back".into(),
                enabled: true,
            }],
            cursor: 0,
            config: false,
        });
        for size in [(1024, 768), (1280, 720), (1920, 1080)] {
            hud.update(&title, size, 1.).unwrap();
            assert!(
                hud.visible_lines()
                    .iter()
                    .any(|l| l == crate::subtitle::SUBTITLE),
                "{size:?}"
            );
            // Painted inside the band's window rows (1024x768: 2 px a texel).
            if size == (1024, 768) {
                let c = hud.canvas();
                let lit = |y: u32| {
                    (200..500).any(|x| {
                        let o = ((y * c.width + x) * 4) as usize;
                        c.pixels[o + 2] > 195
                    })
                };
                assert!((276..298).any(lit), "subtitle drawn in the band");
                assert!(!(300..330).any(lit), "nothing below it");
            }
        }
        // The key art: the same band, five times wider, low in the image.
        let mut key = vec![0u8; (KEY_WIDTH * KEY_HEIGHT * 4) as usize];
        for y in 0..60 {
            for x in 0..1000 {
                let to = (((500 + y) * KEY_WIDTH + x) * 4) as usize;
                let from = ((y * 200 + x / 5) * 4) as usize;
                key[to..to + 4].copy_from_slice(&band[from..from + 4]);
            }
        }
        let art = TitleArt::new(key, vec![0; (LOGO_SIZE * LOGO_SIZE * 4) as usize]).unwrap();
        assert!(art.has_subtitle());
        assert!(
            art.key.chunks(4).all(|p| p[3] != 136 || p[0] != 255),
            "lettering gone"
        );
    }
    /// re868: the shift that centres a design span, with the owned logo's
    /// numbers (x 80..744 of 1024).
    #[test]
    fn centre_shift_centres_a_span_in_the_design_space() {
        assert_eq!(centre_shift(80., 744., 1024), 100);
        assert_eq!(centre_shift(412., 612., 1024), 0);
        assert_eq!(centre_shift(600., 700., 1024), -138);
        assert_eq!(centre_shift(f32::NAN, 1., 1024), 0);
        assert_eq!(centre_shift(-1e9, -1e9, 1024), i16::MAX);
    }
    /// re868: the owned logo is moved so its visible texels sit in the
    /// middle of the design space, the menu column with it; on screen the
    /// logo and its subtitle are then centred at 16:9, 21:9 and 4:3 sizes,
    /// the subtitle under the logo, and the menu's hits follow.
    #[test]
    fn the_owned_logo_and_subtitle_are_centred_at_every_window_size() {
        let Some(font) = font() else {
            return;
        };
        let band = crate::subtitle::tests::image();
        let mut art = lobby();
        art.images.push(crate::layout::Image {
            width: 200,
            height: 60,
            rgba: band,
        });
        // Left of centre, as the client's: drawn at x 100..500.
        art.sheets.get_mut("win").unwrap()[0].push(crate::layout::Quad {
            verts: [(100, 200), (500, 200), (100, 320), (500, 320)],
            src: (200, 60, 0, 0),
            colors: [[0x80; 4]; 4],
            blend: crate::layout::Blend::Alpha,
            image: 1,
        });
        let (c0, c1) = visible_columns(&art.images[1], (200, 60, 0, 0)).unwrap();
        let want = centre_shift(100. + c0 as f32 * 2., 100. + c1 as f32 * 2., 1024);
        assert!(want > 150, "{want}");
        let mut hud = TitleHud::new(font).unwrap();
        hud.set_layout_art(Some(Arc::new(art)));
        assert_eq!(hud.logo_shift(), Some(want));
        let layout = hud.layout.clone().unwrap();
        let logo = &layout.sheets["win"][0][2];
        assert_eq!(logo.verts[0].0, 100 + want);
        assert_eq!(layout.menu("loby2win").unwrap().elements[0].x, 400 + want);
        let title = model(Screen::Title {
            items: vec![MenuItem {
                label: "Back".into(),
                enabled: true,
            }],
            cursor: 0,
            config: false,
        });
        for size in [
            (1280, 720),
            (1920, 1080),
            (2560, 1080),
            (1024, 768),
            (1600, 1200),
        ] {
            hud.update(&title, size, 1.).unwrap();
            let t = Transform::fit((1024, 768), size);
            let half = size.0 as f32 / 2.;
            // The logo's visible span on screen.
            let lo = t.point(f32::from(logo.verts[0].0) + c0 as f32 * 2., 0.).0;
            let hi = t.point(f32::from(logo.verts[0].0) + c1 as f32 * 2., 0.).0;
            assert!(((lo + hi) / 2. - half).abs() <= 1., "{size:?}: {lo}..{hi}");
            // The painted subtitle (pale-blue rules and lettering) in the
            // logo's rows: centred too.
            let c = hud.canvas();
            let (top, bottom) = (t.point(0., 200.).1 as u32, t.point(0., 320.).1 as u32);
            let mut span: Option<(u32, u32)> = None;
            for y in top..bottom.min(c.height) {
                for x in 0..c.width {
                    let o = ((y * c.width + x) * 4) as usize;
                    if c.pixels[o + 2] > 195 {
                        span = Some(span.map_or((x, x), |(a, b)| (a.min(x), b.max(x))));
                    }
                }
            }
            let (a, b) = span.unwrap_or_else(|| panic!("{size:?}: no subtitle"));
            let centre = (a + b + 1) as f32 / 2.;
            assert!(
                (centre - half).abs() <= 2. * t.sx + 1.,
                "{size:?}: subtitle {a}..{b}"
            );
            // The menu moved with the logo: its first button's hit.
            let menu = layout.menu("loby2win").unwrap();
            let (x, y, w, h) = menu.rect(1);
            let (px, py) = t.point(x as f32 + w as f32 / 2., y as f32 + h as f32 / 2.);
            assert_eq!(hud.hit((px, py)), Some(TitleHit::Item(0)), "{size:?}");
        }
    }
    #[test]
    fn scenery_leaves_the_lobby_backdrop_out_and_keeps_menus_and_hits() {
        let Some(font) = font() else {
            return;
        };
        let mut hud = TitleHud::new(font).unwrap();
        hud.set_layout_art(Some(Arc::new(lobby())));
        let items = ["Select Character", "Create Character", "Delete", "Back"]
            .map(|label| MenuItem {
                label: label.into(),
                enabled: true,
            })
            .to_vec();
        let title = model(Screen::Title {
            items,
            cursor: 1,
            config: true,
        });
        // 1024x768: the design space maps 1:1.
        let size = (1024, 768);
        let opaque = hud.update(&title, size, 1.).unwrap().clone();
        assert!(!hud.scenery_shown());
        assert!(opaque.pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
        let hits_before: Vec<_> = (0..768).filter_map(|y| hud.hit((420., y as f32))).collect();
        hud.set_scenery(true);
        let canvas = hud.update(&title, size, 1.).unwrap().clone();
        assert!(hud.scenery_shown());
        let px = |c: &Canvas, x: u32, y: u32| {
            let o = ((y * c.width + x) * 4) as usize;
            <[u8; 4]>::try_from(&c.pixels[o..o + 4]).unwrap()
        };
        // The backdrop is gone: a corner is transparent.
        assert_eq!(px(&canvas, 10, 700)[3], 0);
        // The logo quad and a button still paint, opaque, as before.
        assert_eq!(px(&canvas, 150, 75), px(&opaque, 150, 75));
        assert_eq!(px(&canvas, 150, 75)[3], 255);
        assert_eq!(px(&canvas, 420, 405)[3], 255);
        let hits: Vec<_> = (0..768).filter_map(|y| hud.hit((420., y as f32))).collect();
        assert_eq!(hits, hits_before, "same buttons, same hits");
        // Roster and other screens keep their own opaque backdrop.
        hud.update(&model(Screen::Busy("Loading".into())), size, 1.)
            .unwrap();
        assert!(!hud.scenery_shown());
        // Settings over the lobby: also see-through around the window.
        let settings = model(Screen::Settings(Box::new(Modal::Settings {
            tabs: vec!["Graphics".into()],
            page: 0,
            selected: 0,
            rows: vec![],
            more_above: false,
            more_below: false,
            note: String::new(),
            status: "Esc back".into(),
        })));
        let canvas = hud.update(&settings, size, 1.).unwrap().clone();
        assert!(hud.scenery_shown());
        assert_eq!(px(&canvas, 2, 2)[3], 0);
        // Switching off repaints the full backdrop.
        hud.set_scenery(false);
        let canvas = hud.update(&title, size, 1.).unwrap().clone();
        assert!(!hud.scenery_shown());
        assert_eq!(canvas.pixels, opaque.pixels);
    }
    #[test]
    fn config_entry_and_settings_window_paint_with_hits() {
        let Some(font) = font() else {
            return;
        };
        let mut hud = TitleHud::new(font).unwrap();
        let items = ["Continue", "New Character", "Delete Character", "Quit"]
            .map(|label| MenuItem {
                label: label.into(),
                enabled: true,
            })
            .to_vec();
        let title = model(Screen::Title {
            items,
            cursor: 4,
            config: true,
        });
        hud.update(&title, (1280, 720), 1.).unwrap();
        let hits: Vec<_> = (0..720).filter_map(|y| hud.hit((640., y as f32))).collect();
        assert!(hits.contains(&TitleHit::Item(4)), "Config has a row");
        assert!(hud.visible_lines().iter().any(|l| l == "Config"));
        let settings = model(Screen::Settings(Box::new(Modal::Settings {
            tabs: vec!["Graphics".into(), "Audio".into()],
            page: 0,
            selected: 0,
            rows: vec![crate::game::SettingsRow {
                id: 0,
                label: "VSync".into(),
                value: "On".into(),
                enabled: true,
                adjustable: true,
            }],
            more_above: false,
            more_below: false,
            note: "Applies now to the window.".into(),
            status: "Esc back".into(),
        })));
        for screen in [(640, 480), (1280, 720)] {
            let canvas = hud.update(&settings, screen, 1.).unwrap();
            assert!(canvas.pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
            for hit in [
                Hit::SettingsTab(1),
                Hit::SettingsRow(0),
                Hit::SettingsAdjust(0, true),
                Hit::SettingsClose,
            ] {
                assert!(
                    hud.hits.iter().any(|(_, h)| *h == TitleHit::Game(hit)),
                    "{hit:?} at {screen:?}"
                );
            }
            assert!(hud.visible_lines().iter().any(|l| l == "VSync"));
        }
        // A title-model change alone (the message) keeps the window painted.
        let mut again = settings.clone();
        again.message = Some("Saved.".into());
        hud.update(&again, (1280, 720), 1.).unwrap();
        assert!(hud.visible_lines().iter().any(|l| l == "VSync"));
        assert!(hud
            .hits
            .iter()
            .any(|(_, h)| *h == TitleHit::Game(Hit::SettingsClose)));
    }
    #[test]
    fn title_nav_runs_config_before_back() {
        // re854: cursor 4 (Config) between Delete (2) and Back (3).
        assert_eq!(title_nav_order(4, true), [0, 1, 2, 4, 3]);
        assert_eq!(title_nav_order(4, false), [0, 1, 2, 3]);
        let mut at = 0;
        let mut seen = vec![at];
        for _ in 0..5 {
            at = title_nav_step(at, 4, true, true);
            seen.push(at);
        }
        assert_eq!(seen, [0, 1, 2, 4, 3, 0]);
        assert_eq!(title_nav_step(0, 4, true, false), 3);
        assert_eq!(title_nav_step(3, 4, true, false), 4);
        // Owned element per cursor matches the loby2win tab order 1-2-3-5-4.
        let element = |c: usize| if c == 4 { LOBBY_CONFIG } else { LOBBY_ITEMS[c] };
        let owned: Vec<_> = title_nav_order(4, true).into_iter().map(element).collect();
        assert_eq!(owned, [1, 2, 3, 5, 4]);
    }
}
