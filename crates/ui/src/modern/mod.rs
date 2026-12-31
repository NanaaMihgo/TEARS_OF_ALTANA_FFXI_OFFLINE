//! re820: the Modern interface, an engine-authored presentation layer that
//! replaces the Classic field HUD when the player chooses it
//! (Settings > Interface > Interface style, or Ctrl+Insert in the field).
//!
//! It is drawn from exactly the same read-only models as Classic
//! ([`crate::game::Model`] and [`crate::field::FieldState`]) plus a small
//! [`ModernState`] of presentation-only extras the viewer supplies (the
//! world clock's day and time, the zone weather, the area name, the minimap
//! raster and the hotbar slots). It holds no game logic: every command still
//! travels through the Classic key and modal paths.
//!
//! Layout (1280x720 design units, scaled by the window and the HUD scale
//! setting): the player's status icons in a row at the top left (under
//! an inventory or action-list window, which opens over it), the command
//! menu top-right beside a round minimap with the clock above it, a
//! ten-slot hotbar bottom-centre over large HP/MP/TP gauges, the job line and
//! the EXP bar, the battle log bottom-left and the party list and quick
//! buttons bottom-right. Panels, gauges, frames and glyph icons are drawn
//! procedurally ([`draw`]); item icons and names come from the owned item
//! records the Classic windows already use.
//!
//! re826: the everyday windows have Modern versions too (`panels`):
//! equipment, status, shops and the Auction House, storage, the pause,
//! Config and Settings windows, the journal, the party window, the Home
//! Point / Survival Guide / Waypoint / Moogle / merit menus, passages,
//! travel and the event message box. Each reads the same modal the Classic
//! window reads and answers the pointer with the same [`Hit`]s, so every
//! command still travels through the existing handlers. re834 adds the
//! career sub-pages (`career`: job and party abilities, weapon skills,
//! skillchains, Maat's trials, the Skills pages), the equipment details,
//! the stats card and the item quantity step (`gear`). re896: area loading
//! has its Modern screen too (`loading`, shared with the title's entry into
//! the world); see `docs/RE_COMPLETION_PROGRAM.md` (re820, re826, re834,
//! re896).
mod career;
mod countdown;
pub mod draw;
mod gear;
pub mod loading;
mod macros;
mod panels;
mod pet;
// re878: the fishing window.
mod fishing;
mod tracker;
mod windows;
pub use gear::{equipment_card_item, stat_text};
pub use panels::stated_values;
pub use windows::unnamed_menu_entries;
pub use windows::{initials as initials_of, list_hue};

use crate::field::{FieldState, ItemScreen};
use crate::font::{Face, Style};
use crate::game::{Hit, Modal, Model};
use crate::hud::Canvas;
use draw::*;
use std::sync::Arc;

/// The Vana'diel day line and weather shown above the minimap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clock {
    pub weekday: String,
    /// "HH:MM".
    pub time: String,
    /// The weekday's index (0 Firesday .. 7 Darksday): the day's colour.
    pub day: u8,
    /// Moon percent 0..=100 and whether it is waxing.
    pub moon: u8,
    pub waxing: bool,
    pub weather: Option<String>,
}

/// What a hotbar slot shows as its face.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlotIcon {
    Empty,
    /// An engine item id (its owned icon when the item records are loaded).
    Item(u32),
    /// An engine-authored glyph: short text on a coloured disc.
    Glyph {
        text: String,
        hue: [u8; 3],
    },
}

/// One hotbar slot as drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotbarSlot {
    pub label: String,
    pub icon: SlotIcon,
    /// A stack count (items).
    pub count: Option<u16>,
    /// Remaining and total recast in ticks (shaded clockwise).
    pub recast: Option<(u32, u32)>,
    /// Drawn dimmed: the engine would refuse it now.
    pub blocked: bool,
}

/// re826: a pointer target of the Modern layer that is not a modal [`Hit`]
/// (the field's hotbar, quick buttons and command menus have no modal; the
/// viewer replays the matching key or selection).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// A hotbar slot (0..10): the slot's digit; 10..20 the Ctrl row's,
    /// 20..30 the Alt row's.
    Hotbar(usize),
    /// The hotbar set switch: the next (true) or previous set.
    HotbarSet(bool),
    /// The hotbar's padlock: lock or unlock its slots.
    HotbarLock,
    /// A quick button (0 Menu, 1 Items, 2 Map, 3 Log, 4 Save, 5 Help).
    Quick(usize),
    /// A command menu row: the owned record's element.
    Menu(crate::field::MenuKind, usize),
    /// The command menu's page arrows (true = next).
    MenuPage(bool),
    /// An action-list row by id: select it, or use it when selected.
    ListRow(u16),
    /// A Trust companion's role preset: the next (true) or previous one.
    ListAdjust(u16, bool),
    /// The open list's or menu's Back.
    Back,
    /// A macro palette cell: the shown set's slot (0..20, the Ctrl row
    /// then the Alt row).
    Macro(u8),
}
impl HotbarSlot {
    pub fn empty() -> Self {
        Self {
            label: String::new(),
            icon: SlotIcon::Empty,
            count: None,
            recast: None,
            blocked: false,
        }
    }
}

/// A point on the minimap, -1..1 from its centre (north up).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapMark {
    pub x: f32,
    pub y: f32,
    pub color: [u8; 3],
    /// The current objective (drawn as a gold diamond).
    pub target: bool,
    /// re896: an area exit (a purple square; pinned to the rim when off
    /// the map, as the Classic map pins its exits).
    pub exit: bool,
}

/// The minimap: a north-up top-down raster centred on the player.
#[derive(Clone, Debug, PartialEq)]
pub struct Minimap {
    pub size: u32,
    pub rgba: Arc<Vec<u8>>,
    /// The player's facing, radians clockwise from north.
    pub heading: f32,
    pub marks: Vec<MapMark>,
    /// re896: where the player is, -1..1 like the marks (`None`: the
    /// centre; the whole-area view is centred on the area instead).
    pub player: Option<(f32, f32)>,
    /// re896: the range shown ("96 m", "Area 840 m"), drawn on the ring.
    pub range: String,
    /// The bearing drawn at the top, radians clockwise from north (0:
    /// north up). The marks, `player` and `heading` are already in this
    /// turned frame ([`turned`]); the raster and the north marker are
    /// turned where they are drawn.
    pub rotation: f32,
    /// The camera's view as a pale cone from the player's arrow, in the
    /// map's (turned) frame, radians clockwise from the top: drawn when
    /// the map turns with the camera, so the cone points up and the arrow
    /// shows where the character faces inside it.
    pub cone: Option<f32>,
    /// The area's lettered squares, as the large map draws them.
    pub grid: Option<MapGrid>,
}

/// The lines between an area's map squares on a round map (its -1..1 from
/// the centre, north up): evenly spaced from their middle crossing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapGrid {
    pub middle: (f32, f32),
    pub step: f32,
    /// Squares across and down.
    pub squares: u32,
}
impl MapGrid {
    /// The ends of the lines inside a circle of radius 1, in a map turned
    /// by `rotation`.
    pub fn lines(&self, rotation: f32) -> Vec<[(f32, f32); 2]> {
        let mut lines = Vec::new();
        let half = self.squares as f32 / 2.;
        let (mx, my) = self.middle;
        // A step too fine to see (or no step) draws nothing.
        if !(mx.is_finite() && my.is_finite() && self.step > 0.02) {
            return lines;
        }
        let reach = half * self.step;
        for i in 0..=self.squares {
            let along = (i as f32 - half) * self.step;
            for (at, middle, upright) in [(mx + along, my, true), (my + along, mx, false)] {
                let chord = (1. - at * at).max(0.).sqrt();
                let (from, to) = ((middle - reach).max(-chord), (middle + reach).min(chord));
                if at.abs() >= 1. || from >= to {
                    continue;
                }
                let point = |v: f32| turned(rotation, if upright { (at, v) } else { (v, at) });
                lines.push([point(from), point(to)]);
            }
        }
        lines
    }
}

/// Half the width of the camera's view cone on the round maps, radians.
pub const VIEW_HALF: f32 = 0.6;

/// A map point (-1..1, north up) in a map turned so that the bearing
/// `rotation` (radians clockwise from north) is at the top.
pub fn turned(rotation: f32, (x, y): (f32, f32)) -> (f32, f32) {
    let (sin, cos) = rotation.sin_cos();
    (x * cos + y * sin, y * cos - x * sin)
}

/// The inverse of [`turned`]: where a point drawn on the turned map lies on
/// the north-up raster.
pub fn unturned(rotation: f32, (x, y): (f32, f32)) -> (f32, f32) {
    turned(-rotation, (x, y))
}

/// The line being typed in the Modern chat box, and why the game refused it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatBox {
    pub draft: String,
    /// The bytes of the draft after the caret.
    pub after: usize,
    pub error: Option<String>,
}

/// The presentation-only extras the Modern interface shows.
#[derive(Clone, Debug, PartialEq)]
pub struct ModernState {
    /// The HUD scale setting (1 = 100 %).
    pub scale: f32,
    pub clock: Option<Clock>,
    pub area: String,
    pub minimap: Option<Minimap>,
    /// Ten slots, keys 1..9 and 0.
    /// The bar's ten slots, then (when shown) the Ctrl row's ten and the
    /// Alt row's ten.
    pub hotbar: Vec<HotbarSlot>,
    /// A line over the hotbar (how to assign, or what just changed).
    pub hotbar_hint: Option<String>,
    /// re826: the hotbar set shown (0-based) and how many there are.
    pub hotbar_set: usize,
    pub hotbar_sets: usize,
    /// The slots are locked (the padlock beside the bar).
    pub hotbar_locked: bool,
    /// re826: the open action list's live recasts: row id, remaining and
    /// total ticks.
    pub list_recasts: Vec<(u16, u32, u32)>,
    /// re826: the status window's summary lines (attributes, combat values,
    /// merits, job points), as the engine's own pages word them.
    pub status_lines: Vec<String>,
    /// re834: the window target under the pointer (the viewer resolves it
    /// from the last frame's hits), for the equipment stats card.
    pub hover: Option<Hit>,
    /// re843: where the player moved (and scaled) the HUD's elements.
    pub layout: crate::placement::Layout,
    /// re843: the layout editor's outlines and help (edit mode).
    pub edit: Option<crate::placement::EditOverlay>,
    /// re844: the log settings for the Modern log: its most rows (the
    /// Log lines setting, at most 7) and the rows open now (the hold);
    /// `None` is all 7 open (as before re844).
    pub log_rows: Option<(usize, usize)>,
    /// The chat box at the foot of the log, while a line is typed.
    pub chat: Option<ChatBox>,
    /// The macro palette while Alt or Ctrl+Shift is held (or a sample
    /// while the layout editor places it).
    pub macros: Option<crate::field::MacroPalette>,
    /// The battlefield countdown while a time limit runs (or a sample
    /// while the layout editor places it).
    pub countdown: Option<crate::countdown::Countdown>,
}

type Key = (
    Model,
    FieldState,
    ModernState,
    (u32, u32),
    u32,
    usize,
    Option<crate::pet::PetGauge>,
    Option<crate::enemy::EnemyGauge>,
    Option<crate::tracker::Tracker>,
);

/// What every field element reads except the inputs that change while the
/// player walks, waits or fights (the round map, the clock, the hotbar's
/// recasts and the cast bar, the statuses' timers, the gauges and the
/// party, the target): the model without its gauges and target, the field
/// without its cast, statuses and party, the state without its map,
/// clock, hotbar and pointer, the screen, the scale, the dialogue page,
/// the font and text mode and the owned art.
type Base = (
    Model,
    FieldState,
    ModernState,
    (u32, u32),
    u32,
    usize,
    (u64, crate::font::TextMode),
    [usize; 2],
);

/// The player's HP, MP, TP and experience.
type Gauges = ((u16, u16), (u16, u16), u16, Option<(u32, u32)>);

/// The fast-changing inputs a field element reads besides the [`Base`].
#[derive(Clone, Debug, PartialEq)]
enum Reads {
    /// Nothing more.
    Base,
    /// The round map and the clock over it.
    Map(Option<Minimap>, Option<Clock>),
    /// The hotbar, the line over it and the cast bar.
    Bar(Vec<HotbarSlot>, Option<String>, Option<(String, u16)>),
    /// The player's statuses.
    Buffs(Vec<crate::field::Status>),
    /// The player's gauges and experience and the party.
    Vitals(Box<(Gauges, Vec<crate::field::Member>)>),
    /// The target.
    Target(Option<crate::game::Target>),
    /// The pet gauge.
    Pet(Option<crate::pet::PetGauge>),
    /// The enemy gauge.
    Enemy(Option<crate::enemy::EnemyGauge>),
    /// The quest tracker.
    Tracker(Option<crate::tracker::Tracker>),
}

/// The round map's ground as kept: its raster, size, turn, view cone and
/// player (the floats as bits).
type MapGround = (Arc<Vec<u8>>, u32, u32, Option<u32>, Option<(u32, u32)>);

/// What a kept sprite (a part of an element drawn often, kept as drawn
/// until what it shows changes) shows, and where: its pen x and y and the
/// scale, as bits.
#[derive(Clone, Debug, PartialEq)]
enum SpriteKey {
    /// The round map's ground: the raster, its size, turn, view cone and
    /// player (or none without a map).
    Ground(Option<MapGround>, [u32; 3]),
    /// A hotbar slot (its recast as [`windows::recast_shown`]).
    Slot(usize, HotbarSlot, [u32; 3]),
}
impl SpriteKey {
    /// Which sprite: one ground, one per slot.
    fn id(&self) -> (u8, usize) {
        match self {
            Self::Ground(..) => (0, 0),
            Self::Slot(i, ..) => (1, *i),
        }
    }
}

/// A sprite as drawn: what for (and in which fonts and art), its pixels
/// (top left at `at`) and the text lines it showed.
struct Sprite {
    key: SpriteKey,
    drawn_in: ((u64, crate::font::TextMode), usize),
    at: (i32, i32),
    layer: Canvas,
    visible: Vec<String>,
}

/// A field element as last drawn: what it read, its pixels (`layer`, its
/// top left at `at` on the screen) and what it recorded.
struct Retained {
    base: u64,
    reads: Reads,
    at: (i32, i32),
    layer: Canvas,
    bounds: Vec<R>,
    hits: Vec<(R, Hit)>,
    picks: Vec<(R, Pick)>,
    visible: Vec<String>,
    notes: Vec<crate::placement::LayoutRect>,
}

