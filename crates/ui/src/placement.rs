//! re843: movable HUD elements (engine-authored).
//!
//! A [`Layout`] holds, per interface style, where the player moved an
//! element. An element with no entry is drawn exactly where the style puts
//! it (so an untouched layout paints the same pixels as before re843). An
//! entry is resolution independent: it names the screen edge (or centre)
//! each axis is measured from and the distance from that edge to the
//! element's own matching edge, in the style's UI units (Classic: pixels
//! of the retail menu resolution; Modern: its 1280x720 design units times
//! the HUD scale). So an element kept 12 units off the right edge stays
//! 12 units off it at any window size and HUD scale, and a resolved
//! position is always clamped on screen.
use crate::hud::Canvas;
use std::collections::BTreeMap;

/// Which interface an element belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Style {
    Classic,
    Modern,
}
impl Style {
    pub fn id(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Modern => "modern",
        }
    }
    pub fn elements(self) -> &'static [Element] {
        match self {
            Self::Classic => &Element::CLASSIC,
            Self::Modern => &Element::MODERN,
        }
    }
}

/// A movable HUD element.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Element {
    /// The owned party list (`ptwN`), with its job blocks.
    ClassicParty,
    /// The owned log window (`logwindo`).
    ClassicLog,
    /// The owned target window (`targetwi`).
    ClassicTarget,
    /// The owned status icon strip (`buff`).
    ClassicStatus,
    /// The owned cast bar (`casttime`).
    ClassicCast,
    /// The battlefield countdown (`cnttime`), shown while a time limit
    /// runs.
    ClassicCountdown,
    /// The terrain map (F2) and its legend.
    ClassicMap,
    /// The command menus, their help line and the action lists, moved
    /// together (measured by the main menu's window).
    ClassicMenus,
    /// The Classic hotbar (ENGINE-AUTHORED; its set tab and hint move
    /// with it).
    ClassicHotbar,
    /// The macro palette shown while Ctrl or Alt is held (its tab moves
    /// with it).
    ClassicMacros,
    /// The pet gauge shown while a pet is out (`crate::pet`).
    ClassicPet,
    /// The enemy gauge shown during a fight (`crate::enemy`).
    ClassicEnemy,
    /// The quest tracker (`crate::tracker`).
    ClassicTracker,
    /// A Modern hotbar set (0-based; the cast bar and hint over it move
    /// with it).
    ModernHotbar(u8),
    ModernParty,
    ModernTarget,
    ModernLog,
    /// The round map with the clock, area name and weather.
    ModernMinimap,
    /// The HP/MP/TP gauges with the job line.
    ModernGauges,
    /// The Trust list window.
    ModernTrust,
    /// The player's status icons.
    ModernBuffs,
    /// The battlefield countdown, shown while a time limit runs.
    ModernCountdown,
    /// The quick buttons.
    ModernQuick,
    /// The macro palette shown while Alt or Ctrl+Shift is held.
    ModernMacros,
    /// The pet gauge shown while a pet is out.
    ModernPet,
    /// The enemy gauge shown during a fight.
    ModernEnemy,
    /// The quest tracker.
    ModernTracker,
    /// re844: a Classic window (the full log, the event and dialogue
    /// windows, the item, equipment, shop, storage and engine windows).
    ClassicWindow(Window),
    /// re844: a Modern window.
    ModernWindow(Window),
}