/// The Modern painter. [`crate::hud::SceneHud`] dispatches to it when a
/// [`ModernState`] is set and [`ModernHud::handles`] the frame.
pub struct ModernHud {
    fonts: Fonts,
    state: Option<ModernState>,
    canvas: Canvas,
    key: Option<Key>,
    /// re868: [`crate::font::generation`] at the last repaint.
    font_generation: u64,
    bounds: Vec<R>,
    hits: Vec<(R, Hit)>,
    picks: Vec<(R, Pick)>,
    visible: Vec<String>,
    /// The dialogue shown, its page and page count.
    dialogue: Option<(u32, String, String)>,
    page: usize,
    pages: usize,
    shown_modal: Option<Modal>,
    /// re843: where each HUD element was drawn this frame.
    layout_rects: Vec<crate::placement::LayoutRect>,
    /// The last [`Base`] and its generation (bumped when it changes).
    base: Option<Base>,
    base_generation: u64,
    /// This frame's fast-changing inputs of the map, the hotbar, the
    /// statuses, the gauges and party, and the target.
    reads: [Reads; 5],
    /// Each field element as last drawn: a repaint draws again only the
    /// elements whose inputs changed and replays the rest.
    retained: std::collections::BTreeMap<crate::placement::Element, Retained>,
    /// Whether elements are retained (tests compare with drawing all).
    retain: bool,
    /// Blank layers of the screen's size to draw elements on.
    layers: Vec<Canvas>,
    /// Where the last repaint drew on the frame, a box per element and
    /// one for what lies between (cleared for the next).
    inks: Vec<Ink>,
    /// How many layers are being drawn on ([`Painter::layer_in`]).
    depth: usize,
    /// The kept sprites ([`Painter::sprite`]).
    sprites: Vec<Sprite>,
    /// The pet gauge (`crate::pet`; `None`: no pet out).
    pet: Option<crate::pet::PetGauge>,
    /// The enemy gauge (`crate::enemy`; `None`: no fight).
    enemy: Option<crate::enemy::EnemyGauge>,
    /// The quest tracker (`crate::tracker`; `None`: nothing followed).
    tracker: Option<crate::tracker::Tracker>,
}

impl ModernHud {
    /// `regular` and optional `italic` are caller-supplied font files.
    pub fn new(regular: Vec<u8>, italic: Option<Vec<u8>>) -> Result<Self, String> {
        // re840: an owned font cache gives the Text face and, for italic,
        // the client's italic name face.
        let regular = Face::from_bytes(regular).map_err(|e| format!("Modern UI font: {e}"))?;
        let italic = match italic {
            Some(bytes) => {
                Face::from_bytes(bytes).map_err(|e| format!("Modern UI italic font: {e}"))?
            }
            None => regular.styled(Style::Name),
        };
        Ok(Self {
            fonts: Fonts::new(regular, italic),
            state: None,
            canvas: Canvas {
                width: 0,
                height: 0,
                pixels: Vec::new(),
            },
            key: None,
            font_generation: crate::font::generation(),
            bounds: Vec::new(),
            hits: Vec::new(),
            picks: Vec::new(),
            visible: Vec::new(),
            dialogue: None,
            page: 0,
            pages: 1,
            shown_modal: None,
            layout_rects: Vec::new(),
            base: None,
            base_generation: 0,
            reads: [
                Reads::Base,
                Reads::Base,
                Reads::Base,
                Reads::Base,
                Reads::Base,
            ],
            retained: Default::default(),
            retain: true,
            layers: Vec::new(),
            inks: Vec::new(),
            depth: 0,
            sprites: Vec::new(),
            pet: None,
            enemy: None,
            tracker: None,
        })
    }
    /// re843: where each HUD element was drawn (screen pixels).
    pub fn layout_rects(&self) -> &[crate::placement::LayoutRect] {
        &self.layout_rects
    }
    /// `None` returns to Classic.
    pub fn set_state(&mut self, state: Option<ModernState>) {
        self.state = state;
    }
    /// The enemy gauge to draw (`None`: no fight).
    pub fn set_enemy(&mut self, enemy: Option<crate::enemy::EnemyGauge>) {
        self.enemy = enemy;
    }
    /// The pet gauge to draw (`None`: no pet out).
    pub fn set_pet(&mut self, pet: Option<crate::pet::PetGauge>) {
        self.pet = pet;
    }
    /// The quest tracker to draw (`None`: nothing is followed).
    pub fn set_tracker(&mut self, tracker: Option<crate::tracker::Tracker>) {
        self.tracker = tracker;
    }
    pub fn enabled(&self) -> bool {
        self.state.is_some()
    }
    /// Whether the Modern layer draws this frame (else Classic does).
    pub fn handles(model: &Model, field: &FieldState) -> bool {
        // re896: the loading screen covers everything, in either case.
        if matches!(model.modal, Some(Modal::AreaLoading { .. })) {
            return true;
        }
        if field.event.is_some() {
            // re826: the event message box (with its choices).
            return model.modal.is_none();
        }
        if field.actions.is_some() {
            return true;
        }
        match &model.modal {
            None | Some(Modal::Dialogue { .. }) => true,
            Some(Modal::Items { .. }) => field
                .items
                .as_ref()
                .is_none_or(|v| v.screen == ItemScreen::Items),
            // re826: the owned equipment screen's view (without the owned
            // windows Classic draws its engine panel).
            Some(Modal::Equipment { .. }) => field
                .items
                .as_ref()
                .is_some_and(|v| v.screen == ItemScreen::Equipment),
            Some(
                Modal::Career { .. }
                | Modal::Shop { .. }
                | Modal::Storage { .. }
                | Modal::Pause { .. }
                | Modal::HollaRetreat { .. }
                | Modal::Config { .. }
                | Modal::Settings { .. }
                | Modal::ReturnTitle { .. }
                | Modal::Journal { .. }
                | Modal::Party { .. }
                | Modal::Warp { .. }
                | Modal::Synthesis { .. }
                | Modal::Fishing { .. }
                | Modal::Passage { .. }
                | Modal::Travel { .. }
                // re834: the career sub-pages and the equipment details.
                | Modal::Abilities { .. }
                | Modal::PartyAbilities { .. }
                | Modal::WeaponSkills { .. }
                | Modal::Skillchains { .. }
                | Modal::MaatTrials { .. }
                | Modal::Skills { .. }
                | Modal::EquipmentHelp { .. },
            ) => true,
            Some(_) => false,
        }
    }
    pub fn canvas(&self) -> &Canvas {
        &self.canvas
    }
    pub fn covers(&self, p: (f32, f32)) -> bool {
        self.bounds.iter().any(|r| r.contains(p))
    }
    pub fn modal_hit(&self, p: (f32, f32)) -> Option<(Modal, Hit)> {
        let hit = self.hits.iter().find(|(r, _)| r.contains(p))?.1;
        Some((self.shown_modal.clone()?, hit))
    }
    /// re826: the field target under the pointer (checked after the modal
    /// hits).
    pub fn pick(&self, p: (f32, f32)) -> Option<Pick> {
        self.picks
            .iter()
            .rev()
            .find(|(r, _)| r.contains(p))
            .map(|x| x.1)
    }
    pub fn pick_center(&self, pick: Pick) -> Option<(f32, f32)> {
        let r = self.picks.iter().find(|(_, k)| *k == pick)?.0;
        Some((r.x + r.w / 2., r.y + r.h / 2.))
    }
    pub fn hit_center(&self, hit: Hit) -> Option<(f32, f32)> {
        let r = self.hits.iter().find(|(_, h)| *h == hit)?.0;
        Some((r.x + r.w / 2., r.y + r.h / 2.))
    }
    pub fn visible_lines(&self) -> &[String] {
        &self.visible
    }
    pub fn page(&mut self, forward: bool) {
        if self.dialogue.is_none() {
            return;
        }
        let next = if forward {
            (self.page + 1).min(self.pages.saturating_sub(1))
        } else {
            self.page.saturating_sub(1)
        };
        if next != self.page {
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
    pub fn dialogue_more(&self, modal: &Modal) -> bool {
        matches!(modal, Modal::Dialogue { .. })
            && self.shown_modal.as_ref() == Some(modal)
            && self.page + 1 < self.pages
    }
    /// The bottom band other overlays must keep clear.
    pub fn bottom_band(&self) -> u32 {
        self.canvas.height / 4
    }

    /// Paint the frame; `None` when nothing changed since the last call.
    pub fn update(
        &mut self,
        model: &Model,
        field: &FieldState,
        art: Art<'_>,
        screen: (u32, u32),
    ) -> Option<&Canvas> {
        let mut state = self.state.clone()?;
        if screen.0 == 0 || screen.1 == 0 {
            self.key = None;
            return None;
        }
        // The round map's marks and arrows in steps of about a pixel, so
        // the frame is drawn again only when one visibly moves.
        if let Some(map) = &mut state.minimap {
            steady(map);
        }
        // The recasts as drawn (whole seconds and pie steps) for the keys.
        let keyed = ModernState {
            hotbar: state
                .hotbar
                .iter()
                .map(|slot| HotbarSlot {
                    recast: slot.recast.map(|(l, t)| windows::recast_shown(l, t)),
                    ..slot.clone()
                })
                .collect(),
            list_recasts: state
                .list_recasts
                .iter()
                .map(|&(id, l, t)| {
                    let (secs, steps) = windows::recast_shown(l, t);
                    (id, secs, steps)
                })
                .collect(),
            ..state.clone()
        };
        let s = ((screen.0 as f32 / 1280.).min(screen.1 as f32 / 720.)
            * if state.scale.is_finite() {
                state.scale.clamp(0.5, 2.)
            } else {
                1.
            })
        .max(0.4);
        let key = (
            model.clone(),
            field.clone(),
            keyed.clone(),
            screen,
            s.to_bits(),
            self.page,
            self.pet.clone(),
            self.enemy.clone(),
            self.tracker.clone(),
        );
        if self.key.as_ref() == Some(&key) && self.font_generation == crate::font::generation() {
            return None;
        }
        let vitals = (model.hp, model.mp, model.tp, model.exp);
        let base = (
            Model {
                hp: Default::default(),
                mp: Default::default(),
                tp: Default::default(),
                exp: None,
                target: None,
                ..model.clone()
            },
            FieldState {
                cast: None,
                statuses: Vec::new(),
                party: Vec::new(),
                ..field.clone()
            },
            ModernState {
                minimap: None,
                clock: None,
                hotbar: Vec::new(),
                hotbar_hint: None,
                hover: None,
                ..keyed.clone()
            },
            screen,
            s.to_bits(),
            self.page,
            (crate::font::generation(), crate::font::text_mode()),
            [
                art.items.map_or(0, |a| std::ptr::from_ref(a) as usize),
                art.field.map_or(0, |a| std::ptr::from_ref(a) as usize),
            ],
        );
        if self.base.as_ref() != Some(&base) {
            self.base = Some(base);
            self.base_generation += 1;
        }
        self.reads = [
            Reads::Map(state.minimap.clone(), state.clock.clone()),
            Reads::Bar(keyed.hotbar, state.hotbar_hint.clone(), field.cast.clone()),
            Reads::Buffs(field.statuses.clone()),
            Reads::Vitals(Box::new((vitals, field.party.clone()))),
            Reads::Target(model.target.clone()),
        ];
        // The last frame's pixels cleared where it drew (a new canvas
        // when the screen changed).
        if (self.canvas.width, self.canvas.height) == screen {
            for ink in self.inks.drain(..) {
                clear_ink(&mut self.canvas, ink);
            }
        } else {
            self.inks.clear();
            self.canvas = Canvas {
                width: screen.0,
                height: screen.1,
                pixels: vec![0; screen.0 as usize * screen.1 as usize * 4],
            };
            self.layers.clear();
        }
        let outer = swap_ink(NO_INK);
        self.bounds.clear();
        self.hits.clear();
        self.picks.clear();
        self.visible.clear();
        self.layout_rects.clear();
        self.shown_modal = model.modal.clone();
        let mut p = Painter {
            hud: self,
            s,
            w: screen.0 as f32 / s,
            h: screen.1 as f32 / s,
            art,
            hover: state.hover,
        };
        p.paint(model, field, &state);
        let last = swap_ink(outer);
        self.inks.push(last);
        self.fonts
            .cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .end_repaint();
        self.key = Some(key);
        self.font_generation = crate::font::generation();
        Some(&self.canvas)
    }
}

/// The round map's marks and player in 128ths of its radius (about a pixel
/// at the usual sizes) and its arrow and view cone in 512ths of a turn.
fn steady(map: &mut Minimap) {
    let place = |v: f32| (v * 128.).round() / 128.;
    let turn = |a: f32| {
        let step = std::f32::consts::TAU / 512.;
        (a / step).round() * step
    };
    for m in &mut map.marks {
        (m.x, m.y) = (place(m.x), place(m.y));
    }
    map.player = map.player.map(|(x, y)| (place(x), place(y)));
    map.heading = turn(map.heading);
    map.cone = map.cone.map(turn);
}

/// A retained element's pixels laid over `canvas` (source-over).
fn lay(canvas: &mut Canvas, kept: &Retained) {
    let (w, h) = (kept.layer.width as i32, kept.layer.height as i32);
    crate::placement::composite(canvas, &kept.layer, (0, 0, w, h), kept.at);
}

/// The owned records the Modern windows read (shared with Classic).
#[derive(Clone, Copy, Default)]
pub struct Art<'a> {
    pub items: Option<&'a crate::items::ItemArt>,
    pub field: Option<&'a crate::field::FieldArt>,
}

/// One frame's painting context: `s` px per design unit, `w`x`h` units.
pub(crate) struct Painter<'a> {
    pub hud: &'a mut ModernHud,
    pub s: f32,
    pub w: f32,
    pub h: f32,
    pub art: Art<'a>,
    /// re834: the window target under the pointer.
    pub hover: Option<Hit>,
}

/// re896: the Modern loading screen's text through the Modern fonts.
impl loading::Ink for Painter<'_> {
    fn canvas(&mut self) -> &mut Canvas {
        &mut self.hud.canvas
    }
    fn text(&mut self, text: &str, x: f32, baseline: f32, size: f32, rgb: [u8; 3]) {
        if text.is_empty() {
            return;
        }
        // The shadow pass (black) is not a visible line.
        if rgb != [0, 0, 0] {
            self.hud.visible.push(text.to_string());
        }
        self.hud
            .fonts
            .draw(&mut self.hud.canvas, text, x, baseline, size, rgb, false);
    }
    fn width(&self, text: &str, size: f32) -> f32 {
        self.hud.fonts.width(text, size, false)
    }
}

impl Painter<'_> {
    /// re896: a zone change or travel load: the shared Modern loading
    /// screen over the whole window (the departing scene never shows).
    fn area_loading(&mut self, model: &Model) {
        let Some(Modal::AreaLoading {
            destination,
            message,
            failed,
            cancellable,
            progress,
        }) = &model.modal
        else {
            return;
        };
        self.hud.dialogue = None;
        self.hud.page = 0;
        self.hud.pages = 1;
        let screen = (self.hud.canvas.width, self.hud.canvas.height);
        let (button, hint) = if *failed {
            (Some("Back"), "Esc back")
        } else if *cancellable {
            (Some("Cancel"), "Esc cancel")
        } else {
            (None, "")
        };
        let view = loading::LoadingView {
            kicker: if *failed {
                "Area unavailable"
            } else {
                "Now loading"
            },
            destination,
            message,
            progress: *progress,
            failed: *failed,
            button,
            hint,
        };
        let s = self.s;
        let l = loading::paint(self, screen, s, &view);
        self.bound(R::new(0., 0., screen.0 as f32, screen.1 as f32));
        if button.is_some() {
            self.hud.hits.push((l.button, Hit::TravelClose));
        }
    }
}

/// The job abbreviation of a `pname` job id (1 = WAR).
pub fn job_abbreviation(job: u8) -> Option<&'static str> {
    crate::items::JOBS
        .get(usize::from(job).checked_sub(1)?)
        .copied()
}