/// re844: the movable windows (each drawn only while open; the editor
/// lists the ones shown).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Window {
    /// The full (expanded) log (Classic `fulllog`).
    FullLog,
    /// An event's message window.
    Event,
    /// A conversation's window (with its trade and offer rows).
    Dialogue,
    /// The item windows (bag list, details, commands).
    Items,
    /// The equipment windows.
    Equipment,
    /// A shop or trade window.
    Shop,
    /// The storage (Mog House) window.
    Storage,
    /// The game menu (Esc) and its Return to Title confirmation.
    GameMenu,
    /// Config and the Settings window (the Interface page too).
    Settings,
    Journal,
    /// The ability, weapon skill, skill and emote lists and the item
    /// details card.
    Career,
    /// The status (career) window.
    Status,
    /// The party (and Trust call) window.
    Party,
}
impl Window {
    pub fn id(self) -> &'static str {
        match self {
            Self::FullLog => "fulllog",
            Self::Event => "event",
            Self::Dialogue => "dialogue",
            Self::Items => "items",
            Self::Equipment => "equipment",
            Self::Shop => "shop",
            Self::Storage => "storage",
            Self::GameMenu => "gamemenu",
            Self::Settings => "settings",
            Self::Journal => "journal",
            Self::Career => "lists",
            Self::Status => "status_window",
            Self::Party => "party_window",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::FullLog => "Full log",
            Self::Event => "Event window",
            Self::Dialogue => "Dialogue window",
            Self::Items => "Item window",
            Self::Equipment => "Equipment window",
            Self::Shop => "Shop and trade",
            Self::Storage => "Storage window",
            Self::GameMenu => "Game menu",
            Self::Settings => "Settings and Config",
            Self::Journal => "Journal",
            Self::Career => "Ability and skill lists",
            Self::Status => "Status window",
            Self::Party => "Party window",
        }
    }
    /// The window a modal is drawn in (none: it keeps its own place).
    pub fn of_modal(modal: &crate::game::Modal) -> Option<Window> {
        use crate::game::Modal as M;
        Some(match modal {
            M::Items { .. } | M::Inventory { .. } => Self::Items,
            M::Equipment { .. } => Self::Equipment,
            M::Shop { .. } => Self::Shop,
            M::Storage { .. } => Self::Storage,
            M::Pause { .. } | M::HollaRetreat { .. } | M::ReturnTitle { .. } => Self::GameMenu,
            M::Config { .. } | M::Settings { .. } => Self::Settings,
            M::Journal { .. } | M::QuestLog(_) => Self::Journal,
            M::Career { .. } => Self::Status,
            M::Party { .. } => Self::Party,
            M::Dialogue { .. } => Self::Dialogue,
            M::Abilities { .. }
            | M::PartyAbilities { .. }
            | M::WeaponSkills { .. }
            | M::Skillchains { .. }
            | M::MaatTrials { .. }
            | M::Skills { .. }
            | M::Emotes { .. }
            | M::EquipmentHelp { .. } => Self::Career,
            _ => return None,
        })
    }
}

impl Element {
    pub const CLASSIC: [Element; 26] = [
        Self::ClassicParty,
        Self::ClassicLog,
        Self::ClassicTarget,
        Self::ClassicStatus,
        Self::ClassicCast,
        Self::ClassicCountdown,
        Self::ClassicMap,
        Self::ClassicMenus,
        Self::ClassicHotbar,
        Self::ClassicMacros,
        Self::ClassicPet,
        Self::ClassicEnemy,
        Self::ClassicTracker,
        Self::ClassicWindow(Window::FullLog),
        Self::ClassicWindow(Window::Event),
        Self::ClassicWindow(Window::Dialogue),
        Self::ClassicWindow(Window::Items),
        Self::ClassicWindow(Window::Equipment),
        Self::ClassicWindow(Window::Shop),
        Self::ClassicWindow(Window::Storage),
        Self::ClassicWindow(Window::GameMenu),
        Self::ClassicWindow(Window::Settings),
        Self::ClassicWindow(Window::Journal),
        Self::ClassicWindow(Window::Career),
        Self::ClassicWindow(Window::Status),
        Self::ClassicWindow(Window::Party),
    ];
    pub const MODERN: [Element; 29] = [
        Self::ModernHotbar(0),
        Self::ModernHotbar(1),
        Self::ModernHotbar(2),
        Self::ModernHotbar(3),
        Self::ModernParty,
        Self::ModernTarget,
        Self::ModernLog,
        Self::ModernMinimap,
        Self::ModernGauges,
        Self::ModernTrust,
        Self::ModernBuffs,
        Self::ModernCountdown,
        Self::ModernQuick,
        Self::ModernMacros,
        Self::ModernPet,
        Self::ModernEnemy,
        Self::ModernTracker,
        Self::ModernWindow(Window::Event),
        Self::ModernWindow(Window::Dialogue),
        Self::ModernWindow(Window::Items),
        Self::ModernWindow(Window::Equipment),
        Self::ModernWindow(Window::Shop),
        Self::ModernWindow(Window::Storage),
        Self::ModernWindow(Window::GameMenu),
        Self::ModernWindow(Window::Settings),
        Self::ModernWindow(Window::Journal),
        Self::ModernWindow(Window::Career),
        Self::ModernWindow(Window::Status),
        Self::ModernWindow(Window::Party),
    ];
    pub fn style(self) -> Style {
        match self {
            Self::ClassicParty
            | Self::ClassicLog
            | Self::ClassicTarget
            | Self::ClassicStatus
            | Self::ClassicCast
            | Self::ClassicCountdown
            | Self::ClassicMap
            | Self::ClassicMenus
            | Self::ClassicHotbar
            | Self::ClassicMacros
            | Self::ClassicPet
            | Self::ClassicEnemy
            | Self::ClassicTracker
            | Self::ClassicWindow(_) => Style::Classic,
            _ => Style::Modern,
        }
    }
    /// The element's key in `hud-layout.toml` (within its style's section).
    pub fn id(self) -> &'static str {
        match self {
            Self::ClassicParty | Self::ModernParty => "party",
            Self::ClassicLog | Self::ModernLog => "log",
            Self::ClassicTarget | Self::ModernTarget => "target",
            Self::ClassicStatus => "status",
            Self::ClassicCast => "cast",
            Self::ClassicCountdown | Self::ModernCountdown => "countdown",
            Self::ClassicMap => "map",
            Self::ClassicMenus => "menus",
            Self::ClassicHotbar => "hotbar",
            Self::ClassicMacros | Self::ModernMacros => "macros",
            Self::ClassicPet | Self::ModernPet => "pet",
            Self::ClassicEnemy | Self::ModernEnemy => "enemy",
            Self::ClassicTracker | Self::ModernTracker => "tracker",
            Self::ModernHotbar(0) => "hotbar1",
            Self::ModernHotbar(1) => "hotbar2",
            Self::ModernHotbar(2) => "hotbar3",
            Self::ModernHotbar(_) => "hotbar4",
            Self::ModernMinimap => "minimap",
            Self::ModernGauges => "gauges",
            Self::ModernTrust => "trust",
            Self::ModernBuffs => "buffs",
            Self::ModernQuick => "quick",
            Self::ClassicWindow(w) | Self::ModernWindow(w) => w.id(),
        }
    }
    pub fn from_id(style: Style, id: &str) -> Option<Element> {
        style.elements().iter().copied().find(|e| e.id() == id)
    }
    /// The name shown on the element's outline in edit mode.
    pub fn label(self) -> &'static str {
        match self {
            Self::ClassicParty | Self::ModernParty => "Party list",
            Self::ClassicLog | Self::ModernLog => "Log",
            Self::ClassicTarget | Self::ModernTarget => "Target",
            Self::ClassicStatus => "Status icons",
            Self::ClassicCast => "Cast bar",
            Self::ClassicCountdown | Self::ModernCountdown => "Battlefield time",
            Self::ClassicMap => "Map",
            Self::ClassicMenus => "Menus",
            Self::ClassicHotbar => "Hotbar",
            Self::ClassicMacros | Self::ModernMacros => "Macro palette",
            Self::ClassicPet | Self::ModernPet => "Pet gauge",
            Self::ClassicEnemy | Self::ModernEnemy => "Enemy gauge",
            Self::ClassicTracker | Self::ModernTracker => "Quest tracker",
            Self::ModernHotbar(0) => "Hotbar set 1",
            Self::ModernHotbar(1) => "Hotbar set 2",
            Self::ModernHotbar(2) => "Hotbar set 3",
            Self::ModernHotbar(_) => "Hotbar set 4",
            Self::ModernMinimap => "Map and clock",
            Self::ModernGauges => "HP/MP/TP gauges",
            Self::ModernTrust => "Trust list",
            Self::ModernBuffs => "Status icons",
            Self::ModernQuick => "Quick buttons",
            Self::ClassicWindow(w) | Self::ModernWindow(w) => w.label(),
        }
    }
    /// re844: the window this element is, if it is one.
    pub fn window(self) -> Option<Window> {
        match self {
            Self::ClassicWindow(w) | Self::ModernWindow(w) => Some(w),
            _ => None,
        }
    }
    /// re844: the window element of `style`.
    pub fn of_window(style: Style, window: Window) -> Element {
        match style {
            Style::Classic => Self::ClassicWindow(window),
            Style::Modern => Self::ModernWindow(window),
        }
    }
    /// re844: the Classic log can be resized (width and lines).
    pub fn resizable(self) -> bool {
        self == Self::ClassicLog
    }
    /// The logs' width can be set (the Classic log's, and the Modern
    /// log's: its text wraps to the width; its text size is its scale).
    pub fn widens(self) -> bool {
        matches!(self, Self::ClassicLog | Self::ModernLog)
    }
    /// re844: elements whose opacity can be set (Modern ones; the Classic
    /// log's window).
    pub fn fades(self) -> bool {
        self.style() == Style::Modern || self == Self::ClassicLog
    }
    /// Modern elements can also be scaled.
    pub fn scalable(self) -> bool {
        self.style() == Style::Modern
    }
}

/// Where an axis is measured from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Edge {
    /// The left (or top) screen edge to the element's left (top) edge.
    Start,
    /// The screen centre to the element's centre.
    Centre,
    /// The right (bottom) screen edge to the element's right (bottom) edge.
    End,
}