/// "Red Mage  Lv 4 / Warrior Lv 2" -> ("Red Mage", Some(4), Some("Warrior Lv 2")).
pub fn split_job(job: &str) -> (String, Option<u16>, Option<String>) {
    let (main, sub) = match job.split_once(" / ") {
        Some((m, s)) => (m, Some(s.trim().to_string())),
        None => (job, None),
    };
    match main.rsplit_once("Lv") {
        Some((name, level)) => (
            name.trim().to_string(),
            level.trim().parse().ok(),
            sub.filter(|s| !s.is_empty()),
        ),
        None => (main.trim().to_string(), None, sub),
    }
}

/// The day's colour (Firesday red .. Darksday grey).
pub fn day_colour(day: u8) -> [u8; 3] {
    [
        [222, 72, 56],
        [206, 172, 92],
        [74, 136, 226],
        [92, 196, 104],
        [150, 214, 236],
        [168, 98, 214],
        [244, 242, 236],
        [96, 92, 110],
    ][usize::from(day % 8)]
}

impl Painter<'_> {
    pub fn u(&self, v: f32) -> f32 {
        v * self.s
    }
    pub fn r(&self, x: f32, y: f32, w: f32, h: f32) -> R {
        R::new(x * self.s, y * self.s, w * self.s, h * self.s)
    }
    pub fn canvas(&mut self) -> &mut Canvas {
        &mut self.hud.canvas
    }
    pub fn bound(&mut self, r: R) {
        self.hud.bounds.push(r);
    }
    /// Text at design units (baseline `y`), size in units.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, t: &str, x: f32, y: f32, size: f32, rgb: [u8; 3], italic: bool) -> f32 {
        let (x, y, size) = (self.u(x), self.u(y), self.u(size));
        if !t.is_empty() {
            self.hud.visible.push(t.to_string());
        }
        self.hud
            .fonts
            .draw(&mut self.hud.canvas, t, x, y, size, rgb, italic)
            / self.s
    }
    /// re908: a heavy HUD figure (the gauges' values) right-aligned at
    /// `right`: the outline font's bold cut ([`Style::Figure`]); the owned
    /// and traced fonts draw it as regular text.
    pub fn figure_right(&mut self, t: &str, right: f32, y: f32, size: f32, rgb: [u8; 3]) {
        let fonts = self.hud.fonts.with(
            self.hud.fonts.regular.styled(Style::Figure),
            self.hud.fonts.italic.clone(),
        );
        let (r, y, size) = (self.u(right), self.u(y), self.u(size));
        if !t.is_empty() {
            self.hud.visible.push(t.to_string());
        }
        let w = fonts.width(t, size, false);
        fonts.draw(&mut self.hud.canvas, t, r - w, y, size, rgb, false);
    }
    /// re912: the regular face as plain HUD figures ([`Style::Numeral`]):
    /// drawn as the regular text, or in the outline font's Italic with
    /// Figure style = Italic.
    fn numeral_fonts(&self) -> Fonts {
        self.hud.fonts.with(
            self.hud.fonts.regular.styled(Style::Numeral),
            self.hud.fonts.italic.clone(),
        )
    }
    /// re912: the width of a plain figure ([`Painter::numeral`]).
    pub fn numeral_width(&self, t: &str, size: f32) -> f32 {
        self.numeral_fonts().width(t, self.u(size), false) / self.s
    }
    /// re912: a plain HUD figure (experience, party and target numbers,
    /// recasts) with its left at `x`, baseline `y`; upright it is exactly
    /// [`Painter::text`] in the regular face.
    pub fn numeral(&mut self, t: &str, x: f32, y: f32, size: f32, rgb: [u8; 3]) {
        let fonts = self.numeral_fonts();
        let (x, y, size) = (self.u(x), self.u(y), self.u(size));
        if !t.is_empty() {
            self.hud.visible.push(t.to_string());
        }
        fonts.draw(&mut self.hud.canvas, t, x, y, size, rgb, false);
    }
    /// re912: [`Painter::numeral`] right-aligned at `right`.
    pub fn numeral_right(&mut self, t: &str, right: f32, y: f32, size: f32, rgb: [u8; 3]) {
        let w = self.numeral_width(t, size);
        self.numeral(t, right - w, y, size, rgb);
    }
    /// re912: [`Painter::numeral`] centred on `cx`.
    pub fn numeral_centre(&mut self, t: &str, cx: f32, y: f32, size: f32, rgb: [u8; 3]) {
        let w = self.numeral_width(t, size);
        self.numeral(t, cx - w / 2., y, size, rgb);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn text_right(
        &mut self,
        t: &str,
        right: f32,
        y: f32,
        size: f32,
        rgb: [u8; 3],
        italic: bool,
    ) {
        let w = self.width(t, size, italic);
        self.text(t, right - w, y, size, rgb, italic);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn text_centre(&mut self, t: &str, cx: f32, y: f32, size: f32, rgb: [u8; 3], italic: bool) {
        let w = self.width(t, size, italic);
        self.text(t, cx - w / 2., y, size, rgb, italic);
    }
    pub fn width(&self, t: &str, size: f32, italic: bool) -> f32 {
        self.hud.fonts.width(t, self.u(size), italic) / self.s
    }
    pub fn fit(&self, t: &str, size: f32, italic: bool, max: f32) -> String {
        self.hud.fonts.fit(t, self.u(size), italic, self.u(max))
    }
    pub fn wrap(&self, t: &str, size: f32, max: f32) -> Vec<String> {
        self.hud.fonts.wrap(t, self.u(size), self.u(max))
    }
    /// A titled window: body panel, title bar with the emblem, a rule.
    pub fn window(&mut self, x: f32, y: f32, w: f32, h: f32, title: &str) -> R {
        let r = self.r(x, y, w, h);
        let s = self.s;
        panel(self.canvas(), r, s);
        self.bound(r);
        self.emblem(x + 16., y + 16.);
        self.text(title, x + 30., y + 22., 17., TEXT, true);
        rule(self.canvas(), r.x + 8. * s, r.y + 29. * s, r.w - 16. * s, s);
        r
    }
    /// A gold rule at design units.
    pub fn rule_at(&mut self, x: f32, y: f32, w: f32) {
        let (x, y, w, s) = (self.u(x), self.u(y), self.u(w), self.s);
        rule(self.canvas(), x, y, w, s);
    }
    /// The small gold swirl emblem of a window title.
    pub fn emblem(&mut self, cx: f32, cy: f32) {
        let (cx, cy, s) = (self.u(cx), self.u(cy), self.s);
        ring(self.canvas(), cx, cy, 7. * s, 1.4 * s, GOLD);
        ring(
            self.canvas(),
            cx + 1.5 * s,
            cy - 1. * s,
            3.6 * s,
            1.2 * s,
            GOLD,
        );
        disc(self.canvas(), cx + 2. * s, cy - 1. * s, 1.2 * s, GOLD, GOLD);
    }
    /// A selected list row: the gold bar and the pointer in front of it.
    pub fn selected_row(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let r = self.r(x, y, w, h);
        let s = self.s;
        selection(self.canvas(), r, s);
        pointer(self.canvas(), r.x - 17. * s, r.y + r.h / 2., s);
    }
    pub fn hit(&mut self, x: f32, y: f32, w: f32, h: f32, hit: Hit) {
        let r = self.r(x, y, w, h);
        self.hud.hits.push((r, hit));
    }
    pub fn pick(&mut self, x: f32, y: f32, w: f32, h: f32, pick: Pick) {
        let r = self.r(x, y, w, h);
        self.hud.picks.push((r, pick));
    }

    fn paint(&mut self, model: &Model, field: &FieldState, state: &ModernState) {
        if matches!(model.modal, Some(Modal::AreaLoading { .. })) {
            self.area_loading(model);
            return;
        }
        if let Some(event) = &field.event {
            // re826: during an event only its message box shows (as Classic
            // shows only its message window); re844: where the player
            // moved it.
            let element = crate::placement::Element::ModernWindow(crate::placement::Window::Event);
            // A silent moment of an event has no box (nor has it in Classic).
            if !(event.lines.is_empty() && event.options.is_empty()) {
                self.window_element(element, state, |p| p.event_box(event));
            }
            return;
        }
        // re843: each movable element where the player's layout puts it.
        use crate::placement::Element as E;
        let editing = state.edit.is_some();
        self.element(
            E::ModernLog,
            state,
            |p| p.log_rect(field, state),
            |p| p.log(field, model, state),
        );
        self.element(
            E::ModernParty,
            state,
            |p| p.party_rect(field),
            |p| p.party(model, field),
        );
        self.element(
            E::ModernQuick,
            state,
            |p| p.quick_rect(),
            |p| p.quick_buttons(),
        );
        self.element(
            E::ModernGauges,
            state,
            |p| p.gauges_rect(),
            |p| p.gauges(model, field),
        );
        let set = E::ModernHotbar(state.hotbar_set.min(3) as u8);
        self.element(
            set,
            state,
            |p| p.hotbar_rect(state),
            |p| p.hotbar(state, field),
        );
        // The macro palette while its keys are held (a sample while the
        // layout editor places it).
        if let Some(palette) = &state.macros {
            self.element(
                E::ModernMacros,
                state,
                |p| p.macros_rect(state),
                |p| p.macro_palette(palette, state),
            );
        }
        // The pet gauge while a pet is out (a sample while the layout
        // editor places it).
        if let Some(pet) = self.hud.pet.clone() {
            self.element(
                E::ModernPet,
                state,
                |p| p.pet_rect(field),
                |p| p.pet_window(&pet, field),
            );
        }
        // The enemy being fought, by the party list whatever is targeted.
        if let Some(enemy) = self.hud.enemy.clone() {
            self.element(
                E::ModernEnemy,
                state,
                |p| p.enemy_rect(field),
                |p| p.enemy_window(&enemy, field),
            );
        }
        // The quest tracker, which makes room for a window, a list or a
        // menu (the layout editor shows it to place it).
        let open = model.modal.is_some() || field.actions.is_some() || field.menu.is_some();
        if let Some(tracker) = self.hud.tracker.clone().filter(|_| !open || editing) {
            self.element(
                E::ModernTracker,
                state,
                |p| p.tracker_rect(&tracker),
                |p| p.tracker(&tracker),
            );
        }
        self.element(
            E::ModernMinimap,
            state,
            |p| p.minimap_rect(state),
            |p| p.top_right(state),
        );
        self.element(
            E::ModernBuffs,
            state,
            |p| p.buffs_rect(field),
            |p| p.statuses(field),
        );
        // The battlefield countdown while a time limit runs.
        if let Some(c) = &state.countdown {
            self.element(
                E::ModernCountdown,
                state,
                |p| p.countdown_rect(state),
                |p| p.countdown(c, state),
            );
        }
        let sample;
        let target_model = if editing && model.target.is_none() {
            sample = Model {
                target: Some(crate::game::Target {
                    name: "Target".into(),
                    distance: "4.4'".into(),
                    detail: String::new(),
                    hp: Some((1, 1)),
                    hostile: false,
                    notorious: false,
                    note: String::new(),
                }),
                ..model.clone()
            };
            &sample
        } else {
            model
        };
        self.element(
            E::ModernTarget,
            state,
            |p| p.target_rect(),
            |p| p.target(target_model),
        );
        if let Some(menu) = &field.menu {
            self.command_menu(menu);
        }
        let trust = field.actions.as_ref().filter(|l| l.title == "Trust");
        if trust.is_some() || editing {
            let rows = trust.map_or(6, |l| l.rows.len());
            self.element(
                E::ModernTrust,
                state,
                |p| p.trust_rect(rows),
                |p| {
                    if let Some(list) = trust {
                        p.trust_list(list);
                    }
                },
            );
        }
        if let Some(list) = &field.actions {
            if list.title != "Trust" {
                self.action_list(list, state);
            }
        } else if let Some(element) = model
            .modal
            .as_ref()
            .and_then(crate::placement::Window::of_modal)
            .map(crate::placement::Element::ModernWindow)
        {
            // re844: each window where the player's layout puts it.
            self.window_element(element, state, |p| p.modal_window(model, field, state));
        } else {
            self.modal_window(model, field, state);
        }
        if matches!(
            model.modal,
            None | Some(
                Modal::Items { .. }
                    | Modal::Equipment { .. }
                    | Modal::Shop { .. }
                    | Modal::Party { .. }
            )
        ) {
            if let Some(message) = &model.message {
                self.toast(message);
            }
        }
        if !matches!(
            model.modal,
            Some(Modal::Dialogue { .. } | Modal::EquipmentHelp { .. })
        ) {
            self.hud.dialogue = None;
            self.hud.page = 0;
            self.hud.pages = 1;
        }
        if let Some(edit) = &state.edit {
            self.edit_overlay(edit);
        }
    }

    /// The open modal's window (no action list open).
    fn modal_window(&mut self, model: &Model, field: &FieldState, state: &ModernState) {
        if field.actions.is_some() {
            return;
        }
        {
            match &model.modal {
                Some(Modal::Items { .. }) => self.inventory(model, field),
                Some(Modal::Dialogue { .. }) => self.dialogue(model),
                Some(Modal::Equipment { .. }) => self.equipment(field),
                Some(Modal::Career { .. }) => self.status_window(model, field, state),
                Some(Modal::Shop { .. }) => self.shop(model),
                Some(Modal::Storage { .. }) => self.storage(model),
                Some(Modal::Pause { .. }) => self.pause(model),
                Some(Modal::HollaRetreat { .. }) => self.holla(model),
                Some(Modal::Config { .. }) => self.config(model),
                Some(Modal::Settings { .. }) => self.settings(model),
                Some(Modal::ReturnTitle { .. }) => self.return_title(model),
                Some(Modal::Journal { .. }) => self.journal(model),
                Some(Modal::Party { .. }) => self.party_window(model),
                Some(Modal::Warp { .. }) => self.warp(model),
                Some(Modal::Synthesis { .. }) => self.synthesis(model),
                Some(Modal::Fishing { .. }) => self.fishing(model),
                Some(Modal::Passage { .. }) => self.passage(model),
                Some(Modal::Travel { .. }) => self.travel(model),
                Some(Modal::Abilities { .. }) => self.career_abilities(model),
                Some(Modal::PartyAbilities { .. }) => self.career_party_abilities(model),
                Some(Modal::WeaponSkills { .. }) => self.career_weapon_skills(model),
                Some(Modal::Skillchains { .. }) => self.career_skillchains(model),
                Some(Modal::MaatTrials { .. }) => self.career_maat(model),
                Some(Modal::Skills { .. }) => self.career_skills(model),
                Some(Modal::EquipmentHelp { .. }) => self.equipment_details(model, field, state),
                _ => {}
            }
        }
    }

    /// re844: paint a window through `paint` where the player's layout
    /// puts it: as [`Self::element`], its own place being the union of the
    /// bounds it records (windows size themselves to their content).
    fn window_element(
        &mut self,
        element: crate::placement::Element,
        state: &ModernState,
        paint: impl FnOnce(&mut Self),
    ) {
        let unit = self.s;
        let place = state.layout.get(element).copied();
        let opacity = state.layout.opacity(element);
        let union = |rects: &[R]| {
            rects
                .iter()
                .fold(None, |acc: Option<(f32, f32, f32, f32)>, r| {
                    Some(match acc {
                        None => (r.x, r.y, r.x + r.w, r.y + r.h),
                        Some(a) => (
                            a.0.min(r.x),
                            a.1.min(r.y),
                            a.2.max(r.x + r.w),
                            a.3.max(r.y + r.h),
                        ),
                    })
                })
        };
        let b = self.hud.bounds.len();
        if place.is_none() && opacity.is_none() {
            paint(self);
            if let Some(u) = union(&self.hud.bounds[b..]) {
                self.note(element, R::new(u.0, u.1, u.2 - u.0, u.3 - u.1), unit);
            }
            return;
        }
        let (s, w, h) = (self.s, self.w, self.h);
        let (sw, sh) = (self.hud.canvas.width, self.hud.canvas.height);
        let k = place.map_or(1., |p| p.scale_factor());
        if (k - 1.).abs() > 1e-3 {
            self.s = s * k;
            self.w = sw as f32 / self.s;
            self.h = sh as f32 / self.s;
        }
        let outer = self.layer_in();
        let (hi, pi) = (self.hud.hits.len(), self.hud.picks.len());
        paint(self);
        let (layer, ink) = self.layer_out(outer);
        // The layer holds only the window: all it drew moves.
        let drawn = (ink[0], ink[1], ink[2] - ink[0] + 1, ink[3] - ink[1] + 1);
        let Some(own) = union(&self.hud.bounds[b..]) else {
            crate::placement::composite_alpha(
                &mut self.hud.canvas,
                &layer,
                drawn,
                (0, 0),
                opacity.unwrap_or(1.),
            );
            self.recycle(layer, ink);
            self.s = s;
            self.w = w;
            self.h = h;
            return;
        };
        let own = R::new(own.0, own.1, own.2 - own.0, own.3 - own.1);
        let offset = match place {
            Some(place) => {
                let at = place.resolve(
                    (own.w / unit, own.h / unit),
                    (sw as f32 / unit, sh as f32 / unit),
                );
                (
                    (at.0 * unit - own.x).round() as i32,
                    (at.1 * unit - own.y).round() as i32,
                )
            }
            None => (0, 0),
        };
        crate::placement::composite_alpha(
            &mut self.hud.canvas,
            &layer,
            drawn,
            offset,
            opacity.unwrap_or(1.),
        );
        self.recycle(layer, ink);
        let (dx, dy) = (offset.0 as f32, offset.1 as f32);
        let shift = |r: &mut R| {
            r.x += dx;
            r.y += dy;
        };
        self.hud.bounds[b..].iter_mut().for_each(shift);
        self.hud.hits[hi..].iter_mut().for_each(|x| shift(&mut x.0));
        self.hud.picks[pi..]
            .iter_mut()
            .for_each(|x| shift(&mut x.0));
        self.s = s;
        self.w = w;
        self.h = h;
        self.note(element, R::new(own.x + dx, own.y + dy, own.w, own.h), unit);
    }

    /// Draw on a blank layer of the screen's size from here on: the frame
    /// and its drawn box, for [`Self::layer_out`].
    fn layer_in(&mut self) -> (Canvas, Ink) {
        let (sw, sh) = (self.hud.canvas.width, self.hud.canvas.height);
        let layer = match self.hud.layers.pop() {
            Some(l) if (l.width, l.height) == (sw, sh) => l,
            _ => Canvas {
                width: sw,
                height: sh,
                pixels: vec![0; sw as usize * sh as usize * 4],
            },
        };
        let full = std::mem::replace(&mut self.hud.canvas, layer);
        self.hud.depth += 1;
        (full, swap_ink(NO_INK))
    }
    /// Back to the frame: the layer drawn since [`Self::layer_in`] and
    /// what was drawn on it.
    fn layer_out(&mut self, (full, ink): (Canvas, Ink)) -> (Canvas, Ink) {
        let layer = std::mem::replace(&mut self.hud.canvas, full);
        self.hud.depth -= 1;
        (layer, swap_ink(ink))
    }
    /// On the frame itself: note where it was drawn on since the last note
    /// (the box of what lies between elements, or of one element).
    fn note_ink(&mut self) {
        if self.hud.depth == 0 {
            let ink = swap_ink(NO_INK);
            if ink[0] <= ink[2] {
                self.hud.inks.push(ink);
            }
        }
    }
    /// A layer done with: cleared where it was drawn on and kept for the
    /// next.
    fn recycle(&mut self, mut layer: Canvas, ink: Ink) {
        clear_ink(&mut layer, ink);
        if self.hud.layers.len() < 4 {
            self.hud.layers.push(layer);
        }
    }

    /// Draw `paint` (which records no pointer targets or bounds) through a
    /// kept sprite: drawn anew on a blank layer only when `key` (or the
    /// fonts or art) changed since that sprite was last drawn, else its
    /// pixels and text lines are laid again; either way laid over the
    /// frame as a layer is.
    fn sprite(&mut self, key: SpriteKey, paint: impl FnOnce(&mut Self)) {
        if !self.hud.retain {
            return paint(self);
        }
        let drawn_in = (
            (crate::font::generation(), crate::font::text_mode()),
            self.art.items.map_or(0, |a| std::ptr::from_ref(a) as usize),
        );
        let id = key.id();
        let found = self.hud.sprites.iter().position(|s| s.key.id() == id);
        if let Some(i) = found {
            let kept = &self.hud.sprites[i];
            if kept.key == key && kept.drawn_in == drawn_in {
                let hud = &mut *self.hud;
                let kept = &hud.sprites[i];
                let (w, h) = (kept.layer.width as i32, kept.layer.height as i32);
                crate::placement::composite(&mut hud.canvas, &kept.layer, (0, 0, w, h), kept.at);
                hud.visible.extend(kept.visible.iter().cloned());
                return;
            }
            self.hud.sprites.swap_remove(i);
        }
        let marks = (
            self.hud.visible.len(),
            self.hud.hits.len() + self.hud.picks.len() + self.hud.bounds.len(),
        );
        let outer = self.layer_in();
        paint(self);
        let (layer, ink) = self.layer_out(outer);
        debug_assert_eq!(
            marks.1,
            self.hud.hits.len() + self.hud.picks.len() + self.hud.bounds.len(),
            "a sprite records no pointer targets or bounds"
        );
        let (sw, sh) = (layer.width as i32, layer.height as i32);
        let (x0, y0) = (ink[0].max(0), ink[1].max(0));
        let (x1, y1) = ((ink[2] + 1).min(sw), (ink[3] + 1).min(sh));
        let (w, h) = ((x1 - x0).max(0), (y1 - y0).max(0));
        let mut pixels = Vec::with_capacity(w as usize * h as usize * 4);
        for y in y0..y0 + h {
            let at = (y as usize * sw as usize + x0 as usize) * 4;
            pixels.extend_from_slice(&layer.pixels[at..at + w as usize * 4]);
        }
        self.recycle(layer, ink);
        let kept = Sprite {
            key,
            drawn_in,
            at: (x0, y0),
            layer: Canvas {
                width: w as u32,
                height: h as u32,
                pixels,
            },
            visible: self.hud.visible[marks.0..].to_vec(),
        };
        crate::placement::composite(&mut self.hud.canvas, &kept.layer, (0, 0, w, h), kept.at);
        self.hud.sprites.push(kept);
    }

    /// A field element through [`Self::placed`], drawn again only when
    /// what it reads changed since it was last drawn; else its pixels and
    /// what it recorded are replayed. A drawn element is kept as the pixels
    /// in its place, its bounds and pointer targets (with a margin for
    /// shadows and text), laid over the frame as a layer is.
    fn element(
        &mut self,
        element: crate::placement::Element,
        state: &ModernState,
        rect: impl Fn(&Self) -> R,
        paint: impl FnOnce(&mut Self),
    ) {
        self.note_ink();
        self.kept(element, state, rect, paint);
        self.note_ink();
    }
    fn kept(
        &mut self,
        element: crate::placement::Element,
        state: &ModernState,
        rect: impl Fn(&Self) -> R,
        paint: impl FnOnce(&mut Self),
    ) {
        use crate::placement::Element as E;
        if !self.hud.retain {
            return self.placed(element, state, rect, paint);
        }
        let reads = match element {
            E::ModernMinimap => self.hud.reads[0].clone(),
            E::ModernHotbar(_) => self.hud.reads[1].clone(),
            E::ModernBuffs => self.hud.reads[2].clone(),
            E::ModernParty | E::ModernGauges => self.hud.reads[3].clone(),
            E::ModernTarget => self.hud.reads[4].clone(),
            E::ModernPet => Reads::Pet(self.hud.pet.clone()),
            E::ModernEnemy => Reads::Enemy(self.hud.enemy.clone()),
            E::ModernTracker => Reads::Tracker(self.hud.tracker.clone()),
            _ => Reads::Base,
        };
        let base = self.hud.base_generation;
        let (sw, sh) = (self.hud.canvas.width, self.hud.canvas.height);
        if let Some(kept) = self
            .hud
            .retained
            .remove(&element)
            .filter(|k| k.base == base && k.reads == reads)
        {
            let hud = &mut *self.hud;
            lay(&mut hud.canvas, &kept);
            hud.bounds.extend_from_slice(&kept.bounds);
            hud.hits.extend_from_slice(&kept.hits);
            hud.picks.extend_from_slice(&kept.picks);
            hud.visible.extend(kept.visible.iter().cloned());
            hud.layout_rects.extend_from_slice(&kept.notes);
            hud.retained.insert(element, kept);
            return;
        }
        let marks = (
            self.hud.bounds.len(),
            self.hud.hits.len(),
            self.hud.picks.len(),
            self.hud.visible.len(),
            self.hud.layout_rects.len(),
        );
        let outer = self.layer_in();
        self.placed(element, state, rect, paint);
        let (layer, ink) = self.layer_out(outer);
        // As a placed element's layer: its place, bounds and pointer
        // targets, with a margin (at the element's own scale).
        let k = match state.layout.get(element) {
            Some(place) if element.scalable() => place.scale_factor(),
            _ => 1.,
        };
        let margin = 24. * self.s * k;
        let hud = &*self.hud;
        let rects = hud.bounds[marks.0..]
            .iter()
            .copied()
            .chain(hud.hits[marks.1..].iter().map(|x| x.0))
            .chain(hud.picks[marks.2..].iter().map(|x| x.0))
            .chain(
                hud.layout_rects[marks.4..]
                    .iter()
                    .map(|n| R::new(n.rect.0, n.rect.1, n.rect.2, n.rect.3)),
            );
        let mut span: Option<(f32, f32, f32, f32)> = None;
        for r in rects {
            let (a, b, c, d) = (
                r.x - margin,
                r.y - margin,
                r.x + r.w + margin,
                r.y + r.h + margin,
            );
            span = Some(match span {
                None => (a, b, c, d),
                Some(o) => (o.0.min(a), o.1.min(b), o.2.max(c), o.3.max(d)),
            });
        }
        // ... and of that only where it drew (the rest is blank).
        let region = span.map_or((0, 0, 0, 0), |(a, b, c, d)| {
            let (x0, y0) = (
                (a.floor() as i32).max(0).max(ink[0]),
                (b.floor() as i32).max(0).max(ink[1]),
            );
            let (x1, y1) = (
                (c.ceil() as i32)
                    .min(sw as i32)
                    .min(ink[2].saturating_add(1)),
                (d.ceil() as i32)
                    .min(sh as i32)
                    .min(ink[3].saturating_add(1)),
            );
            if x0 < x1 && y0 < y1 {
                (x0, y0, x1 - x0, y1 - y0)
            } else {
                (0, 0, 0, 0)
            }
        });
        let mut pixels = Vec::with_capacity(region.2 as usize * region.3 as usize * 4);
        for y in region.1..region.1 + region.3 {
            let at = (y as usize * sw as usize + region.0 as usize) * 4;
            pixels.extend_from_slice(&layer.pixels[at..at + region.2 as usize * 4]);
        }
        let kept = Retained {
            base,
            reads,
            at: (region.0, region.1),
            layer: Canvas {
                width: region.2 as u32,
                height: region.3 as u32,
                pixels,
            },
            bounds: hud.bounds[marks.0..].to_vec(),
            hits: hud.hits[marks.1..].to_vec(),
            picks: hud.picks[marks.2..].to_vec(),
            visible: hud.visible[marks.3..].to_vec(),
            notes: hud.layout_rects[marks.4..].to_vec(),
        };
        self.recycle(layer, ink);
        lay(&mut self.hud.canvas, &kept);
        self.hud.retained.insert(element, kept);
    }

    /// re843: paint one movable element: in place when the layout leaves
    /// it there, else (scaled about its own anchor when its placement
    /// scales it) on a layer composited where the placement puts it, with
    /// its pointer targets and bounds moved alike. `rect` is the element's
    /// own place in design units at the painter's scale.
    fn placed(
        &mut self,
        element: crate::placement::Element,
        state: &ModernState,
        rect: impl Fn(&Self) -> R,
        paint: impl FnOnce(&mut Self),
    ) {
        let unit = self.s;
        let opacity = state.layout.opacity(element);
        let place = match state.layout.get(element).copied() {
            Some(place) => place,
            None if opacity.is_none() => {
                let r = rect(self);
                paint(self);
                self.note(element, self.r(r.x, r.y, r.w, r.h), unit);
                return;
            }
            // re844: faded in its own place.
            None => {
                let d = rect(self);
                let own = self.r(d.x, d.y, d.w, d.h);
                crate::placement::Placement::from_rect(
                    (own.x / unit, own.y / unit),
                    (own.w / unit, own.h / unit),
                    (
                        self.hud.canvas.width as f32 / unit,
                        self.hud.canvas.height as f32 / unit,
                    ),
                    100,
                )
            }
        };
        let (s, w, h) = (self.s, self.w, self.h);
        let (sw, sh) = (self.hud.canvas.width, self.hud.canvas.height);
        let k = if element.scalable() {
            place.scale_factor()
        } else {
            1.
        };
        if (k - 1.).abs() > 1e-3 {
            self.s = s * k;
            self.w = sw as f32 / self.s;
            self.h = sh as f32 / self.s;
        }
        let d = rect(self);
        let own = self.r(d.x, d.y, d.w, d.h);
        let at = place.resolve(
            (own.w / unit, own.h / unit),
            (sw as f32 / unit, sh as f32 / unit),
        );
        let offset = (
            (at.0 * unit - own.x).round() as i32,
            (at.1 * unit - own.y).round() as i32,
        );
        let outer = self.layer_in();
        let (b, hi, pi) = (
            self.hud.bounds.len(),
            self.hud.hits.len(),
            self.hud.picks.len(),
        );
        paint(self);
        let (layer, ink) = self.layer_out(outer);
        // What the element drew lies in its own place, its bounds and its
        // pointer targets (a margin for shadows and text).
        let margin = 24. * self.s;
        let mut region = (
            own.x - margin,
            own.y - margin,
            own.x + own.w + margin,
            own.y + own.h + margin,
        );
        let rects = self.hud.bounds[b..]
            .iter()
            .chain(self.hud.hits[hi..].iter().map(|x| &x.0))
            .chain(self.hud.picks[pi..].iter().map(|x| &x.0))
            .copied()
            .collect::<Vec<_>>();
        for r in rects {
            region.0 = region.0.min(r.x - margin);
            region.1 = region.1.min(r.y - margin);
            region.2 = region.2.max(r.x + r.w + margin);
            region.3 = region.3.max(r.y + r.h + margin);
        }
        let region = (
            region.0.floor() as i32,
            region.1.floor() as i32,
            (region.2 - region.0).ceil() as i32,
            (region.3 - region.1).ceil() as i32,
        );
        crate::placement::composite_alpha(
            &mut self.hud.canvas,
            &layer,
            region,
            offset,
            opacity.unwrap_or(1.),
        );
        self.recycle(layer, ink);
        let (dx, dy) = (offset.0 as f32, offset.1 as f32);
        let shift = |r: &mut R| {
            r.x += dx;
            r.y += dy;
        };
        self.hud.bounds[b..].iter_mut().for_each(shift);
        self.hud.hits[hi..].iter_mut().for_each(|x| shift(&mut x.0));
        self.hud.picks[pi..]
            .iter_mut()
            .for_each(|x| shift(&mut x.0));
        self.s = s;
        self.w = w;
        self.h = h;
        self.note(element, R::new(own.x + dx, own.y + dy, own.w, own.h), unit);
    }
    fn note(&mut self, element: crate::placement::Element, r: R, unit: f32) {
        self.hud.layout_rects.push(crate::placement::LayoutRect {
            element,
            rect: (r.x, r.y, r.w, r.h),
            unit,
        });
    }
    /// re843: edit mode: each element outlined and named (the selected one
    /// gold), and the help window at the top.
    fn edit_overlay(&mut self, edit: &crate::placement::EditOverlay) {
        let s = self.s;
        let rects = self.hud.layout_rects.clone();
        for lr in rects {
            let selected = edit.selected == Some(lr.element);
            let (x, y, w, h) = lr.rect;
            let colour = if selected {
                crate::placement::SELECTED
            } else {
                crate::placement::OUTLINE
            };
            let px = (
                x.round() as i32,
                y.round() as i32,
                w.round() as i32,
                h.round() as i32,
            );
            let width = ((if selected { 2.5 } else { 1.2 }) * s).round().max(1.) as i32;
            crate::placement::outline(self.canvas(), px, colour, width);
            let label = lr.element.label();
            let size = 13.;
            let tw = self.width(label, size, false) + 10.;
            let (lx, ly) = (x / s, (y / s - 18.).max(0.));
            let tag = self.r(lx, ly, tw, 17.);
            fill_round(self.canvas(), tag, 3. * s, [0, 0, 0, 200], [0, 0, 0, 200]);
            let rgb = if selected { TEXT_GOLD } else { TEXT };
            self.text(label, lx + 5., ly + 13., size, rgb, false);
        }
        let w = (self.w - 40.).min(620.);
        let x = self.w / 2. - w / 2.;
        let line = edit.status.as_deref().unwrap_or(&edit.help).to_owned();
        let lines = self.wrap(&line, 12.5, w - 32.);
        let h = 44. + lines.len().min(4) as f32 * 17.;
        let y = 66.;
        let r = self.r(x, y, w, h);
        panel(self.canvas(), r, s);
        let title = match edit.selected {
            Some(e) => format!("HUD layout: {}", e.label()),
            None => "HUD layout".into(),
        };
        self.text(&title, x + 16., y + 22., 16., TEXT_GOLD, true);
        for (i, l) in lines.iter().take(4).enumerate() {
            self.text(l, x + 16., y + 44. + i as f32 * 17., 12.5, TEXT, false);
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    #[test]
    fn job_lines_split_into_name_level_and_support() {
        assert_eq!(
            split_job("Red Mage  Lv 4 / Warrior Lv 2"),
            ("Red Mage".into(), Some(4), Some("Warrior Lv 2".into()))
        );
        assert_eq!(
            split_job("Warrior  Lv 75"),
            ("Warrior".into(), Some(75), None)
        );
        assert_eq!(split_job("Traveler"), ("Traveler".into(), None, None));
        assert_eq!(job_abbreviation(1), Some("WAR"));
        assert_eq!(job_abbreviation(5), Some("RDM"));
        assert_eq!(job_abbreviation(0), None);
        assert_eq!(job_abbreviation(23), None);
    }
    pub(super) fn model() -> Model {
        Model {
            gil: None,
            modal: None,
            name: "Vespera".into(),
            job: "Red Mage  Lv 4".into(),
            hp: (52, 64),
            mp: (48, 72),
            tp: 1192,
            exp: Some((800, 1250)),
            status: String::new(),
            message: None,
            target: None,
            objective: String::new(),
            objective_detail: String::new(),
            chat: vec![],
        }
    }
    pub(super) fn state() -> ModernState {
        let mut hotbar = vec![HotbarSlot {
            label: "Cure".into(),
            icon: SlotIcon::Glyph {
                text: "Cur".into(),
                hue: [220, 220, 210],
            },
            count: None,
            recast: Some((60, 120)),
            blocked: false,
        }];
        hotbar.resize(10, HotbarSlot::empty());
        ModernState {
            scale: 1.,
            clock: None,
            area: "West Ronfaure".into(),
            minimap: None,
            hotbar,
            hotbar_hint: None,
            hotbar_set: 0,
            hotbar_sets: 4,
            hotbar_locked: false,
            list_recasts: vec![],
            status_lines: vec![],
            hover: None,
            layout: Default::default(),
            edit: None,
            log_rows: None,
            chat: None,
            macros: None,
            countdown: None,
        }
    }
    fn font() -> Option<Vec<u8>> {
        std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf").ok()
    }
    /// re896: Modern area loading is its own opaque screen at every size:
    /// the destination, the kicker, the stage count; Cancel / Back answer
    /// with the travel close hit only when offered; nothing of the field.
    #[test]
    fn modern_area_loading_is_opaque_with_destination_stage_and_close() {
        let Some(font) = font() else {
            return;
        };
        for screen in [(1280, 720), (800, 600), (2560, 1440)] {
            for (failed, cancellable) in [(false, true), (false, false), (true, false)] {
                let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
                hud.set_modern_fonts(font.clone(), None).unwrap();
                hud.set_modern(Some(state()));
                let m = Model {
                    modal: Some(Modal::AreaLoading {
                        destination: "Pashhow Marshlands".into(),
                        message: "Reading and decoding world...".into(),
                        failed,
                        cancellable,
                        progress: (!failed).then_some((2, 3)),
                    }),
                    ..model()
                };
                let canvas = hud.update_game(m, screen, 1.).unwrap();
                assert!(
                    canvas.pixels.chunks(4).all(|p| p[3] == 255),
                    "{screen:?}: opaque"
                );
                let shown = hud.visible_lines().join(" | ");
                assert!(shown.contains("Pashhow Marshlands"), "{shown}");
                assert!(!shown.contains("West Ronfaure"), "no field: {shown}");
                if failed {
                    assert!(shown.contains("AREA UNAVAILABLE"), "{shown}");
                } else {
                    assert!(
                        shown.contains("NOW LOADING") && shown.contains("2 / 3"),
                        "{shown}"
                    );
                }
                assert_eq!(
                    hud.modal_hit_center(Hit::TravelClose).is_some(),
                    failed || cancellable,
                    "{screen:?} {failed} {cancellable}"
                );
            }
        }
    }
    /// A map turned to a bearing puts that bearing at the top: east up
    /// moves an east mark to the top and north to the left; unturning
    /// gives the point back.
    #[test]
    fn a_turned_map_puts_its_bearing_at_the_top() {
        let close =
            |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1e-5 && (a.1 - b.1).abs() < 1e-5;
        let east = std::f32::consts::FRAC_PI_2;
        assert!(close(turned(east, (1., 0.)), (0., -1.)));
        assert!(close(turned(east, (0., -1.)), (-1., 0.)));
        assert!(close(turned(0., (0.3, 0.4)), (0.3, 0.4)));
        for bearing in [0.4f32, 2.0, -1.3] {
            let p = (0.25, -0.6);
            assert!(close(unturned(bearing, turned(bearing, p)), p));
        }
    }
    /// re896: the round map shows its range on the ring, an exit square
    /// and (whole-area view) the player's arrow away from the centre.
    #[test]
    fn modern_minimap_shows_range_exits_and_an_off_centre_player() {
        let Some(font) = font() else {
            return;
        };
        let paint = |player: Option<(f32, f32)>| {
            let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
            hud.set_modern_fonts(font.clone(), None).unwrap();
            hud.set_modern(Some(ModernState {
                minimap: Some(Minimap {
                    size: 4,
                    rgba: Arc::new(vec![200; 64]),
                    heading: 0.,
                    marks: vec![MapMark {
                        x: -0.97,
                        y: 0.,
                        color: [204, 145, 255],
                        target: false,
                        exit: true,
                    }],
                    player,
                    range: "Area 880 m".into(),
                    rotation: 0.,
                    cone: None,
                    grid: None,
                }),
                ..state()
            }));
            let canvas = hud.update_game(model(), (1280, 720), 1.).unwrap().clone();
            (hud, canvas)
        };
        let px = |c: &Canvas, x: u32, y: u32| {
            let i = ((y * c.width + x) * 4) as usize;
            [c.pixels[i], c.pixels[i + 1], c.pixels[i + 2]]
        };
        // At 1280x720 the map's centre is (1190, 120); the arrow's body
        // covers (1191, 122) when the player is at the centre.
        let (hud, centre) = paint(None);
        assert!(hud.visible_lines().iter().any(|l| l == "Area 880 m"));
        assert_eq!(px(&centre, 1191, 122), [250, 250, 250]);
        let (_, moved) = paint(Some((0.5, 0.5)));
        assert_ne!(px(&moved, 1191, 122), [250, 250, 250]);
        // ... and is drawn half way to the rim (66 px radius inside the ring).
        assert_eq!(px(&moved, 1191 + 33, 122 + 33), [250, 250, 250]);
        // The exit square on the west rim (purple).
        let west = px(&centre, 1190 - 64, 120);
        assert!(west[2] > 200 && west[0] > 150 && west[1] < 170, "{west:?}");
    }
    #[test]
    fn modern_off_leaves_the_classic_canvas_and_switching_reuploads() {
        let Some(font) = font() else {
            return;
        };
        let screen = (1280, 720);
        let mut classic = crate::hud::SceneHud::new(font.clone()).unwrap();
        let reference = classic.update_game(model(), screen, 1.).unwrap().clone();
        let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
        hud.set_modern_fonts(font, None).unwrap();
        // No Modern state: exactly the Classic canvas.
        let off = hud.update_game(model(), screen, 1.).unwrap().clone();
        assert_eq!(off.pixels, reference.pixels);
        hud.set_modern(Some(state()));
        let modern = hud.update_game(model(), screen, 1.).unwrap().clone();
        assert_ne!(modern.pixels, reference.pixels);
        assert!(hud.visible_lines().iter().any(|l| l == "Red Mage Level: 4"));
        assert!(hud.visible_lines().iter().any(|l| l == "West Ronfaure"));
        assert!(hud.update_game(model(), screen, 1.).is_none(), "unchanged");
        // Back to Classic: the Classic canvas is uploaded again although
        // its own model did not change.
        hud.set_modern(None);
        let back = hud.update_game(model(), screen, 1.).unwrap();
        assert_eq!(back.pixels, reference.pixels);
    }
    #[test]
    fn modern_windows_answer_the_pointer_with_the_classic_hits() {
        use crate::game::{PartyRow, ServiceChoice, SettingsRow, ShopChoice};
        let Some(font) = font() else {
            return;
        };
        let shop = Modal::Shop {
            actor: 1,
            title: "Shop".into(),
            sell: false,
            choices: (0..12)
                .map(|i| ShopChoice {
                    id: 100 + i,
                    label: format!("Item {i}"),
                    unit: 10,
                    owned: 0,
                })
                .collect(),
            details: String::new(),
            selected: Some(101),
            quantity: 2,
            gil: 100,
            total: 20,
            blocker: None,
            confirmation: None,
            category: Some("All (12)".into()),
        };
        let settings = Modal::Settings {
            tabs: vec!["Audio".into(), "Interface".into()],
            page: 1,
            selected: 0,
            rows: vec![SettingsRow {
                id: 0,
                label: "Interface style".into(),
                value: "Modern".into(),
                enabled: true,
                adjustable: true,
            }],
            more_above: false,
            more_below: false,
            note: String::new(),
            status: String::new(),
        };
        let party = Modal::Party {
            selected: 0,
            rows: vec![PartyRow {
                id: 3,
                label: "Kupipi".into(),
                status: "WHM".into(),
                hp: 1,
                hp_max: 2,
                mp: 1,
                mp_max: 2,
            }],
            order: 1,
            order_enabled: true,
            toggle_label: "Release".into(),
            toggle_blocker: None,
            recruit_blocker: Some("No".into()),
            medicine: None,
            cleanse: None,
            equipment: None,
        };
        let warp = Modal::Warp {
            title: "Home Point".into(),
            lines: vec!["Choose.".into()],
            rows: vec![
                ServiceChoice {
                    id: 0,
                    label: "Here".into(),
                    blocker: None,
                },
                ServiceChoice {
                    id: 1,
                    label: "There".into(),
                    blocker: Some("Not yet touched".into()),
                },
            ],
            selected: 0,
        };
        let cases: Vec<(Modal, Vec<Hit>, Vec<Hit>)> = vec![
            (
                shop,
                vec![
                    Hit::ShopTab(true),
                    Hit::ShopCategory(true),
                    Hit::ShopChoose(105),
                    Hit::ShopChoose(110),
                    Hit::ShopQuantity(false),
                    Hit::ShopTrade,
                    Hit::ShopClose,
                ],
                vec![Hit::ShopConfirm],
            ),
            (
                settings,
                vec![
                    Hit::SettingsTab(0),
                    Hit::SettingsRow(0),
                    Hit::SettingsAdjust(0, true),
                    Hit::SettingsClose,
                ],
                vec![],
            ),
            (
                party,
                vec![
                    Hit::PartyChoose(3),
                    Hit::PartyToggle,
                    Hit::PartyOrder(4),
                    Hit::PartyClose,
                ],
                vec![Hit::PartyRecruit],
            ),
            (
                warp,
                vec![Hit::PassageAction(0), Hit::PassageClose],
                vec![Hit::PassageAction(1)],
            ),
        ];
        for screen in [(1280, 720), (2560, 1440)] {
            for (modal, hits, absent) in &cases {
                let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
                hud.set_modern_fonts(font.clone(), None).unwrap();
                hud.set_modern(Some(state()));
                let m = Model {
                    modal: Some(modal.clone()),
                    ..model()
                };
                hud.update_game(m, screen, 1.).unwrap();
                for hit in hits {
                    let p = hud.modal_hit_center(*hit).expect("painted");
                    assert_eq!(
                        hud.modal_hit(p, screen, 1.).map(|(_, h)| h),
                        Some(*hit),
                        "{hit:?} at {screen:?}"
                    );
                }
                for hit in absent {
                    assert!(hud.modal_hit_center(*hit).is_none(), "{hit:?} disabled");
                }
            }
        }
    }
    /// The equipment screen names the combat numbers and what a tried piece
    /// changes; item lists show fifteen rows, and the selected one always.
    #[test]
    fn equipment_numbers_and_long_lists_are_drawn() {
        let Some(font) = font() else {
            return;
        };
        let row = |i: u32, hit| crate::field::ItemRow {
            item: Some(i),
            label: format!("Piece {i}"),
            count: 1,
            equipped: false,
            dim: false,
            choose: hit,
        };
        let mut view = crate::field::ItemView {
            screen: ItemScreen::Equipment,
            bag: "Equipment".into(),
            used: 1,
            capacity: 30,
            rows: vec![row(1, Hit::ChooseWeapon(Some(1)))],
            selected: 0,
            top: 0,
            stage: crate::field::ItemStage::Choose,
            info: None,
            slots: (0..16).map(|i| (None, Hit::GearSlot(i))).collect(),
            slot: 1,
            stats: (Some(310), Some(205)),
            sheet: Vec::new(),
            combat: vec![("Attack", 310, 12), ("Evasion", 188, -7)],
            resists: (0..8).map(|i| (40 + i, 0)).collect(),
            help: None,
            notice: None,
            hotkeys: String::new(),
            frame: 0,
            focus_ticks: 0,
        };
        let equipment = Model {
            modal: Some(Modal::Equipment {
                slot: 0,
                slots: vec![],
                choices: vec![],
                selected: None,
                details: vec![],
                status: String::new(),
                defense: 0,
                equip_enabled: false,
                owner: None,
            }),
            ..model()
        };
        let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
        hud.set_modern_fonts(font, None).unwrap();
        hud.set_modern(Some(state()));
        hud.set_field(FieldState {
            items: Some(view.clone()),
            ..FieldState::default()
        });
        hud.update_game(equipment, (1920, 1080), 1.).unwrap();
        let lines = hud.visible_lines();
        for want in ["Attack", "310", "+12", "188", "-7", "40", "47"] {
            assert!(lines.iter().any(|l| l == want), "{want}: {lines:?}");
        }
        view.screen = ItemScreen::Items;
        view.stage = crate::field::ItemStage::Browse;
        view.rows = (0..40).map(|i| row(i, Hit::ChooseItem(i))).collect();
        for (selected, top) in [(0, 0), (9, 0), (39, 30)] {
            (view.selected, view.top) = (selected, top);
            hud.set_field(FieldState {
                items: Some(view.clone()),
                ..FieldState::default()
            });
            let modal = Modal::Items {
                bag_capacity: 30,
                choices: vec![],
                selected: None,
                label: String::new(),
                details: vec![],
                quantity: 1,
                owned: 1,
                use_label: String::new(),
                use_blocker: None,
                discard_blocker: None,
                confirmation: None,
                pending: 0,
                pending_details: None,
                collect_enabled: false,
            };
            hud.update_game(
                Model {
                    modal: Some(modal),
                    ..model()
                },
                (1920, 1080),
                1.,
            );
            let shown = (0..40)
                .filter(|i| hud.modal_hit_center(Hit::ChooseItem(*i)).is_some())
                .collect::<Vec<_>>();
            assert_eq!(shown.len(), crate::field::MODERN_ITEM_ROWS);
            assert!(shown.contains(&(selected as u32)), "{selected}: {shown:?}");
        }
    }
    /// re834: the career sub-pages, the equipment details and the quantity
    /// step answer the pointer with the Classic pages' hits, and a command
    /// the engine refuses has no target.
    #[test]
    fn career_pages_details_and_the_quantity_step_answer_with_the_classic_hits() {
        use crate::game::{AbilityChoice, ServiceChoice, WeaponSkillChoice};
        let Some(font) = font() else {
            return;
        };
        let ability = |id: u16, blocker: Option<&str>| AbilityChoice {
            id,
            label: format!("Ability {id}"),
            details: vec!["Detail".into()],
            blocker: blocker.map(str::to_owned),
            cancel_blocker: Some("Not active".into()),
        };
        let ws = |id: u16, blocker: Option<&str>| WeaponSkillChoice {
            id,
            label: format!("Skill {id}"),
            details: vec!["Detail".into()],
            blocker: blocker.map(str::to_owned),
        };
        let skills = |page: u8| Modal::Skills {
            page,
            family_blocker: None,
            blade_blocker: Some("No".into()),
            defense_blocker: None,
            ranged_blocker: None,
            fire_blocker: Some("No".into()),
            attributes: vec!["STR 9".into()],
            combat: "ATK 1".into(),
            attribute_blocker: None,
            physical_blocker: None,
            trait_blocker: None,
            traits_enabled: false,
            rows: vec!["Sword 1".into()],
            summary: String::new(),
        };
        let cases: Vec<(Modal, Vec<Hit>, Vec<Hit>)> = vec![
            (
                Modal::Abilities {
                    selected: 1,
                    rows: (1..=10)
                        .map(|i| ability(i, (i == 3).then_some("No")))
                        .collect(),
                },
                vec![
                    Hit::ChooseAbility(3),
                    Hit::UseAbility(1),
                    Hit::AbilitiesPage(true),
                    Hit::PartyAbilitiesOpen,
                    Hit::MaatTrialsOpen,
                    Hit::AbilitiesClose,
                ],
                vec![Hit::CancelAbility(1), Hit::AbilitiesPage(false)],
            ),
            (
                Modal::WeaponSkills {
                    selected: 2,
                    rows: (1..=7).map(|i| ws(i, (i == 2).then_some("No"))).collect(),
                    summary: String::new(),
                    adoption_blocker: None,
                },
                vec![
                    Hit::ChooseWeaponSkill(1),
                    Hit::WeaponSkillsPage(true),
                    Hit::SkillchainsOpen,
                    Hit::AdoptWeaponSkills,
                    Hit::WeaponSkillsClose,
                ],
                vec![Hit::UseWeaponSkill(2), Hit::WeaponSkillsPage(false)],
            ),
            (
                Modal::PartyAbilities {
                    selected: 1,
                    member: Some(2),
                    enemy: None,
                    rows: vec![ws(1, None), ws(2, None)],
                    friends: vec![ServiceChoice {
                        id: 2,
                        label: "Curilla".into(),
                        blocker: None,
                    }],
                    summary: String::new(),
                    adoption_blocker: Some("No".into()),
                },
                vec![
                    Hit::ChoosePartyAbility(2),
                    Hit::PartyAbilityFriend(2),
                    Hit::UsePartyAbility(1, Some(2)),
                    Hit::PartyAbilitiesClose,
                ],
                vec![Hit::AdoptPartyAbilities],
            ),
            (
                Modal::Skillchains {
                    rows: vec![],
                    summary: String::new(),
                },
                vec![Hit::SkillchainsClose],
                vec![],
            ),
            (
                Modal::MaatTrials {
                    rows: vec![],
                    summary: String::new(),
                },
                vec![Hit::MaatTrialsClose],
                vec![],
            ),
            (
                skills(1),
                vec![
                    Hit::SkillsPage(0),
                    Hit::SkillsPage(4),
                    Hit::WeaponSkillsOpen,
                    Hit::AdoptCombatFamilies,
                    Hit::SkillsClose,
                ],
                vec![Hit::SkillsPage(1), Hit::AdoptBladeSkills],
            ),
            (
                skills(3),
                vec![Hit::AdoptRanged, Hit::SkillsPage(2)],
                vec![Hit::FireRanged],
            ),
            (
                Modal::EquipmentHelp {
                    title: "Leather Vest".into(),
                    details: vec!["DEF:7 HP+10".into()],
                },
                vec![Hit::EquipmentHelpClose],
                vec![Hit::DialoguePage(true), Hit::DialoguePage(false)],
            ),
        ];
        for screen in [(1280, 720), (2560, 1440)] {
            for (modal, hits, absent) in &cases {
                let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
                hud.set_modern_fonts(font.clone(), None).unwrap();
                hud.set_modern(Some(state()));
                let m = Model {
                    modal: Some(modal.clone()),
                    ..model()
                };
                hud.update_game(m, screen, 1.).unwrap();
                for hit in hits {
                    let p = hud
                        .modal_hit_center(*hit)
                        .unwrap_or_else(|| panic!("{hit:?} painted"));
                    assert_eq!(
                        hud.modal_hit(p, screen, 1.).map(|(_, h)| h),
                        Some(*hit),
                        "{hit:?} at {screen:?}"
                    );
                }
                for hit in absent {
                    assert!(hud.modal_hit_center(*hit).is_none(), "{hit:?} disabled");
                }
            }
        }
        // The quantity step: at 1 of 3, Min and - are off.
        let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
        hud.set_modern_fonts(font.clone(), None).unwrap();
        hud.set_modern(Some(state()));
        let view = |count: u16| crate::field::ItemView {
            screen: ItemScreen::Items,
            bag: "Inventory".into(),
            used: 1,
            capacity: 30,
            rows: vec![crate::field::ItemRow {
                item: Some(846),
                label: "Insect Wing".into(),
                count: 3,
                equipped: false,
                dim: false,
                choose: Hit::ChooseItem(846),
            }],
            selected: 0,
            top: 0,
            stage: crate::field::ItemStage::Quantity { count, max: 3 },
            info: None,
            slots: vec![],
            slot: 0,
            stats: (None, None),
            sheet: Vec::new(),
            combat: Vec::new(),
            resists: Vec::new(),
            help: None,
            notice: None,
            hotkeys: String::new(),
            frame: 0,
            focus_ticks: 0,
        };
        let items = Model {
            modal: Some(Modal::Items {
                bag_capacity: 30,
                choices: vec![],
                selected: Some(846),
                label: String::new(),
                details: vec![],
                quantity: 1,
                owned: 3,
                use_label: String::new(),
                use_blocker: None,
                discard_blocker: None,
                confirmation: None,
                pending: 0,
                pending_details: None,
                collect_enabled: false,
            }),
            ..model()
        };
        for (count, on, off) in [
            (
                1,
                vec![
                    Hit::ItemQuantity(true),
                    Hit::ItemQuantityLimit(true),
                    Hit::ItemQuantityConfirm,
                    Hit::ItemQuantityCancel,
                ],
                vec![Hit::ItemQuantity(false), Hit::ItemQuantityLimit(false)],
            ),
            (
                3,
                vec![Hit::ItemQuantity(false), Hit::ItemQuantityLimit(false)],
                vec![Hit::ItemQuantity(true), Hit::ItemQuantityLimit(true)],
            ),
        ] {
            hud.set_field(FieldState {
                items: Some(view(count)),
                ..FieldState::default()
            });
            hud.update_game(items.clone(), (1280, 720), 1.).unwrap();
            assert!(hud.visible_lines().iter().any(|l| l == &count.to_string()));
            for hit in on {
                assert!(hud.modal_hit_center(hit).is_some(), "{hit:?} at {count}");
            }
            for hit in off {
                assert!(hud.modal_hit_center(hit).is_none(), "{hit:?} at {count}");
            }
        }
    }
    #[test]
    fn field_picks_cover_the_hotbar_quick_buttons_and_menus() {
        let Some(font) = font() else {
            return;
        };
        let screen = (1280, 720);
        let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
        hud.set_modern_fonts(font, None).unwrap();
        hud.set_modern(Some(state()));
        hud.set_field(FieldState {
            menu: Some(crate::field::MenuView {
                kind: crate::field::MenuKind::Main,
                focus: 1,
                disabled: vec![],
                frame: 0,
                pressed: false,
                hotkeys: String::new(),
                focus_ticks: 0,
            }),
            ..FieldState::default()
        });
        hud.update_game(model(), screen, 1.).unwrap();
        for pick in [
            Pick::Hotbar(0),
            Pick::Hotbar(9),
            Pick::HotbarSet(true),
            Pick::Quick(0),
            Pick::Quick(5),
            Pick::Menu(crate::field::MenuKind::Main, 2),
            Pick::MenuPage(true),
        ] {
            let p = hud.modern_pick_center(pick).expect("painted");
            assert_eq!(hud.modern_pick(p), Some(pick), "{pick:?}");
        }
        // Classic has no field picks.
        hud.set_modern(None);
        hud.update_game(model(), screen, 1.).unwrap();
        assert!(hud.modern_pick((640., 600.)).is_none());
    }
    /// re843: an untouched layout paints the same pixels; a moved hotbar
    /// carries its slots' pointer targets, keeps its edge distance at
    /// another size and can be scaled; edit mode reports every element.
    #[test]
    fn layout_moves_and_scales_modern_elements_with_their_pointer_targets() {
        use crate::placement::{Edge, Element, Layout, Placement};
        let Some(font) = font() else {
            return;
        };
        let paint = |layout: Layout, edit, screen: (u32, u32)| {
            let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
            hud.set_modern_fonts(font.clone(), None).unwrap();
            hud.set_modern(Some(ModernState {
                layout,
                edit,
                ..state()
            }));
            hud.set_field(FieldState::default());
            hud.update_game(model(), screen, 1.).unwrap();
            hud
        };
        let base = paint(Layout::default(), None, (1280, 720));
        let rect = |h: &crate::hud::SceneHud, e: Element| {
            h.layout_rects()
                .iter()
                .find(|r| r.element == e)
                .map(|r| r.rect)
                .unwrap()
        };
        let home = rect(&base, Element::ModernHotbar(0));
        let slot = base.modern_pick_center(Pick::Hotbar(0)).unwrap();
        // The bar 10 units under the top edge, centred.
        let mut layout = Layout::default();
        layout.set(
            Element::ModernHotbar(0),
            Placement {
                h: Edge::Centre,
                v: Edge::Start,
                x: 0,
                y: 10,
                scale: 100,
            },
        );
        let moved = paint(layout.clone(), None, (1280, 720));
        let r = rect(&moved, Element::ModernHotbar(0));
        assert_eq!((r.1, r.2, r.3), (10., home.2, home.3));
        let to = moved.modern_pick_center(Pick::Hotbar(0)).unwrap();
        // Centred: the bar's own rect (wider left, for the set shield)
        // moves to the screen's centre line.
        let dx = 640. - (home.0 + home.2 / 2.);
        assert!((to.0 - (slot.0 + dx)).abs() < 1.5, "{to:?} {slot:?}");
        assert!((to.1 - (slot.1 - (home.1 - 10.))).abs() < 1.5);
        assert_eq!(moved.modern_pick(to), Some(Pick::Hotbar(0)));
        assert_eq!(moved.modern_pick(slot), None, "nothing left behind");
        // At 2560x1440 the design units double: still 10 units (20 px).
        let big = paint(layout.clone(), None, (2560, 1440));
        assert_eq!(rect(&big, Element::ModernHotbar(0)).1, 20.);
        // A set other than the shown one does not move the bar.
        let mut other = Layout::default();
        other.set(
            Element::ModernHotbar(2),
            *layout.get(Element::ModernHotbar(0)).unwrap(),
        );
        assert_eq!(
            rect(&paint(other, None, (1280, 720)), Element::ModernHotbar(0)),
            home
        );
        // Scaled to 150 %: half as large again about the bottom edge.
        let mut scaled = Layout::default();
        let log = rect(&base, Element::ModernLog);
        scaled.set(
            Element::ModernLog,
            Placement {
                h: Edge::Start,
                v: Edge::End,
                x: 12,
                y: 12,
                scale: 150,
            },
        );
        let s = rect(&paint(scaled, None, (1280, 720)), Element::ModernLog);
        assert!((s.2 - log.2 * 1.5).abs() < 1. && (s.3 - log.3 * 1.5).abs() < 1.);
        assert!((s.1 + s.3 - (720. - 12.)).abs() < 1.);
        // Edit mode: every element with a rect, the target as a sample.
        let edit = crate::placement::EditOverlay {
            selected: Some(Element::ModernParty),
            help: "Drag to move".into(),
            status: None,
            extra: vec![],
        };
        let mut quiet = model();
        quiet.target = None;
        let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
        hud.set_modern_fonts(font.clone(), None).unwrap();
        hud.set_modern(Some(ModernState {
            edit: Some(edit),
            ..state()
        }));
        hud.set_field(FieldState::default());
        hud.update_game(quiet, (1280, 720), 1.).unwrap();
        let shown: Vec<_> = hud.layout_rects().iter().map(|r| r.element).collect();
        for e in [
            Element::ModernLog,
            Element::ModernParty,
            Element::ModernQuick,
            Element::ModernGauges,
            Element::ModernHotbar(0),
            Element::ModernMinimap,
            Element::ModernBuffs,
            Element::ModernTarget,
            Element::ModernTrust,
        ] {
            assert!(shown.contains(&e), "{e:?} in {shown:?}");
        }
        assert!(hud
            .visible_lines()
            .iter()
            .any(|l| l == "HUD layout: Party list"));
        assert!(hud.visible_lines().iter().any(|l| l == "Target"));
    }
    #[test]
    fn modern_untouched_layout_paints_the_same_pixels() {
        let Some(font) = font() else {
            return;
        };
        let mut a = crate::hud::SceneHud::new(font.clone()).unwrap();
        a.set_modern_fonts(font.clone(), None).unwrap();
        a.set_modern(Some(state()));
        let first = a
            .update_game(model(), (1280, 720), 1.)
            .unwrap()
            .pixels
            .clone();
        let mut b = crate::hud::SceneHud::new(font.clone()).unwrap();
        b.set_modern_fonts(font, None).unwrap();
        b.set_modern(Some(ModernState {
            layout: Default::default(),
            ..state()
        }));
        let second = b
            .update_game(model(), (1280, 720), 1.)
            .unwrap()
            .pixels
            .clone();
        assert!(first == second);
    }
    /// The Synthesis menu's seventeen small rows all show, apart and on the
    /// screen, at the common sizes and HUD scales.
    #[test]
    fn the_modern_synthesis_menu_shows_a_whole_recipe_at_once() {
        let Some(font) = font() else {
            return;
        };
        for (screen, scale) in [
            ((1280, 720), 1.),
            ((1920, 1080), 1.),
            ((1920, 1080), 1.25),
            ((2560, 1440), 1.),
            ((3840, 2160), 1.),
        ] {
            let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
            hud.set_modern_fonts(font.clone(), None).unwrap();
            hud.set_modern(Some(ModernState { scale, ..state() }));
            hud.set_field(FieldState::default());
            let mut open = model();
            open.modal = Some(crate::game::warp_tests::menu());
            hud.update_game(open, screen, 1.).unwrap();
            let at: Vec<Option<(f32, f32)>> = (0..17)
                .map(|id| hud.modal_hit_center(Hit::PassageAction(id)))
                .collect();
            assert!(at[9].is_none(), "the refused row has no target");
            let ys: Vec<f32> = at.iter().flatten().map(|p| p.1).collect();
            assert_eq!(ys.len(), 16, "{screen:?} {scale}");
            assert!(ys.windows(2).all(|w| w[1] - w[0] >= 12.), "{ys:?}");
            assert!(ys[0] > 0. && ys[15] < screen.1 as f32);
        }
    }
    /// re844: a Modern window moves by its edges (at two sizes and HUD
    /// scales), scales and fades; the log takes the log settings' rows;
    /// a layout of unopened windows paints the same pixels as none.
    #[test]
    fn modern_windows_move_scale_and_fade_and_the_log_takes_its_rows() {
        use crate::placement::{Edge, Element, Extra, Layout, Placement, Window};
        let Some(font) = font() else {
            return;
        };
        let pause = Modal::Pause {
            selected: 0,
            confirm_exit: false,
            busy: false,
            online: false,
            message: None,
            error_detail: None,
            retreat: None,
        };
        let paint = |layout: Layout,
                     modal: Option<Modal>,
                     screen: (u32, u32),
                     scale: f32,
                     log_rows: Option<(usize, usize)>| {
            let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
            hud.set_modern_fonts(font.clone(), None).unwrap();
            hud.set_modern(Some(ModernState {
                layout,
                scale,
                log_rows,
                ..state()
            }));
            hud.set_field(FieldState {
                log: (0..9).map(|i| format!("Line {i}")).collect(),
                ..FieldState::default()
            });
            let m = Model {
                modal: modal.clone(),
                ..model()
            };
            let pixels = hud.update_game(m, screen, 1.).unwrap().pixels.clone();
            (pixels, hud)
        };
        let rect = |h: &crate::hud::SceneHud, e: Element| {
            h.layout_rects()
                .iter()
                .find(|r| r.element == e)
                .map(|r| r.rect)
                .unwrap_or_else(|| panic!("{e:?}"))
        };
        let menu = Element::ModernWindow(Window::GameMenu);
        let corner = Placement {
            h: Edge::Start,
            v: Edge::Start,
            x: 10,
            y: 20,
            scale: 100,
        };
        let mut others = Layout::default();
        others.set(Element::ModernWindow(Window::Shop), corner);
        others.set(Element::ClassicWindow(Window::GameMenu), corner);
        others.set_extra(
            Element::ClassicLog,
            Extra {
                lines: Some(12),
                ..Extra::default()
            },
        );
        let (base, home) = paint(
            Layout::default(),
            Some(pause.clone()),
            (1280, 720),
            1.,
            None,
        );
        let (same, _) = paint(others, Some(pause.clone()), (1280, 720), 1., None);
        assert!(base == same, "untouched");
        let own = rect(&home, menu);
        let mut layout = Layout::default();
        layout.set(menu, corner);
        for (screen, scale) in [((1280, 720), 1.), ((2560, 1440), 1.), ((1280, 720), 1.5)] {
            let (moved, hud) = paint(layout.clone(), Some(pause.clone()), screen, scale, None);
            let (_, at_home) = paint(Layout::default(), Some(pause.clone()), screen, scale, None);
            let s = (screen.0 as f32 / 1280.).min(screen.1 as f32 / 720.) * scale;
            let r = rect(&hud, menu);
            let o = rect(&at_home, menu);
            assert!(
                (r.0 - 10. * s).abs() < 1. && (r.1 - 20. * s).abs() < 1.,
                "{r:?} {s}"
            );
            assert_eq!((r.2, r.3), (o.2, o.3));
            assert!(moved != base || screen != (1280, 720));
            // The pointer targets moved with it.
            let hit = hud.modal_hit((r.0 + r.2 / 2., r.1 + r.3 / 2.), screen, 1.);
            assert!(
                hit.is_some() || hud.covers_point((r.0 + 2., r.1 + 2.)),
                "{screen:?}"
            );
        }
        // Scaled 150 %: one and a half times as large.
        layout.set(
            menu,
            Placement {
                scale: 150,
                ..corner
            },
        );
        let (_, hud) = paint(layout.clone(), Some(pause.clone()), (1280, 720), 1., None);
        let r = rect(&hud, menu);
        assert!((r.2 - own.2 * 1.5).abs() < 2. && (r.3 - own.3 * 1.5).abs() < 2.);
        // Faded in its own place: lighter pixels, the same rect.
        let mut faded = Layout::default();
        faded.set_extra(
            menu,
            Extra {
                opacity: Some(50),
                ..Extra::default()
            },
        );
        let (light, hud) = paint(faded, Some(pause.clone()), (1280, 720), 1., None);
        assert!(light != base);
        assert_eq!(rect(&hud, menu), own);
        // The log: 3 rows of most (the window 16 + 3 x 18 tall), open
        // rows shrinking it; none open hides it; full is 7.
        let (_, hud) = paint(Layout::default(), None, (1280, 720), 1., None);
        assert_eq!(rect(&hud, Element::ModernLog).3, 16. + 7. * 18.);
        let (_, hud) = paint(Layout::default(), None, (1280, 720), 1., Some((3, 3)));
        assert_eq!(rect(&hud, Element::ModernLog).3, 16. + 3. * 18.);
        assert!(hud.visible_lines().iter().any(|l| l == "Line 8"));
        assert!(!hud.visible_lines().iter().any(|l| l == "Line 5"));
        let (_, hud) = paint(Layout::default(), None, (1280, 720), 1., Some((8, 0)));
        assert!(!hud.visible_lines().iter().any(|l| l.starts_with("Line ")));
        assert_eq!(
            rect(&hud, Element::ModernLog).3,
            16. + 7. * 18.,
            "at most 7"
        );
    }
    #[test]
    fn modern_scales_with_the_window() {
        let Some(font) = font() else {
            return;
        };
        for screen in [(1280, 720), (1920, 1080), (2560, 1440), (3440, 1440)] {
            let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
            hud.set_modern_fonts(font.clone(), None).unwrap();
            hud.set_modern(Some(state()));
            let c = hud.update_game(model(), screen, 1.).unwrap();
            assert_eq!((c.width, c.height), screen);
            let s = (screen.0 as f32 / 1280.).min(screen.1 as f32 / 720.);
            // The gauges cover the bottom centre; the scene's centre is free.
            assert!(hud.covers_point((screen.0 as f32 / 2., screen.1 as f32 - 20. * s)));
            assert!(!hud.covers_point((screen.0 as f32 / 2., screen.1 as f32 / 2.)));
        }
    }
    /// An event menu's selected row shows its item's owned description and
    /// icon; a row without one shows the rows alone.
    #[test]
    fn an_event_menu_describes_the_selected_item() {
        let Some(font) = font() else {
            return;
        };
        let art = crate::items::ItemArt::new(std::collections::HashMap::from([(
            7,
            crate::items::ItemEntry {
                owned: 7,
                kind: crate::items::ItemKind::General,
                name: "Test Ring".into(),
                description: "A made-up ring.".into(),
                rare: false,
                ex: false,
                stack: 1,
                level: 0,
                slots: 0,
                races: 0,
                jobs: 0,
                skill: 0,
                icon: crate::layout::Image {
                    width: 32,
                    height: 32,
                    rgba: [255, 0, 0, 255].repeat(1024),
                },
            },
        )]))
        .unwrap();
        let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
        hud.set_modern_fonts(font, None).unwrap();
        hud.set_modern(Some(state()));
        hud.set_item_art(Some(std::sync::Arc::new(art)));
        // An event that says nothing shows nothing.
        hud.set_field(FieldState {
            event: Some(Default::default()),
            ..Default::default()
        });
        let silent = hud.update_game(model(), (1280, 720), 1.);
        assert!(silent.is_none_or(|c| c.pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 0)));
        let mut shown = |selected| {
            hud.set_field(FieldState {
                event: Some(crate::field::EventWindow {
                    lines: vec!["Which one?".into()],
                    options: vec!["Test Ring...7 pts.".into(), "Back.".into()],
                    items: vec![Some(7), None],
                    selected,
                    ..Default::default()
                }),
                ..Default::default()
            });
            let c = hud.update_game(model(), (1280, 720), 1.).unwrap();
            let red = c
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[..3] == [255, 0, 0]);
            let red = red.count();
            (hud.visible_lines().to_vec(), red)
        };
        let (lines, both) = shown(0);
        assert!(lines.iter().any(|l| l == "A made-up ring."), "{lines:?}");
        let (lines, row) = shown(1);
        assert!(!lines.iter().any(|l| l == "A made-up ring."));
        assert!(both > row && row > 0, "{both} {row}");
    }
    #[test]
    fn events_and_unhandled_windows_fall_back_to_classic() {
        let model = Model {
            gil: None,
            modal: None,
            name: "A".into(),
            job: String::new(),
            hp: (1, 1),
            mp: (0, 0),
            tp: 0,
            exp: None,
            status: String::new(),
            message: None,
            target: None,
            objective: String::new(),
            objective_detail: String::new(),
            chat: vec![],
        };
        let mut field = FieldState::default();
        assert!(ModernHud::handles(&model, &field));
        // re826: the journal is a Modern window; re834: so are the career
        // sub-pages; re896: so is area loading.
        let journal = Model {
            modal: Some(Modal::Journal {
                kind: Default::default(),
                page: 0,
                pages: 1,
                title: String::new(),
                body: String::new(),
            }),
            ..model.clone()
        };
        assert!(ModernHud::handles(&journal, &field));
        let skills = Model {
            modal: Some(Modal::Skillchains {
                rows: vec![],
                summary: String::new(),
            }),
            ..model.clone()
        };
        assert!(ModernHud::handles(&skills, &field));
        let loading = Model {
            modal: Some(Modal::AreaLoading {
                destination: String::new(),
                message: String::new(),
                failed: false,
                cancellable: false,
                progress: Some((1, 3)),
            }),
            ..model.clone()
        };
        assert!(ModernHud::handles(&loading, &field));
        field.event = Some(Default::default());
        assert!(ModernHud::handles(&model, &field), "the event box");
        assert!(
            ModernHud::handles(&loading, &field),
            "loading covers an event"
        );
        assert!(!ModernHud::handles(&journal, &field));
    }
}

/// The Modern HUD's per-frame cost on a representative field scene (the
/// synthetic owned font, no game data).
#[cfg(test)]
mod bench {
    use super::*;
    use crate::field::{JobLevel, Member, Status};

    pub(super) fn hud() -> ModernHud {
        let bytes = crate::font::tests::full_ascii().encode().unwrap();
        ModernHud::new(bytes, None).unwrap()
    }
    pub(super) fn model() -> Model {
        Model {
            gil: None,
            modal: None,
            name: "Vespera".into(),
            job: "Red Mage  Lv 41 / Black Mage Lv 20".into(),
            hp: (520, 640),
            mp: (480, 720),
            tp: 1192,
            exp: Some((8000, 12500)),
            status: String::new(),
            message: None,
            target: Some(crate::game::Target {
                name: "Forest Hare".into(),
                distance: "4.4'".into(),
                detail: "Easy prey".into(),
                hp: Some((70, 100)),
                hostile: true,
                notorious: false,
                note: String::new(),
            }),
            objective: "Find the Orcish camp".into(),
            objective_detail: String::new(),
            chat: vec![],
        }
    }
    pub(super) fn field() -> FieldState {
        let member = |name: &str| Member {
            name: name.into(),
            job: Some(JobLevel { job: 5, level: 41 }),
            sub: Some(JobLevel { job: 4, level: 20 }),
            hp: (520, 640),
            mp: (480, 720),
            tp: 1192,
            statuses: vec![],
        };
        FieldState {
            party: vec![member("Vespera"), member("Shantotto"), member("Ayame")],
            statuses: (0..4)
                .map(|i| Status {
                    id: 40 + i,
                    seconds: Some(120 + u32::from(i)),
                    faded: false,
                    mark: String::new(),
                })
                .collect(),
            log: (0..12)
                .map(|i| format!("The Forest Hare takes {} points of damage. ({i})", 10 + i))
                .collect(),
            ..Default::default()
        }
    }
    /// Frame `t` of a walk: marks drift a little, the recasts count down.
    pub(super) fn state(t: u32) -> ModernState {
        walk(t, t)
    }
    /// The marks as at frame `map`, the recasts as at frame `recasts`.
    pub(super) fn walk(map: u32, recasts: u32) -> ModernState {
        let t = recasts;
        let labels = ["Cure", "Dia", "Bio", "Fire", "Stone", "Haste", "Refresh"];
        let mut hotbar: Vec<HotbarSlot> = labels
            .iter()
            .enumerate()
            .map(|(i, l)| HotbarSlot {
                label: (*l).into(),
                icon: SlotIcon::Glyph {
                    text: l[..3].into(),
                    hue: [220, 220, 210],
                },
                count: None,
                recast: (i < 3).then(|| (600u32.saturating_sub(t), 600)),
                blocked: false,
            })
            .collect();
        hotbar.resize(10, HotbarSlot::empty());
        let drift = map as f32 * 0.0004;
        ModernState {
            scale: 1.,
            clock: Some(Clock {
                weekday: "Firesday".into(),
                time: "12:34".into(),
                day: 0,
                moon: 60,
                waxing: true,
                weather: Some("Sunshine".into()),
            }),
            area: "West Ronfaure".into(),
            minimap: Some(Minimap {
                size: 96,
                rgba: Arc::new(vec![180; 96 * 96 * 4]),
                heading: 0.3 + drift,
                marks: (0..20)
                    .map(|i| MapMark {
                        x: (i as f32 * 0.37).sin() * 0.8 + drift,
                        y: (i as f32 * 0.53).cos() * 0.8 - drift,
                        color: [220, 60, 60],
                        target: i == 0,
                        exit: i == 1,
                    })
                    .collect(),
                player: None,
                range: "96 m · Lv 1-10".into(),
                rotation: 0.,
                cone: Some(0.2 + drift),
                grid: Some(MapGrid {
                    middle: (drift, -drift),
                    step: 0.4,
                    squares: 16,
                }),
            }),
            hotbar,
            hotbar_hint: None,
            hotbar_set: 0,
            hotbar_sets: 4,
            hotbar_locked: false,
            list_recasts: vec![],
            status_lines: vec![],
            hover: None,
            layout: Default::default(),
            edit: None,
            log_rows: None,
            chat: None,
            macros: None,
            countdown: None,
        }
    }

    /// The bench's layout: every field element moved a little (each then
    /// paints on a layer of its own).
    pub(super) fn moved() -> crate::placement::Layout {
        use crate::placement::{Element as E, Placement};
        let mut layout = crate::placement::Layout::default();
        let screen = (1280., 720.);
        for (e, at, size) in [
            (E::ModernLog, (20., 500.), (330., 140.)),
            (E::ModernParty, (960., 520.), (300., 110.)),
            (E::ModernGauges, (420., 650.), (440., 50.)),
            (E::ModernHotbar(0), (380., 560.), (560., 70.)),
            (E::ModernMinimap, (1100., 40.), (160., 200.)),
            (E::ModernTarget, (480., 20.), (340., 50.)),
            (E::ModernQuick, (20., 20.), (200., 40.)),
            (E::ModernBuffs, (20., 80.), (200., 30.)),
        ] {
            layout.set(e, Placement::from_rect(at, size, screen, 100));
        }
        layout
    }

    /// A HUD drawing every element each repaint.
    fn drawing_all() -> ModernHud {
        let mut hud = hud();
        hud.retain = false;
        hud
    }
    /// Repaints that keep elements, reuse layers and the frame, and replay
    /// text draw what drawing everything anew draws, frame after frame, with
    /// the elements in place, moved, scaled and faded, at several sizes.
    #[test]
    fn retained_repaints_draw_as_fresh_ones() {
        crate::font::use_text_mode(crate::font::TextMode::Game);
        let model = model();
        let scaled = {
            use crate::placement::{Element as E, Extra, Placement};
            let mut layout = moved();
            let mut p = Placement::from_rect((1100., 40.), (160., 200.), (1280., 720.), 150);
            p.scale = 150;
            layout.set(E::ModernMinimap, p);
            layout.set_extra(
                E::ModernParty,
                Extra {
                    opacity: Some(60),
                    ..Default::default()
                },
            );
            layout
        };
        for (layout, screen) in [
            (Default::default(), (1280, 720)),
            (moved(), (1920, 1080)),
            (scaled, (1366, 768)),
        ] {
            let mut kept = hud();
            let frames: Vec<ModernState> = (0..40)
                .map(|t| ModernState {
                    layout: layout.clone(),
                    ..state(t * 7)
                })
                .collect();
            let mut repainted = 0;
            for (t, state) in frames.iter().enumerate() {
                // Now and then the gauges, the target, a companion, the
                // statuses' timers and the log (the base: all drawn again)
                // change.
                let mut model = model.clone();
                if t % 13 == 12 {
                    model.tp = 1000 + t as u16;
                }
                // A window opens over the field for a while, and closes.
                if (20..24).contains(&t) {
                    model.modal = Some(Modal::Journal {
                        kind: Default::default(),
                        page: 0,
                        pages: 1,
                        title: "Journal".into(),
                        body: format!("Entry {t}"),
                    });
                }
                if t % 7 == 3 {
                    model.target = None;
                } else if let Some(target) = &mut model.target {
                    target.hp = Some((70 - t as u16, 100));
                }
                let mut field = field();
                for st in &mut field.statuses {
                    st.seconds = st.seconds.map(|s| s - t as u32 / 5);
                }
                field.party[1].hp.0 -= t as u32 / 3;
                if t % 11 == 5 {
                    field.log.push(format!("Line {t}"));
                }
                kept.set_state(Some(state.clone()));
                let Some(c) = kept.update(&model, &field, Art::default(), screen) else {
                    continue;
                };
                repainted += 1;
                let c = c.clone();
                let mut fresh = drawing_all();
                fresh.set_state(Some(state.clone()));
                let f = fresh
                    .update(&model, &field, Art::default(), screen)
                    .unwrap()
                    .clone();
                // Where two elements overlap, a kept element is laid over
                // the other as a layer is, which may round a channel the
                // other way: within one step, at a few pixels (the padlock's round
                // edges add some). (Fully
                // transparent pixels are alike whatever their colour.)
                let mut differ = 0;
                for (a, b) in c.pixels.chunks(4).zip(f.pixels.chunks(4)) {
                    if a != b && (a[3], b[3]) != (0, 0) {
                        differ += 1;
                        let near = a.iter().zip(b).all(|(x, y)| x.abs_diff(*y) <= 1);
                        assert!(near, "{screen:?} frame {t}: {a:?} for {b:?}");
                    }
                }
                assert!(differ <= 40, "{screen:?} frame {t}: {differ} pixels differ");
                assert_eq!(kept.hits, fresh.hits, "frame {t}");
                assert_eq!(kept.picks, fresh.picks, "frame {t}");
                assert_eq!(kept.visible, fresh.visible, "frame {t}");
                assert_eq!(kept.layout_rects, fresh.layout_rects, "frame {t}");
            }
            assert!(repainted >= 10, "{repainted}");
        }
    }
    /// Sub-pixel motion on the round map draws nothing again; a step of
    /// a mark does, and only the map is drawn anew.
    #[test]
    fn sub_pixel_map_motion_is_not_drawn_again() {
        let (model, field) = (model(), field());
        let mut hud = hud();
        // (Tests running beside this one may change the font generation,
        // which draws everything again.)
        let fonts = crate::font::generation();
        let frame = |hud: &mut ModernHud, nudge: f32| {
            let mut s = state(0);
            if let Some(map) = &mut s.minimap {
                // On the steps, then nudged.
                for m in &mut map.marks {
                    m.x = (m.x * 128.).round() / 128. + nudge;
                }
                map.heading = 0.5 + nudge;
            }
            hud.set_state(Some(s));
            hud.update(&model, &field, Art::default(), (1920, 1080))
                .is_some()
        };
        assert!(frame(&mut hud, 0.));
        if crate::font::generation() == fonts {
            assert!(!frame(&mut hud, 0.001), "a fraction of a pixel");
        }
        let misses = hud.fonts.cache.lock().unwrap().misses;
        let generation = hud.base_generation;
        assert!(frame(&mut hud, 0.05), "several pixels");
        if crate::font::generation() == fonts {
            assert_eq!(hud.base_generation, generation, "the rest kept");
            let drawn = hud.fonts.cache.lock().unwrap().misses - misses;
            assert_eq!(drawn, 0, "no text drawn anew: {drawn}");
        }
    }

    /// Tester: the player's status icons sit in a row at the top left,
    /// clear of the target and the round map, and wrap to a second row;
    /// where the HUD is scaled up past the room beside the target they sit
    /// under it, still at the top.
    #[test]
    fn status_row_sits_at_the_top_left_and_wraps() {
        use crate::placement::Element as E;
        let statuses = |n: u16| -> Vec<Status> {
            (0..n)
                .map(|i| Status {
                    id: 40 + i,
                    seconds: Some(120),
                    faded: false,
                    mark: String::new(),
                })
                .collect()
        };
        let rect_of = |hud: &ModernHud, e: E| {
            hud.layout_rects
                .iter()
                .find(|r| r.element == e)
                .map(|r| r.rect)
                .unwrap()
        };
        for (screen, scale) in [
            ((1280, 720), 1.),
            ((1920, 1080), 1.),
            ((2390, 1355), 1.),
            ((3840, 2160), 1.),
            ((1280, 720), 2.),
        ] {
            let mut hud = hud();
            hud.set_state(Some(ModernState { scale, ..state(0) }));
            let mut field = field();
            let (sw, sh) = (screen.0 as f32, screen.1 as f32);
            let mut one_row = 0.;
            let unit = (sw / 1280.).min(sh / 720.) * scale;
            for n in [4, 12, 20, 40] {
                field.statuses = statuses(n);
                hud.update(&model(), &field, Art::default(), screen);
                let (x, y, w, h) = rect_of(&hud, E::ModernBuffs);
                assert!(x < sw * 0.05 && y < sh * 0.22, "{screen:?} {n}: top left");
                let per = (w / (windows::BUFF_PITCH * unit)).round() as usize;
                if scale == 1. {
                    assert_eq!(per, windows::BUFFS_PER_ROW_MAX, "{screen:?}");
                }
                if n == 4 {
                    one_row = h;
                }
                let rows = usize::from(n).min(windows::BUFFS_SHOWN).div_ceil(per) as f32;
                assert!(rows >= 2. || n < 20, "{screen:?} {n}: wraps");
                assert!(
                    (h - one_row * rows).abs() < 1.,
                    "{screen:?} {n}: {rows} rows"
                );
                for other in [E::ModernTarget, E::ModernMinimap] {
                    let o = rect_of(&hud, other);
                    let apart = x + w <= o.0 || o.0 + o.2 <= x || y + h <= o.1 || o.1 + o.3 <= y;
                    assert!(apart, "{screen:?} {n}: clear of {other:?}");
                }
            }
        }
    }

    /// The status row's timers ticking draw the row again and nothing else.
    #[test]
    fn ticking_status_timers_draw_only_the_row_again() {
        use crate::placement::Element as E;
        let (model, mut field) = (model(), field());
        let mut hud = hud();
        let fonts = crate::font::generation();
        hud.set_state(Some(state(0)));
        assert!(hud
            .update(&model, &field, Art::default(), (1920, 1080))
            .is_some());
        let layers = |hud: &ModernHud| -> Vec<(E, *const u8)> {
            hud.retained
                .iter()
                .map(|(e, k)| (*e, k.layer.pixels.as_ptr()))
                .collect()
        };
        let before = layers(&hud);
        let row = |hud: &ModernHud| -> Vec<u8> {
            hud.retained
                .iter()
                .find(|(e, _)| **e == E::ModernBuffs)
                .map(|(_, k)| k.layer.pixels.clone())
                .expect("the status row")
        };
        let row_before = row(&hud);
        let generation = hud.base_generation;
        for st in &mut field.statuses {
            st.seconds = st.seconds.map(|s| s - 61);
        }
        assert!(hud
            .update(&model, &field, Art::default(), (1920, 1080))
            .is_some());
        if crate::font::generation() != fonts {
            // (A test beside this one changed the fonts: all drawn again.)
            return;
        }
        assert_eq!(hud.base_generation, generation, "the rest kept");
        for (e, ptr) in layers(&hud) {
            let old = before.iter().find(|b| b.0 == e).map(|b| b.1);
            if e == E::ModernBuffs {
                assert!(row(&hud) != row_before, "the row drawn again");
            } else {
                assert_eq!(old, Some(ptr), "{e:?} kept");
            }
        }
    }

    /// This thread's time on a CPU in ns (Linux), else none.
    fn on_cpu() -> Option<u64> {
        let text = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
        text.split_whitespace().next()?.parse().ok()
    }

    /// Per-frame times in ms: the median wall time and the mean time on a
    /// CPU (steadier on a busy machine; the wall time where unknown).
    fn timed(frames: u32, mut frame: impl FnMut(u32)) -> (f64, f64) {
        let cpu = on_cpu();
        let mut times: Vec<f64> = (0..frames)
            .map(|t| {
                let start = std::time::Instant::now();
                frame(t);
                start.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        let mean = match (cpu, on_cpu()) {
            (Some(a), Some(b)) => (b - a) as f64 / 1e6 / f64::from(frames),
            _ => times.iter().sum::<f64>() / f64::from(frames),
        };
        times.sort_by(f64::total_cmp);
        (times[times.len() / 2], mean)
    }

    /// Run with `cargo test -p ui --release modern_frame_cost -- --ignored
    /// --nocapture`: per frame, the median wall time and the mean time on
    /// a CPU of a forced repaint (everything drawn anew), of walking (the
    /// round map's marks drift) and of walking in a fight (the recasts tick
    /// too), and how many frames repainted; with the default layout and
    /// with every element moved.
    #[test]
    #[ignore]
    fn modern_frame_cost() {
        crate::font::use_text_mode(crate::font::TextMode::Game);
        for layout in [false, true] {
            for screen in [(1920, 1080), (2560, 1440), (3840, 2160)] {
                let mut hud = hud();
                let (model, field) = (model(), field());
                let state = |map, recasts| {
                    let mut s = walk(map, recasts);
                    if layout {
                        s.layout = moved();
                    }
                    s
                };
                let n = 120;
                hud.set_state(Some(state(0, 0)));
                hud.update(&model, &field, Art::default(), screen);
                let forced = timed(n, |_| {
                    hud.key = None;
                    hud.retained.clear();
                    hud.update(&model, &field, Art::default(), screen);
                });
                let mut line = format!(
                    "{screen:?} {}: forced {:.2} ms (CPU {:.2})",
                    if layout { "moved" } else { "default" },
                    forced.0,
                    forced.1
                );
                for fight in [false, true] {
                    let mut painted = 0;
                    let frame = timed(n, |t| {
                        hud.set_state(Some(state(t + 1, if fight { t + 1 } else { 0 })));
                        painted += usize::from(
                            hud.update(&model, &field, Art::default(), screen).is_some(),
                        );
                    });
                    line += &format!(
                        "; {} {:.2} ms (CPU {:.2}, {painted}/{n} drawn)",
                        if fight { "fight" } else { "walk" },
                        frame.0,
                        frame.1
                    );
                }
                println!("{line}");
            }
        }
    }
}