/// The per-element scale range in percent (Modern only).
pub const SCALE_RANGE: (u16, u16, u16) = (50, 200, 10);
/// Positions beyond this many units from their edge are refused.
pub const LIMIT: i32 = 20_000;

/// One moved element.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Placement {
    pub h: Edge,
    pub v: Edge,
    pub x: i32,
    pub y: i32,
    /// Percent (Modern elements; Classic ones keep 100).
    pub scale: u16,
}

fn axis(edge: Edge, at: f32, size: f32, screen: f32) -> f32 {
    match edge {
        Edge::Start => at,
        Edge::Centre => screen / 2. + at - size / 2.,
        Edge::End => screen - at - size,
    }
}
fn measure(edge: Edge, pos: f32, size: f32, screen: f32) -> f32 {
    match edge {
        Edge::Start => pos,
        Edge::Centre => pos + size / 2. - screen / 2.,
        Edge::End => screen - pos - size,
    }
}
fn nearest(centre: f32, screen: f32) -> Edge {
    if centre < screen / 3. {
        Edge::Start
    } else if centre > screen * 2. / 3. {
        Edge::End
    } else {
        Edge::Centre
    }
}

/// `pos` kept so that a `size` element stays on a `screen`.
pub fn clamp(pos: (f32, f32), size: (f32, f32), screen: (f32, f32)) -> (f32, f32) {
    let c = |p: f32, s: f32, n: f32| {
        let p = if p.is_finite() { p } else { 0. };
        p.min(n - s).max(0.)
    };
    (c(pos.0, size.0, screen.0), c(pos.1, size.1, screen.1))
}

impl Placement {
    /// The top-left corner of a `size` element on a `screen` (both in the
    /// style's units), clamped on screen.
    pub fn resolve(&self, size: (f32, f32), screen: (f32, f32)) -> (f32, f32) {
        clamp(
            (
                axis(self.h, self.x as f32, size.0, screen.0),
                axis(self.v, self.y as f32, size.1, screen.1),
            ),
            size,
            screen,
        )
    }
    /// The placement that puts a `size` element at `pos`, measured from
    /// the nearest third of the screen on each axis.
    pub fn from_rect(pos: (f32, f32), size: (f32, f32), screen: (f32, f32), scale: u16) -> Self {
        let pos = clamp(pos, size, screen);
        let h = nearest(pos.0 + size.0 / 2., screen.0);
        let v = nearest(pos.1 + size.1 / 2., screen.1);
        let r = |v: f32| (v.round() as i32).clamp(-LIMIT, LIMIT);
        Self {
            h,
            v,
            x: r(measure(h, pos.0, size.0, screen.0)),
            y: r(measure(v, pos.1, size.1, screen.1)),
            scale,
        }
    }
    pub fn scale_factor(&self) -> f32 {
        f32::from(self.scale.clamp(SCALE_RANGE.0, SCALE_RANGE.1)) / 100.
    }
}

/// The anchor's name in `hud-layout.toml` ("bottom-right", "top",
/// "centre"...).
pub fn anchor_name(h: Edge, v: Edge) -> &'static str {
    match (v, h) {
        (Edge::Start, Edge::Start) => "top-left",
        (Edge::Start, Edge::Centre) => "top",
        (Edge::Start, Edge::End) => "top-right",
        (Edge::Centre, Edge::Start) => "left",
        (Edge::Centre, Edge::Centre) => "centre",
        (Edge::Centre, Edge::End) => "right",
        (Edge::End, Edge::Start) => "bottom-left",
        (Edge::End, Edge::Centre) => "bottom",
        (Edge::End, Edge::End) => "bottom-right",
    }
}
/// The (horizontal, vertical) edges an anchor name stands for.
pub fn parse_anchor(name: &str) -> Option<(Edge, Edge)> {
    [Edge::Start, Edge::Centre, Edge::End]
        .into_iter()
        .flat_map(|v| [Edge::Start, Edge::Centre, Edge::End].map(|h| (h, v)))
        .find(|(h, v)| {
            anchor_name(*h, *v) == name
                || (name == "center" && *h == Edge::Centre && *v == Edge::Centre)
        })
}

/// Snap `pos` of a `size` element to the screen's edges and centre lines
/// and to the edges of `others` ((x, y, w, h)) when within `threshold`.
pub fn snap(
    pos: (f32, f32),
    size: (f32, f32),
    others: &[(f32, f32, f32, f32)],
    screen: (f32, f32),
    threshold: f32,
) -> (f32, f32) {
    let best = |p: f32, s: f32, n: f32, spans: &mut dyn Iterator<Item = (f32, f32)>| {
        let mut targets = vec![0., n - s, n / 2. - s / 2.];
        for (a, len) in spans {
            targets.extend([a, a + len - s, a + len, a - s]);
        }
        targets
            .into_iter()
            .filter(|t| t.is_finite() && (t - p).abs() <= threshold)
            .min_by(|a, b| (a - p).abs().total_cmp(&(b - p).abs()))
            .unwrap_or(p)
    };
    let x = best(
        pos.0,
        size.0,
        screen.0,
        &mut others.iter().map(|r| (r.0, r.2)),
    );
    let y = best(
        pos.1,
        size.1,
        screen.1,
        &mut others.iter().map(|r| (r.1, r.3)),
    );
    clamp((x, y), size, screen)
}

/// re844: the Classic log's width bounds (units) and line bounds.
pub const LOG_WIDTH: (i32, i32) = (160, 4000);
pub const LOG_LINES: (u8, u8) = (2, 16);
/// re844: the opacity bounds in percent (and the editor's step).
pub const OPACITY: (u8, u8, u8) = (20, 100, 10);

/// re844: an element's size and look beside its place: the Classic log's
/// width (units) and lines, and an opacity (percent). None: the style's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Extra {
    pub width: Option<i32>,
    pub lines: Option<u8>,
    pub opacity: Option<u8>,
}
impl Extra {
    pub fn is_empty(&self) -> bool {
        self.width.is_none() && self.lines.is_none() && self.opacity.is_none()
    }
}

/// Where the player moved each element (none: the style's own place).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Layout {
    entries: BTreeMap<Element, Placement>,
    /// re844: resized or faded elements.
    extras: BTreeMap<Element, Extra>,
    /// The log's text size in percent, both styles (0: 100). A setting
    /// handed over with the layout, not part of `hud-layout.toml`.
    log_text: u8,
}
/// The log's text size: percent, by [`LOG_TEXT_STEP`].
pub const LOG_TEXT: (u8, u8) = (80, 200);
pub const LOG_TEXT_STEP: u8 = 10;
impl Layout {
    /// This layout with the log's text at `percent`.
    pub fn with_log_text(mut self, percent: u8) -> Self {
        self.log_text = if percent == 100 {
            0
        } else {
            percent.clamp(LOG_TEXT.0, LOG_TEXT.1)
        };
        self
    }
    /// The log's text size as a factor.
    pub fn log_text(&self) -> f32 {
        if self.log_text == 0 {
            1.
        } else {
            f32::from(self.log_text) / 100.
        }
    }
    /// re844: `element`'s size and opacity (empty: the style's own).
    pub fn extra(&self, element: Element) -> Extra {
        self.extras.get(&element).copied().unwrap_or_default()
    }
    /// re844: set (or with an empty one, forget) `element`'s extra, each
    /// value kept within its bounds (an opacity of 100 is the default).
    pub fn set_extra(&mut self, element: Element, extra: Extra) {
        let extra = Extra {
            width: extra
                .width
                .filter(|_| element.widens())
                .map(|w| w.clamp(LOG_WIDTH.0, LOG_WIDTH.1)),
            lines: extra
                .lines
                .filter(|_| element.resizable())
                .map(|l| l.clamp(LOG_LINES.0, LOG_LINES.1)),
            opacity: extra
                .opacity
                .filter(|_| element.fades())
                .map(|o| o.clamp(OPACITY.0, OPACITY.1))
                .filter(|o| *o < 100),
        };
        if extra.is_empty() {
            self.extras.remove(&element);
        } else {
            self.extras.insert(element, extra);
        }
    }
    /// re844: `element`'s opacity as a factor when below 100 %.
    pub fn opacity(&self, element: Element) -> Option<f32> {
        self.extras
            .get(&element)
            .and_then(|e| e.opacity)
            .filter(|o| *o < 100)
            .map(|o| f32::from(o) / 100.)
    }
    /// re844: every element with a size or opacity.
    pub fn extras(&self) -> impl Iterator<Item = (Element, &Extra)> {
        self.extras.iter().map(|(e, x)| (*e, x))
    }
    /// re844: every element with a place, a size or an opacity.
    pub fn elements(&self) -> Vec<Element> {
        let mut all: Vec<Element> = self
            .entries
            .keys()
            .chain(self.extras.keys())
            .copied()
            .collect();
        all.sort();
        all.dedup();
        all
    }
    pub fn get(&self, element: Element) -> Option<&Placement> {
        self.entries.get(&element)
    }
    pub fn set(&mut self, element: Element, placement: Placement) {
        self.entries.insert(element, placement);
    }
    pub fn reset(&mut self, element: Element) -> bool {
        let extra = self.extras.remove(&element).is_some();
        self.entries.remove(&element).is_some() || extra
    }
    /// Forget every element of `style`; true when any was moved.
    pub fn reset_style(&mut self, style: Style) -> bool {
        let before = self.entries.len() + self.extras.len();
        self.entries.retain(|e, _| e.style() != style);
        self.extras.retain(|e, _| e.style() != style);
        before != self.entries.len() + self.extras.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.extras.is_empty()
    }
    pub fn iter(&self) -> impl Iterator<Item = (Element, &Placement)> {
        self.entries.iter().map(|(e, p)| (*e, p))
    }
    pub fn style_moved(&self, style: Style) -> bool {
        self.entries
            .keys()
            .chain(self.extras.keys())
            .any(|e| e.style() == style)
    }
    /// The whole-unit offset from an element's own place `pos` (`size`, on
    /// `screen`, all in its style's units) to where the layout puts it;
    /// (0, 0) for an element that was not moved.
    pub fn offset(
        &self,
        element: Element,
        pos: (f32, f32),
        size: (f32, f32),
        screen: (f32, f32),
    ) -> (i32, i32) {
        match self.get(element) {
            Some(p) => {
                let at = p.resolve(size, screen);
                ((at.0 - pos.0).round() as i32, (at.1 - pos.1).round() as i32)
            }
            None => (0, 0),
        }
    }
}

/// Edit mode as the HUD shows it: every element outlined and named, the
/// selected one highlighted, and a help line.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct EditOverlay {
    pub selected: Option<Element>,
    pub help: String,
    pub status: Option<String>,
    /// Elements another overlay draws (the Classic map), in screen pixels.
    pub extra: Vec<(Element, (i32, i32, i32, i32))>,
}

/// Where an element was drawn this frame: screen pixels, and how many
/// pixels one of its style's units is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutRect {
    pub element: Element,
    pub rect: (f32, f32, f32, f32),
    pub unit: f32,
}

/// The outline colours: selected (gold) and the others (pale blue).
pub const SELECTED: [u8; 4] = [255, 214, 96, 255];
pub const OUTLINE: [u8; 4] = [150, 200, 255, 220];

/// An edit-mode outline: a translucent tint over `r` and a `width` frame.
pub fn outline(canvas: &mut Canvas, r: (i32, i32, i32, i32), colour: [u8; 4], width: i32) {
    let (x0, y0) = (r.0.max(0), r.1.max(0));
    let x1 = (r.0 + r.2).min(canvas.width as i32);
    let y1 = (r.1 + r.3).min(canvas.height as i32);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    // The frame is cleared where it was drawn on: an outline not noted
    // stayed on the screen after the layout editor closed.
    crate::modern::draw::mark_ink(x0, y0, x1 - 1, y1 - 1);
    let w = canvas.width as usize;
    for y in y0..y1 {
        for x in x0..x1 {
            let edge = x < r.0 + width
                || x >= r.0 + r.2 - width
                || y < r.1 + width
                || y >= r.1 + r.3 - width;
            let (c, a) = if edge {
                (colour, f32::from(colour[3]) / 255.)
            } else {
                (colour, 0.12)
            };
            let i = (y as usize * w + x as usize) * 4;
            crate::hud::blend(&mut canvas.pixels[i..i + 4], [c[0], c[1], c[2]], a);
        }
    }
}

/// Source-over `layer`'s pixels inside `region` (x, y, w, h in the layer)
/// onto `canvas`, moved by `offset`.
pub fn composite(
    canvas: &mut Canvas,
    layer: &Canvas,
    region: (i32, i32, i32, i32),
    offset: (i32, i32),
) {
    composite_alpha(canvas, layer, region, offset, 1.)
}

/// re844: [`composite`] with the layer's alpha times `alpha` (0..1).
pub fn composite_alpha(
    canvas: &mut Canvas,
    layer: &Canvas,
    region: (i32, i32, i32, i32),
    offset: (i32, i32),
    alpha: f32,
) {
    let alpha = if alpha.is_finite() {
        alpha.clamp(0., 1.)
    } else {
        1.
    };
    let whole = alpha >= 1.;
    let (lw, lh) = (layer.width as i32, layer.height as i32);
    let (cw, ch) = (canvas.width as i32, canvas.height as i32);
    // The layer's columns that land on the canvas.
    let x0 = region.0.max(0).max(-offset.0);
    let x1 = (region.0 + region.2).min(lw).min(cw - offset.0);
    let y0 = region.1.max(0).max(-offset.1);
    let y1 = (region.1 + region.3).min(lh).min(ch - offset.1);
    if x0 >= x1 {
        return;
    }
    if y0 < y1 {
        crate::modern::draw::mark_ink(
            x0 + offset.0,
            y0 + offset.1,
            x1 - 1 + offset.0,
            y1 - 1 + offset.1,
        );
    }
    let n = (x1 - x0) as usize * 4;
    for y in y0..y1 {
        let s = (y as usize * lw as usize + x0 as usize) * 4;
        let d = ((y + offset.1) as usize * cw as usize + (x0 + offset.0) as usize) * 4;
        let row = layer.pixels[s..s + n].as_chunks::<4>().0;
        let out = canvas.pixels[d..d + n].as_chunks_mut::<4>().0;
        for (src, dst) in row.iter().zip(out) {
            let a = if whole {
                src[3]
            } else {
                (f32::from(src[3]) * alpha).round() as u8
            };
            if a == 0 {
                continue;
            }
            if a == 255 || dst[3] == 0 {
                dst.copy_from_slice(&[src[0], src[1], src[2], a]);
                continue;
            }
            crate::hud::blend(dst, [src[0], src[1], src[2]], f32::from(a) / 255.);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placements_keep_their_edge_distance_across_resolutions_and_clamp() {
        // 12 units off the right and 20 off the bottom, a 100x40 element.
        let p = Placement::from_rect((1280. - 112., 720. - 60.), (100., 40.), (1280., 720.), 100);
        assert_eq!((p.h, p.v, p.x, p.y), (Edge::End, Edge::End, 12, 20));
        assert_eq!(p.resolve((100., 40.), (1280., 720.)), (1168., 660.));
        // A wider and taller screen keeps the distances to its edges.
        assert_eq!(p.resolve((100., 40.), (2560., 1440.)), (2448., 1380.));
        assert_eq!(p.resolve((100., 40.), (1024., 768.)), (912., 708.));
        // A centred element stays centred.
        let c = Placement::from_rect((590., 300.), (100., 40.), (1280., 720.), 100);
        assert_eq!((c.h, c.v, c.x, c.y), (Edge::Centre, Edge::Centre, 0, -40));
        assert_eq!(c.resolve((100., 40.), (1920., 1080.)), (910., 480.));
        // Top-left keeps its distance from the origin.
        let t = Placement::from_rect((30., 8.), (100., 40.), (1280., 720.), 100);
        assert_eq!((t.h, t.v, t.x, t.y), (Edge::Start, Edge::Start, 30, 8));
        assert_eq!(t.resolve((100., 40.), (2560., 1440.)), (30., 8.));
        // Off-screen placements and tiny screens clamp on screen.
        let far = Placement {
            h: Edge::Start,
            v: Edge::End,
            x: 5000,
            y: -300,
            scale: 100,
        };
        assert_eq!(far.resolve((100., 40.), (1280., 720.)), (1180., 680.));
        assert_eq!(far.resolve((100., 40.), (80., 30.)), (0., 0.));
        let nan = clamp((f32::NAN, 9e9), (10., 10.), (100., 100.));
        assert_eq!(nan, (0., 90.));
        // from_rect clamps what it records.
        let off = Placement::from_rect((-50., 900.), (100., 40.), (1280., 720.), 120);
        assert_eq!(
            (off.h, off.v, off.x, off.y, off.scale),
            (Edge::Start, Edge::End, 0, 0, 120)
        );
    }

    #[test]
    fn snapping_takes_screen_edges_centres_and_neighbours() {
        let others = [(400., 300., 200., 100.)];
        let screen = (1280., 720.);
        // Near the left edge and the top: both snap to 0.
        assert_eq!(snap((6., 5.), (50., 20.), &others, screen, 8.), (0., 0.));
        // Right of the neighbour: my left meets its right edge (600).
        assert_eq!(
            snap((604., 350.), (50., 20.), &others, screen, 8.),
            (600., 350.)
        );
        // Its left edge to mine, its bottom to my top.
        assert_eq!(
            snap((395., 403.), (50., 20.), &others, screen, 8.),
            (400., 400.)
        );
        // The horizontal centre line.
        assert_eq!(
            snap((618., 200.), (40., 20.), &[], screen, 8.),
            (620., 200.)
        );
        // Too far from anything: unchanged.
        assert_eq!(
            snap((100., 200.), (50., 20.), &others, screen, 8.),
            (100., 200.)
        );
    }

    #[test]
    fn layouts_offset_only_moved_elements_and_reset() {
        let mut l = Layout::default();
        assert_eq!(
            l.offset(Element::ClassicParty, (10., 10.), (5., 5.), (100., 100.)),
            (0, 0)
        );
        l.set(
            Element::ClassicParty,
            Placement {
                h: Edge::Start,
                v: Edge::Start,
                x: 20,
                y: 30,
                scale: 100,
            },
        );
        l.set(
            Element::ModernLog,
            Placement {
                h: Edge::End,
                v: Edge::End,
                x: 0,
                y: 0,
                scale: 150,
            },
        );
        assert_eq!(
            l.offset(Element::ClassicParty, (10., 10.), (5., 5.), (100., 100.)),
            (10, 20)
        );
        assert!(l.style_moved(Style::Classic) && l.style_moved(Style::Modern));
        assert!(l.reset_style(Style::Classic));
        assert!(!l.reset_style(Style::Classic));
        assert!(!l.style_moved(Style::Classic));
        assert!(l.reset(Element::ModernLog) && l.is_empty());
        for style in [Style::Classic, Style::Modern] {
            for e in style.elements() {
                assert_eq!(Element::from_id(style, e.id()), Some(*e));
                assert_eq!(e.style(), style);
            }
        }
        for name in [
            "top-left",
            "top",
            "top-right",
            "left",
            "centre",
            "right",
            "bottom-left",
            "bottom",
            "bottom-right",
        ] {
            let (h, v) = parse_anchor(name).unwrap();
            assert_eq!(anchor_name(h, v), name);
        }
        assert_eq!(parse_anchor("center"), Some((Edge::Centre, Edge::Centre)));
        assert_eq!(parse_anchor("middle"), None);
    }

    #[test]
    fn composite_moves_a_layer_and_blends_over_the_canvas() {
        let mut canvas = Canvas {
            width: 4,
            height: 4,
            pixels: vec![0; 64],
        };
        canvas.pixels[28..32].copy_from_slice(&[0, 0, 255, 255]);
        let mut layer = Canvas {
            width: 4,
            height: 4,
            pixels: vec![0; 64],
        };
        layer.pixels[0..4].copy_from_slice(&[255, 0, 0, 255]);
        layer.pixels[4..8].copy_from_slice(&[0, 255, 0, 128]);
        composite(&mut canvas, &layer, (0, 0, 2, 1), (2, 1));
        let px = |c: &Canvas, x: usize, y: usize| {
            c.pixels[(y * 4 + x) * 4..(y * 4 + x) * 4 + 4].to_vec()
        };
        assert_eq!(px(&canvas, 2, 1), [255, 0, 0, 255]);
        // Half green over opaque blue.
        let mixed = px(&canvas, 3, 1);
        assert_eq!(mixed[3], 255);
        assert!(mixed[1] > 120 && mixed[2] > 120, "{mixed:?}");
        assert_eq!(px(&canvas, 0, 0), [0, 0, 0, 0]);
        // re844: at half opacity an opaque pixel lands half covering.
        let mut faded = Canvas {
            width: 4,
            height: 4,
            pixels: vec![0; 64],
        };
        composite_alpha(&mut faded, &layer, (0, 0, 1, 1), (0, 0), 0.5);
        assert_eq!(px(&faded, 0, 0), [255, 0, 0, 128]);
    }

    /// re844: each modal opens in one movable window kind; travel and
    /// loading screens keep their places.
    #[test]
    fn modals_map_to_their_windows() {
        use crate::game::Modal;
        let pause = Modal::Pause {
            selected: 0,
            confirm_exit: false,
            busy: false,
            online: false,
            message: None,
            error_detail: None,
            retreat: None,
        };
        assert_eq!(Window::of_modal(&pause), Some(Window::GameMenu));
        let e = Element::of_window(Style::Modern, Window::GameMenu);
        assert_eq!(
            (e.style(), e.window()),
            (Style::Modern, Some(Window::GameMenu))
        );
        assert_eq!(
            Element::from_id(Style::Classic, "fulllog"),
            Some(Element::ClassicWindow(Window::FullLog))
        );
        assert_eq!(
            Element::from_id(Style::Modern, "fulllog"),
            None,
            "Modern's full log is its log"
        );
        assert!(Element::ClassicLog.resizable() && !Element::ModernLog.resizable());
        assert!(Element::ClassicLog.widens() && Element::ModernLog.widens());
        assert!(!Element::ModernParty.widens());
        let mut wide = Layout::default();
        wide.set_extra(
            Element::ModernLog,
            Extra {
                width: Some(520),
                lines: Some(12),
                opacity: None,
            },
        );
        assert_eq!(wide.extra(Element::ModernLog).width, Some(520));
        assert_eq!(wide.extra(Element::ModernLog).lines, None);
        assert!(Element::ClassicLog.fades() && !Element::ClassicParty.fades());
        assert!(Element::ModernWindow(Window::Shop).fades());
    }
}
