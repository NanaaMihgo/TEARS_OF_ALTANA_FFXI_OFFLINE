//! Player settings (re693): one small versioned `settings.toml` per install,
//! next to the character saves in the save root (`FFXI_SAVE_DIR`).
//!
//! The file is presentation and input preference, plus (re754) the
//! install's gameplay rates, which the host receives as clamped session
//! configuration (`world_core::session_rules`). It is never part of a
//! character, roster or journey: save identity, the roster and the successor
//! verifier's fixtures never read it, and it is only written when the player
//! changes a setting. Every default reproduces the engine's behaviour before
//! settings existed (all graphics enhancements off, every volume 100 % of the
//! existing stream volume, the built-in key bindings, damage numbers following
//! `FFXI_DAMAGE_NUMBERS`). A missing, old, newer or invalid file falls back to
//! those defaults with a message saying why; the bad file is left untouched
//! until the player saves new settings over it.
//!
//! The format is a deliberately small TOML subset (sections, `key = value`
//! with booleans, integers and quoted strings, `#` comments), read and
//! written here without a TOML dependency.
use crate::log_colours::{Colour, Colours, Tone};
use std::path::{Path, PathBuf};
use winit::keyboard::KeyCode;

pub mod menu;

/// The file name inside the save root.
pub const FILE_NAME: &str = "settings.toml";
/// The format version this engine reads and writes.
pub const VERSION: u32 = 1;

/// The settings file for a save root.
pub fn path_in(root: &Path) -> PathBuf {
    root.join(FILE_NAME)
}

/// re825: the interface style lives in its own file beside
/// `settings.toml`. Builds before re820 refuse any unknown key in
/// `settings.toml` and fall back to defaults (then save those defaults on
/// the first change), so the style is kept out of the shared file. A
/// `settings.toml` written by v115 still carries `interface_style`; it is
/// read once and dropped by the next save.
pub const INTERFACE_FILE_NAME: &str = "interface.toml";

/// The `interface.toml` text for `style` (re837: and the field panels;
/// builds before re837 read only `interface_style` and ignore the line).
pub fn serialize_interface(style: InterfaceStyle, panels: FieldPanels) -> String {
    format!(
        "# Tears of Altana Offline interface settings (kept apart from settings.toml).\ninterface_style = \"{}\"\n# The Classic field's panels: retail, or developer (the objective panel, self gauges and terrain map).\nfield_panels = \"{}\"\n",
        style.id(),
        panels.id()
    )
}

fn interface_value<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .find_map(|l| {
            let (key, value) = l.split_once('=')?;
            (key.trim() == name).then_some(())?;
            value.trim().strip_prefix('"')?.strip_suffix('"')
        })
}

/// re843: the whole `interface.toml`: the style and field panels (as
/// [`serialize_interface`]) and the Classic log's rows and hold. Builds
/// before re843 read only the lines they know.
pub fn serialize_interface_file(g: &GameplaySettings) -> String {
    let mut text = format!(
        "{}# The Classic log's most open rows (1-8) and how long it stays open after a new line (seconds; 0 = always open).\nlog_lines = {}\nlog_hold = {}\n# The text font as earlier versions read it (game or engine); text_font below is the one used.\nui_font = \"{}\"\n# The text font: engine = Engine (sharp), the default; game = Classic (game), the client's own font.\ntext_font = \"{}\"\n",
        serialize_interface(g.interface, g.field_panels),
        g.log_lines.clamp(1, 8),
        g.log_hold,
        g.text_font.legacy_id(),
        g.text_font.id()
    );
    text.push_str(&format!(
        "# The field map's view range: default (Classic 64 m, Modern 96 m), metres across, or area (the whole area).\nminimap_range = \"{}\"\n",
        g.minimap_range.id()
    ));
    // Only when the maps turn (the default is north up), so a default
    // file is unchanged.
    if g.minimap_rotation != MinimapRotation::North {
        text.push_str(&format!(
            "# Which way the field maps turn: north (north up, the default), camera or facing.\nminimap_rotation = \"{}\"\n",
            g.minimap_rotation.id()
        ));
    }
    // re912: only when the italic figures are chosen (the default is
    // upright), so a default file is unchanged.
    if g.figure_style == FigureStyle::Italic {
        text.push_str(
            "# The HUD figures and damage numbers with Text font = Engine (sharp): upright (the default) or italic.\nfigure_style = \"italic\"\n",
        );
    }
    // re900: only when bare Insert switches the style (the default is
    // Ctrl+Insert), so a default file is unchanged.
    if g.bare_insert {
        text.push_str(
            "# The key that switches Classic/Modern in the field: ctrl_insert (the default) or insert.\nstyle_switch = \"insert\"\n",
        );
    }
    // Only when the engine's layouts are chosen (the default is the
    // client's windows), so a default file is unchanged.
    if g.engine_windows {
        text.push_str(
            "# The Classic windows' layouts (retail, the default: the client's own windows; engine: the engine's layouts); older builds ignore it.\nclassic_windows = \"engine\"\n",
        );
    }
    // Only when the Classic hotbar is not always shown (the default), so a
    // default file is unchanged. Builds that knew only on and off read
    // "off" as before and keep the bar on for "held" (a value they do not
    // know); the builds whose default was "held" read a file without the
    // line as "held".
    if g.classic_hotbar != HotbarShown::Always {
        text.push_str(&format!(
            "# The Classic interface's hotbar: always (the default), held (shown while Ctrl or Alt is held), or off (the fixed action keys only); older builds read only off.\nclassic_hotbar = \"{}\"\n",
            g.classic_hotbar.id()
        ));
    }
    // Only when Modern's Ctrl and Alt rows are hidden.
    if !g.hotbar_rows {
        text.push_str(
            "# The Modern hotbar's Ctrl and Alt rows: on (the default) or off; older builds ignore it.\nhotbar_rows = \"off\"\n",
        );
    }
    // Only when the log's text is not at its own size.
    if g.log_text != 100 {
        text.push_str(&format!(
            "# The log's text size in percent (80-200, by 10); older builds ignore it.\nlog_text = {}\n",
            g.log_text
        ));
    }
    if g.target_lines != TargetLines::Monsters {
        text.push_str(&format!(
            "# The lines in the world from a monster to the one it is after: monsters (the default), both (also from you to your target) or off; older builds ignore it.\ntarget_lines = \"{}\"\n",
            g.target_lines.id()
        ));
    }
    if !g.exit_lines {
        text.push_str(
            "# The dotted lines across an area's exits: on (the default) or off; older builds ignore it.\nexit_lines = \"off\"\n",
        );
    }
    // Only the log colours that are not the default ones.
    let usual = Colours::default();
    for tone in Tone::ALL {
        let colour = g.log_colours.get(tone);
        if colour != usual.get(tone) {
            text.push_str(&format!("{} = \"{}\"\n", tone.id(), colour.id()));
        }
    }
    text
}

/// The log's colours named by `interface.toml` text (the usual ones for a
/// line that is missing or names no colour).
pub fn parse_log_colours(text: &str) -> Colours {
    let mut colours = Colours::default();
    for tone in Tone::ALL {
        if let Some(colour) = interface_value(text, tone.id()).and_then(Colour::from_id) {
            colours.set(tone, colour);
        }
    }
    colours
}

/// The log's text size named by `interface.toml` text.
pub fn parse_log_text(text: &str) -> Option<u8> {
    use ui::placement::{LOG_TEXT, LOG_TEXT_STEP};
    let n = u8::try_from(interface_number(text, "log_text")?).ok()?;
    ((LOG_TEXT.0..=LOG_TEXT.1).contains(&n) && n % LOG_TEXT_STEP == 0).then_some(n)
}

/// When `interface.toml` text shows the Classic hotbar; `None` when it
/// names no valid choice (older files: the default). "on", which older
/// builds also read, is always.
pub fn parse_classic_hotbar(text: &str) -> Option<HotbarShown> {
    match interface_value(text, "classic_hotbar")? {
        "on" | "always" => Some(HotbarShown::Always),
        "held" => Some(HotbarShown::Held),
        "off" => Some(HotbarShown::Off),
        _ => None,
    }
}

/// Whether `interface.toml` text shows Modern's Ctrl and Alt hotbar rows;
/// `None` when it names no valid choice (the default: shown).
pub fn parse_hotbar_rows(text: &str) -> Option<bool> {
    match interface_value(text, "hotbar_rows")? {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

/// The target lines named by `interface.toml` text.
pub fn parse_target_lines(text: &str) -> Option<TargetLines> {
    let id = interface_value(text, "target_lines")?;
    TargetLines::ALL.into_iter().find(|l| l.id() == id)
}

/// Whether `interface.toml` text shows the lines across exits.
pub fn parse_exit_lines(text: &str) -> Option<bool> {
    match interface_value(text, "exit_lines")? {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

/// Whether `interface.toml` text chooses the engine's layouts for the
/// Classic windows; `None` when it names no valid choice (older files:
/// the client's windows).
pub fn parse_engine_windows(text: &str) -> Option<bool> {
    match interface_value(text, "classic_windows")? {
        "engine" => Some(true),
        "retail" => Some(false),
        _ => None,
    }
}

/// re900: whether `interface.toml` text makes bare Insert switch the
/// interface style; `None` when it names no valid choice (files before
/// re900: Ctrl+Insert).
pub fn parse_bare_insert(text: &str) -> Option<bool> {
    match interface_value(text, "style_switch")? {
        "insert" => Some(true),
        "ctrl_insert" => Some(false),
        _ => None,
    }
}

/// re896: the map range named by `interface.toml` text; `None` when the
/// file names none validly (files before re896: Default).
pub fn parse_minimap_range(text: &str) -> Option<MinimapRange> {
    MinimapRange::from_id(interface_value(text, "minimap_range")?)
}

/// The map rotation named by `interface.toml` text; `None` when the file
/// names none validly (older files: north up).
pub fn parse_minimap_rotation(text: &str) -> Option<MinimapRotation> {
    let value = interface_value(text, "minimap_rotation")?;
    MinimapRotation::ALL.into_iter().find(|r| r.id() == value)
}

/// re908: the text font named by `interface.toml` text's `text_font`;
/// `None` when the file names none validly, which reads as the default
/// (Engine (sharp)). The old `ui_font` key is not read: every file before
/// re908 carries `ui_font = "game"` from the old default, so it would pick
/// the original assets without the player having chosen them.
pub fn parse_text_font(text: &str) -> Option<TextFont> {
    let value = interface_value(text, "text_font")?;
    // re913: re908-re912's "Classic (smoothed)" is Classic (game) now.
    if value == "smoothed" {
        return Some(TextFont::Game);
    }
    TextFont::ALL.into_iter().find(|f| f.id() == value)
}

/// re912: the figure style named by `interface.toml` text's
/// `figure_style`; `None` when the file names none validly (every file
/// before re912), which reads as the default (Upright).
pub fn parse_figure_style(text: &str) -> Option<FigureStyle> {
    let value = interface_value(text, "figure_style")?;
    FigureStyle::ALL.into_iter().find(|f| f.id() == value)
}

/// re908: the `ui_font` value builds re868-re907 read (`game` or `engine`;
/// anything else reads Game there), for the compatibility tests.
pub fn parse_legacy_ui_font(text: &str) -> Option<&'static str> {
    match interface_value(text, "ui_font")? {
        "game" => Some("game"),
        "engine" => Some("engine"),
        _ => None,
    }
}

fn interface_number(text: &str, name: &str) -> Option<u32> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .find_map(|l| {
            let (key, value) = l.split_once('=')?;
            (key.trim() == name).then_some(())?;
            value.trim().parse().ok()
        })
}

/// re843: the Classic log's settings named by `interface.toml` text, each
/// `None` when absent or out of range (files before re843: re837's).
pub fn parse_log_settings(text: &str) -> (Option<u8>, Option<u16>) {
    let lines = interface_number(text, "log_lines")
        .filter(|n| (1..=8).contains(n))
        .map(|n| n as u8);
    let hold = interface_number(text, "log_hold")
        .filter(|n| LOG_HOLDS.contains(&(*n as u16)) && *n <= u32::from(u16::MAX))
        .map(|n| n as u16);
    (lines, hold)
}

/// The style named by `interface.toml` text; `None` if it names none validly.
pub fn parse_interface(text: &str) -> Option<InterfaceStyle> {
    let value = interface_value(text, "interface_style")?;
    InterfaceStyle::ALL.into_iter().find(|i| i.id() == value)
}

/// re837: the field panels named by `interface.toml` text; `None` when the
/// file names none validly (files before re837: retail).
pub fn parse_field_panels(text: &str) -> Option<FieldPanels> {
    let value = interface_value(text, "field_panels")?;
    FieldPanels::ALL.into_iter().find(|p| p.id() == value)
}

fn load_interface(root: &Path) -> Option<String> {
    let bytes = std::fs::read(root.join(INTERFACE_FILE_NAME)).ok()?;
    if bytes.len() > 4096 {
        return None;
    }
    String::from_utf8(bytes).ok()
}

// ---------------------------------------------------------------------------
// Graphics
// ---------------------------------------------------------------------------

/// The anti-aliasing the renderer offers. MSAA is not available: every
/// renderer pipeline is single-sampled (docs/GRAPHICS_ENHANCEMENTS.md), so the
/// only choice besides Off is FXAA. A re693 file's `msaa4` reads as FXAA.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AntiAliasing {
    #[default]
    Off,
    Fxaa,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, PartialOrd, Ord)]
pub enum Shadows {
    #[default]
    Off,
    Low,
    High,
}
impl Shadows {
    pub const ALL: [Shadows; 3] = [Self::Off, Self::Low, Self::High];
    fn id(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Low => "low",
            Self::High => "high",
        }
    }
}

/// re887: Settings > Graphics > Dynamic lighting, an engine enhancement off
/// by default. The switch turns the four parts on together; each part can
/// be switched on its own. Written as [`DYNAMIC_DIRECTIVE`] lines, which
/// builds before re887 read as comments (their parser refuses unknown
/// keys), and only when not the default (a default file stays
/// byte-identical to v128's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DynamicLighting {
    pub enabled: bool,
    /// Lamps, torches, braziers and crystals light their surroundings.
    pub local_lights: bool,
    /// Spells, weapon skills and fire/lightning effects light briefly.
    pub effect_lights: bool,
    /// The sun and moon cast shadows (shadow map quality and distance).
    pub shadows: Shadows,
    /// The sun and moon move across the sky and light from their direction.
    pub sun_moon: bool,
    /// re890: lamps the zone keeps no light for get an ENGINE light (part
    /// of Local lights). Written as its own `#! dynamic_engine_lights`
    /// line, only when off.
    pub engine_lights: bool,
    /// re890: local light strength, percent of re887's look
    /// ([`LIGHT_STRENGTH_STEPS`]; default twice it).
    pub light_strength: u16,
    /// re890: point light range, percent ([`LIGHT_RANGE_STEPS`]).
    pub light_range: u16,
    /// re890: sun and moon shadow darkness, percent ([`SHADOW_STRENGTH_STEPS`]).
    pub shadow_strength: u16,
    /// re890: effect light strength, percent of re887's look.
    pub effect_strength: u16,
    /// The sun and moon colour the world (golden low sun, cool moon) and
    /// their path shows on it. Written as `#! dynamic_natural_light`, only
    /// when off.
    pub natural_light: bool,
    /// Height haze, glow toward the sun or moon and light shafts. Written
    /// as `#! dynamic_atmospherics`, only when off.
    pub atmospherics: bool,
    /// Texture relief and specular highlights. Written as
    /// `#! dynamic_materials`, only when off.
    pub materials: bool,
    /// Bodies of water ripple, reflect the sky and glint. Written as
    /// `#! dynamic_water`, only when off.
    pub water: bool,
}
/// re890: the strength rows' (low, high, step), percent.
pub const LIGHT_STRENGTH_STEPS: (u16, u16, u16) = (
    renderer::LIGHT_STRENGTH_RANGE.0,
    renderer::LIGHT_STRENGTH_RANGE.1,
    25,
);
pub const LIGHT_RANGE_STEPS: (u16, u16, u16) = (
    renderer::LIGHT_RANGE_RANGE.0,
    renderer::LIGHT_RANGE_RANGE.1,
    10,
);
pub const SHADOW_STRENGTH_STEPS: (u16, u16, u16) = (0, renderer::DEFAULT_SHADOW_STRENGTH, 10);
/// re890: the strengths' `#! dynamic_` keys, in file order.
const STRENGTH_KEYS: [&str; 4] = [
    "light_strength",
    "light_range",
    "shadow_strength",
    "effect_strength",
];
impl Default for DynamicLighting {
    fn default() -> Self {
        Self {
            enabled: false,
            local_lights: true,
            effect_lights: true,
            shadows: Shadows::Low,
            sun_moon: true,
            engine_lights: true,
            light_strength: renderer::DEFAULT_LIGHT_STRENGTH,
            light_range: renderer::DEFAULT_LIGHT_RANGE,
            shadow_strength: renderer::DEFAULT_SHADOW_STRENGTH,
            effect_strength: renderer::DEFAULT_LIGHT_STRENGTH,
            natural_light: true,
            atmospherics: true,
            materials: true,
            water: true,
        }
    }
}
impl DynamicLighting {
    /// These settings while the switch is on, else the strengths at their
    /// defaults (what the renderer is given).
    pub fn tuned(&self) -> Self {
        if self.enabled {
            *self
        } else {
            Self {
                enabled: self.enabled,
                ..Self::default()
            }
        }
    }
    /// re890: the strengths in [`STRENGTH_KEYS`] order.
    fn strengths(&self) -> [u16; 4] {
        [
            self.light_strength,
            self.light_range,
            self.shadow_strength,
            self.effect_strength,
        ]
    }
    fn strength_mut(&mut self, key: &str) -> Option<&mut u16> {
        match key {
            "light_strength" => Some(&mut self.light_strength),
            "light_range" => Some(&mut self.light_range),
            "shadow_strength" => Some(&mut self.shadow_strength),
            "effect_strength" => Some(&mut self.effect_strength),
            _ => None,
        }
    }
    fn strength_steps(key: &str) -> (u16, u16, u16) {
        match key {
            "light_range" => LIGHT_RANGE_STEPS,
            "shadow_strength" => SHADOW_STRENGTH_STEPS,
            _ => LIGHT_STRENGTH_STEPS,
        }
    }
    /// Whether the ENGINE lamp lights draw (the switch, Local lights and
    /// the part).
    pub fn engine_lights_on(&self) -> bool {
        self.enabled && self.local_lights && self.engine_lights
    }
    /// Whether the sun and moon direction applies (the switch and the part).
    pub fn sun_moon_on(&self) -> bool {
        self.enabled && self.sun_moon
    }
    /// The shadows the dynamic lighting asks for (Off while switched off).
    pub fn shadows_on(&self) -> Shadows {
        if self.enabled {
            self.shadows
        } else {
            Shadows::Off
        }
    }
}
/// re887: the prefix of the `[graphics]` lines that carry
/// [`DynamicLighting`] (`#! dynamic_lighting = true`, ...). They start with
/// `#`, so builds before re887 read them as comments.
pub const DYNAMIC_DIRECTIVE: &str = "#! dynamic_";
/// The `[controls]` line that carries [`TargetSystem`]
/// (`#! target_system = "modern"`). It is written even when the value is the
/// default, because a settings file that names it is the only one that takes
/// `Modern`: a file without it (every file written before the setting exists)
/// keeps `Classic`. It starts with `#`, so builds before it read it as a
/// comment and read the rest of the file as they always did.
pub const TARGET_SYSTEM_DIRECTIVE: &str = "#! target_system";
/// The `[controls]` line that carries [`TargetRange`], written like
/// [`TARGET_SYSTEM_DIRECTIVE`]: always, and as a comment for older builds.
pub const TARGET_RANGE_DIRECTIVE: &str = "#! target_range";
/// The `[controls]` line that carries [`ControlSettings::tab_lock`]
/// (`#! tab_lock = false`). Written only when the lock is off, as a comment
/// for older builds; a file without it keeps the lock on, as Tab always did.
pub const TAB_LOCK_DIRECTIVE: &str = "#! tab_lock";
/// The `[bindings]` line that carries the key of [`Action::LockOn`]
/// (`#! lock_on = "End"`). Written only when it is not the default, as a
/// comment for older builds, which refuse a binding they do not know.
pub const LOCK_ON_DIRECTIVE: &str = "#! lock_on";
/// The `[bindings]` line that carries the key of [`Action::Map`], written
/// and read the same way. M, its default, could not be bound before it.
pub const MAP_DIRECTIVE: &str = "#! map";
/// The `[bindings]` line that carries the key of [`Action::Chat`]
/// (`#! chat = "Space"`). Written always, as a comment for older builds: a
/// file without it is from before Space opened the chat line, and its Strike
/// moves off Space ([`Bindings::give_chat_a_key`]).
pub const CHAT_DIRECTIVE: &str = "#! chat";
/// The `[controls]` line that carries [`ControlSettings::pad_lock`]
/// (`#! pad_lock = "l3"`), written and read the same way.
pub const PAD_LOCK_DIRECTIVE: &str = "#! pad_lock";
/// The `[gameplay]` line that carries [`GameplaySettings::enemy_levels`]
/// (`#! enemy_levels = false`). Written only when the levels are hidden,
/// as a comment to builds that do not know it.
pub const ENEMY_LEVELS_DIRECTIVE: &str = "#! enemy_levels";
/// The `[graphics]` line that carries [`DrawDistance`]
/// (`#! draw_distance = "far"`), written always, and as a comment for
/// builds before it.
pub const DRAW_DISTANCE_DIRECTIVE: &str = "#! draw_distance";

/// ENGINE-AUTHORED: how far away town residents and field monsters are
/// drawn (Settings > Graphics).
///
/// The original client draws other actors within about 50 units, and the
/// engine did the same before this setting existed (`Standard`). Beyond
/// that, an actor appeared or vanished in one frame while the scenery behind
/// it was drawn much farther. `Far` and `Very far` are the engine's own
/// choice. Targeting is unchanged: Tab and the game's actions still reach
/// only `world_core::authority::TARGET_RANGE`. Presentation only: no save,
/// rule or event outcome reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DrawDistance {
    /// 50 units, the original's reach.
    Standard,
    /// 80 units, the default.
    #[default]
    Far,
    /// 120 units.
    VeryFar,
}
impl DrawDistance {
    pub const ALL: [DrawDistance; 3] = [Self::Standard, Self::Far, Self::VeryFar];
    /// The reach in world units.
    pub fn units(self) -> f32 {
        match self {
            Self::Standard => 50.,
            Self::Far => 80.,
            Self::VeryFar => 120.,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard (50)",
            Self::Far => "Far (80)",
            Self::VeryFar => "Very far (120)",
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Far => "far",
            Self::VeryFar => "very_far",
        }
    }
}

/// The renderer's optional enhancements, field for field
/// `renderer::GraphicsOptions { rim_lighting, anti_aliasing, shadows,
/// ambient_occlusion, bloom, bloom_intensity }`; [`GraphicsSettings::adapter`]
/// maps them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphicsSettings {
    pub rim_lighting: bool,
    pub anti_aliasing: AntiAliasing,
    pub shadows: Shadows,
    pub ambient_occlusion: bool,
    pub bloom: bool,
    /// re740: bloom strength, percent of the (softened) default; used while
    /// `bloom` is on. 0 adds no glow.
    pub bloom_intensity: u16,
    /// How much brighter than the install's own light caves, dungeons and
    /// halls are drawn, percent of the engine's lift
    /// (`weather::indoor_lift`); 0 is the original's light. The presets
    /// keep it.
    pub indoor_light: u16,
    /// re887: dynamic lighting (its own switch; the presets keep it).
    pub dynamic: DynamicLighting,
}
impl Default for GraphicsSettings {
    fn default() -> Self {
        Self {
            rim_lighting: false,
            anti_aliasing: AntiAliasing::Off,
            shadows: Shadows::Off,
            ambient_occlusion: false,
            bloom: false,
            bloom_intensity: renderer::DEFAULT_BLOOM_INTENSITY,
            indoor_light: DEFAULT_INDOOR_LIGHT,
            dynamic: DynamicLighting::default(),
        }
    }
}

impl GraphicsSettings {
    /// The renderer options these settings select (re695, the re693 adapter
    /// point). The viewer's `App::apply_graphics` applies them live, with the
    /// `FFXI_GFX_*` environment as per-feature overrides. The defaults map to
    /// `GraphicsOptions::default()`, all off: the renderer's original path.
    pub fn adapter(&self) -> renderer::GraphicsOptions {
        renderer::GraphicsOptions {
            rim_lighting: self.rim_lighting,
            anti_aliasing: match self.anti_aliasing {
                AntiAliasing::Off => renderer::AntiAliasing::Off,
                AntiAliasing::Fxaa => renderer::AntiAliasing::Fxaa,
            },
            // re887: one shadow map serves both rows; the higher wins.
            shadows: match self.shadows.max(self.dynamic.shadows_on()) {
                Shadows::Off => renderer::ShadowQuality::Off,
                Shadows::Low => renderer::ShadowQuality::Low,
                Shadows::High => renderer::ShadowQuality::High,
            },
            ambient_occlusion: self.ambient_occlusion,
            bloom: self.bloom,
            bloom_intensity: self.bloom_intensity,
            // The zones' own lamps light them as the original does, whether
            // or not the engine's dynamic lighting is on; its row turns
            // them off with the rest of it.
            local_lights: !self.dynamic.enabled || self.dynamic.local_lights,
            effect_lights: self.dynamic.enabled && self.dynamic.effect_lights,
            natural_light: self.dynamic.enabled && self.dynamic.natural_light,
            atmospherics: self.dynamic.enabled && self.dynamic.atmospherics,
            materials: self.dynamic.enabled && self.dynamic.materials,
            water: self.dynamic.enabled && self.dynamic.water,
            // re890: the strengths apply only while dynamic lighting is on
            // (else the renderer's defaults: the plain Shadows row keeps its
            // full darkness).
            light_strength: self.dynamic.tuned().light_strength,
            light_range: self.dynamic.tuned().light_range,
            effect_strength: self.dynamic.tuned().effect_strength,
            shadow_strength: self.dynamic.tuned().shadow_strength,
        }
    }
    /// True when every enhancement is off (the engine's own look). The bloom
    /// intensity is a fine-tune of bloom and does not count, nor do the
    /// dynamic lighting parts while its switch is off.
    pub fn is_original(&self) -> bool {
        self.toggles() == Self::default() && !self.dynamic.enabled
    }
    /// These settings with the bloom intensity and the dynamic lighting at
    /// their defaults: what a preset names.
    fn toggles(&self) -> Self {
        Self {
            bloom_intensity: renderer::DEFAULT_BLOOM_INTENSITY,
            indoor_light: DEFAULT_INDOOR_LIGHT,
            dynamic: DynamicLighting::default(),
            ..*self
        }
    }
}

/// A named set of enhancement toggles. `Custom` is any other combination.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Original,
    Balanced,
    High,
    Custom,
}
impl Preset {
    pub const CHOICES: [Preset; 3] = [Preset::Original, Preset::Balanced, Preset::High];
    pub fn label(self) -> &'static str {
        match self {
            Preset::Original => "Original (all off)",
            Preset::Balanced => "Balanced",
            Preset::High => "High",
            Preset::Custom => "Custom",
        }
    }
    pub fn graphics(self) -> Option<GraphicsSettings> {
        match self {
            Preset::Original => Some(GraphicsSettings::default()),
            Preset::Balanced => Some(GraphicsSettings {
                rim_lighting: true,
                anti_aliasing: AntiAliasing::Fxaa,
                shadows: Shadows::Low,
                ambient_occlusion: false,
                bloom: false,
                ..GraphicsSettings::default()
            }),
            Preset::High => Some(GraphicsSettings {
                rim_lighting: true,
                anti_aliasing: AntiAliasing::Fxaa,
                shadows: Shadows::High,
                ambient_occlusion: true,
                bloom: true,
                ..GraphicsSettings::default()
            }),
            Preset::Custom => None,
        }
    }
    /// The preset these toggles match (the bloom intensity is ignored).
    pub fn of(graphics: &GraphicsSettings) -> Preset {
        let toggles = graphics.toggles();
        Self::CHOICES
            .into_iter()
            .find(|p| p.graphics().as_ref() == Some(&toggles))
            .unwrap_or(Preset::Custom)
    }
}

// ---------------------------------------------------------------------------
// Weather and sky (re725)
// ---------------------------------------------------------------------------

/// How zone weather is presented (re725). Presentation only: weather never
/// reaches the authority, a save or an event outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WeatherEffects {
    /// No weather presentation: the engine's look before re725.
    Off,
    /// The original client's owned weather resources (weather lighting and
    /// sky gradient, precipitation, sun, moon, stars, clouds, lightning,
    /// ambient weather sounds and thunder) from the packaged owned weather
    /// cache, driven by the zone weather. The default since re731; a file
    /// without the key (older files) gets it too.
    #[default]
    Classic,
    /// Engine-authored GPU rain/snow, wet surfaces, lightning and fog,
    /// driven by the same zone weather.
    Modern,
}
impl WeatherEffects {
    pub const ALL: [WeatherEffects; 3] = [Self::Off, Self::Classic, Self::Modern];
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Classic => "Classic",
            Self::Modern => "Modern",
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Classic => "classic",
            Self::Modern => "modern",
        }
    }
}

/// How the sky is drawn (re725).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SkyStyle {
    /// The zone's own sky layer and the client's weather-tinted sky (the
    /// engine's sky path before re725).
    #[default]
    Classic,
    /// Engine-authored atmospheric scattering with raymarched volumetric
    /// clouds that follow the time of day and the zone weather.
    Modern,
}
impl SkyStyle {
    pub const ALL: [SkyStyle; 2] = [Self::Classic, Self::Modern];
    pub fn label(self) -> &'static str {
        match self {
            Self::Classic => "Classic",
            Self::Modern => "Modern",
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Modern => "modern",
        }
    }
}

/// The Modern sky's cloud pass cost (re725).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CloudQuality {
    Low,
    #[default]
    Medium,
    High,
}
impl CloudQuality {
    pub const ALL: [CloudQuality; 3] = [Self::Low, Self::Medium, Self::High];
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
    pub fn adapter(self) -> renderer::CloudQuality {
        match self {
            Self::Low => renderer::CloudQuality::Low,
            Self::Medium => renderer::CloudQuality::Medium,
            Self::High => renderer::CloudQuality::High,
        }
    }
}

/// Weather and sky choices (re725), stored in `[graphics]` beside the
/// enhancement toggles but independent of the quality presets. The defaults
/// are weather Classic (re731) and sky Classic: the original client's look.
/// re786: `baked_shading` draws the zone meshes' own vertex colours (the
/// client's look, on by default); off draws them with unit colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AtmosphereSettings {
    pub weather: WeatherEffects,
    pub sky: SkyStyle,
    pub clouds: CloudQuality,
    pub baked_shading: bool,
}
impl Default for AtmosphereSettings {
    fn default() -> Self {
        Self {
            weather: WeatherEffects::default(),
            sky: SkyStyle::default(),
            clouds: CloudQuality::default(),
            baked_shading: true,
        }
    }
}
impl AtmosphereSettings {
    /// True for weather Off and sky Classic: the engine's pre-re725 frame.
    pub fn is_original(&self) -> bool {
        self.weather == WeatherEffects::Off && self.sky == SkyStyle::Classic
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DisplayMode {
    #[default]
    Windowed,
    Borderless,
    Fullscreen,
}

/// The window the engine opens: 1280x720, windowed, vsync on by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplaySettings {
    pub resolution: (u32, u32),
    pub mode: DisplayMode,
    pub vsync: bool,
}
impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            resolution: DEFAULT_RESOLUTION,
            mode: DisplayMode::Windowed,
            vsync: true,
        }
    }
}
/// The window size the engine has always opened.
pub const DEFAULT_RESOLUTION: (u32, u32) = (1280, 720);
/// Offered window sizes (the saved value may be any other valid size).
pub const RESOLUTIONS: [(u32, u32); 8] = [
    (1024, 768),
    (1280, 720),
    (1366, 768),
    (1600, 900),
    (1920, 1080),
    (2560, 1440),
    (3440, 1440),
    (3840, 2160),
];

// ---------------------------------------------------------------------------
// Audio
// ---------------------------------------------------------------------------

/// Percent multipliers over the engine's existing stream volume (which F6/F7
/// and the Config panel still change). 100 everywhere is today's mix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioSettings {
    pub master: u8,
    pub music: u8,
    /// Authored cues and one-shot PCM (interface sounds, foley, emotes).
    pub effects: u8,
    /// The owned voice pool: action, ambience and spell voices.
    pub voice: u8,
}
impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            master: 100,
            music: 100,
            effects: 100,
            voice: 100,
        }
    }
}

// ---------------------------------------------------------------------------
// Controls
// ---------------------------------------------------------------------------

/// A field action whose key can be rebound. Every other key keeps its fixed
/// engine function and cannot be taken by a binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Action {
    MoveForward,
    MoveBack,
    MoveLeft,
    MoveRight,
    Autorun,
    WalkToggle,
    CameraLeft,
    CameraRight,
    CameraUp,
    CameraDown,
    RecentreCamera,
    CycleTarget,
    ClearTarget,
    LockOn,
    Interact,
    Engage,
    Strike,
    /// The large map of the area (`area_map`).
    Map,
    /// The chat line. T opens it too, whatever key this is.
    Chat,
}
impl Action {
    pub const ALL: [Action; 19] = [
        Action::MoveForward,
        Action::MoveBack,
        Action::MoveLeft,
        Action::MoveRight,
        Action::Autorun,
        Action::WalkToggle,
        Action::CameraLeft,
        Action::CameraRight,
        Action::CameraUp,
        Action::CameraDown,
        Action::RecentreCamera,
        Action::CycleTarget,
        Action::ClearTarget,
        Action::LockOn,
        Action::Interact,
        Action::Engage,
        Action::Strike,
        Action::Map,
        Action::Chat,
    ];
    /// The key the action has until the player chooses another.
    pub fn default_key(self) -> KeyCode {
        match self {
            Action::Strike => KeyCode::Backquote,
            Action::Chat => KeyCode::Space,
            _ => self.engine_key(),
        }
    }
    /// The engine key the action stands for, whatever key it is bound to.
    pub fn engine_key(self) -> KeyCode {
        match self {
            Action::MoveForward => KeyCode::KeyW,
            Action::MoveBack => KeyCode::KeyS,
            Action::MoveLeft => KeyCode::KeyA,
            Action::MoveRight => KeyCode::KeyD,
            Action::Autorun => KeyCode::KeyQ,
            Action::WalkToggle => KeyCode::Slash,
            Action::CameraLeft => KeyCode::ArrowLeft,
            Action::CameraRight => KeyCode::ArrowRight,
            Action::CameraUp => KeyCode::ArrowUp,
            Action::CameraDown => KeyCode::ArrowDown,
            Action::RecentreCamera => KeyCode::Home,
            Action::CycleTarget => KeyCode::Tab,
            Action::ClearTarget => KeyCode::Backspace,
            Action::LockOn => KeyCode::NumpadMultiply,
            Action::Interact => KeyCode::KeyE,
            Action::Engage => KeyCode::KeyC,
            Action::Strike => KeyCode::Space,
            Action::Map => KeyCode::KeyM,
            Action::Chat => KeyCode::KeyT,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Action::MoveForward => "Move forward",
            Action::MoveBack => "Move back",
            Action::MoveLeft => "Move left",
            Action::MoveRight => "Move right",
            Action::Autorun => "Autorun",
            Action::WalkToggle => "Walk/run toggle",
            Action::CameraLeft => "Camera left",
            Action::CameraRight => "Camera right",
            Action::CameraUp => "Camera up",
            Action::CameraDown => "Camera down",
            Action::RecentreCamera => "Recenter camera",
            Action::CycleTarget => "Cycle target",
            Action::ClearTarget => "Clear target",
            Action::LockOn => "Lock on / off",
            Action::Interact => "Talk / interact",
            Action::Engage => "Engage / disengage",
            Action::Strike => "Strike",
            Action::Map => "Large map",
            Action::Chat => "Open chat",
        }
    }
    /// The file key, e.g. `move_forward`.
    pub fn id(self) -> &'static str {
        match self {
            Action::MoveForward => "move_forward",
            Action::MoveBack => "move_back",
            Action::MoveLeft => "move_left",
            Action::MoveRight => "move_right",
            Action::Autorun => "autorun",
            Action::WalkToggle => "walk_toggle",
            Action::CameraLeft => "camera_left",
            Action::CameraRight => "camera_right",
            Action::CameraUp => "camera_up",
            Action::CameraDown => "camera_down",
            Action::RecentreCamera => "recenter_camera",
            Action::CycleTarget => "cycle_target",
            Action::ClearTarget => "clear_target",
            Action::LockOn => "lock_on",
            Action::Interact => "interact",
            Action::Engage => "engage",
            Action::Strike => "strike",
            Action::Map => "map",
            Action::Chat => "chat",
        }
    }
    fn from_id(id: &str) -> Option<Action> {
        Self::ALL.into_iter().find(|a| a.id() == id)
    }
}

/// Keys a binding may use: (code, file name, label).
const KEYS: &[(KeyCode, &str, &str)] = &[
    (KeyCode::KeyA, "A", "A"),
    (KeyCode::KeyC, "C", "C"),
    (KeyCode::KeyD, "D", "D"),
    (KeyCode::KeyE, "E", "E"),
    (KeyCode::KeyM, "M", "M"),
    (KeyCode::KeyQ, "Q", "Q"),
    (KeyCode::KeyR, "R", "R"),
    (KeyCode::KeyS, "S", "S"),
    (KeyCode::KeyW, "W", "W"),
    (KeyCode::Digit6, "6", "6"),
    (KeyCode::Digit7, "7", "7"),
    (KeyCode::Digit8, "8", "8"),
    (KeyCode::Digit9, "9", "9"),
    (KeyCode::Digit0, "0", "0"),
    (KeyCode::Minus, "Minus", "-"),
    (KeyCode::Equal, "Equal", "="),
    (KeyCode::BracketLeft, "BracketLeft", "["),
    (KeyCode::BracketRight, "BracketRight", "]"),
    (KeyCode::Backslash, "Backslash", "\\"),
    (KeyCode::Quote, "Quote", "'"),
    (KeyCode::Comma, "Comma", ","),
    (KeyCode::Period, "Period", "."),
    (KeyCode::Slash, "Slash", "/"),
    (KeyCode::Backquote, "Backquote", "`"),
    (KeyCode::Space, "Space", "Space"),
    (KeyCode::Tab, "Tab", "Tab"),
    (KeyCode::Backspace, "Backspace", "Backspace"),
    (KeyCode::Home, "Home", "Home"),
    (KeyCode::End, "End", "End"),
    (KeyCode::Insert, "Insert", "Insert"),
    (KeyCode::ArrowUp, "ArrowUp", "Up arrow"),
    (KeyCode::ArrowDown, "ArrowDown", "Down arrow"),
    (KeyCode::ArrowLeft, "ArrowLeft", "Left arrow"),
    (KeyCode::ArrowRight, "ArrowRight", "Right arrow"),
    (KeyCode::Numpad0, "Numpad0", "Numpad 0"),
    (KeyCode::Numpad1, "Numpad1", "Numpad 1"),
    (KeyCode::Numpad2, "Numpad2", "Numpad 2"),
    (KeyCode::Numpad3, "Numpad3", "Numpad 3"),
    (KeyCode::Numpad4, "Numpad4", "Numpad 4"),
    (KeyCode::Numpad5, "Numpad5", "Numpad 5"),
    (KeyCode::Numpad6, "Numpad6", "Numpad 6"),
    (KeyCode::Numpad8, "Numpad8", "Numpad 8"),
    (KeyCode::Numpad9, "Numpad9", "Numpad 9"),
    (KeyCode::NumpadAdd, "NumpadAdd", "Numpad +"),
    (KeyCode::NumpadMultiply, "NumpadMultiply", "Numpad *"),
    (KeyCode::NumpadDecimal, "NumpadDecimal", "Numpad ."),
];

/// Keys with a fixed engine function (menus, chat, saving, development
/// keys, alternates): a binding can never take them.
const RESERVED: &[(KeyCode, &str)] = &[
    (KeyCode::Enter, "Enter"),
    (KeyCode::NumpadEnter, "Numpad Enter"),
    (KeyCode::Escape, "Esc"),
    (KeyCode::PageUp, "Page Up"),
    (KeyCode::PageDown, "Page Down"),
    (KeyCode::Delete, "Delete"),
    (KeyCode::F1, "F1"),
    (KeyCode::F2, "F2"),
    (KeyCode::F3, "F3"),
    (KeyCode::F4, "F4"),
    (KeyCode::F5, "F5"),
    (KeyCode::F6, "F6"),
    (KeyCode::F7, "F7"),
    (KeyCode::F8, "F8"),
    (KeyCode::F9, "F9"),
    (KeyCode::F10, "F10"),
    (KeyCode::F11, "F11"),
    (KeyCode::F12, "F12"),
    (KeyCode::KeyB, "B"),
    (KeyCode::KeyF, "F"),
    (KeyCode::KeyG, "G"),
    (KeyCode::KeyH, "H"),
    (KeyCode::KeyI, "I"),
    (KeyCode::KeyJ, "J"),
    (KeyCode::KeyK, "K"),
    (KeyCode::KeyL, "L"),
    (KeyCode::KeyN, "N"),
    (KeyCode::KeyO, "O"),
    (KeyCode::KeyP, "P"),
    (KeyCode::KeyT, "T"),
    (KeyCode::KeyU, "U"),
    (KeyCode::KeyV, "V"),
    (KeyCode::KeyX, "X"),
    (KeyCode::KeyY, "Y"),
    (KeyCode::KeyZ, "Z"),
    (KeyCode::Digit1, "1"),
    (KeyCode::Digit2, "2"),
    (KeyCode::Digit3, "3"),
    (KeyCode::Digit4, "4"),
    (KeyCode::Digit5, "5"),
    (KeyCode::Semicolon, ";"),
    (KeyCode::Numpad7, "Numpad 7"),
    (KeyCode::NumpadDivide, "Numpad /"),
    (KeyCode::NumpadSubtract, "Numpad -"),
];

pub fn key_label(key: KeyCode) -> String {
    KEYS.iter()
        .find(|k| k.0 == key)
        .map(|k| k.2.to_owned())
        .or_else(|| RESERVED.iter().find(|k| k.0 == key).map(|k| k.1.to_owned()))
        .unwrap_or_else(|| format!("{key:?}"))
}
fn key_name(key: KeyCode) -> Option<&'static str> {
    KEYS.iter().find(|k| k.0 == key).map(|k| k.1)
}
fn key_from_name(name: &str) -> Option<KeyCode> {
    KEYS.iter().find(|k| k.1 == name).map(|k| k.0)
}

/// Why a key cannot be bound to an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conflict {
    /// Another bindable action already uses the key.
    Action(Action),
    /// The key has a fixed engine function.
    Reserved,
    /// Modifiers and other keys outside the offered set.
    Unsupported,
}

/// One key per bindable action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bindings {
    keys: [KeyCode; Action::ALL.len()],
}
impl Default for Bindings {
    fn default() -> Self {
        Self {
            keys: Action::ALL.map(Action::default_key),
        }
    }
}
impl Bindings {
    fn index(action: Action) -> usize {
        Action::ALL.iter().position(|a| *a == action).unwrap()
    }
    pub fn key(&self, action: Action) -> KeyCode {
        self.keys[Self::index(action)]
    }
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    /// Whether `key` may be bound to `action`.
    pub fn check(&self, action: Action, key: KeyCode) -> Result<(), Conflict> {
        if RESERVED.iter().any(|r| r.0 == key) {
            return Err(Conflict::Reserved);
        }
        if key_name(key).is_none() {
            return Err(Conflict::Unsupported);
        }
        match Action::ALL
            .into_iter()
            .find(|a| *a != action && self.key(*a) == key)
        {
            Some(other) => Err(Conflict::Action(other)),
            None => Ok(()),
        }
    }
    /// Bind `key` to `action` if that leaves no conflict.
    pub fn bind(&mut self, action: Action, key: KeyCode) -> Result<(), Conflict> {
        self.check(action, key)?;
        self.keys[Self::index(action)] = key;
        Ok(())
    }
    /// Bind `key` to `action`; the action that held it takes `action`'s old
    /// key, so the two exchange keys. Reserved keys are still refused.
    pub fn swap(&mut self, action: Action, key: KeyCode) -> Result<Option<Action>, Conflict> {
        match self.check(action, key) {
            Ok(()) => {
                self.keys[Self::index(action)] = key;
                Ok(None)
            }
            Err(Conflict::Action(other)) => {
                let old = self.key(action);
                self.keys[Self::index(other)] = old;
                self.keys[Self::index(action)] = key;
                Ok(Some(other))
            }
            Err(conflict) => Err(conflict),
        }
    }
    /// Bindings from before [`Action::Chat`]: Space, which was Strike's
    /// default, opens the chat line now, and Strike goes to its new default.
    /// A key the player gave to something else stays there.
    fn give_chat_a_key(&mut self) {
        let strike = Self::index(Action::Strike);
        if self.keys[strike] == KeyCode::Space {
            self.keys[strike] = Action::Strike.default_key();
        }
        for action in [Action::Strike, Action::Chat] {
            if self.check(action, self.key(action)).is_err() {
                let free = KEYS.iter().rev().map(|k| k.0);
                if let Some(key) = free.into_iter().find(|k| self.check(action, *k).is_ok()) {
                    self.keys[Self::index(action)] = key;
                }
            }
        }
    }
    /// The engine key a physical key stands for in the field. `None` means
    /// the key is swallowed: it is the default or the engine key of an action
    /// that is on another key. Keys with a fixed function pass, so T opens
    /// the chat line beside the key bound to it.
    pub fn translate(&self, physical: KeyCode) -> Option<KeyCode> {
        if let Some(action) = Action::ALL.into_iter().find(|a| self.key(*a) == physical) {
            return Some(action.engine_key());
        }
        let fixed = RESERVED.iter().any(|r| r.0 == physical);
        if !fixed
            && Action::ALL
                .into_iter()
                .any(|a| a.default_key() == physical || a.engine_key() == physical)
        {
            return None;
        }
        Some(physical)
    }
}

/// ENGINE-AUTHORED: the gamepad button that locks the camera on the target in
/// the field (Settings > Controls). The button gives up its usual field
/// action, except R3, which still recentres the camera while nothing is
/// targeted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PadLock {
    #[default]
    R3,
    L3,
    Lt,
    Lb,
    Back,
    Off,
}
impl PadLock {
    pub const ALL: [PadLock; 6] = [
        Self::R3,
        Self::L3,
        Self::Lt,
        Self::Lb,
        Self::Back,
        Self::Off,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::R3 => "R3 (right stick)",
            Self::L3 => "L3 (left stick)",
            Self::Lt => "LT",
            Self::Lb => "LB",
            Self::Back => "Back / View",
            Self::Off => "Off",
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::R3 => "r3",
            Self::L3 => "l3",
            Self::Lt => "lt",
            Self::Lb => "lb",
            Self::Back => "back",
            Self::Off => "off",
        }
    }
}

/// How Tab and the sub-target cursor choose targets (re719).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AutoTarget {
    /// Every direction around the player: nearest first, then outward by
    /// distance (the default).
    #[default]
    AnyDirection,
    /// The original client's rule: nearest in front of the player, then left
    /// to right across the view, only candidates in front of the camera.
    InView,
}
impl AutoTarget {
    pub const ALL: [AutoTarget; 2] = [AutoTarget::AnyDirection, AutoTarget::InView];
    pub fn label(self) -> &'static str {
        match self {
            AutoTarget::AnyDirection => "Any direction",
            AutoTarget::InView => "In view only",
        }
    }
    fn id(self) -> &'static str {
        match self {
            AutoTarget::AnyDirection => "any_direction",
            AutoTarget::InView => "in_view",
        }
    }
}

/// How Tab and the sub-target cursor weigh the actors they may take.
///
/// `Classic` is re719's two orders above, picked by [`AutoTarget`]. `Modern`
/// (the engine's, and the default for a new settings file) takes the closest
/// actor in front of the player: a candidate costs its distance plus a
/// penalty for how far off the middle of the view it stands, so what is in
/// front wins unless something beside or behind the camera is nearer by more
/// than that penalty. An actor behind the camera is still reachable — it is
/// last in the order instead of being dropped.
///
/// Stored as `target_system` under `[controls]`. A settings file written
/// before it exists has no such line and reads `Classic`, so a player's Tab
/// keeps behaving as it did; only a new file (or an explicit choice) takes
/// `Modern`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TargetSystem {
    /// re719's orders, chosen by [`AutoTarget`].
    Classic,
    /// Weighed by distance and view angle, any direction still reachable.
    #[default]
    Modern,
}
impl TargetSystem {
    pub const ALL: [TargetSystem; 2] = [Self::Modern, Self::Classic];
    pub fn label(self) -> &'static str {
        match self {
            Self::Classic => "Classic (front first)",
            Self::Modern => "Modern (weighed)",
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Modern => "modern",
        }
    }
}

/// ENGINE-AUTHORED: how far Tab and the `<st>` cursor reach for a target.
///
/// The install keeps no figure of its own for the field's selection reach, and
/// the authority's 50 units (`world_core::authority::TARGET_RANGE`, which this
/// setting never widens) is far enough that Tab took actors the player could
/// barely see. The three steps are the engine's choice; `Original` is the
/// authority's 50 units, so the widest step is exactly what the engine did
/// before the setting existed.
///
/// Stored as `target_range` under `[controls]`. A settings file written before
/// it exists has no such line and reads `Standard`, the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TargetRange {
    /// Close enough to be read at a glance.
    Close,
    /// The default: about a dozen body lengths.
    #[default]
    Standard,
    /// The authority's targeting range, 50 units.
    Original,
}
impl TargetRange {
    pub const ALL: [TargetRange; 3] = [Self::Close, Self::Standard, Self::Original];
    /// The reach in world units.
    pub fn units(self) -> f32 {
        match self {
            Self::Close => 12.,
            Self::Standard => 25.,
            Self::Original => world_core::authority::TARGET_RANGE,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Close => "Close (12)",
            Self::Standard => "Standard (25)",
            Self::Original => "Original (50)",
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::Close => "close",
            Self::Standard => "standard",
            Self::Original => "original",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlSettings {
    pub bindings: Bindings,
    /// Keyboard camera turn speed, percent of the original rate.
    pub camera_speed: u16,
    pub invert_x: bool,
    pub invert_y: bool,
    /// Mouse-drag orbit sensitivity, percent of the original rate.
    pub mouse_sensitivity: u16,
    /// re719: Tab / sub-target selection order (`TargetSystem::Classic`).
    pub auto_target: AutoTarget,
    /// Which of the two orders Tab / the sub-target cursor follow.
    pub target_system: TargetSystem,
    /// How far Tab and the sub-target cursor reach for a target.
    pub target_range: TargetRange,
    /// Whether Tab / Shift+Tab also lock the camera on the target they take
    /// (on by default, as the engine always did). Off, Tab only selects; a
    /// clicked name plate still locks. ENGINE-AUTHORED: the original
    /// client's Tab selects without locking and has a separate lock-on.
    pub tab_lock: bool,
    /// The gamepad button that locks the camera on the target.
    pub pad_lock: PadLock,
    /// re728: swing the camera behind the moving player (the original's
    /// auto-recentre, on by default).
    pub auto_recentre: bool,
    /// re728: camera smoothing, percent of the original's easing time
    /// (0 = none).
    pub camera_smoothing: u16,
    /// re728: the rest field of view in degrees; the default 57 stands for
    /// the original's focal value 350 (57.5°).
    pub field_of_view: u16,
    /// re743: gamepad stick deadzone, percent of full deflection.
    pub stick_deadzone: u16,
    /// re743: invert the right stick's vertical camera axis (the keyboard
    /// and mouse keep `invert_y`).
    pub stick_invert_y: bool,
}
impl Default for ControlSettings {
    fn default() -> Self {
        Self {
            bindings: Bindings::default(),
            camera_speed: 100,
            invert_x: false,
            invert_y: false,
            mouse_sensitivity: 100,
            auto_target: AutoTarget::AnyDirection,
            target_system: TargetSystem::Modern,
            target_range: TargetRange::Standard,
            tab_lock: true,
            pad_lock: PadLock::default(),
            auto_recentre: true,
            camera_smoothing: 100,
            field_of_view: FOV_DEFAULT,
            stick_deadzone: DEADZONE_DEFAULT,
            stick_invert_y: false,
        }
    }
}
impl ControlSettings {
    /// Scale and sign for the keyboard camera axes (yaw, height).
    pub fn camera_axes(&self) -> (f32, f32) {
        let s = f32::from(self.camera_speed) / 100.;
        (
            if self.invert_x { -s } else { s },
            if self.invert_y { -s } else { s },
        )
    }
    /// re728: the focal value (the original's zoom unit) for the rest field
    /// of view: f = 192 / tan(fov / 2), and exactly 350 at the default.
    pub fn rest_focal(&self) -> f32 {
        if self.field_of_view == FOV_DEFAULT {
            return 350.;
        }
        let half = (f32::from(self.field_of_view).to_radians() * 0.5).tan();
        (192. / half.max(1e-3)).clamp(242., 900.)
    }
    /// re728: the smoothing time scale (1 = the original's rates).
    pub fn smoothing(&self) -> f32 {
        f32::from(self.camera_smoothing) / 100.
    }
    /// Scale and sign for a mouse-drag delta (horizontal, vertical).
    pub fn mouse_axes(&self) -> (f32, f32) {
        let s = f32::from(self.mouse_sensitivity) / 100.;
        (
            if self.invert_x { -s } else { s },
            if self.invert_y { -s } else { s },
        )
    }
}

// ---------------------------------------------------------------------------
// Interface (the `[gameplay]` section; re693's "Gameplay & UI" page)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DamageNumbers {
    /// Follow `FFXI_DAMAGE_NUMBERS` (1 or 2 on; otherwise off), as before.
    #[default]
    Environment,
    Off,
    On,
}
impl DamageNumbers {
    /// Whether numbers show, given the environment's own answer.
    pub fn enabled(self, environment: bool) -> bool {
        match self {
            DamageNumbers::Environment => environment,
            DamageNumbers::Off => false,
            DamageNumbers::On => true,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BattleLogView {
    /// The chat panel opens on the battle log (the engine's start).
    #[default]
    Battle,
    Chat,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BattleLogWording {
    /// The original battle-message templates when the owned table is loaded.
    #[default]
    Original,
    /// The engine's authored lines, even with the owned table.
    Engine,
}

/// re820: which interface draws the field HUD. Classic is the owned
/// original layout; Modern is the engine-authored layer (`ui::modern`).
/// Presentation only: both read the same game state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum InterfaceStyle {
    #[default]
    Classic,
    Modern,
}
impl InterfaceStyle {
    pub const ALL: [InterfaceStyle; 2] = [Self::Classic, Self::Modern];
    pub fn label(self) -> &'static str {
        match self {
            Self::Classic => "Classic",
            Self::Modern => "Modern",
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Modern => "modern",
        }
    }
    /// The other style (the Insert key's toggle).
    pub fn toggled(self) -> Self {
        match self {
            Self::Classic => Self::Modern,
            Self::Modern => Self::Classic,
        }
    }
}

/// re837: what the Classic field shows besides the owned HUD. Retail (the
/// default) is the original field: party list, target, status icons and a
/// log that opens with new lines. Developer adds the engine's panels (the
/// objective/status panel, the self gauges and the terrain map open from
/// the start); F2 or the menu's Map opens the map in either.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FieldPanels {
    #[default]
    Retail,
    Developer,
}
impl FieldPanels {
    pub const ALL: [FieldPanels; 2] = [Self::Retail, Self::Developer];
    pub fn label(self) -> &'static str {
        match self {
            Self::Retail => "Retail",
            Self::Developer => "Developer",
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::Retail => "retail",
            Self::Developer => "developer",
        }
    }
    pub fn toggled(self) -> Self {
        match self {
            Self::Retail => Self::Developer,
            Self::Developer => Self::Retail,
        }
    }
}

/// re868: the font every text painter draws with. re908: three choices;
/// re913: two. Engine, shown "Engine (sharp)" and the default, is the
/// bundled outline font (Fira Sans Condensed, SIL OFL) rasterised at the
/// screen's size with a screen-resolution outline (`ui::font::outline`),
/// the HUD's sprite text included. Game, shown "Classic (game)", is the
/// original assets: the client's own font and HUD sprites from the owned
/// install, as stored at 1:1 and rebuilt clean above it (re913,
/// `ui::font::sharp::Look::Clean`). re908-re912's third choice, "Classic
/// (smoothed)" (re872's traced rebuild), is merged into Classic (game):
/// its `smoothed` reads as Game.
///
/// Stored in `interface.toml` only, under `text_font` (`engine` / `game`);
/// a file without it (every file before re908) reads Engine, whatever its
/// `ui_font` says (old builds wrote `ui_font = "game"` as their default).
/// `ui_font` is still written for builds re868-re907: `game` for Game,
/// `engine` (their traced font) otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TextFont {
    #[default]
    Engine,
    Game,
}
impl TextFont {
    /// The menu's order.
    pub const ALL: [TextFont; 2] = [Self::Engine, Self::Game];
    pub fn label(self) -> &'static str {
        match self {
            Self::Engine => "Engine (sharp)",
            Self::Game => "Classic (game)",
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::Engine => "engine",
            Self::Game => "game",
        }
    }
    /// The `ui_font` value for builds re868-re907.
    fn legacy_id(self) -> &'static str {
        match self {
            Self::Game => "game",
            Self::Engine => "engine",
        }
    }
    /// How `ui::font` draws this choice.
    pub fn mode(self) -> ui::font::TextMode {
        match self {
            Self::Engine => ui::font::TextMode::Outline,
            Self::Game => ui::font::TextMode::Game,
        }
    }
    /// The next choice in the menu's order.
    pub fn toggled(self) -> Self {
        match self {
            Self::Engine => Self::Game,
            Self::Game => Self::Engine,
        }
    }
}

/// re912: how the outline font's HUD figures are drawn with Text font =
/// Engine (sharp): Upright (the default) or Italic. Italic takes the heavy
/// figures ([`ui::font::Style::Figure`]: the Modern HP/MP/TP gauge values
/// and the damage and heal numbers) from SemiBold to SemiBold Italic and
/// the plain ones ([`ui::font::Style::Numeral`]: the Modern experience,
/// party and target numbers, recasts, item counts, moon and gil) from
/// Regular to Italic. No effect with the Classic fonts. Stored in
/// `interface.toml` only, as `figure_style = "italic"` and only when Italic
/// is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FigureStyle {
    #[default]
    Upright,
    Italic,
}
impl FigureStyle {
    /// The menu's order.
    pub const ALL: [FigureStyle; 2] = [Self::Upright, Self::Italic];
    pub fn label(self) -> &'static str {
        match self {
            Self::Upright => "Upright",
            Self::Italic => "Italic",
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::Upright => "upright",
            Self::Italic => "italic",
        }
    }
    /// Whether `ui::font::outline` draws the italic figure cut.
    pub fn italic(self) -> bool {
        self == Self::Italic
    }
}

/// Which way the field maps (the Modern round map and the Classic map)
/// turn: north up (the default, as before), or turned so that where the
/// camera looks, or where the character faces, is up. Stored in
/// `interface.toml` only, as `minimap_rotation`, and only when not north up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MinimapRotation {
    #[default]
    North,
    Camera,
    Facing,
}
impl MinimapRotation {
    /// The menu's order.
    pub const ALL: [MinimapRotation; 3] = [Self::North, Self::Camera, Self::Facing];
    pub fn label(self) -> &'static str {
        match self {
            Self::North => "North up",
            Self::Camera => "Turn with camera",
            Self::Facing => "Turn with facing",
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::North => "north",
            Self::Camera => "camera",
            Self::Facing => "facing",
        }
    }
}

/// The thin lines in the world that show who is after whom
/// (ENGINE-AUTHORED). Stored in `interface.toml` only, as `target_lines`, and
/// only when not the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TargetLines {
    /// From each monster in a fight to the one it is after.
    #[default]
    Monsters,
    /// Those, and one from the player to the target.
    Both,
    Off,
}
impl TargetLines {
    /// The menu's order.
    pub const ALL: [TargetLines; 3] = [Self::Monsters, Self::Both, Self::Off];
    pub fn label(self) -> &'static str {
        match self {
            Self::Monsters => "Monsters",
            Self::Both => "Monsters and you",
            Self::Off => "Off",
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::Monsters => "monsters",
            Self::Both => "both",
            Self::Off => "off",
        }
    }
}

/// When the Classic interface's hotbar shows (ENGINE-AUTHORED). Always is
/// the default (the macro palette, not the bar, is what shows while Ctrl
/// or Alt is held); Held shows it only while Ctrl or Alt is held, and
/// while the HUD layout editor or a list for filling its slots is open;
/// its slots run on their number keys whether it shows or not. Stored in
/// `interface.toml` only, as `classic_hotbar`, and only when not the
/// default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum HotbarShown {
    /// No hotbar: the fixed action keys only.
    Off,
    #[default]
    Always,
    Held,
}
impl HotbarShown {
    /// The menu's order.
    pub const ALL: [HotbarShown; 3] = [Self::Off, Self::Always, Self::Held];
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Always => "Always",
            Self::Held => "Ctrl or Alt held",
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Always => "always",
            Self::Held => "held",
        }
    }
    /// The bar is on (its keys run, whether it shows or not).
    pub fn on(self) -> bool {
        self != Self::Off
    }
}

/// re896: the field map's view range (the Modern round map and the
/// Classic terrain map share it). Default is each style's own (Classic
/// 64 m, Modern 96 m, as before re896); the wheel over the map or
/// Ctrl+Page Up/Down steps through [`MinimapRange::STEPS`]. Stored in
/// `interface.toml` only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MinimapRange {
    #[default]
    Default,
    /// Metres across the map, one of [`MINIMAP_METRES`].
    Metres(u16),
    /// The whole area (its walkable ground's extent).
    Area,
}
/// re896: the map ranges in metres across, nearest first.
pub const MINIMAP_METRES: [u16; 6] = [32, 64, 96, 128, 192, 256];
impl MinimapRange {
    /// Every step the zoom passes through, nearest first; Area is last.
    pub const STEPS: [MinimapRange; 7] = [
        Self::Metres(32),
        Self::Metres(64),
        Self::Metres(96),
        Self::Metres(128),
        Self::Metres(192),
        Self::Metres(256),
        Self::Area,
    ];
    /// The range actually shown: Default is the style's own.
    pub fn resolve(self, modern: bool) -> Self {
        match self {
            Self::Default => Self::Metres(if modern { 96 } else { 64 }),
            other => other,
        }
    }
    /// One step out (`out`, wider) or in from the range shown; the ends
    /// stay (32 m nearest, the whole area widest).
    pub fn zoomed(self, modern: bool, out: bool) -> Self {
        let now = self.resolve(modern);
        let i = Self::STEPS.iter().position(|s| *s == now).unwrap_or(1);
        let j = if out {
            (i + 1).min(Self::STEPS.len() - 1)
        } else {
            i.saturating_sub(1)
        };
        Self::STEPS[j]
    }
    /// Metres across (`None`: the whole area).
    pub fn metres(self, modern: bool) -> Option<f32> {
        match self.resolve(modern) {
            Self::Metres(m) => Some(f32::from(m)),
            _ => None,
        }
    }
    pub fn label(self) -> String {
        match self {
            Self::Default => "Style default".into(),
            Self::Metres(m) => format!("{m} m"),
            Self::Area => "Whole area".into(),
        }
    }
    fn id(self) -> String {
        match self {
            Self::Default => "default".into(),
            Self::Metres(m) => m.to_string(),
            Self::Area => "area".into(),
        }
    }
    fn from_id(id: &str) -> Option<Self> {
        match id {
            "default" => Some(Self::Default),
            "area" => Some(Self::Area),
            _ => id
                .parse::<u16>()
                .ok()
                .filter(|m| MINIMAP_METRES.contains(m))
                .map(Self::Metres),
        }
    }
    /// The Settings row's choices: Default, then every step.
    pub fn choices() -> [Self; 8] {
        let mut all = [Self::Default; 8];
        all[1..].copy_from_slice(&Self::STEPS);
        all
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameplaySettings {
    /// re820; a file without the key (every older file) reads Classic.
    pub interface: InterfaceStyle,
    /// re837: kept in `interface.toml` only (never in `settings.toml`).
    pub field_panels: FieldPanels,
    pub damage_numbers: DamageNumbers,
    pub name_plates: bool,
    /// A monster's level beside its name ("Walking Sapling Lv. 4"), on its
    /// name plate and in the target window (ENGINE-AUTHORED; on by default).
    pub enemy_levels: bool,
    /// HUD window scale, percent of the display scale.
    pub hud_scale: u16,
    pub battle_log_view: BattleLogView,
    pub battle_log_wording: BattleLogWording,
    /// re695: Esc during a cutscene offers to skip it (the script still runs
    /// to its end headless; choices are still asked).
    pub cutscene_skip: bool,
    /// re695: offer the skip only for cutscenes this character has seen.
    pub skip_seen_only: bool,
    /// re843: the Classic log's most open rows (1..=8; in `interface.toml`).
    pub log_lines: u8,
    /// re843: seconds the Classic log stays open after its newest line, one
    /// of [`LOG_HOLDS`] (0: always open; in `interface.toml`).
    pub log_hold: u16,
    /// The log's text size in percent, both styles
    /// (`ui::placement::LOG_TEXT`; in `interface.toml` only).
    pub log_text: u8,
    /// The log's colours by the kind of line, both styles (in
    /// `interface.toml` only).
    pub log_colours: Colours,
    /// re868: the text font (in `interface.toml` only).
    pub text_font: TextFont,
    /// re912: the HUD figures' and damage numbers' cut with the outline
    /// font (in `interface.toml` only).
    pub figure_style: FigureStyle,
    /// re896: the field map's view range (in `interface.toml` only).
    pub minimap_range: MinimapRange,
    /// Which way the field maps turn (in `interface.toml` only).
    pub minimap_rotation: MinimapRotation,
    /// re900: bare Insert switches Classic/Modern in the field, as before
    /// re900 (off: Ctrl+Insert, away from Home; in `interface.toml` only).
    pub bare_insert: bool,
    /// Classic windows in the engine's own layouts (off: the client's
    /// windows and parts where the owned art has them; in `interface.toml`
    /// only).
    pub engine_windows: bool,
    /// The Classic interface's hotbar and when it shows (ENGINE-AUTHORED;
    /// always shown by default; in `interface.toml` only). Modern always
    /// has its own.
    pub classic_hotbar: HotbarShown,
    /// Modern's Ctrl and Alt hotbar rows (ENGINE-AUTHORED; shown by
    /// default; in `interface.toml` only).
    pub hotbar_rows: bool,
    /// The lines from monsters to the ones they are after (in
    /// `interface.toml` only).
    pub target_lines: TargetLines,
    /// The dotted lines across an area's exits (ENGINE-AUTHORED; shown by
    /// default; in `interface.toml` only).
    pub exit_lines: bool,
}

/// re843: the log hold choices in seconds (0 = always open; 15 is re837's).
pub const LOG_HOLDS: [u16; 6] = [5, 10, 15, 30, 60, 0];
impl Default for GameplaySettings {
    fn default() -> Self {
        Self {
            interface: InterfaceStyle::Classic,
            field_panels: FieldPanels::Retail,
            damage_numbers: DamageNumbers::Environment,
            name_plates: true,
            enemy_levels: true,
            hud_scale: 100,
            battle_log_view: BattleLogView::Battle,
            battle_log_wording: BattleLogWording::Original,
            cutscene_skip: true,
            skip_seen_only: false,
            log_lines: 8,
            log_hold: 15,
            log_text: 100,
            log_colours: Colours::default(),
            text_font: TextFont::Engine,
            figure_style: FigureStyle::Upright,
            minimap_range: MinimapRange::Default,
            minimap_rotation: MinimapRotation::North,
            bare_insert: false,
            engine_windows: false,
            classic_hotbar: HotbarShown::Always,
            hotbar_rows: true,
            target_lines: TargetLines::Monsters,
            exit_lines: true,
        }
    }
}
impl GameplaySettings {
    pub fn hud_factor(&self) -> f32 {
        f32::from(self.hud_scale) / 100.
    }
    /// re843: the Classic log's rows and hold in ticks (`None`: always
    /// open), for `ui::field::LogCollapse::update_with`.
    pub fn log_policy(&self) -> (usize, Option<u64>) {
        let rows = usize::from(self.log_lines.clamp(1, 8));
        let hold = (self.log_hold > 0).then(|| u64::from(self.log_hold) * 60);
        (rows, hold)
    }
}

// ---------------------------------------------------------------------------
// Gameplay rates (re754)
// ---------------------------------------------------------------------------

/// re754: the enemy difficulty presets over the enemy damage percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
    VeryHard,
    /// An enemy damage percent that is not a preset's.
    Custom,
}
impl Difficulty {
    pub const CHOICES: [Difficulty; 4] = [
        Difficulty::Easy,
        Difficulty::Normal,
        Difficulty::Hard,
        Difficulty::VeryHard,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Easy => "Easy",
            Difficulty::Normal => "Normal",
            Difficulty::Hard => "Hard",
            Difficulty::VeryHard => "Very Hard",
            Difficulty::Custom => "Custom",
        }
    }
    /// The preset's enemy damage percent.
    pub fn enemy_damage(self) -> Option<u16> {
        match self {
            Difficulty::Easy => Some(50),
            Difficulty::Normal => Some(100),
            Difficulty::Hard => Some(150),
            Difficulty::VeryHard => Some(200),
            Difficulty::Custom => None,
        }
    }
    pub fn of(enemy_damage: u16) -> Difficulty {
        Difficulty::CHOICES
            .into_iter()
            .find(|d| d.enemy_damage() == Some(enemy_damage))
            .unwrap_or(Difficulty::Custom)
    }
}

/// re754: the player's gameplay rates, whole percents (100 = today's play).
/// The host owns them: `session_rules` is handed to it as session
/// configuration and it clamps each value (`world_core::session_rules`).
/// Global for the install (this file), never saved with a character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RulesSettings {
    pub experience: u16,
    pub drops: u16,
    pub gil: u16,
    /// Enemy damage percent; the Difficulty row picks presets of it.
    pub enemy_damage: u16,
    /// re809: ordinary enemies' maximum HP percent.
    pub enemy_hp: u16,
    /// re809: notorious monsters' maximum HP percent.
    pub nm_hp: u16,
    pub movement: u16,
    /// Share of a field enemy's respawn wait kept.
    pub respawn: u16,
    /// re760: combat skill-up rate (re876: and the crafts' skill-up
    /// chance).
    pub skill_ups: u16,
    /// re774: field monster aggression and linking (on, as in the
    /// original game).
    pub aggression: bool,
    /// re775: LandSandBoat's song, ninja tool, guild and other resident
    /// shops (`world_core::lsb_shops`).
    pub retail_shops: bool,
    /// re775: the single-player Auction House (engine policy).
    pub auction_house: bool,
    /// re877: the crafts' combined limit past 70.0 (None: all crafts to
    /// 110, the default; user decision 2026-11-26). Written as the
    /// [`CRAFT_LIMIT_DIRECTIVE`] line, which builds before re877 read as a
    /// comment.
    pub craft_limit: world_core::crafting::CraftLimit,
    /// Whether an advanced job must be earned by its original quest
    /// (`world_core::quest_log`; on by default, off: every job is open).
    pub job_quests: bool,
    /// Whether the F2 map of an area that has a map of its own needs that
    /// map (`world_core::map_vendors`; off: every area's map shows).
    pub owned_maps: bool,
    /// The share of a job ability's wait that is kept (percent).
    pub ability_wait: u16,
    /// Whether a monster that carries no gil pays some anyway.
    pub all_gil: bool,
    /// How many seconds a skillchain stays open to magic bursts.
    pub burst_window: u16,
    /// How often notorious monsters come up.
    pub nm_spawns: world_core::area_combat::NmSpawns,
    /// Whether Wide Scan names the placeholders of notorious monsters.
    pub mark_placeholders: bool,
    /// Whether F5 and the game menu's Save wait until the character rests.
    pub save_resting: bool,
    /// Minutes between automatic saves (0: none; [`AUTOSAVE_MINUTES`]).
    pub autosave: u16,
    /// re916: the fishing daily limit (None by default). Written as the
    /// [`FISHING_LIMIT_DIRECTIVE`] line, which older builds read as a
    /// comment.
    pub fishing_limit: world_core::fishing::FatigueLimit,
}
/// re916: the `[rules]` line that carries the fishing daily limit, written
/// only when not the default (as [`CRAFT_LIMIT_DIRECTIVE`]).
pub const FISHING_LIMIT_DIRECTIVE: &str = "#! fishing_limit";
/// re877: the `[rules]` line that carries the craft skill limit. It starts
/// with `#`, so builds before re877 (whose parser refuses unknown keys)
/// read it as a comment and load the file unchanged; it is written only
/// when the limit is not the default (a default file stays byte-identical
/// to v126's).
pub const CRAFT_LIMIT_DIRECTIVE: &str = "#! craft_limit";
/// The job quests' line in `settings.toml`, a directive like the craft
/// limit's: written only when on, and a comment to older builds.
pub const JOB_QUESTS_DIRECTIVE: &str = "#! job_quests";
/// The owned maps' line, a directive like the job quests'.
pub const OWNED_MAPS_DIRECTIVE: &str = "#! owned_maps";
/// The job abilities' wait, a directive like the job quests': written only
/// when not 100, and a comment to older builds.
pub const ABILITY_WAIT_DIRECTIVE: &str = "#! ability_wait";
/// The magic burst window, likewise written only when not the default.
pub const BURST_WINDOW_DIRECTIVE: &str = "#! burst_window";
/// The notorious monster spawns, likewise written only when not the default.
pub const NM_SPAWNS_DIRECTIVE: &str = "#! nm_spawns";
/// Wide Scan's placeholder marks, likewise written only when off.
pub const MARK_PLACEHOLDERS_DIRECTIVE: &str = "#! mark_placeholders";
/// Gil from every monster, likewise written only when on.
pub const ALL_GIL_DIRECTIVE: &str = "#! all_gil";
/// Manual saves only while resting, likewise written only when on.
pub const SAVE_RESTING_DIRECTIVE: &str = "#! save_resting";
/// The automatic saves, likewise written only when not the default.
pub const AUTOSAVE_DIRECTIVE: &str = "#! autosave";
/// The automatic saves' choices, in minutes (0: off).
pub const AUTOSAVE_MINUTES: [u16; 6] = [0, 2, 5, 10, 15, 30];
impl Default for RulesSettings {
    fn default() -> Self {
        Self {
            experience: 100,
            drops: 100,
            gil: 100,
            enemy_damage: 100,
            enemy_hp: 100,
            nm_hp: 100,
            movement: 100,
            respawn: 100,
            skill_ups: 100,
            aggression: true,
            retail_shops: true,
            auction_house: true,
            craft_limit: world_core::crafting::CraftLimit::None,
            // On, as in the original game: an advanced job is earned.
            job_quests: true,
            owned_maps: false,
            ability_wait: 100,
            all_gil: false,
            // The original game's.
            burst_window: 10,
            nm_spawns: world_core::area_combat::NmSpawns::Standard,
            mark_placeholders: true,
            save_resting: false,
            autosave: 5,
            fishing_limit: world_core::fishing::FatigueLimit::None,
        }
    }
}
impl RulesSettings {
    /// The rule set the host receives.
    pub fn session_rules(&self) -> world_core::session_rules::Rules {
        world_core::session_rules::Rules::new(
            self.experience,
            self.drops,
            self.gil,
            self.enemy_damage,
            self.movement,
            self.respawn,
            self.skill_ups,
        )
        .with_hp(self.enemy_hp, self.nm_hp)
        .with_aggression(self.aggression)
        .with_services(self.retail_shops, self.auction_house)
        .with_craft_limit(self.craft_limit)
        .with_fishing_limit(self.fishing_limit)
        .with_job_quests(self.job_quests)
        .with_owned_maps(self.owned_maps)
        .with_ability_wait(self.ability_wait)
        .with_all_gil(self.all_gil)
        .with_burst_window(self.burst_window)
        .with_nm_spawns(self.nm_spawns)
    }
    pub fn difficulty(&self) -> Difficulty {
        Difficulty::of(self.enemy_damage)
    }
}
/// re754: experience, drop and gil rate steps (percent), 0.5x to 10x; re760
/// the skill-up rate's too.
pub const RATE_STEPS: [u16; 12] = [50, 75, 100, 125, 150, 200, 250, 300, 400, 500, 750, 1000];
/// re754: enemy damage percent (Custom difficulty), 0.5x to 3x.
pub const ENEMY_DAMAGE_RANGE: (u16, u16, u16) = (50, 300, 25);
/// re809: enemy and notorious monster HP percent, 0.25x to 5x.
pub const ENEMY_HP_RANGE: (u16, u16, u16) = (25, 500, 25);
/// re754: player movement speed percent, 0.5x to 2x.
pub const MOVEMENT_RANGE: (u16, u16, u16) = (50, 200, 10);
/// re754: field enemy respawn wait kept, percent.
pub const RESPAWN_RANGE: (u16, u16, u16) = (25, 100, 25);
pub const ABILITY_WAIT_RANGE: (u16, u16, u16) = (10, 100, 10);
/// The magic burst window, seconds.
pub const BURST_WINDOW_RANGE: (u16, u16, u16) = (3, 30, 1);
/// The next or previous rate step (an off-table value moves to its nearest
/// step in that direction).
pub fn rate_step(value: u16, forward: bool) -> u16 {
    if forward {
        RATE_STEPS
            .into_iter()
            .find(|s| *s > value)
            .unwrap_or(RATE_STEPS[RATE_STEPS.len() - 1])
    } else {
        RATE_STEPS
            .into_iter()
            .rev()
            .find(|s| *s < value)
            .unwrap_or(RATE_STEPS[0])
    }
}
/// A percent shown as a rate: 100 -> "1x", 150 -> "1.5x", 75 -> "0.75x".
pub fn rate_label(percent: u16) -> String {
    let whole = percent / 100;
    let part = percent % 100;
    if part == 0 {
        format!("{whole}x")
    } else if part.is_multiple_of(10) {
        format!("{whole}.{}x", part / 10)
    } else {
        format!("{whole}.{part:02}x")
    }
}

// ---------------------------------------------------------------------------
// The whole file
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Settings {
    pub display: DisplaySettings,
    pub graphics: GraphicsSettings,
    /// Weather and sky (re725), serialized in `[graphics]`.
    pub atmosphere: AtmosphereSettings,
    /// How far other actors are drawn, serialized in `[graphics]` as
    /// [`DRAW_DISTANCE_DIRECTIVE`].
    pub draw_distance: DrawDistance,
    pub audio: AudioSettings,
    pub controls: ControlSettings,
    pub gameplay: GameplaySettings,
    /// re754: gameplay rates, serialized in `[rules]`.
    pub rules: RulesSettings,
}

pub const VOLUME_RANGE: (u16, u16, u16) = (0, 100, 5);
pub const CAMERA_SPEED_RANGE: (u16, u16, u16) = (25, 300, 25);
pub const MOUSE_RANGE: (u16, u16, u16) = (25, 300, 25);
/// re728: camera smoothing percent (0 = none, 100 = the original).
pub const SMOOTHING_RANGE: (u16, u16, u16) = (0, 200, 25);
/// re728: the rest field of view in degrees (the zoom band is 24°..77°).
pub const FOV_RANGE: (u16, u16, u16) = (45, 75, 3);
/// re728: the default rest field of view (the original's 57.5°).
pub const FOV_DEFAULT: u16 = 57;
/// re743: gamepad stick deadzone percent.
pub const DEADZONE_RANGE: (u16, u16, u16) = (5, 50, 5);
/// re743: the default stick deadzone (a common resting drift allowance).
pub const DEADZONE_DEFAULT: u16 = 20;
pub const HUD_SCALE_RANGE: (u16, u16, u16) = (75, 150, 5);
/// re740: bloom intensity percent (100 = the softened default).
pub const BLOOM_INTENSITY_RANGE: (u16, u16, u16) = (0, renderer::MAX_BLOOM_INTENSITY, 10);

/// Indoor light percent (100 = the engine's lift, 0 = the original).
pub const INDOOR_LIGHT_RANGE: (u16, u16, u16) = (0, 300, 25);
pub const DEFAULT_INDOOR_LIGHT: u16 = 100;
/// The indoor light's line in [graphics], written only when it is not the
/// default and as a comment, so builds before it read the file.
pub const INDOOR_LIGHT_DIRECTIVE: &str = "#! indoor_light";

/// What loading found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loaded {
    pub settings: Settings,
    /// Set when defaults were used for a reason the player should know.
    pub notice: Option<String>,
}

/// Read `root/settings.toml`. A missing file is silent defaults; anything
/// unreadable, old, newer or invalid is defaults plus a notice.
pub fn load(root: &Path) -> Loaded {
    let mut loaded = load_main(root);
    if let Some(text) = load_interface(root) {
        if let Some(style) = parse_interface(&text) {
            loaded.settings.gameplay.interface = style;
        }
        if let Some(panels) = parse_field_panels(&text) {
            loaded.settings.gameplay.field_panels = panels;
        }
        let (lines, hold) = parse_log_settings(&text);
        if let Some(lines) = lines {
            loaded.settings.gameplay.log_lines = lines;
        }
        if let Some(hold) = hold {
            loaded.settings.gameplay.log_hold = hold;
        }
        if let Some(size) = parse_log_text(&text) {
            loaded.settings.gameplay.log_text = size;
        }
        loaded.settings.gameplay.log_colours = parse_log_colours(&text);
        if let Some(font) = parse_text_font(&text) {
            loaded.settings.gameplay.text_font = font;
        }
        if let Some(style) = parse_figure_style(&text) {
            loaded.settings.gameplay.figure_style = style;
        }
        if let Some(range) = parse_minimap_range(&text) {
            loaded.settings.gameplay.minimap_range = range;
        }
        if let Some(rotation) = parse_minimap_rotation(&text) {
            loaded.settings.gameplay.minimap_rotation = rotation;
        }
        if let Some(bare) = parse_bare_insert(&text) {
            loaded.settings.gameplay.bare_insert = bare;
        }
        if let Some(engine) = parse_engine_windows(&text) {
            loaded.settings.gameplay.engine_windows = engine;
        }
        if let Some(shown) = parse_classic_hotbar(&text) {
            loaded.settings.gameplay.classic_hotbar = shown;
        }
        if let Some(on) = parse_hotbar_rows(&text) {
            loaded.settings.gameplay.hotbar_rows = on;
        }
        if let Some(lines) = parse_target_lines(&text) {
            loaded.settings.gameplay.target_lines = lines;
        }
        if let Some(on) = parse_exit_lines(&text) {
            loaded.settings.gameplay.exit_lines = on;
        }
    }
    loaded
}

fn load_main(root: &Path) -> Loaded {
    let path = path_in(root);
    match std::fs::read(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Loaded {
            settings: Settings::default(),
            notice: None,
        },
        Err(e) => fallback(format!("{FILE_NAME} could not be read ({e})")),
        Ok(bytes) if bytes.len() > 64 * 1024 => {
            fallback(format!("{FILE_NAME} is larger than 64 KiB"))
        }
        Ok(bytes) => match String::from_utf8(bytes) {
            Err(_) => fallback(format!("{FILE_NAME} is not UTF-8 text")),
            Ok(text) => match parse(&text) {
                Ok(settings) => Loaded {
                    settings,
                    notice: None,
                },
                Err(reason) => fallback(format!("{FILE_NAME} {reason}")),
            },
        },
    }
}
fn fallback(reason: String) -> Loaded {
    Loaded {
        settings: Settings::default(),
        notice: Some(format!("{reason}; using default settings.")),
    }
}

/// Write `root/settings.toml` atomically (temporary file, then rename).
pub fn save(root: &Path, settings: &Settings) -> Result<PathBuf, String> {
    std::fs::create_dir_all(root).map_err(|e| format!("Create {}: {e}", root.display()))?;
    let path = path_in(root);
    let temp = root.join(format!("{FILE_NAME}.tmp"));
    std::fs::write(&temp, serialize(settings))
        .map_err(|e| format!("Write {}: {e}", temp.display()))?;
    std::fs::rename(&temp, &path).map_err(|e| format!("Replace {}: {e}", path.display()))?;
    let side = root.join(INTERFACE_FILE_NAME);
    let side_temp = root.join(format!("{INTERFACE_FILE_NAME}.tmp"));
    std::fs::write(&side_temp, serialize_interface_file(&settings.gameplay))
        .map_err(|e| format!("Write {}: {e}", side_temp.display()))?;
    std::fs::rename(&side_temp, &side).map_err(|e| format!("Replace {}: {e}", side.display()))?;
    Ok(path)
}

fn on_off(v: bool) -> &'static str {
    if v {
        "true"
    } else {
        "false"
    }
}
fn aa_name(v: AntiAliasing) -> &'static str {
    match v {
        AntiAliasing::Off => "off",
        AntiAliasing::Fxaa => "fxaa",
    }
}
fn shadows_name(v: Shadows) -> &'static str {
    match v {
        Shadows::Off => "off",
        Shadows::Low => "low",
        Shadows::High => "high",
    }
}
fn mode_name(v: DisplayMode) -> &'static str {
    match v {
        DisplayMode::Windowed => "windowed",
        DisplayMode::Borderless => "borderless",
        DisplayMode::Fullscreen => "fullscreen",
    }
}
fn numbers_name(v: DamageNumbers) -> &'static str {
    match v {
        DamageNumbers::Environment => "environment",
        DamageNumbers::Off => "off",
        DamageNumbers::On => "on",
    }
}

/// The file text for `settings`.
pub fn serialize(s: &Settings) -> String {
    let mut out = String::new();
    out.push_str(
        "# Tears of Altana Offline settings: presentation, input and gameplay rates; never part of a save.\n",
    );
    out.push_str(&format!("version = {VERSION}\n\n[display]\n"));
    out.push_str(&format!(
        "resolution = \"{}x{}\"\nmode = \"{}\"\nvsync = {}\n\n[graphics]\n",
        s.display.resolution.0,
        s.display.resolution.1,
        mode_name(s.display.mode),
        on_off(s.display.vsync)
    ));
    // Draw distance rides a directive line older builds read as a comment.
    out.push_str(&format!(
        "{DRAW_DISTANCE_DIRECTIVE} = \"{}\"\n",
        s.draw_distance.id()
    ));
    let g = &s.graphics;
    out.push_str(&format!(
        "rim_lighting = {}\nanti_aliasing = \"{}\"\nshadows = \"{}\"\nambient_occlusion = {}\nbloom = {}\nbloom_intensity = {}\nweather = \"{}\"\nsky = \"{}\"\ncloud_quality = \"{}\"\nbaked_shading = {}\n",
        on_off(g.rim_lighting),
        aa_name(g.anti_aliasing),
        shadows_name(g.shadows),
        on_off(g.ambient_occlusion),
        on_off(g.bloom),
        g.bloom_intensity,
        s.atmosphere.weather.id(),
        s.atmosphere.sky.id(),
        s.atmosphere.clouds.id(),
        on_off(s.atmosphere.baked_shading)
    ));
    // re887: only a non-default dynamic lighting is written, as lines older
    // builds read as comments.
    let d = &g.dynamic;
    let re887_part = DynamicLighting {
        enabled: d.enabled,
        local_lights: d.local_lights,
        effect_lights: d.effect_lights,
        shadows: d.shadows,
        sun_moon: d.sun_moon,
        ..DynamicLighting::default()
    };
    if re887_part != DynamicLighting::default() {
        out.push_str(&format!(
            "# Dynamic lighting (Settings > Graphics).\n{DYNAMIC_DIRECTIVE}lighting = {}\n{DYNAMIC_DIRECTIVE}local_lights = {}\n{DYNAMIC_DIRECTIVE}effect_lights = {}\n{DYNAMIC_DIRECTIVE}shadows = \"{}\"\n{DYNAMIC_DIRECTIVE}sun_moon = {}\n",
            on_off(d.enabled),
            on_off(d.local_lights),
            on_off(d.effect_lights),
            d.shadows.id(),
            on_off(d.sun_moon),
        ));
    }
    // re890: the lamp lights part, only when off (its default is on).
    if !d.engine_lights {
        out.push_str(&format!(
            "# Lamp lights (Settings > Graphics > Dynamic lighting).\n{DYNAMIC_DIRECTIVE}engine_lights = {}\n",
            on_off(d.engine_lights),
        ));
    }
    // The natural light, atmospherics and materials parts, each only when
    // off (their default is on); older builds skip the unknown keys.
    for (key, on) in [
        ("natural_light", d.natural_light),
        ("atmospherics", d.atmospherics),
        ("materials", d.materials),
        ("water", d.water),
    ] {
        if !on {
            out.push_str(&format!(
                "# {} (Settings > Graphics > Dynamic lighting).\n{DYNAMIC_DIRECTIVE}{key} = false\n",
                match key {
                    "natural_light" => "Natural light",
                    "atmospherics" => "Atmospherics",
                    "water" => "Water",
                    _ => "Surface materials",
                }
            ));
        }
    }
    // re890: each strength, only when not its default.
    let defaults = DynamicLighting::default().strengths();
    let strengths = d.strengths();
    if strengths != defaults {
        out.push_str("# Dynamic lighting strengths, in percent.\n");
        for ((key, value), default) in STRENGTH_KEYS.iter().zip(strengths).zip(defaults) {
            if value != default {
                out.push_str(&format!("{DYNAMIC_DIRECTIVE}{key} = {value}\n"));
            }
        }
    }
    if s.graphics.indoor_light != DEFAULT_INDOOR_LIGHT {
        out.push_str(&format!(
            "# Indoor light, in percent (0: the original's).\n{INDOOR_LIGHT_DIRECTIVE} = {}\n",
            s.graphics.indoor_light
        ));
    }
    out.push_str("\n[audio]\n");
    let a = &s.audio;
    out.push_str(&format!(
        "master = {}\nmusic = {}\neffects = {}\nvoice = {}\n\n[controls]\n",
        a.master, a.music, a.effects, a.voice
    ));
    let c = &s.controls;
    out.push_str(&format!(
        "camera_speed = {}\ninvert_x = {}\ninvert_y = {}\nmouse_sensitivity = {}\nauto_target = \"{}\"\n",
        c.camera_speed,
        on_off(c.invert_x),
        on_off(c.invert_y),
        c.mouse_sensitivity,
        c.auto_target.id()
    ));
    // The target system rides a directive line so a build without it still
    // reads the file: see [`TARGET_SYSTEM_DIRECTIVE`].
    out.push_str(&format!(
        "{TARGET_SYSTEM_DIRECTIVE} = \"{}\"\n{TARGET_RANGE_DIRECTIVE} = \"{}\"\n",
        c.target_system.id(),
        c.target_range.id()
    ));
    if !c.tab_lock {
        out.push_str(&format!(
            "# Tab locks the camera on its target: true (the default) or false.\n{TAB_LOCK_DIRECTIVE} = false\n"
        ));
    }
    if c.pad_lock != PadLock::default() {
        out.push_str(&format!(
            "# Gamepad lock-on button: r3 (the default), l3, lt, lb, back or off.\n{PAD_LOCK_DIRECTIVE} = \"{}\"\n",
            c.pad_lock.id()
        ));
    }
    // re728: camera behaviour.
    out.push_str(&format!(
        "auto_recentre = {}\ncamera_smoothing = {}\nfield_of_view = {}\n",
        on_off(c.auto_recentre),
        c.camera_smoothing,
        c.field_of_view
    ));
    // re743: gamepad.
    out.push_str(&format!(
        "stick_deadzone = {}\nstick_invert_y = {}\n\n[bindings]\n",
        c.stick_deadzone,
        on_off(c.stick_invert_y)
    ));
    for action in Action::ALL {
        let directive = match action {
            Action::LockOn => Some(LOCK_ON_DIRECTIVE),
            Action::Map => Some(MAP_DIRECTIVE),
            Action::Chat => Some(CHAT_DIRECTIVE),
            _ => None,
        };
        if let Some(directive) = directive {
            let key = c.bindings.key(action);
            if action == Action::Chat || key != action.default_key() {
                out.push_str(&format!(
                    "{directive} = \"{}\"\n",
                    key_name(key).unwrap_or("?")
                ));
            }
            continue;
        }
        out.push_str(&format!(
            "{} = \"{}\"\n",
            action.id(),
            key_name(c.bindings.key(action)).unwrap_or("?")
        ));
    }
    let p = &s.gameplay;
    out.push_str(&format!(
        "\n[gameplay]\ndamage_numbers = \"{}\"\nname_plates = {}\nhud_scale = {}\nbattle_log_view = \"{}\"\nbattle_log_wording = \"{}\"\ncutscene_skip = {}\nskip_seen_only = {}\n",
        numbers_name(p.damage_numbers),
        on_off(p.name_plates),
        p.hud_scale,
        match p.battle_log_view {
            BattleLogView::Battle => "battle",
            BattleLogView::Chat => "chat",
        },
        match p.battle_log_wording {
            BattleLogWording::Original => "original",
            BattleLogWording::Engine => "engine",
        },
        on_off(p.cutscene_skip),
        on_off(p.skip_seen_only),
    ));
    if !p.enemy_levels {
        out.push_str(&format!(
            "# A monster's level beside its name: true (the default) or false.\n{ENEMY_LEVELS_DIRECTIVE} = false\n"
        ));
    }
    // re754: gameplay rates, percent (100 = today's play).
    let r = &s.rules;
    out.push_str(&format!(
        "\n[rules]\nexperience = {}\ndrops = {}\ngil = {}\nenemy_damage = {}\nenemy_hp = {}\nnm_hp = {}\nmovement = {}\nrespawn = {}\nskill_ups = {}\naggression = {}\nretail_shops = {}\nauction_house = {}\n",
        r.experience,
        r.drops,
        r.gil,
        r.enemy_damage,
        r.enemy_hp,
        r.nm_hp,
        r.movement,
        r.respawn,
        r.skill_ups,
        on_off(r.aggression),
        on_off(r.retail_shops),
        on_off(r.auction_house)
    ));
    // re877: only a non-default limit is written, as a line older builds
    // read as a comment.
    if r.craft_limit != world_core::crafting::CraftLimit::None {
        out.push_str(&format!(
            "# The craft skill limit: none or retail.\n{CRAFT_LIMIT_DIRECTIVE} = \"{}\"\n",
            r.craft_limit.id()
        ));
    }
    // Likewise the job quests, when off (on is the default: no line).
    if !r.job_quests {
        out.push_str(&format!(
            "# Advanced jobs need their original quests: true (the default) or false.\n{JOB_QUESTS_DIRECTIVE} = false\n"
        ));
    }
    // Likewise the owned maps, when on.
    if r.owned_maps {
        out.push_str(&format!(
            "# An area's own map is needed for its F2 map: true or false.\n{OWNED_MAPS_DIRECTIVE} = true\n"
        ));
    }
    // Likewise the job abilities' wait and the gil from every monster.
    if r.ability_wait != 100 {
        out.push_str(&format!(
            "# The share of a job ability's wait that is kept: 10 to 100.\n{ABILITY_WAIT_DIRECTIVE} = {}\n",
            r.ability_wait
        ));
    }
    if r.burst_window != RulesSettings::default().burst_window {
        out.push_str(&format!(
            "# Seconds a skillchain stays open to magic bursts: 3 to 30.\n{BURST_WINDOW_DIRECTIVE} = {}\n",
            r.burst_window
        ));
    }
    if r.nm_spawns != RulesSettings::default().nm_spawns {
        out.push_str(&format!(
            "# How often notorious monsters come up: retail, standard or fast.\n{NM_SPAWNS_DIRECTIVE} = \"{}\"\n",
            r.nm_spawns.id()
        ));
    }
    if !r.mark_placeholders {
        out.push_str(&format!(
            "# Wide Scan names notorious monsters' placeholders: true or false.\n{MARK_PLACEHOLDERS_DIRECTIVE} = false\n"
        ));
    }
    if r.all_gil {
        out.push_str(&format!(
            "# Every monster drops gil: true or false.\n{ALL_GIL_DIRECTIVE} = true\n"
        ));
    }
    if r.save_resting {
        out.push_str(&format!(
            "# Manual saves only while resting: true or false.\n{SAVE_RESTING_DIRECTIVE} = true\n"
        ));
    }
    if r.autosave != RulesSettings::default().autosave {
        out.push_str(&format!(
            "# Minutes between automatic saves: 0 (off), 2, 5, 10, 15 or 30.\n{AUTOSAVE_DIRECTIVE} = {}\n",
            r.autosave
        ));
    }
    // re916: likewise the fishing daily limit.
    if r.fishing_limit != world_core::fishing::FatigueLimit::None {
        out.push_str(&format!(
            "# The fishing daily limit: none or retail.\n{FISHING_LIMIT_DIRECTIVE} = \"{}\"\n",
            r.fishing_limit.id()
        ));
    }
    out
}

enum Value {
    Bool(bool),
    Int(i64),
    Text(String),
}
fn value(raw: &str) -> Option<Value> {
    match raw {
        "true" => return Some(Value::Bool(true)),
        "false" => return Some(Value::Bool(false)),
        _ => {}
    }
    if let Some(inner) = raw.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
        return (!inner.contains('"') && !inner.contains('\\'))
            .then(|| Value::Text(inner.to_owned()));
    }
    raw.parse().ok().map(Value::Int)
}
fn strip_comment(line: &str) -> &str {
    let mut quoted = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '#' if !quoted => return &line[..i],
            _ => {}
        }
    }
    line
}

/// Parse the file text. Every key must be known and every value valid;
/// keys may be omitted (they keep their defaults). The version must be
/// present and equal [`VERSION`].
pub fn parse(text: &str) -> Result<Settings, String> {
    let mut s = Settings::default();
    let mut section = String::new();
    let mut version = None;
    let (mut enemy_hp_seen, mut nm_hp_seen) = (false, false);
    let mut target_system_seen = false;
    let mut lock_on_seen = false;
    let mut chat_seen = false;
    for (n, raw) in text.lines().enumerate() {
        let line_no = n + 1;
        // re887: a dynamic lighting line (a comment to builds before re887).
        // An unknown `#! dynamic_` key is a later build's and is skipped.
        if let Some(rest) = raw.trim().strip_prefix(DYNAMIC_DIRECTIVE) {
            if section != "graphics" {
                return Err(format!(
                    "line {line_no}: dynamic lighting outside [graphics]"
                ));
            }
            let Some((key, raw_value)) = rest.split_once('=') else {
                return Err(format!("line {line_no}: expected key = value"));
            };
            let (key, raw_value) = (key.trim(), raw_value.trim());
            let bad =
                || format!("line {line_no}: dynamic_{key} = {raw_value} is not a valid value");
            let d = &mut s.graphics.dynamic;
            match (key, value(raw_value)) {
                ("lighting", Some(Value::Bool(b))) => d.enabled = b,
                ("local_lights", Some(Value::Bool(b))) => d.local_lights = b,
                ("effect_lights", Some(Value::Bool(b))) => d.effect_lights = b,
                ("sun_moon", Some(Value::Bool(b))) => d.sun_moon = b,
                ("engine_lights", Some(Value::Bool(b))) => d.engine_lights = b,
                ("natural_light", Some(Value::Bool(b))) => d.natural_light = b,
                ("atmospherics", Some(Value::Bool(b))) => d.atmospherics = b,
                ("materials", Some(Value::Bool(b))) => d.materials = b,
                ("water", Some(Value::Bool(b))) => d.water = b,
                (key, Some(Value::Int(n))) if STRENGTH_KEYS.contains(&key) => {
                    let (lo, hi, _) = DynamicLighting::strength_steps(key);
                    let n = u16::try_from(n)
                        .ok()
                        .filter(|n| (lo..=hi).contains(n))
                        .ok_or_else(bad)?;
                    *d.strength_mut(key).unwrap() = n;
                }
                (key, _) if STRENGTH_KEYS.contains(&key) => return Err(bad()),
                ("shadows", Some(Value::Text(t))) => {
                    d.shadows = Shadows::ALL
                        .into_iter()
                        .find(|v| v.id() == t)
                        .ok_or_else(bad)?
                }
                (
                    "lighting" | "local_lights" | "effect_lights" | "sun_moon" | "shadows"
                    | "engine_lights" | "natural_light" | "atmospherics" | "materials" | "water",
                    _,
                ) => return Err(bad()),
                _ => {}
            }
            continue;
        }
        if let Some(rest) = raw.trim().strip_prefix(INDOOR_LIGHT_DIRECTIVE) {
            let bad = || format!("line {line_no}: {INDOOR_LIGHT_DIRECTIVE}{rest} is not valid");
            if section != "graphics" {
                return Err(format!("line {line_no}: indoor_light outside [graphics]"));
            }
            let (lo, hi, _) = INDOOR_LIGHT_RANGE;
            s.graphics.indoor_light = rest
                .trim()
                .strip_prefix('=')
                .and_then(|n| n.trim().parse().ok())
                .filter(|n| (lo..=hi).contains(n))
                .ok_or_else(bad)?;
            continue;
        }
        // The target system (Settings > Controls), written as a comment so
        // builds before it read the file as they always did.
        if let Some(rest) = raw.trim().strip_prefix(TARGET_SYSTEM_DIRECTIVE) {
            let bad = || {
                format!("line {line_no}: {TARGET_SYSTEM_DIRECTIVE} = {rest} is not a valid value")
            };
            if section != "controls" {
                return Err(format!("line {line_no}: target_system outside [controls]"));
            }
            let Some((key, raw_value)) = rest.split_once('=') else {
                return Err(format!("line {line_no}: expected key = value"));
            };
            if !key.trim().is_empty() {
                return Err(format!(
                    "line {line_no}: unknown key {} in [controls]",
                    key.trim()
                ));
            }
            s.controls.target_system = match value(raw_value.trim()) {
                Some(Value::Text(t)) => TargetSystem::ALL.into_iter().find(|a| a.id() == t),
                _ => None,
            }
            .ok_or_else(bad)?;
            target_system_seen = true;
            continue;
        }
        // How far actors are drawn (Settings > Graphics), the same way.
        if let Some(rest) = raw.trim().strip_prefix(DRAW_DISTANCE_DIRECTIVE) {
            let bad = || {
                format!("line {line_no}: {DRAW_DISTANCE_DIRECTIVE} = {rest} is not a valid value")
            };
            if section != "graphics" {
                return Err(format!("line {line_no}: draw_distance outside [graphics]"));
            }
            let Some((key, raw_value)) = rest.split_once('=') else {
                return Err(format!("line {line_no}: expected key = value"));
            };
            if !key.trim().is_empty() {
                return Err(format!(
                    "line {line_no}: unknown key {} in [graphics]",
                    key.trim()
                ));
            }
            s.draw_distance = match value(raw_value.trim()) {
                Some(Value::Text(t)) => DrawDistance::ALL.into_iter().find(|a| a.id() == t),
                _ => None,
            }
            .ok_or_else(bad)?;
            continue;
        }
        // The targeting reach (Settings > Controls), the same way.
        if let Some(rest) = raw.trim().strip_prefix(TARGET_RANGE_DIRECTIVE) {
            let bad = || {
                format!("line {line_no}: {TARGET_RANGE_DIRECTIVE} = {rest} is not a valid value")
            };
            if section != "controls" {
                return Err(format!("line {line_no}: target_range outside [controls]"));
            }
            let Some((key, raw_value)) = rest.split_once('=') else {
                return Err(format!("line {line_no}: expected key = value"));
            };
            if !key.trim().is_empty() {
                return Err(format!(
                    "line {line_no}: unknown key {} in [controls]",
                    key.trim()
                ));
            }
            s.controls.target_range = match value(raw_value.trim()) {
                Some(Value::Text(t)) => TargetRange::ALL.into_iter().find(|a| a.id() == t),
                _ => None,
            }
            .ok_or_else(bad)?;
            continue;
        }
        // Whether Tab locks the camera (Settings > Controls), the same way.
        if let Some(rest) = raw.trim().strip_prefix(TAB_LOCK_DIRECTIVE) {
            if section != "controls" {
                return Err(format!("line {line_no}: tab_lock outside [controls]"));
            }
            s.controls.tab_lock = match rest.trim().strip_prefix('=').map(str::trim) {
                Some("true") => true,
                Some("false") => false,
                _ => {
                    return Err(format!(
                        "line {line_no}: tab_lock = {} is not a valid value",
                        rest.trim()
                    ))
                }
            };
            continue;
        }
        // The gamepad's lock-on button (Settings > Controls), the same way.
        if let Some(rest) = raw.trim().strip_prefix(PAD_LOCK_DIRECTIVE) {
            if section != "controls" {
                return Err(format!("line {line_no}: pad_lock outside [controls]"));
            }
            s.controls.pad_lock = rest
                .trim()
                .strip_prefix('=')
                .and_then(|v| match value(v.trim()) {
                    Some(Value::Text(t)) => PadLock::ALL.into_iter().find(|b| b.id() == t),
                    _ => None,
                })
                .ok_or_else(|| {
                    format!(
                        "line {line_no}: pad_lock = {} is not a valid value",
                        rest.trim()
                    )
                })?;
            continue;
        }
        // The lock-on key, the same way.
        if let Some(rest) = raw.trim().strip_prefix(LOCK_ON_DIRECTIVE) {
            if section != "bindings" {
                return Err(format!("line {line_no}: lock_on outside [bindings]"));
            }
            let code = rest
                .trim()
                .strip_prefix('=')
                .and_then(|v| match value(v.trim()) {
                    Some(Value::Text(t)) => key_from_name(&t),
                    _ => None,
                })
                .ok_or_else(|| {
                    format!(
                        "line {line_no}: lock_on = {} is not a valid value",
                        rest.trim()
                    )
                })?;
            s.controls.bindings.keys[Bindings::index(Action::LockOn)] = code;
            lock_on_seen = true;
            continue;
        }
        // The large map's key, the same way.
        if let Some(rest) = raw.trim().strip_prefix(MAP_DIRECTIVE) {
            if section != "bindings" {
                return Err(format!("line {line_no}: map outside [bindings]"));
            }
            let code = rest
                .trim()
                .strip_prefix('=')
                .and_then(|v| match value(v.trim()) {
                    Some(Value::Text(t)) => key_from_name(&t),
                    _ => None,
                })
                .ok_or_else(|| {
                    format!("line {line_no}: map = {} is not a valid value", rest.trim())
                })?;
            s.controls.bindings.keys[Bindings::index(Action::Map)] = code;
            continue;
        }
        // The chat line's key, the same way.
        if let Some(rest) = raw.trim().strip_prefix(CHAT_DIRECTIVE) {
            if section != "bindings" {
                return Err(format!("line {line_no}: chat outside [bindings]"));
            }
            let code = rest
                .trim()
                .strip_prefix('=')
                .and_then(|v| match value(v.trim()) {
                    Some(Value::Text(t)) => key_from_name(&t),
                    _ => None,
                })
                .ok_or_else(|| {
                    format!(
                        "line {line_no}: chat = {} is not a valid value",
                        rest.trim()
                    )
                })?;
            s.controls.bindings.keys[Bindings::index(Action::Chat)] = code;
            chat_seen = true;
            continue;
        }
        // Whether monsters' names show their level, the same way.
        if let Some(rest) = raw.trim().strip_prefix(ENEMY_LEVELS_DIRECTIVE) {
            if section != "gameplay" {
                return Err(format!("line {line_no}: enemy_levels outside [gameplay]"));
            }
            s.gameplay.enemy_levels = match rest.trim().strip_prefix('=').map(str::trim) {
                Some("true") => true,
                Some("false") => false,
                _ => {
                    return Err(format!(
                        "line {line_no}: enemy_levels = {} is not a valid value",
                        rest.trim()
                    ))
                }
            };
            continue;
        }
        // re916: the fishing daily limit's directive line (a comment to
        // older builds).
        if let Some(rest) = raw.trim().strip_prefix(FISHING_LIMIT_DIRECTIVE) {
            if section != "rules" {
                return Err(format!("line {line_no}: fishing_limit outside [rules]"));
            }
            let limit = rest
                .trim()
                .strip_prefix('=')
                .and_then(|v| v.trim().strip_prefix('"'))
                .and_then(|v| v.strip_suffix('"'))
                .and_then(world_core::fishing::FatigueLimit::from_id);
            s.rules.fishing_limit = limit.ok_or_else(|| {
                format!(
                    "line {line_no}: fishing_limit = {} is not a valid value",
                    rest.trim()
                )
            })?;
            continue;
        }
        // The ability wait's and the gil option's directive lines.
        if let Some(rest) = raw.trim().strip_prefix(ABILITY_WAIT_DIRECTIVE) {
            let value = rest
                .trim()
                .strip_prefix('=')
                .and_then(|v| v.trim().parse().ok());
            s.rules.ability_wait = match value {
                Some(v) if section == "rules" && (10..=100).contains(&v) && v % 10 == 0 => v,
                _ => {
                    return Err(format!(
                        "line {line_no}: ability_wait is a [rules] value of 10 to 100 in tens"
                    ))
                }
            };
            continue;
        }
        if let Some(rest) = raw.trim().strip_prefix(BURST_WINDOW_DIRECTIVE) {
            let value = rest
                .trim()
                .strip_prefix('=')
                .and_then(|v| v.trim().parse().ok());
            s.rules.burst_window = match value {
                Some(v) if section == "rules" && (3..=30).contains(&v) => v,
                _ => {
                    return Err(format!(
                        "line {line_no}: burst_window is a [rules] value of 3 to 30 seconds"
                    ))
                }
            };
            continue;
        }
        if let Some(rest) = raw.trim().strip_prefix(NM_SPAWNS_DIRECTIVE) {
            s.rules.nm_spawns = rest
                .trim()
                .strip_prefix('=')
                .and_then(|v| {
                    world_core::area_combat::NmSpawns::from_id(v.trim().trim_matches('"'))
                })
                .filter(|_| section == "rules")
                .ok_or_else(|| {
                    format!(
                        "line {line_no}: nm_spawns is a [rules] value: retail, standard or fast"
                    )
                })?;
            continue;
        }
        if let Some(rest) = raw.trim().strip_prefix(MARK_PLACEHOLDERS_DIRECTIVE) {
            s.rules.mark_placeholders = match rest.trim().strip_prefix('=').map(str::trim) {
                Some("true") if section == "rules" => true,
                Some("false") if section == "rules" => false,
                _ => {
                    return Err(format!(
                        "line {line_no}: mark_placeholders is a [rules] value, true or false"
                    ))
                }
            };
            continue;
        }
        if let Some(rest) = raw.trim().strip_prefix(AUTOSAVE_DIRECTIVE) {
            s.rules.autosave = rest
                .trim()
                .strip_prefix('=')
                .and_then(|v| v.trim().parse().ok())
                .filter(|v| section == "rules" && AUTOSAVE_MINUTES.contains(v))
                .ok_or_else(|| {
                    format!(
                        "line {line_no}: autosave is a [rules] value: 0, 2, 5, 10, 15 or 30 minutes"
                    )
                })?;
            continue;
        }
        if let Some(rest) = raw.trim().strip_prefix(SAVE_RESTING_DIRECTIVE) {
            s.rules.save_resting = match rest.trim().strip_prefix('=').map(str::trim) {
                Some("true") if section == "rules" => true,
                Some("false") if section == "rules" => false,
                _ => {
                    return Err(format!(
                        "line {line_no}: save_resting is a [rules] value, true or false"
                    ))
                }
            };
            continue;
        }
        if let Some(rest) = raw.trim().strip_prefix(ALL_GIL_DIRECTIVE) {
            s.rules.all_gil = match rest.trim().strip_prefix('=').map(str::trim) {
                Some("true") if section == "rules" => true,
                Some("false") if section == "rules" => false,
                _ => {
                    return Err(format!(
                        "line {line_no}: all_gil is a [rules] value, true or false"
                    ))
                }
            };
            continue;
        }
        // The owned maps' directive line (a comment to older builds).
        if let Some(rest) = raw.trim().strip_prefix(OWNED_MAPS_DIRECTIVE) {
            if section != "rules" {
                return Err(format!("line {line_no}: owned_maps outside [rules]"));
            }
            s.rules.owned_maps = match rest.trim().strip_prefix('=').map(str::trim) {
                Some("true") => true,
                Some("false") => false,
                _ => {
                    return Err(format!(
                        "line {line_no}: owned_maps = {} is not a valid value",
                        rest.trim()
                    ))
                }
            };
            continue;
        }
        // The job quests' directive line (a comment to older builds).
        if let Some(rest) = raw.trim().strip_prefix(JOB_QUESTS_DIRECTIVE) {
            if section != "rules" {
                return Err(format!("line {line_no}: job_quests outside [rules]"));
            }
            s.rules.job_quests = match rest.trim().strip_prefix('=').map(str::trim) {
                Some("true") => true,
                Some("false") => false,
                _ => {
                    return Err(format!(
                        "line {line_no}: job_quests = {} is not a valid value",
                        rest.trim()
                    ))
                }
            };
            continue;
        }
        // re877: the craft skill limit's directive line (a comment to
        // builds before re877).
        if let Some(rest) = raw.trim().strip_prefix(CRAFT_LIMIT_DIRECTIVE) {
            if section != "rules" {
                return Err(format!("line {line_no}: craft_limit outside [rules]"));
            }
            let limit = rest
                .trim()
                .strip_prefix('=')
                .and_then(|v| v.trim().strip_prefix('"'))
                .and_then(|v| v.strip_suffix('"'))
                .and_then(world_core::crafting::CraftLimit::from_id);
            s.rules.craft_limit = limit.ok_or_else(|| {
                format!(
                    "line {line_no}: craft_limit = {} is not a valid value",
                    rest.trim()
                )
            })?;
            continue;
        }
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            let name = name.trim();
            if ![
                "display", "graphics", "audio", "controls", "bindings", "gameplay", "rules",
            ]
            .contains(&name)
            {
                return Err(format!("line {line_no}: unknown section [{name}]"));
            }
            section = name.to_owned();
            continue;
        }
        let Some((key, raw_value)) = line.split_once('=') else {
            return Err(format!("line {line_no}: expected key = value"));
        };
        let (key, raw_value) = (key.trim(), raw_value.trim());
        let Some(v) = value(raw_value) else {
            return Err(format!("line {line_no}: {key} has an unreadable value"));
        };
        let bad = || format!("line {line_no}: {key} = {raw_value} is not a valid value");
        let percent = |v: &Value, (lo, hi, _): (u16, u16, u16)| match v {
            Value::Int(i) if (i64::from(lo)..=i64::from(hi)).contains(i) => Some(*i as u16),
            _ => None,
        };
        let flag = |v: &Value| match v {
            Value::Bool(b) => Some(*b),
            _ => None,
        };
        let text = |v: &Value| match v {
            Value::Text(t) => Some(t.clone()),
            _ => None,
        };
        match (section.as_str(), key) {
            ("", "version") => match v {
                Value::Int(i) => version = Some(i),
                _ => return Err(bad()),
            },
            ("display", "resolution") => {
                let parsed = text(&v).and_then(|t| {
                    let (w, h) = t.split_once('x')?;
                    let (w, h): (u32, u32) = (w.parse().ok()?, h.parse().ok()?);
                    ((320..=16384).contains(&w) && (240..=16384).contains(&h)).then_some((w, h))
                });
                s.display.resolution = parsed.ok_or_else(bad)?;
            }
            ("display", "mode") => {
                s.display.mode = match text(&v).as_deref() {
                    Some("windowed") => DisplayMode::Windowed,
                    Some("borderless") => DisplayMode::Borderless,
                    Some("fullscreen") => DisplayMode::Fullscreen,
                    _ => return Err(bad()),
                }
            }
            ("display", "vsync") => s.display.vsync = flag(&v).ok_or_else(bad)?,
            ("graphics", "rim_lighting") => s.graphics.rim_lighting = flag(&v).ok_or_else(bad)?,
            ("graphics", "anti_aliasing") => {
                s.graphics.anti_aliasing = match text(&v).as_deref() {
                    Some("off") => AntiAliasing::Off,
                    // re693 offered "MSAA 4x"; the renderer serves it
                    // with FXAA (it has no multisampled pipelines).
                    Some("fxaa" | "msaa4") => AntiAliasing::Fxaa,
                    _ => return Err(bad()),
                }
            }
            ("graphics", "shadows") => {
                s.graphics.shadows = match text(&v).as_deref() {
                    Some("off") => Shadows::Off,
                    Some("low") => Shadows::Low,
                    Some("high") => Shadows::High,
                    _ => return Err(bad()),
                }
            }
            ("graphics", "ambient_occlusion") => {
                s.graphics.ambient_occlusion = flag(&v).ok_or_else(bad)?
            }
            ("graphics", "bloom") => s.graphics.bloom = flag(&v).ok_or_else(bad)?,
            // re740; older files omit it (the default, 100).
            ("graphics", "bloom_intensity") => {
                s.graphics.bloom_intensity = percent(&v, BLOOM_INTENSITY_RANGE).ok_or_else(bad)?
            }
            // re725; files written before re725 omit these (defaults).
            ("graphics", "weather") => {
                s.atmosphere.weather = text(&v)
                    .and_then(|t| WeatherEffects::ALL.into_iter().find(|w| w.id() == t))
                    .ok_or_else(bad)?
            }
            ("graphics", "sky") => {
                s.atmosphere.sky = text(&v)
                    .and_then(|t| SkyStyle::ALL.into_iter().find(|w| w.id() == t))
                    .ok_or_else(bad)?
            }
            ("graphics", "cloud_quality") => {
                s.atmosphere.clouds = text(&v)
                    .and_then(|t| CloudQuality::ALL.into_iter().find(|w| w.id() == t))
                    .ok_or_else(bad)?
            }
            // re786; older files omit it (on).
            ("graphics", "baked_shading") => {
                s.atmosphere.baked_shading = flag(&v).ok_or_else(bad)?
            }
            ("audio", "master" | "music" | "effects" | "voice") => {
                let p = percent(&v, VOLUME_RANGE).ok_or_else(bad)? as u8;
                match key {
                    "master" => s.audio.master = p,
                    "music" => s.audio.music = p,
                    "effects" => s.audio.effects = p,
                    _ => s.audio.voice = p,
                }
            }
            ("controls", "camera_speed") => {
                s.controls.camera_speed = percent(&v, CAMERA_SPEED_RANGE).ok_or_else(bad)?
            }
            ("controls", "mouse_sensitivity") => {
                s.controls.mouse_sensitivity = percent(&v, MOUSE_RANGE).ok_or_else(bad)?
            }
            ("controls", "invert_x") => s.controls.invert_x = flag(&v).ok_or_else(bad)?,
            ("controls", "invert_y") => s.controls.invert_y = flag(&v).ok_or_else(bad)?,
            ("controls", "auto_recentre") => s.controls.auto_recentre = flag(&v).ok_or_else(bad)?,
            ("controls", "camera_smoothing") => {
                s.controls.camera_smoothing = percent(&v, SMOOTHING_RANGE).ok_or_else(bad)?
            }
            ("controls", "field_of_view") => {
                s.controls.field_of_view = percent(&v, FOV_RANGE).ok_or_else(bad)?
            }
            ("controls", "stick_deadzone") => {
                s.controls.stick_deadzone = percent(&v, DEADZONE_RANGE).ok_or_else(bad)?
            }
            ("controls", "stick_invert_y") => {
                s.controls.stick_invert_y = flag(&v).ok_or_else(bad)?
            }
            ("controls", "auto_target") => {
                s.controls.auto_target = text(&v)
                    .and_then(|t| AutoTarget::ALL.into_iter().find(|a| a.id() == t))
                    .ok_or_else(bad)?
            }
            ("controls", "target_system") => {
                s.controls.target_system = text(&v)
                    .and_then(|t| TargetSystem::ALL.into_iter().find(|a| a.id() == t))
                    .ok_or_else(bad)?;
                target_system_seen = true;
            }
            ("controls", "target_range") => {
                s.controls.target_range = text(&v)
                    .and_then(|t| TargetRange::ALL.into_iter().find(|a| a.id() == t))
                    .ok_or_else(bad)?
            }
            ("bindings", id) => {
                let Some(action) = Action::from_id(id) else {
                    return Err(format!("line {line_no}: unknown binding {id}"));
                };
                let code = text(&v).and_then(|t| key_from_name(&t)).ok_or_else(bad)?;
                // Duplicates are checked once every binding is read.
                s.controls.bindings.keys[Bindings::index(action)] = code;
                lock_on_seen |= action == Action::LockOn;
                chat_seen |= action == Action::Chat;
            }
            ("gameplay", "damage_numbers") => {
                s.gameplay.damage_numbers = match text(&v).as_deref() {
                    Some("environment") => DamageNumbers::Environment,
                    Some("off") => DamageNumbers::Off,
                    Some("on") => DamageNumbers::On,
                    _ => return Err(bad()),
                }
            }
            ("gameplay", "name_plates") => s.gameplay.name_plates = flag(&v).ok_or_else(bad)?,
            // re820 (v115) wrote it here; re825 keeps it in interface.toml
            // and reads this one only until the next save drops it.
            ("gameplay", "interface_style") => {
                s.gameplay.interface = text(&v)
                    .and_then(|t| InterfaceStyle::ALL.into_iter().find(|i| i.id() == t))
                    .ok_or_else(bad)?
            }
            ("gameplay", "hud_scale") => {
                s.gameplay.hud_scale = percent(&v, HUD_SCALE_RANGE).ok_or_else(bad)?
            }
            ("gameplay", "battle_log_view") => {
                s.gameplay.battle_log_view = match text(&v).as_deref() {
                    Some("battle") => BattleLogView::Battle,
                    Some("chat") => BattleLogView::Chat,
                    _ => return Err(bad()),
                }
            }
            ("gameplay", "battle_log_wording") => {
                s.gameplay.battle_log_wording = match text(&v).as_deref() {
                    Some("original") => BattleLogWording::Original,
                    Some("engine") => BattleLogWording::Engine,
                    _ => return Err(bad()),
                }
            }
            ("gameplay", "cutscene_skip") => s.gameplay.cutscene_skip = flag(&v).ok_or_else(bad)?,
            ("gameplay", "skip_seen_only") => {
                s.gameplay.skip_seen_only = flag(&v).ok_or_else(bad)?
            }
            // re754; files written before re754 omit [rules] (defaults);
            // re760: files written before re760 omit skill_ups (1x).
            ("rules", "experience" | "drops" | "gil" | "skill_ups") => {
                let p = match v {
                    Value::Int(i) if RATE_STEPS.iter().any(|s| i64::from(*s) == i) => i as u16,
                    _ => return Err(bad()),
                };
                match key {
                    "experience" => s.rules.experience = p,
                    "drops" => s.rules.drops = p,
                    "skill_ups" => s.rules.skill_ups = p,
                    _ => s.rules.gil = p,
                }
            }
            // re775: files written before re775 omit both (on).
            ("rules", "retail_shops") => s.rules.retail_shops = flag(&v).ok_or_else(bad)?,
            ("rules", "auction_house") => s.rules.auction_house = flag(&v).ok_or_else(bad)?,
            ("rules", "enemy_damage") => {
                s.rules.enemy_damage = percent(&v, ENEMY_DAMAGE_RANGE).ok_or_else(bad)?
            }
            // re809: see the migration after this loop.
            ("rules", "enemy_hp") => {
                s.rules.enemy_hp = percent(&v, ENEMY_HP_RANGE).ok_or_else(bad)?;
                enemy_hp_seen = true;
            }
            ("rules", "nm_hp") => {
                s.rules.nm_hp = percent(&v, ENEMY_HP_RANGE).ok_or_else(bad)?;
                nm_hp_seen = true;
            }
            ("rules", "movement") => {
                s.rules.movement = percent(&v, MOVEMENT_RANGE).ok_or_else(bad)?
            }
            ("rules", "respawn") => s.rules.respawn = percent(&v, RESPAWN_RANGE).ok_or_else(bad)?,
            // re774: files written before re774 omit it (on).
            ("rules", "aggression") => s.rules.aggression = flag(&v).ok_or_else(bad)?,
            (section, key) => {
                let place = if section.is_empty() {
                    "the top level".to_owned()
                } else {
                    format!("[{section}]")
                };
                return Err(format!("line {line_no}: unknown key {key} in {place}"));
            }
        }
    }
    match version {
        None => return Err("has no version; it predates versioned settings".into()),
        Some(v) if v < i64::from(VERSION) => {
            return Err(format!(
                "is version {v}, older than this engine's {VERSION}"
            ))
        }
        Some(v) if v > i64::from(VERSION) => {
            return Err(format!(
                "is version {v}, written by a newer engine (this one reads {VERSION})"
            ))
        }
        Some(_) => {}
    }
    // re809: before re809 enemy HP followed the Difficulty (the enemy
    // damage percent, re757) for every enemy, notorious monsters included;
    // a file without the HP rates keeps that play.
    if !enemy_hp_seen {
        s.rules.enemy_hp = s.rules.enemy_damage;
    }
    if !nm_hp_seen {
        s.rules.nm_hp = s.rules.enemy_damage;
    }
    // Only a file that names the target system takes Modern. Every file
    // written before it exists keeps the Tab behaviour its player knows.
    if !target_system_seen {
        s.controls.target_system = TargetSystem::Classic;
    }
    // A file from before the lock-on key may hold its default for another
    // action: that action keeps it and lock-on takes a free key.
    if !lock_on_seen {
        let b = &mut s.controls.bindings;
        if b.check(Action::LockOn, b.key(Action::LockOn)).is_err() {
            let free = std::iter::once(KeyCode::End)
                .chain(KEYS.iter().rev().map(|k| k.0))
                .find(|k| b.check(Action::LockOn, *k).is_ok());
            if let Some(key) = free {
                b.keys[Bindings::index(Action::LockOn)] = key;
            }
        }
    }
    if !chat_seen {
        s.controls.bindings.give_chat_a_key();
    }
    for (i, a) in Action::ALL.iter().enumerate() {
        for b in &Action::ALL[i + 1..] {
            if s.controls.bindings.key(*a) == s.controls.bindings.key(*b) {
                return Err(format!(
                    "binds {} to both {} and {}",
                    key_label(s.controls.bindings.key(*a)),
                    a.label(),
                    b.label()
                ));
            }
        }
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The original's picture: only the zones' own lamps.
    fn lamps() -> renderer::GraphicsOptions {
        renderer::GraphicsOptions {
            local_lights: true,
            ..Default::default()
        }
    }

    fn temp_root(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "ffxi-settings-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn defaults_equal_the_engine_behaviour_before_settings() {
        let s = Settings::default();
        assert_eq!(
            s.display.resolution,
            (1280, 720),
            "the window main.rs opened"
        );
        assert_eq!(s.display.mode, DisplayMode::Windowed);
        assert!(s.display.vsync, "the context's AutoVsync");
        assert!(s.graphics.is_original(), "all enhancements off");
        assert_eq!(Preset::of(&s.graphics), Preset::Original);
        // The zones' own lamps light them, as in the original; nothing else.
        assert_eq!(s.graphics.adapter(), lamps());
        assert_eq!(
            [
                s.audio.master,
                s.audio.music,
                s.audio.effects,
                s.audio.voice
            ],
            [100; 4]
        );
        // Every built-in key is bound, and default bindings remap the chat
        // line's key and Strike's alone.
        for action in Action::ALL {
            assert_eq!(s.controls.bindings.key(action), action.default_key());
        }
        for (code, _, _) in KEYS.iter().chain(
            RESERVED
                .iter()
                .map(|(c, n)| (*c, *n, *n))
                .collect::<Vec<_>>()
                .iter(),
        ) {
            let engine = match *code {
                KeyCode::Space => KeyCode::KeyT,
                KeyCode::Backquote => KeyCode::Space,
                code => code,
            };
            assert_eq!(s.controls.bindings.translate(*code), Some(engine));
        }
        assert_eq!(s.controls.camera_axes(), (1., 1.));
        assert_eq!(s.controls.mouse_axes(), (1., 1.));
        assert_eq!(s.gameplay.hud_factor(), 1.);
        assert!(s.gameplay.name_plates);
        assert_eq!(s.gameplay.battle_log_view, BattleLogView::Battle);
        assert_eq!(s.gameplay.battle_log_wording, BattleLogWording::Original);
        assert!(s.gameplay.cutscene_skip && !s.gameplay.skip_seen_only);
        // Damage numbers follow FFXI_DAMAGE_NUMBERS exactly.
        assert!(s.gameplay.damage_numbers.enabled(true));
        assert!(!s.gameplay.damage_numbers.enabled(false));
        assert!(!DamageNumbers::Off.enabled(true));
        assert!(DamageNumbers::On.enabled(false));
    }

    #[test]
    fn round_trip_keeps_every_field() {
        let mut s = Settings {
            display: DisplaySettings {
                resolution: (1920, 1080),
                mode: DisplayMode::Borderless,
                vsync: false,
            },
            graphics: Preset::High.graphics().unwrap(),
            ..Settings::default()
        };
        s.graphics.bloom = false;
        s.audio = AudioSettings {
            master: 80,
            music: 35,
            effects: 0,
            voice: 55,
        };
        s.controls
            .bindings
            .bind(Action::MoveForward, KeyCode::ArrowUp)
            .unwrap_err();
        s.controls
            .bindings
            .swap(Action::MoveForward, KeyCode::ArrowUp)
            .unwrap();
        s.controls.camera_speed = 150;
        s.controls.invert_y = true;
        s.controls.mouse_sensitivity = 50;
        s.controls.auto_target = AutoTarget::InView;
        s.controls.stick_deadzone = 35;
        s.controls.stick_invert_y = true;
        s.gameplay = GameplaySettings {
            interface: InterfaceStyle::Modern,
            field_panels: FieldPanels::Developer,
            damage_numbers: DamageNumbers::On,
            name_plates: false,
            enemy_levels: false,
            hud_scale: 125,
            battle_log_view: BattleLogView::Chat,
            battle_log_wording: BattleLogWording::Engine,
            cutscene_skip: false,
            skip_seen_only: true,
            log_lines: 5,
            log_hold: 30,
            log_text: 150,
            log_colours: {
                let mut c = Colours::default();
                c.set(Tone::Taken, Colour::Pink);
                c.set(Tone::Chat, Colour::Cyan);
                c
            },
            text_font: TextFont::Engine,
            figure_style: FigureStyle::Italic,
            minimap_range: MinimapRange::Metres(192),
            minimap_rotation: MinimapRotation::Camera,
            bare_insert: true,
            engine_windows: true,
            classic_hotbar: HotbarShown::Held,
            hotbar_rows: false,
            target_lines: TargetLines::Both,
            exit_lines: false,
        };
        s.rules = RulesSettings {
            experience: 250,
            drops: 1000,
            gil: 50,
            enemy_damage: 175,
            enemy_hp: 425,
            nm_hp: 25,
            movement: 200,
            respawn: 25,
            skill_ups: 400,
            aggression: false,
            retail_shops: false,
            auction_house: true,
            craft_limit: world_core::crafting::CraftLimit::Retail,
            job_quests: false,
            owned_maps: true,
            ability_wait: 40,
            all_gil: true,
            burst_window: 25,
            nm_spawns: world_core::area_combat::NmSpawns::Fast,
            mark_placeholders: false,
            save_resting: true,
            autosave: 15,
            fishing_limit: world_core::fishing::FatigueLimit::Retail,
        };
        let text = serialize(&s);
        // re825: the style round-trips through interface.toml instead.
        let mut main = parse(&text).unwrap();
        let side = serialize_interface(s.gameplay.interface, s.gameplay.field_panels);
        main.gameplay.interface = parse_interface(&side).unwrap();
        main.gameplay.field_panels = parse_field_panels(&side).unwrap();
        // re843: and the log settings through interface.toml too.
        let (lines, hold) = parse_log_settings(&serialize_interface_file(&s.gameplay));
        main.gameplay.log_lines = lines.unwrap();
        main.gameplay.log_hold = hold.unwrap();
        main.gameplay.log_text = parse_log_text(&serialize_interface_file(&s.gameplay)).unwrap();
        main.gameplay.log_colours = parse_log_colours(&serialize_interface_file(&s.gameplay));
        // re868: and the text font.
        main.gameplay.text_font = parse_text_font(&serialize_interface_file(&s.gameplay)).unwrap();
        // re896: and the map range.
        main.gameplay.minimap_range =
            parse_minimap_range(&serialize_interface_file(&s.gameplay)).unwrap();
        // re900: and the style switch key.
        main.gameplay.bare_insert =
            parse_bare_insert(&serialize_interface_file(&s.gameplay)).unwrap();
        // And the Classic windows' layouts.
        main.gameplay.engine_windows =
            parse_engine_windows(&serialize_interface_file(&s.gameplay)).unwrap();
        // And the Classic hotbar.
        main.gameplay.classic_hotbar =
            parse_classic_hotbar(&serialize_interface_file(&s.gameplay)).unwrap();
        // And Modern's Ctrl and Alt rows.
        main.gameplay.hotbar_rows =
            parse_hotbar_rows(&serialize_interface_file(&s.gameplay)).unwrap();
        // re912: and the figure style.
        main.gameplay.figure_style =
            parse_figure_style(&serialize_interface_file(&s.gameplay)).unwrap();
        // And the map rotation.
        main.gameplay.minimap_rotation =
            parse_minimap_rotation(&serialize_interface_file(&s.gameplay)).unwrap();
        main.gameplay.target_lines =
            parse_target_lines(&serialize_interface_file(&s.gameplay)).unwrap();
        main.gameplay.exit_lines =
            parse_exit_lines(&serialize_interface_file(&s.gameplay)).unwrap();
        assert_eq!(main, s);
        assert_eq!(Preset::of(&s.graphics), Preset::Custom);
        assert_eq!(
            parse(&serialize(&Settings::default())),
            Ok(Settings::default())
        );
        // Through the file, atomically, in the save root.
        let root = temp_root("roundtrip");
        let path = save(&root, &s).unwrap();
        assert_eq!(path, root.join("settings.toml"));
        assert!(!root.join("settings.toml.tmp").exists());
        assert_eq!(
            load(&root),
            Loaded {
                settings: s,
                notice: None
            }
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn camera_settings_default_to_the_original_and_read_from_older_files() {
        // re728: auto-recentre on, smoothing 100 %, field of view 57 (focal
        // 350, the original's 57.5°).
        let d = Settings::default().controls;
        assert!(d.auto_recentre);
        assert_eq!((d.camera_smoothing, d.field_of_view), (100, 57));
        assert_eq!(d.rest_focal(), 350.);
        assert_eq!(d.smoothing(), 1.);
        // A file written before re728 has none of the keys: defaults.
        let old = "version = 1\n[controls]\ncamera_speed = 150\nauto_target = \"in_view\"\n";
        let s = parse(old).unwrap();
        assert!(s.controls.auto_recentre);
        assert_eq!(s.controls.camera_smoothing, 100);
        assert_eq!(s.controls.field_of_view, FOV_DEFAULT);
        assert_eq!(s.controls.camera_speed, 150);
        // Round trip.
        let mut c = Settings::default();
        c.controls.auto_recentre = false;
        c.controls.camera_smoothing = 0;
        c.controls.field_of_view = 69;
        let text = serialize(&c);
        assert!(text.contains("auto_recentre = false\n"));
        assert!(text.contains("camera_smoothing = 0\n"));
        assert!(text.contains("field_of_view = 69\n"));
        assert_eq!(parse(&text).unwrap(), c);
        assert_eq!(c.controls.smoothing(), 0.);
        // 69° is about the original's first-person focal value 280.
        assert!((c.controls.rest_focal() - 280.).abs() < 6.);
        assert!(serialize(&Settings::default()).contains("auto_recentre = true\n"));
        // Out-of-range or mistyped values are refused.
        for bad in [
            "camera_smoothing = 250",
            "field_of_view = 30",
            "field_of_view = 90",
            "auto_recentre = 1",
            "camera_smoothing = \"on\"",
        ] {
            let text = format!("version = 1\n[controls]\n{bad}\n");
            assert!(parse(&text).is_err(), "{bad}");
        }
        // Every field of view in range stays inside the zoom band.
        for fov in (FOV_RANGE.0..=FOV_RANGE.1).step_by(usize::from(FOV_RANGE.2)) {
            let c = ControlSettings {
                field_of_view: fov,
                ..ControlSettings::default()
            };
            assert!((242. ..=900.).contains(&c.rest_focal()), "{fov}");
        }
    }

    #[test]
    fn weather_and_sky_default_to_the_original_look_and_round_trip() {
        let s = Settings::default();
        // re731: Classic (the original client's weather) is the default.
        assert_eq!(s.atmosphere.weather, WeatherEffects::Classic);
        assert_eq!(s.atmosphere.sky, SkyStyle::Classic);
        assert_eq!(s.atmosphere.clouds, CloudQuality::Medium);
        assert!(!s.atmosphere.is_original());
        // A file written before re725 (or before re731 with no weather key)
        // has no weather/sky keys: it gets the defaults, Classic weather.
        let old = "version = 1\n[graphics]\nrim_lighting = true\nbloom = false\n";
        let parsed = parse(old).unwrap();
        assert_eq!(parsed.atmosphere, AtmosphereSettings::default());
        assert_eq!(parsed.atmosphere.weather, WeatherEffects::Classic);
        assert!(parsed.graphics.rim_lighting);
        // A re725 file that chose Off keeps Off.
        let off = parse("version = 1\n[graphics]\nweather = \"off\"\n").unwrap();
        assert_eq!(off.atmosphere.weather, WeatherEffects::Off);
        assert!(off.atmosphere.is_original());
        // Every combination survives the file; presets ignore it.
        for weather in WeatherEffects::ALL {
            for sky in SkyStyle::ALL {
                for clouds in CloudQuality::ALL {
                    let s = Settings {
                        atmosphere: AtmosphereSettings {
                            weather,
                            sky,
                            clouds,
                            baked_shading: clouds != CloudQuality::Low,
                        },
                        ..Settings::default()
                    };
                    let text = serialize(&s);
                    assert!(text.contains(&format!("weather = \"{}\"", weather.id())));
                    assert_eq!(Preset::of(&s.graphics), Preset::Original);
                    assert_eq!(parse(&text), Ok(s));
                }
            }
        }
        let modern = parse("version = 1\n[graphics]\nweather = \"modern\"\nsky = \"modern\"\ncloud_quality = \"high\"\n").unwrap();
        assert_eq!(
            modern.atmosphere,
            AtmosphereSettings {
                weather: WeatherEffects::Modern,
                sky: SkyStyle::Modern,
                clouds: CloudQuality::High,
                baked_shading: true,
            }
        );
        assert!(!modern.atmosphere.is_original());
        for bad in [
            "version = 1\n[graphics]\nweather = \"rainy\"\n",
            "version = 1\n[graphics]\nsky = true\n",
            "version = 1\n[graphics]\ncloud_quality = \"ultra\"\n",
            "version = 1\n[display]\nweather = \"off\"\n",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn gamepad_settings_default_read_from_older_files_and_refuse_bad_values() {
        // re743: deadzone 20 %, stick Y not inverted; files written before
        // re743 have neither key and still load with the defaults.
        let d = Settings::default().controls;
        assert_eq!((d.stick_deadzone, d.stick_invert_y), (20, false));
        let old = "version = 1\n[controls]\ncamera_speed = 150\n";
        let s = parse(old).unwrap();
        assert_eq!(s.controls.stick_deadzone, DEADZONE_DEFAULT);
        assert!(!s.controls.stick_invert_y);
        let text = serialize(&Settings::default());
        assert!(text.contains("stick_deadzone = 20\n"));
        assert!(text.contains("stick_invert_y = false\n"));
        let s =
            parse("version = 1\n[controls]\nstick_deadzone = 45\nstick_invert_y = true\n").unwrap();
        assert_eq!(
            (s.controls.stick_deadzone, s.controls.stick_invert_y),
            (45, true)
        );
        for bad in [
            "stick_deadzone = 0",
            "stick_deadzone = 80",
            "stick_invert_y = 1",
        ] {
            assert!(
                parse(&format!("version = 1\n[controls]\n{bad}\n")).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn gameplay_rates_default_to_today_read_from_older_files_and_refuse_bad_values() {
        // re754: every rate 1x, and the host receives exactly the default
        // rule set (today's behaviour, byte for byte).
        let d = Settings::default().rules;
        assert_eq!(d, RulesSettings::default());
        assert_eq!(
            (
                d.experience,
                d.drops,
                d.gil,
                d.enemy_damage,
                d.movement,
                d.respawn,
                d.skill_ups
            ),
            (100, 100, 100, 100, 100, 100, 100)
        );
        // re774: the rates are today's; aggression is on, as in the original.
        assert!(d.aggression);
        assert_eq!(
            d.session_rules(),
            world_core::session_rules::Rules::DEFAULT
                .with_aggression(true)
                .with_job_quests(true)
                .with_burst_window(10)
                .with_nm_spawns(world_core::area_combat::NmSpawns::Standard)
        );
        assert_eq!(d.difficulty(), Difficulty::Normal);
        // A file written before re754 has no [rules] and loads the defaults.
        let old = "version = 1\n[gameplay]\nhud_scale = 125\n";
        let s = parse(old).unwrap();
        assert_eq!(s.rules, RulesSettings::default());
        assert_eq!(s.gameplay.hud_scale, 125);
        let text = serialize(&Settings::default());
        assert!(text.ends_with(
            "[rules]\nexperience = 100\ndrops = 100\ngil = 100\nenemy_damage = 100\nenemy_hp = 100\nnm_hp = 100\nmovement = 100\nrespawn = 100\nskill_ups = 100\naggression = true\nretail_shops = true\nauction_house = true\n"
        ));
        // re774: a file written before re774 has no aggression: on; it can
        // be turned off.
        assert!(
            parse("version = 1\n[rules]\nskill_ups = 100\n")
                .unwrap()
                .rules
                .aggression
        );
        let s = parse("version = 1\n[rules]\naggression = false\n").unwrap();
        assert!(!s.rules.aggression && !s.rules.session_rules().aggression());
        assert!(parse("version = 1\n[rules]\naggression = 2\n").is_err());
        // A file written before re760 has no skill_ups: 1x.
        let s = parse(
            "version = 1\n[rules]\nexperience = 200\ndrops = 100\ngil = 100\nenemy_damage = 100\nmovement = 100\nrespawn = 100\n",
        )
        .unwrap();
        assert_eq!(s.rules.skill_ups, 100);
        assert_eq!(s.rules.experience, 200);
        let s = parse("version = 1\n[rules]\nskill_ups = 750\n").unwrap();
        assert_eq!(s.rules.session_rules().skill_up_percent(), 750);
        let s = parse(
            "version = 1\n[rules]\nexperience = 1000\ndrops = 50\ngil = 300\nenemy_damage = 225\nmovement = 150\nrespawn = 50\n",
        )
        .unwrap();
        assert_eq!(
            s.rules,
            RulesSettings {
                experience: 1000,
                drops: 50,
                gil: 300,
                enemy_damage: 225,
                // re809: no HP rates in the file: they follow the damage.
                enemy_hp: 225,
                nm_hp: 225,
                movement: 150,
                respawn: 50,
                skill_ups: 100,
                aggression: true,
                retail_shops: true,
                auction_house: true,
                craft_limit: world_core::crafting::CraftLimit::None,
                job_quests: true,
                owned_maps: false,
                ability_wait: 100,
                all_gil: false,
                burst_window: 10,
                nm_spawns: world_core::area_combat::NmSpawns::Standard,
                mark_placeholders: true,
                save_resting: false,
                autosave: 5,
                fishing_limit: world_core::fishing::FatigueLimit::None,
            }
        );
        assert_eq!(s.rules.difficulty(), Difficulty::Custom);
        for bad in [
            "experience = 0",
            "experience = 1100",
            "experience = 110",
            "drops = 20000",
            "gil = \"2x\"",
            "enemy_damage = 25",
            "enemy_damage = 400",
            "movement = 40",
            "movement = 250",
            "respawn = 10",
            "respawn = 150",
            "skill_ups = 0",
            "skill_ups = 40",
            "skill_ups = 110",
            "skill_ups = 2000",
            "speed = 100",
        ] {
            assert!(
                parse(&format!("version = 1\n[rules]\n{bad}\n")).is_err(),
                "{bad}"
            );
        }
        // Presets and labels.
        for (d, p) in [
            (Difficulty::Easy, 50),
            (Difficulty::Normal, 100),
            (Difficulty::Hard, 150),
            (Difficulty::VeryHard, 200),
        ] {
            assert_eq!(Difficulty::of(p), d);
            assert_eq!(d.enemy_damage(), Some(p));
        }
        assert_eq!(rate_label(100), "1x");
        assert_eq!(rate_label(150), "1.5x");
        assert_eq!(rate_label(75), "0.75x");
        assert_eq!(rate_label(1000), "10x");
        assert_eq!(rate_step(100, true), 125);
        assert_eq!(rate_step(100, false), 75);
        assert_eq!(rate_step(1000, true), 1000);
        assert_eq!(rate_step(50, false), 50);
    }

    #[test]
    fn re809_hp_rates_round_trip_migrate_from_the_difficulty_and_refuse_bad_values() {
        // Today's play: both 1x, and the host gets 1x for both.
        let d = RulesSettings::default();
        assert_eq!((d.enemy_hp, d.nm_hp), (100, 100));
        let rules = d.session_rules();
        assert_eq!(
            (rules.enemy_hp_percent(), rules.nm_hp_percent()),
            (100, 100)
        );
        // Written and read back.
        let mut s = Settings::default();
        s.rules.enemy_hp = 250;
        s.rules.nm_hp = 500;
        let text = serialize(&s);
        assert!(text.contains("enemy_hp = 250\nnm_hp = 500\n"));
        assert_eq!(parse(&text), Ok(s.clone()));
        let rules = s.rules.session_rules();
        assert_eq!(
            (rules.enemy_hp_percent(), rules.nm_hp_percent()),
            (250, 500)
        );
        assert_eq!(rules.enemy_damage_percent(), 100, "HP never sets damage");
        // A file from before re809: HP followed the Difficulty, for every
        // enemy; the HP rates take the saved enemy damage, so play is
        // unchanged.
        let old = parse("version = 1\n[rules]\nenemy_damage = 150\n").unwrap();
        assert_eq!(
            (old.rules.enemy_damage, old.rules.enemy_hp, old.rules.nm_hp),
            (150, 150, 150)
        );
        assert_eq!(old.rules.difficulty(), Difficulty::Hard);
        let none = parse("version = 1\n[rules]\nexperience = 200\n").unwrap();
        assert_eq!((none.rules.enemy_hp, none.rules.nm_hp), (100, 100));
        // Either key alone is kept, the other migrates; order is free.
        let one = parse("version = 1\n[rules]\nnm_hp = 300\nenemy_damage = 50\n").unwrap();
        assert_eq!((one.rules.enemy_hp, one.rules.nm_hp), (50, 300));
        let one = parse("version = 1\n[rules]\nenemy_hp = 75\nenemy_damage = 200\n").unwrap();
        assert_eq!((one.rules.enemy_hp, one.rules.nm_hp), (75, 200));
        // The range is 0.25x..5x.
        for ok in [
            "enemy_hp = 25",
            "enemy_hp = 500",
            "nm_hp = 25",
            "nm_hp = 500",
        ] {
            assert!(
                parse(&format!("version = 1\n[rules]\n{ok}\n")).is_ok(),
                "{ok}"
            );
        }
        for bad in [
            "enemy_hp = 0",
            "enemy_hp = 20",
            "enemy_hp = 525",
            "nm_hp = 10",
            "nm_hp = 1000",
            "nm_hp = true",
        ] {
            assert!(
                parse(&format!("version = 1\n[rules]\n{bad}\n")).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn auto_target_defaults_to_any_direction_and_reads_from_older_files() {
        assert_eq!(
            Settings::default().controls.auto_target,
            AutoTarget::AnyDirection
        );
        // A file written before re719 has no auto_target key: it still loads,
        // every other value kept, with the default selection.
        let old = "version = 1\n[controls]\ncamera_speed = 150\nmouse_sensitivity = 50\n";
        let s = parse(old).unwrap();
        assert_eq!(s.controls.auto_target, AutoTarget::AnyDirection);
        assert_eq!(s.controls.camera_speed, 150);
        let faithful = parse("version = 1\n[controls]\nauto_target = \"in_view\"\n").unwrap();
        assert_eq!(faithful.controls.auto_target, AutoTarget::InView);
        assert!(serialize(&faithful).contains("auto_target = \"in_view\"\n"));
        assert!(serialize(&Settings::default()).contains("auto_target = \"any_direction\"\n"));
        assert!(parse("version = 1\n[controls]\nauto_target = \"behind\"\n")
            .unwrap_err()
            .contains("auto_target"));
        assert!(parse("version = 1\n[controls]\nauto_target = true\n").is_err());
    }

    /// The modern target system is what a new file gets; every file written
    /// before it exists keeps the Tab behaviour its player knows.
    #[test]
    fn target_system_defaults_to_modern_and_older_files_keep_classic() {
        assert_eq!(
            ControlSettings::default().target_system,
            TargetSystem::Modern
        );
        // Written as a directive line, which a build without the setting
        // reads as a comment, and always, so a new file is not taken for an
        // old one.
        let text = serialize(&Settings::default());
        assert!(text.contains("#! target_system = \"modern\"\n"), "{text}");
        assert!(!text.contains("\ntarget_system ="));
        // A file without the key (every file before it) reads Classic, while
        // every other control it does hold is kept.
        let old = parse("version = 1\n[controls]\ncamera_speed = 150\nauto_target = \"in_view\"\n")
            .unwrap();
        assert_eq!(old.controls.target_system, TargetSystem::Classic);
        assert_eq!(old.controls.camera_speed, 150);
        assert_eq!(old.controls.auto_target, AutoTarget::InView);
        // Naming it is honoured either way, and round-trips.
        let classic = parse("version = 1\n[controls]\n#! target_system = \"classic\"\n").unwrap();
        assert_eq!(classic.controls.target_system, TargetSystem::Classic);
        assert!(serialize(&classic).contains("#! target_system = \"classic\"\n"));
        // A hand-written plain key is read too, in either form.
        let plain = parse("version = 1\n[controls]\ntarget_system = \"classic\"\n").unwrap();
        assert_eq!(plain.controls.target_system, TargetSystem::Classic);
        let modern = parse("version = 1\n[controls]\ntarget_system = \"modern\"\n").unwrap();
        assert_eq!(modern.controls.target_system, TargetSystem::Modern);
        assert_eq!(parse(&serialize(&modern)).unwrap(), modern);
        // Anything else is refused, the directive form included.
        assert!(
            parse("version = 1\n[controls]\ntarget_system = \"weighed\"\n")
                .unwrap_err()
                .contains("target_system")
        );
        assert!(parse("version = 1\n[controls]\ntarget_system = true\n").is_err());
        assert!(
            parse("version = 1\n[controls]\n#! target_system = \"weighed\"\n")
                .unwrap_err()
                .contains("target_system")
        );
        assert!(parse("version = 1\n[controls]\n#! target_system = true\n").is_err());
        assert!(parse("version = 1\n[controls]\n#! target_system\n").is_err());
        assert!(parse("version = 1\n#! target_system = \"modern\"\n").is_err());
        assert!(parse("version = 1\n[audio]\n#! target_system = \"modern\"\n").is_err());
        // The two settings are independent: a Classic file keeps its choice
        // when it saves, and a Modern one leaves it alone.
        let modern_with_classic = parse(
            "version = 1\n[controls]\ntarget_system = \"modern\"\nauto_target = \"in_view\"\n",
        )
        .unwrap();
        assert_eq!(modern_with_classic.controls.auto_target, AutoTarget::InView);
        assert!(serialize(&modern_with_classic).contains("auto_target = \"in_view\"\n"));
    }

    /// Tab's camera lock is on by default and for every file written before
    /// the setting; off is written as a directive line an older build reads
    /// as a comment.
    #[test]
    fn enemy_levels_default_on_and_round_trip_off() {
        assert!(Settings::default().gameplay.enemy_levels);
        let text = serialize(&Settings::default());
        assert!(!text.contains("enemy_levels"), "{text}");
        assert!(parse(&text).unwrap().gameplay.enemy_levels);
        let mut off = Settings::default();
        off.gameplay.enemy_levels = false;
        let text = serialize(&off);
        assert!(text.contains("#! enemy_levels = false\n"), "{text}");
        assert_eq!(parse(&text).unwrap(), off);
        for bad in [
            "version = 1\n[gameplay]\n#! enemy_levels = maybe\n",
            "version = 1\n[controls]\n#! enemy_levels = false\n",
        ] {
            assert!(parse(bad).unwrap_err().contains("enemy_levels"), "{bad}");
        }
    }
    #[test]
    fn tab_lock_defaults_on_and_round_trips_off() {
        assert!(ControlSettings::default().tab_lock);
        let text = serialize(&Settings::default());
        assert!(!text.contains("tab_lock"), "{text}");
        let old = parse("version = 1\n[controls]\ncamera_speed = 150\n").unwrap();
        assert!(old.controls.tab_lock);
        let mut off = Settings::default();
        off.controls.tab_lock = false;
        let text = serialize(&off);
        assert!(text.contains("#! tab_lock = false\n"), "{text}");
        assert_eq!(parse(&text).unwrap(), off);
        assert!(
            parse("version = 1\n[controls]\n#! tab_lock = true\n")
                .unwrap()
                .controls
                .tab_lock
        );
        for bad in [
            "version = 1\n[controls]\n#! tab_lock = maybe\n",
            "version = 1\n[controls]\n#! tab_lock\n",
            "version = 1\n[audio]\n#! tab_lock = false\n",
        ] {
            assert!(parse(bad).unwrap_err().contains("tab_lock"), "{bad}");
        }
    }

    #[test]
    fn lock_on_key_and_button_round_trip_and_old_files_keep_their_keys() {
        // Defaults write nothing a build before them would refuse.
        let text = serialize(&Settings::default());
        assert!(
            !text.contains("lock_on") && !text.contains("pad_lock"),
            "{text}"
        );
        let mut s = Settings::default();
        assert_eq!(
            s.controls.bindings.key(Action::LockOn),
            KeyCode::NumpadMultiply
        );
        s.controls
            .bindings
            .bind(Action::LockOn, KeyCode::KeyR)
            .unwrap();
        for button in PadLock::ALL {
            s.controls.pad_lock = button;
            let text = serialize(&s);
            assert!(text.contains("#! lock_on = \"R\"\n"), "{text}");
            assert_eq!(parse(&text).unwrap(), s);
        }
        // A file from before: Numpad * already bound to something else.
        let old = parse("version = 1\n[bindings]\nautorun = \"NumpadMultiply\"\n").unwrap();
        let b = &old.controls.bindings;
        assert_eq!(b.key(Action::Autorun), KeyCode::NumpadMultiply);
        assert_eq!(b.key(Action::LockOn), KeyCode::End);
        assert_eq!(parse(&serialize(&old)).unwrap(), old);
        for bad in [
            "version = 1\n[bindings]\n#! lock_on = \"K\"\n",
            "version = 1\n[controls]\n#! lock_on = \"R\"\n",
            "version = 1\n[controls]\n#! pad_lock = \"start\"\n",
            "version = 1\n[audio]\n#! pad_lock = \"l3\"\n",
        ] {
            assert!(parse(bad).unwrap_err().contains("lock"), "{bad}");
        }
    }

    #[test]
    fn the_map_key_round_trips_and_is_hidden_from_older_builds() {
        let mut s = Settings::default();
        assert_eq!(s.controls.bindings.key(Action::Map), KeyCode::KeyM);
        assert!(!serialize(&s).contains("map ="));
        s.controls
            .bindings
            .bind(Action::Map, KeyCode::Insert)
            .unwrap();
        let text = serialize(&s);
        assert!(text.contains("#! map = \"Insert\"\n"), "{text}");
        assert_eq!(parse(&text).unwrap(), s);
        let b = &s.controls.bindings;
        assert_eq!(b.translate(KeyCode::Insert), Some(KeyCode::KeyM));
        assert_eq!(b.translate(KeyCode::KeyM), None);
        for bad in [
            "version = 1\n[bindings]\n#! map = \"K\"\n",
            "version = 1\n[controls]\n#! map = \"R\"\n",
        ] {
            assert!(parse(bad).unwrap_err().contains("map"), "{bad}");
        }
    }

    #[test]
    fn space_opens_the_chat_line_and_older_files_follow() {
        let d = Settings::default();
        let b = &d.controls.bindings;
        assert_eq!(b.key(Action::Chat), KeyCode::Space);
        assert_eq!(b.translate(KeyCode::Space), Some(KeyCode::KeyT));
        // T goes on opening it, and Strike has a key of its own.
        assert_eq!(b.translate(KeyCode::KeyT), Some(KeyCode::KeyT));
        assert_eq!(b.translate(KeyCode::Backquote), Some(KeyCode::Space));
        let text = serialize(&d);
        assert!(text.contains("#! chat = \"Space\"\n"), "{text}");
        assert_eq!(parse(&text).unwrap(), d);
        // Every older file names Strike's key: on its old default it moves.
        let old = text
            .replace("#! chat = \"Space\"\n", "")
            .replace("strike = \"Backquote\"", "strike = \"Space\"");
        assert_ne!(old, text);
        assert_eq!(parse(&old).unwrap(), d);
        // What the player chose stays: Strike elsewhere, Space or ` in use.
        let of = |text: &str| parse(text).unwrap().controls.bindings;
        let b = of("version = 1\n[bindings]\nstrike = \"R\"\n");
        assert_eq!(b.key(Action::Strike), KeyCode::KeyR);
        assert_eq!(b.key(Action::Chat), KeyCode::Space);
        let b = of("version = 1\n[bindings]\nautorun = \"Space\"\nstrike = \"R\"\n");
        assert_eq!(b.key(Action::Autorun), KeyCode::Space);
        assert_eq!(b.translate(KeyCode::Space), Some(KeyCode::KeyQ));
        assert_ne!(b.key(Action::Chat), KeyCode::Space);
        let b = of("version = 1\n[bindings]\nautorun = \"Backquote\"\nstrike = \"Space\"\n");
        assert_eq!(b.key(Action::Autorun), KeyCode::Backquote);
        assert_eq!(b.key(Action::Chat), KeyCode::Space);
        // A file of this build keeps Strike on Space when it was put there.
        let mut s = Settings::default();
        let b = &mut s.controls.bindings;
        assert_eq!(
            b.swap(Action::Strike, KeyCode::Space),
            Ok(Some(Action::Chat))
        );
        assert_eq!(b.translate(KeyCode::Space), Some(KeyCode::Space));
        assert_eq!(b.translate(KeyCode::Backquote), Some(KeyCode::KeyT));
        assert_eq!(parse(&serialize(&s)).unwrap(), s);
        for bad in [
            "version = 1\n[bindings]\n#! chat = \"K\"\n",
            "version = 1\n[controls]\n#! chat = \"R\"\n",
        ] {
            assert!(parse(bad).unwrap_err().contains("chat"), "{bad}");
        }
    }

    /// The targeting reach is a new default for every file: a settings file
    /// written before it exists reads Standard, not the old 50 units.
    #[test]
    fn target_range_defaults_to_standard_round_trips_and_steps() {
        assert_eq!(
            ControlSettings::default().target_range,
            TargetRange::Standard
        );
        assert_eq!(
            TargetRange::ALL,
            [
                TargetRange::Close,
                TargetRange::Standard,
                TargetRange::Original
            ]
        );
        assert_eq!(TargetRange::Close.units(), 12.);
        assert_eq!(TargetRange::Standard.units(), 25.);
        assert_eq!(
            TargetRange::Original.units(),
            world_core::authority::TARGET_RANGE,
            "the widest step is exactly the engine's old reach"
        );
        // Written always, as a directive line an older build reads as a
        // comment, beside the target system.
        let text = serialize(&Settings::default());
        assert!(text.contains("#! target_range = \"standard\"\n"), "{text}");
        assert!(!text.contains("\ntarget_range ="));
        // A file without the key reads Standard, and the other control it
        // holds is kept.
        let old =
            parse("version = 1\n[controls]\ncamera_speed = 150\ntarget_system = \"classic\"\n")
                .unwrap();
        assert_eq!(old.controls.target_range, TargetRange::Standard);
        assert_eq!(old.controls.camera_speed, 150);
        // Named either way, and round-tripped.
        for (id, range) in [
            ("close", TargetRange::Close),
            ("standard", TargetRange::Standard),
            ("original", TargetRange::Original),
        ] {
            let directive = parse(&format!(
                "version = 1\n[controls]\n#! target_range = \"{id}\"\n"
            ))
            .unwrap();
            assert_eq!(directive.controls.target_range, range);
            let plain = parse(&format!(
                "version = 1\n[controls]\ntarget_range = \"{id}\"\n"
            ))
            .unwrap();
            assert_eq!(plain.controls.target_range, range);
            assert_eq!(parse(&serialize(&plain)).unwrap(), plain);
        }
        // Anything else is refused, in either form and section.
        for bad in [
            "version = 1\n[controls]\ntarget_range = \"far\"\n",
            "version = 1\n[controls]\ntarget_range = 25\n",
            "version = 1\n[controls]\n#! target_range = \"far\"\n",
            "version = 1\n[controls]\n#! target_range = true\n",
            "version = 1\n[audio]\n#! target_range = \"close\"\n",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    /// ENGINE-AUTHORED draw distance: Far by default (also for a file
    /// written before it exists), Standard is the original's 50 units, and
    /// the line is a directive older builds read as a comment.
    #[test]
    fn draw_distance_defaults_to_far_round_trips_and_refuses_the_rest() {
        assert_eq!(Settings::default().draw_distance, DrawDistance::Far);
        assert_eq!(
            DrawDistance::Standard.units(),
            world_core::authority::TARGET_RANGE,
            "Standard is exactly the engine's old reach"
        );
        assert!(DrawDistance::ALL
            .windows(2)
            .all(|w| w[0].units() < w[1].units()));
        let text = serialize(&Settings::default());
        assert!(text.contains("\n#! draw_distance = \"far\"\n"), "{text}");
        let graphics = text.find("[graphics]").unwrap();
        let audio = text.find("[audio]").unwrap();
        let line = text.find("#! draw_distance").unwrap();
        assert!(graphics < line && line < audio, "{text}");
        let old = parse("version = 1\n[graphics]\nbloom = true\n").unwrap();
        assert_eq!(old.draw_distance, DrawDistance::Far);
        assert!(old.graphics.bloom);
        for (id, distance) in [
            ("standard", DrawDistance::Standard),
            ("far", DrawDistance::Far),
            ("very_far", DrawDistance::VeryFar),
        ] {
            let s = parse(&format!(
                "version = 1\n[graphics]\n#! draw_distance = \"{id}\"\n"
            ))
            .unwrap();
            assert_eq!(s.draw_distance, distance);
            assert_eq!(parse(&serialize(&s)).unwrap(), s);
        }
        for bad in [
            "version = 1\n[graphics]\n#! draw_distance = \"near\"\n",
            "version = 1\n[graphics]\n#! draw_distance = 80\n",
            "version = 1\n[graphics]\n#! draw_distance_x = \"far\"\n",
            "version = 1\n[audio]\n#! draw_distance = \"far\"\n",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn missing_old_newer_and_invalid_files_fall_back_with_a_message() {
        let root = temp_root("fallback");
        // Missing: silent defaults, and nothing is created by reading.
        assert_eq!(
            load(&root),
            Loaded {
                settings: Settings::default(),
                notice: None
            }
        );
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0);
        let cases = [
            ("[audio]\nmaster = 50\n", "has no version"),
            ("version = 0\n[audio]\nmaster = 50\n", "older than"),
            ("version = 2\n", "newer engine"),
            (
                "version = 1\n[audio]\nmaster = 150\n",
                "line 3: master = 150",
            ),
            ("version = 1\n[audio]\nloud = 5\n", "unknown key loud"),
            ("version = 1\n[sound]\n", "unknown section"),
            ("version = 1\nnonsense\n", "expected key = value"),
            (
                "version = 1\n[bindings]\nmove_forward = \"S\"\n",
                "binds S to both Move forward and Move back",
            ),
            (
                "version = 1\n[bindings]\nmove_forward = \"K\"\n",
                "not a valid value",
            ),
            (
                "version = 1\n[display]\nresolution = \"wide\"\n",
                "not a valid value",
            ),
        ];
        for (text, reason) in cases {
            std::fs::write(path_in(&root), text).unwrap();
            let loaded = load(&root);
            assert_eq!(loaded.settings, Settings::default(), "{text}");
            let notice = loaded.notice.unwrap();
            assert!(notice.contains(reason), "{notice} lacks {reason}");
            assert!(notice.ends_with("using default settings."), "{notice}");
            // The bad file is left for the player until they save over it.
            assert_eq!(std::fs::read_to_string(path_in(&root)).unwrap(), text);
        }
        std::fs::write(path_in(&root), [0xff, 0xfe]).unwrap();
        assert!(load(&root).notice.unwrap().contains("not UTF-8"));
        // Comments and omitted keys are fine.
        std::fs::write(
            path_in(&root),
            "# mine\nversion = 1 # current\n[audio]\nmusic = 40 # quieter\n",
        )
        .unwrap();
        let loaded = load(&root);
        assert_eq!(loaded.notice, None);
        assert_eq!(loaded.settings.audio.music, 40);
        assert_eq!(loaded.settings.audio.master, 100);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn keybinding_conflicts_are_detected_and_swaps_exchange_keys() {
        let mut b = Bindings::default();
        assert_eq!(
            b.bind(Action::MoveForward, KeyCode::KeyS),
            Err(Conflict::Action(Action::MoveBack))
        );
        assert_eq!(
            b.bind(Action::MoveForward, KeyCode::KeyK),
            Err(Conflict::Reserved)
        );
        assert_eq!(
            b.bind(Action::Strike, KeyCode::Enter),
            Err(Conflict::Reserved)
        );
        assert_eq!(
            b.bind(Action::Strike, KeyCode::ShiftLeft),
            Err(Conflict::Unsupported)
        );
        assert!(b.is_default(), "refused binds change nothing");
        // Rebinding to its own key is allowed and changes nothing.
        assert_eq!(b.bind(Action::MoveForward, KeyCode::KeyW), Ok(()));
        assert!(b.is_default());
        // A free key: W is then swallowed, the new key stands for W.
        assert_eq!(b.bind(Action::MoveForward, KeyCode::Digit8), Ok(()));
        assert_eq!(b.translate(KeyCode::Digit8), Some(KeyCode::KeyW));
        assert_eq!(b.translate(KeyCode::KeyW), None);
        assert_eq!(
            b.translate(KeyCode::KeyK),
            Some(KeyCode::KeyK),
            "fixed keys pass"
        );
        // A swap exchanges the two actions' keys.
        assert_eq!(
            b.swap(Action::MoveBack, KeyCode::Digit8),
            Ok(Some(Action::MoveForward))
        );
        assert_eq!(b.key(Action::MoveBack), KeyCode::Digit8);
        assert_eq!(b.key(Action::MoveForward), KeyCode::KeyS);
        assert_eq!(b.translate(KeyCode::KeyS), Some(KeyCode::KeyW));
        assert_eq!(b.translate(KeyCode::Digit8), Some(KeyCode::KeyS));
        assert_eq!(
            b.swap(Action::MoveBack, KeyCode::F9),
            Err(Conflict::Reserved)
        );
        // R (home point after defeat) may carry an action such as autorun;
        // the field passes R through while the player is downed.
        let mut r = Bindings::default();
        assert_eq!(r.bind(Action::Autorun, KeyCode::KeyR), Ok(()));
        assert_eq!(r.translate(KeyCode::KeyR), Some(KeyCode::KeyQ));
        assert_eq!(r.translate(KeyCode::KeyQ), None);
        // No key is ever bound twice.
        let keys: std::collections::HashSet<_> = Action::ALL.map(|a| b.key(a)).into();
        assert_eq!(keys.len(), Action::ALL.len());
        // Every default key is offered and none is reserved.
        for action in Action::ALL {
            assert!(key_name(action.default_key()).is_some());
            assert!(!RESERVED.iter().any(|r| r.0 == action.default_key()));
        }
    }

    #[test]
    fn baked_shading_defaults_on_round_trips_and_older_files_get_it_on() {
        // re786: the zone meshes' vertex colours, on by default.
        let d = Settings::default();
        assert!(d.atmosphere.baked_shading);
        assert!(serialize(&d).contains("\ncloud_quality = \"medium\"\nbaked_shading = true\n"));
        let old = parse("version = 1\n[graphics]\nweather = \"off\"\n").unwrap();
        assert!(old.atmosphere.baked_shading);
        let off = parse("version = 1\n[graphics]\nbaked_shading = false\n").unwrap();
        assert!(!off.atmosphere.baked_shading);
        assert_eq!(parse(&serialize(&off)).unwrap(), off);
        // It is not an enhancement: the presets ignore it.
        assert!(off.graphics.is_original());
        assert_eq!(Preset::of(&off.graphics), Preset::Original);
        for bad in ["\"flat\"", "2"] {
            let text = format!("version = 1\n[graphics]\nbaked_shading = {bad}\n");
            assert!(parse(&text).is_err(), "{bad}");
        }
    }

    #[test]
    fn indoor_light_is_kept_only_when_changed_and_older_files_get_the_default() {
        let d = Settings::default();
        assert_eq!(d.graphics.indoor_light, 100);
        assert!(!serialize(&d).contains("indoor_light"));
        for n in [0u16, 25, 100, 300] {
            let mut s = Settings::default();
            s.graphics.indoor_light = n;
            assert_eq!(parse(&serialize(&s)).unwrap(), s, "{n}");
            assert_eq!(Preset::of(&s.graphics), Preset::of(&d.graphics));
        }
        for bad in ["-25", "325", "on"] {
            let text = format!("version = 1\n[graphics]\n#! indoor_light = {bad}\n");
            assert!(parse(&text).is_err(), "{bad}");
        }
    }

    #[test]
    fn bloom_intensity_defaults_parses_round_trips_and_older_files_get_the_default() {
        let d = Settings::default();
        assert_eq!(d.graphics.bloom_intensity, 100);
        assert!(serialize(&d).contains("\nbloom = false\nbloom_intensity = 100\n"));
        // A file written before re740 has no key: the default, 100.
        let old = parse("version = 1\n[graphics]\nbloom = true\n").unwrap();
        assert!(old.graphics.bloom);
        assert_eq!(old.graphics.bloom_intensity, 100);
        for n in [0u16, 50, 100, 150, 200] {
            let text = format!("version = 1\n[graphics]\nbloom = true\nbloom_intensity = {n}\n");
            let s = parse(&text).unwrap();
            assert_eq!(s.graphics.bloom_intensity, n);
            assert_eq!(parse(&serialize(&s)).unwrap(), s);
            assert_eq!(s.graphics.adapter().bloom_intensity, n);
            // The intensity tunes bloom; it does not make a preset Custom.
            let mut high = Preset::High.graphics().unwrap();
            high.bloom_intensity = n;
            assert_eq!(Preset::of(&high), Preset::High);
        }
        for bad in ["-10", "210", "\"loud\"", "on"] {
            let text = format!("version = 1\n[graphics]\nbloom_intensity = {bad}\n");
            assert!(parse(&text).is_err(), "{bad}");
        }
        // With bloom off the intensity changes nothing: still the original.
        let quiet = parse("version = 1\n[graphics]\nbloom_intensity = 30\n").unwrap();
        assert!(quiet.graphics.is_original());
        assert!(renderer::GraphicsOptions {
            local_lights: false,
            ..quiet.graphics.adapter()
        }
        .is_off());
    }

    #[test]
    fn presets_name_their_toggles() {
        for p in Preset::CHOICES {
            assert_eq!(Preset::of(&p.graphics().unwrap()), p);
        }
        use renderer::{AntiAliasing as Aa, GraphicsOptions, ShadowQuality};
        // High is everything the renderer offers at its highest setting,
        // except dynamic lighting, which has its own switch (re887).
        assert_eq!(
            Preset::High.graphics().unwrap().adapter(),
            GraphicsOptions {
                effect_lights: false,
                natural_light: false,
                atmospherics: false,
                materials: false,
                water: false,
                ..GraphicsOptions::ALL
            }
        );
        assert_eq!(
            Preset::Balanced.graphics().unwrap().adapter(),
            GraphicsOptions {
                rim_lighting: true,
                anti_aliasing: Aa::Fxaa,
                shadows: ShadowQuality::Low,
                ambient_occlusion: false,
                bloom: false,
                bloom_intensity: renderer::DEFAULT_BLOOM_INTENSITY,
                local_lights: true,
                effect_lights: false,
                ..GraphicsOptions::default()
            }
        );
        assert_eq!(Preset::Original.graphics().unwrap().adapter(), lamps());
        // A re693 file's "msaa4" reads as FXAA and is written back as such.
        let old = parse("version = 1\n[graphics]\nanti_aliasing = \"msaa4\"\n").unwrap();
        assert_eq!(old.graphics.anti_aliasing, AntiAliasing::Fxaa);
        assert!(serialize(&old).contains("anti_aliasing = \"fxaa\""));
    }

    #[test]
    fn interface_style_defaults_classic_round_trips_and_refuses_bad_values() {
        // re820: every file before the key existed reads Classic.
        let old = parse("version = 1\n[gameplay]\nname_plates = true\n").unwrap();
        assert_eq!(old.gameplay.interface, InterfaceStyle::Classic);
        assert_eq!(
            Settings::default().gameplay.interface,
            InterfaceStyle::Classic
        );
        let mut s = Settings::default();
        s.gameplay.interface = InterfaceStyle::Modern;
        // re825: settings.toml never carries the key (older builds refuse
        // unknown keys); a v115 file that does still parses.
        let text = serialize(&s);
        assert!(!text.contains("interface_style"));
        assert_eq!(
            parse(&text).unwrap().gameplay.interface,
            InterfaceStyle::Classic
        );
        let v115 = text.replace("[gameplay]\n", "[gameplay]\ninterface_style = \"modern\"\n");
        assert_eq!(parse(&v115).unwrap(), s);
        assert_eq!(
            parse_interface(&serialize_interface(
                InterfaceStyle::Modern,
                FieldPanels::Retail
            )),
            Some(InterfaceStyle::Modern)
        );
        assert_eq!(parse_interface("interface_style = \"fancy\"\n"), None);
        assert!(parse("version = 1\n[gameplay]\ninterface_style = \"fancy\"\n").is_err());
        assert!(parse("version = 1\n[gameplay]\ninterface_style = true\n").is_err());
        assert_eq!(InterfaceStyle::Classic.toggled(), InterfaceStyle::Modern);
        assert_eq!(InterfaceStyle::Modern.toggled(), InterfaceStyle::Classic);
    }

    /// re837: the field panels live in interface.toml beside the style; a
    /// file without the line (v115-v117) reads Retail, and the new line is
    /// one that v116/v117's reader (the first `interface_style` line) skips.
    #[test]
    fn field_panels_default_retail_and_stay_out_of_settings_toml() {
        assert_eq!(
            Settings::default().gameplay.field_panels,
            FieldPanels::Retail
        );
        let mut s = Settings::default();
        s.gameplay.field_panels = FieldPanels::Developer;
        assert!(!serialize(&s).contains("field_panels"));
        assert_eq!(parse(&serialize(&s)).unwrap(), Settings::default());
        let side = serialize_interface(InterfaceStyle::Classic, FieldPanels::Developer);
        assert_eq!(parse_field_panels(&side), Some(FieldPanels::Developer));
        assert_eq!(parse_interface(&side), Some(InterfaceStyle::Classic));
        let v117 = "interface_style = \"modern\"\n";
        assert_eq!(parse_field_panels(v117), None);
        assert_eq!(parse_interface(v117), Some(InterfaceStyle::Modern));
        assert_eq!(parse_field_panels("field_panels = \"debug\"\n"), None);
        // The v116/v117 reader: the first valid `interface_style` line.
        let old_reader = |text: &str| {
            text.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
                .find_map(|l| {
                    let (key, value) = l.split_once('=')?;
                    (key.trim() == "interface_style").then_some(())?;
                    let value = value.trim().strip_prefix('"')?.strip_suffix('"')?;
                    InterfaceStyle::ALL.into_iter().find(|i| i.id() == value)
                })
        };
        let modern = serialize_interface(InterfaceStyle::Modern, FieldPanels::Developer);
        assert_eq!(old_reader(&modern), Some(InterfaceStyle::Modern));
        let root = std::env::temp_dir().join(format!("re837-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        save(&root, &s).unwrap();
        assert_eq!(load(&root).settings, s);
        std::fs::write(root.join(INTERFACE_FILE_NAME), v117).unwrap();
        assert_eq!(
            load(&root).settings.gameplay.field_panels,
            FieldPanels::Retail
        );
        assert_eq!(FieldPanels::Retail.toggled(), FieldPanels::Developer);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// re843: the Classic log's rows and hold live in interface.toml (never
    /// settings.toml); files without them keep re837's 8 rows and 15 s;
    /// bad values are ignored; the readers of v116-v118 still find their
    /// lines.
    #[test]
    fn log_settings_default_round_trip_and_stay_out_of_settings_toml() {
        let d = GameplaySettings::default();
        assert_eq!((d.log_lines, d.log_hold), (8, 15));
        assert_eq!(d.log_policy(), (8, Some(15 * 60)));
        let always = GameplaySettings {
            log_hold: 0,
            log_lines: 3,
            ..d
        };
        assert_eq!(always.log_policy(), (3, None));
        let file = serialize_interface_file(&always);
        assert_eq!(parse_log_settings(&file), (Some(3), Some(0)));
        assert_eq!(parse_interface(&file), Some(InterfaceStyle::Classic));
        assert_eq!(parse_field_panels(&file), Some(FieldPanels::Retail));
        assert_eq!(
            parse_log_settings("interface_style = \"modern\"\n"),
            (None, None)
        );
        assert_eq!(
            parse_log_settings("log_lines = 0\nlog_hold = 7\n"),
            (None, None)
        );
        assert_eq!(
            parse_log_settings("log_lines = 9\nlog_hold = -5\n"),
            (None, None)
        );
        assert_eq!(parse_log_settings("log_lines = \"4\"\n"), (None, None));
        let text = serialize(&Settings {
            gameplay: always,
            ..Settings::default()
        });
        assert!(!text.contains("log_lines") && !text.contains("log_hold"));
        // v116/v117: the first interface_style line; v118: the two keys.
        let first = file
            .lines()
            .find(|l| l.trim_start().starts_with("interface_style"))
            .unwrap();
        assert_eq!(first, "interface_style = \"classic\"");
        let root = temp_root("log-settings");
        save(
            &root,
            &Settings {
                gameplay: always,
                ..Settings::default()
            },
        )
        .unwrap();
        let loaded = load(&root).settings.gameplay;
        assert_eq!((loaded.log_lines, loaded.log_hold), (3, 0));
        std::fs::remove_dir_all(root).unwrap();
    }

    /// re868: the text font lives in interface.toml (never settings.toml).
    /// re908: under `text_font`; a file without it (every file before re908,
    /// which all carry `ui_font = "game"` from the old default) reads Engine
    /// (sharp), the outline font, so an old `ui_font` alone never selects
    /// the original assets; a value this build does not know reads Engine.
    /// The file still carries `ui_font` for builds re868-re907 (game for
    /// Classic (game), engine otherwise), and their readers (the line
    /// readers above, unchanged since re843) find their values unchanged.
    #[test]
    fn text_font_defaults_to_engine_round_trips_and_older_readers_ignore_it() {
        assert_eq!(GameplaySettings::default().text_font, TextFont::Engine);
        assert_eq!(TextFont::Engine.toggled(), TextFont::Game);
        assert_eq!(TextFont::Game.toggled(), TextFont::Engine);
        // re913: Classic (smoothed) merged into Classic (game).
        assert_eq!(
            parse_text_font("text_font = \"smoothed\"\n"),
            Some(TextFont::Game)
        );
        // v124's interface.toml exactly as it writes it (re843's format).
        let v124 = "# Tears of Altana Offline interface settings (kept apart from settings.toml).\ninterface_style = \"modern\"\n# The Classic field's panels: retail, or developer (the objective panel, self gauges and terrain map).\nfield_panels = \"developer\"\n# The Classic log's most open rows (1-8) and how long it stays open after a new line (seconds; 0 = always open).\nlog_lines = 4\nlog_hold = 30\n";
        // v132's, with the old default `ui_font = "game"` (re896's format).
        let v132 = format!("{v124}# re868: the text font (game = Classic, the client's own font as drawn from the owned data; engine = Engine (sharp), since re872 that same font rebuilt sharp at any size); builds before re868 ignore it.\nui_font = \"game\"\n# The field map's view range: default (Classic 64 m, Modern 96 m), metres across, or area (the whole area).\nminimap_range = \"default\"\n");
        assert_eq!(parse_text_font(v124), None);
        assert_eq!(parse_text_font(&v132), None, "old ui_font is not read");
        assert_eq!(parse_text_font("ui_font = \"engine\"\n"), None);
        assert_eq!(parse_text_font("text_font = \"comic\"\n"), None);
        assert_eq!(parse_text_font("text_font = engine\n"), None);
        for font in TextFont::ALL {
            let g = GameplaySettings {
                interface: InterfaceStyle::Modern,
                field_panels: FieldPanels::Developer,
                log_lines: 4,
                log_hold: 30,
                text_font: font,
                ..GameplaySettings::default()
            };
            let file = serialize_interface_file(&g);
            assert_eq!(parse_text_font(&file), Some(font), "{file}");
            // What builds re868-re907 read: game only for Classic (game).
            let legacy = if font == TextFont::Game {
                "game"
            } else {
                "engine"
            };
            assert_eq!(parse_legacy_ui_font(&file), Some(legacy));
            // What an older build reads from the new file: the same as from its own.
            let old = |text: &str| {
                (
                    parse_interface(text),
                    parse_field_panels(text),
                    parse_log_settings(text),
                )
            };
            assert_eq!(old(&file), old(v124));
            assert!(file.len() < 4096, "older builds read at most 4096 bytes");
            assert!(!serialize(&Settings {
                gameplay: g,
                ..Settings::default()
            })
            .contains("text_font"));
        }
        // Through the files: saved, loaded; then a v124 or v132 file (old
        // default `ui_font = "game"`) reads Engine (sharp).
        let root = temp_root("text-font");
        for font in TextFont::ALL {
            let mut s = Settings::default();
            s.gameplay.text_font = font;
            s.gameplay.interface = InterfaceStyle::Modern;
            save(&root, &s).unwrap();
            assert_eq!(load(&root).settings, s);
        }
        for old in [v124, v132.as_str()] {
            std::fs::write(root.join(INTERFACE_FILE_NAME), old).unwrap();
            let loaded = load(&root).settings.gameplay;
            assert_eq!(loaded.text_font, TextFont::Engine);
            assert_eq!(loaded.interface, InterfaceStyle::Modern);
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    /// re912: the figure style lives in interface.toml (never settings.toml)
    /// and only when Italic is chosen: a default file is byte-identical to
    /// re908's, a file without the key (v124-v133) reads Upright, and every
    /// older reader (re825's style, re837's panels, re843's log, re868's
    /// `ui_font`, re896's range, re900's key, re908's `text_font`) finds its
    /// value unchanged in a file that carries it.
    #[test]
    fn figure_style_defaults_upright_round_trips_and_older_readers_ignore_it() {
        let default = GameplaySettings::default();
        assert_eq!(default.figure_style, FigureStyle::Upright);
        assert!(!FigureStyle::Upright.italic() && FigureStyle::Italic.italic());
        let plain = serialize_interface_file(&default);
        assert!(!plain.contains("figure_style") && !plain.contains("The HUD figures"));
        assert_eq!(parse_figure_style(&plain), None);
        // v124's interface.toml exactly as it writes it (re843's format).
        let v124 = "# Tears of Altana Offline interface settings (kept apart from settings.toml).\ninterface_style = \"modern\"\nfield_panels = \"developer\"\nlog_lines = 4\nlog_hold = 30\n";
        assert_eq!(parse_figure_style(v124), None);
        assert_eq!(parse_figure_style("figure_style = \"oblique\"\n"), None);
        assert_eq!(parse_figure_style("figure_style = italic\n"), None);
        assert_eq!(
            parse_figure_style("figure_style = \"upright\"\n"),
            Some(FigureStyle::Upright)
        );
        for font in TextFont::ALL {
            let g = GameplaySettings {
                interface: InterfaceStyle::Modern,
                field_panels: FieldPanels::Developer,
                log_lines: 4,
                log_hold: 30,
                text_font: font,
                figure_style: FigureStyle::Italic,
                minimap_range: MinimapRange::Metres(128),
                bare_insert: true,
                ..GameplaySettings::default()
            };
            let file = serialize_interface_file(&g);
            assert_eq!(parse_figure_style(&file), Some(FigureStyle::Italic));
            assert_eq!(file.matches("figure_style").count(), 1, "{file}");
            assert!(file.len() < 4096, "older builds read at most 4096 bytes");
            // Upright writes exactly the file without the key.
            let upright = serialize_interface_file(&GameplaySettings {
                figure_style: FigureStyle::Upright,
                ..g
            });
            let without: String = file
                .lines()
                .filter(|l| !l.contains("figure_style") && !l.contains("The HUD figures"))
                .map(|l| format!("{l}\n"))
                .collect();
            assert_eq!(upright, without);
            // What builds v124-v133 read from the new file: the same as
            // from the file without the key.
            let old = |text: &str| {
                (
                    parse_interface(text),
                    parse_field_panels(text),
                    parse_log_settings(text),
                    parse_legacy_ui_font(text),
                    parse_minimap_range(text),
                    parse_bare_insert(text),
                    parse_text_font(text),
                )
            };
            assert_eq!(old(&file), old(&without));
            assert!(!serialize(&Settings {
                gameplay: g,
                ..Settings::default()
            })
            .contains("figure_style"));
        }
        // Through the files: saved and loaded; a file without the key
        // reads Upright and keeps the rest.
        let root = temp_root("figure-style");
        let mut s = Settings::default();
        s.gameplay.figure_style = FigureStyle::Italic;
        s.gameplay.interface = InterfaceStyle::Modern;
        save(&root, &s).unwrap();
        assert_eq!(load(&root).settings, s);
        std::fs::write(root.join(INTERFACE_FILE_NAME), v124).unwrap();
        let loaded = load(&root).settings.gameplay;
        assert_eq!(loaded.figure_style, FigureStyle::Upright);
        assert_eq!(loaded.interface, InterfaceStyle::Modern);
        assert_eq!(loaded.log_lines, 4);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// The map rotation lives in interface.toml, is written only when the
    /// maps turn, and a missing or unknown value reads north up.
    #[test]
    fn minimap_rotation_round_trips_and_defaults_to_north_up() {
        let default = GameplaySettings::default();
        assert_eq!(default.minimap_rotation, MinimapRotation::North);
        let file = serialize_interface_file(&default);
        assert!(!file.contains("minimap_rotation"), "{file}");
        assert_eq!(parse_minimap_rotation(&file), None);
        for rotation in MinimapRotation::ALL {
            let g = GameplaySettings {
                minimap_rotation: rotation,
                ..default
            };
            let file = serialize_interface_file(&g);
            let read = parse_minimap_rotation(&file).unwrap_or_default();
            assert_eq!(read, rotation, "{file}");
            // Older readers still find their own lines.
            assert_eq!(parse_minimap_range(&file), Some(MinimapRange::Default));
        }
        assert_eq!(
            parse_minimap_rotation("minimap_rotation = \"spin\"\n"),
            None
        );
    }

    /// re896: the map range lives in interface.toml (never settings.toml);
    /// a file without `minimap_range` (every file before re896) or with a
    /// value this build does not know reads Default; every older reader
    /// (re825's style, re837's panels, re843's log, re868's font) still
    /// finds its value in a file that carries the key.
    #[test]
    fn minimap_range_round_trips_and_older_readers_ignore_it() {
        assert_eq!(
            GameplaySettings::default().minimap_range,
            MinimapRange::Default
        );
        // Each style keeps its own range until the player chooses one.
        assert_eq!(MinimapRange::Default.metres(false), Some(64.));
        assert_eq!(MinimapRange::Default.metres(true), Some(96.));
        assert_eq!(MinimapRange::Area.metres(true), None);
        // The zoom steps (out = wider) and stops at both ends.
        let mut r = MinimapRange::Default;
        let mut seen = vec![];
        for _ in 0..9 {
            r = r.zoomed(false, true);
            seen.push(r);
        }
        assert_eq!(
            seen[..5],
            [
                MinimapRange::Metres(96),
                MinimapRange::Metres(128),
                MinimapRange::Metres(192),
                MinimapRange::Metres(256),
                MinimapRange::Area
            ]
        );
        assert_eq!(*seen.last().unwrap(), MinimapRange::Area);
        assert_eq!(
            MinimapRange::Default.zoomed(true, false),
            MinimapRange::Metres(64)
        );
        assert_eq!(
            MinimapRange::Metres(32).zoomed(true, false),
            MinimapRange::Metres(32)
        );
        // The v131 file (re868's format, no key) reads Default.
        let v131 = serialize_interface_file(&GameplaySettings::default());
        let v131: String = v131
            .lines()
            .filter(|l| {
                !l.contains("minimap_range")
                    && !l.contains("field map's view range")
                    && !l.contains("text_font")
                    && !l.contains("# The text font:")
            })
            .map(|l| format!("{l}\n"))
            .collect();
        assert_eq!(parse_minimap_range(&v131), None);
        assert_eq!(parse_minimap_range("minimap_range = \"100\"\n"), None);
        assert_eq!(parse_minimap_range("minimap_range = 64\n"), None);
        for range in MinimapRange::choices() {
            let g = GameplaySettings {
                interface: InterfaceStyle::Modern,
                text_font: TextFont::Engine,
                log_lines: 4,
                minimap_range: range,
                ..GameplaySettings::default()
            };
            let file = serialize_interface_file(&g);
            assert_eq!(parse_minimap_range(&file), Some(range), "{file}");
            assert!(file.len() < 4096, "older builds read at most 4096 bytes");
            // What an older build reads from the new file: the same as
            // from the file without the key.
            let without: String = file
                .lines()
                .filter(|l| !l.contains("minimap_range"))
                .map(|l| format!("{l}\n"))
                .collect();
            let old = |text: &str| {
                (
                    parse_interface(text),
                    parse_field_panels(text),
                    parse_log_settings(text),
                    parse_legacy_ui_font(text),
                )
            };
            assert_eq!(old(&file), old(&without));
            assert!(!serialize(&Settings {
                gameplay: g,
                ..Settings::default()
            })
            .contains("minimap_range"));
        }
        // Through the files: saved and loaded; a file without the key
        // reads Default and keeps the rest.
        let root = temp_root("minimap-range");
        let mut s = Settings::default();
        s.gameplay.minimap_range = MinimapRange::Metres(256);
        s.gameplay.interface = InterfaceStyle::Modern;
        save(&root, &s).unwrap();
        assert_eq!(load(&root).settings, s);
        std::fs::write(root.join(INTERFACE_FILE_NAME), &v131).unwrap();
        let loaded = load(&root).settings.gameplay;
        assert_eq!(loaded.minimap_range, MinimapRange::Default);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// re900: the style switch key lives in interface.toml (never
    /// settings.toml) and only when bare Insert is chosen: a default file
    /// is byte-identical to re896's, and every older reader finds its
    /// values in a file that carries the key.
    #[test]
    fn bare_insert_defaults_off_round_trips_and_older_readers_ignore_it() {
        let default = GameplaySettings::default();
        assert!(!default.bare_insert);
        let plain = serialize_interface_file(&default);
        assert!(!plain.contains("style_switch") && !plain.contains("switches Classic/Modern"));
        assert_eq!(parse_bare_insert(&plain), None);
        let on = GameplaySettings {
            bare_insert: true,
            interface: InterfaceStyle::Modern,
            text_font: TextFont::Engine,
            minimap_range: MinimapRange::Metres(128),
            ..default
        };
        let file = serialize_interface_file(&on);
        assert_eq!(parse_bare_insert(&file), Some(true));
        assert_eq!(
            parse_bare_insert("style_switch = \"ctrl_insert\"\n"),
            Some(false)
        );
        assert_eq!(parse_bare_insert("style_switch = \"home\"\n"), None);
        assert_eq!(parse_bare_insert("style_switch = insert\n"), None);
        let without: String = file
            .lines()
            .filter(|l| !l.contains("style_switch"))
            .map(|l| format!("{l}\n"))
            .collect();
        let old = |text: &str| {
            (
                parse_interface(text),
                parse_field_panels(text),
                parse_log_settings(text),
                parse_legacy_ui_font(text),
                parse_minimap_range(text),
            )
        };
        assert_eq!(old(&file), old(&without));
        assert!(!serialize(&Settings {
            gameplay: on,
            ..Settings::default()
        })
        .contains("style_switch"));
        // Through the files.
        let root = temp_root("bare-insert");
        let mut s = Settings::default();
        s.gameplay.bare_insert = true;
        save(&root, &s).unwrap();
        assert_eq!(load(&root).settings, s);
        s.gameplay.bare_insert = false;
        save(&root, &s).unwrap();
        assert_eq!(load(&root).settings, s);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn interface_style_round_trips_through_its_own_file() {
        let root = std::env::temp_dir().join(format!("re825-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // A v115 settings.toml with the style inside it is read once.
        let mut s = Settings::default();
        s.gameplay.interface = InterfaceStyle::Modern;
        s.gameplay.hud_scale = 120;
        std::fs::create_dir_all(&root).unwrap();
        let v115 =
            serialize(&s).replace("[gameplay]\n", "[gameplay]\ninterface_style = \"modern\"\n");
        std::fs::write(path_in(&root), v115).unwrap();
        assert_eq!(load(&root).settings, s);
        // Saving drops the key from settings.toml and keeps the style apart.
        save(&root, &s).unwrap();
        let main = std::fs::read_to_string(path_in(&root)).unwrap();
        assert!(!main.contains("interface_style"));
        assert!(root.join(INTERFACE_FILE_NAME).exists());
        assert_eq!(load(&root).settings, s);
        // An unreadable settings.toml still keeps the chosen style.
        std::fs::write(path_in(&root), "nonsense").unwrap();
        let fallback = load(&root);
        assert!(fallback.notice.is_some());
        assert_eq!(fallback.settings.gameplay.interface, InterfaceStyle::Modern);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// re877: the craft skill limit defaults to None (all crafts to 110),
    /// round-trips, refuses bad values and leaves a file builds before
    /// re877 read unchanged: a default file is byte-identical to v126's,
    /// and the Retail line is a comment to v126's parser (which refuses an
    /// unknown key).
    #[test]
    fn dynamic_lighting_is_off_round_trips_and_older_parsers_load_it() {
        let d = Settings::default();
        assert!(!d.graphics.dynamic.enabled);
        assert_eq!(d.graphics.adapter(), lamps());
        assert!(d.graphics.is_original());
        let plain = serialize(&d);
        assert!(!plain.contains("dynamic"), "a default file is v128's");
        // Switched on with its defaults: local and effect lights, Low
        // shadows, the sun and moon.
        let mut on = d.clone();
        on.graphics.dynamic.enabled = true;
        let options = on.graphics.adapter();
        assert!(options.local_lights && options.effect_lights);
        assert_eq!(options.shadows, renderer::ShadowQuality::Low);
        assert!(on.graphics.dynamic.sun_moon_on() && !on.graphics.is_original());
        // The presets do not name it (its own switch).
        assert_eq!(Preset::of(&on.graphics), Preset::Original);
        // The higher of the two shadow rows wins.
        on.graphics.shadows = Shadows::High;
        assert_eq!(on.graphics.adapter().shadows, renderer::ShadowQuality::High);
        on.graphics.shadows = Shadows::Off;
        on.graphics.dynamic.shadows = Shadows::High;
        on.graphics.dynamic.effect_lights = false;
        on.graphics.dynamic.sun_moon = false;
        let text = serialize(&on);
        assert!(text.contains(
            "baked_shading = true\n# Dynamic lighting (Settings > Graphics).\n#! dynamic_lighting = true\n#! dynamic_local_lights = true\n#! dynamic_effect_lights = false\n#! dynamic_shadows = \"high\"\n#! dynamic_sun_moon = false\n\n[audio]\n"
        ));
        let back = parse(&text).unwrap();
        assert_eq!(back.graphics, on.graphics);
        assert_eq!(back, on);
        // Switched off, its parts are kept (written while not the default).
        on.graphics.dynamic.enabled = false;
        let kept = parse(&serialize(&on)).unwrap();
        assert_eq!(kept.graphics.dynamic, on.graphics.dynamic);
        assert_eq!(kept.graphics.adapter(), lamps());
        // Every line the new build adds is a comment to an older reader: the
        // file without its comment lines is the default file.
        let strip = |t: &str| -> String {
            t.lines()
                .filter(|l| !l.trim_start().starts_with('#'))
                .map(|l| format!("{l}\n"))
                .collect()
        };
        assert_eq!(strip(&text), strip(&plain));
        // The re877 reader (v127, v128) treats only `#! craft_limit` as a
        // directive: these lines do not start with it.
        assert!(text
            .lines()
            .filter(|l| l.starts_with("#!"))
            .all(|l| !l.starts_with(CRAFT_LIMIT_DIRECTIVE)
                && !l.starts_with(FISHING_LIMIT_DIRECTIVE)));
        // A later build's unknown `#! dynamic_` key is skipped; bad values
        // and a line outside [graphics] are refused.
        let later =
            parse("version = 1\n[graphics]\n#! dynamic_lighting = true\n#! dynamic_bounce = 3\n")
                .unwrap();
        assert!(later.graphics.dynamic.enabled);
        for bad in [
            "version = 1\n[graphics]\n#! dynamic_lighting = yes\n",
            "version = 1\n[graphics]\n#! dynamic_shadows = \"ultra\"\n",
            "version = 1\n[graphics]\n#! dynamic_shadows = true\n",
            "version = 1\n[audio]\n#! dynamic_lighting = true\n",
            "version = 1\n[graphics]\n#! dynamic_lighting\n",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    /// re890: the lamp lights part is on by default (under Local lights and
    /// the switch), its line is written only when off, and a file with it
    /// on is byte-identical to re887's.
    #[test]
    fn lamp_lights_default_on_and_write_their_line_only_when_off() {
        let d = Settings::default();
        assert!(d.graphics.dynamic.engine_lights && !d.graphics.dynamic.engine_lights_on());
        let mut on = d.clone();
        on.graphics.dynamic.enabled = true;
        assert!(on.graphics.dynamic.engine_lights_on());
        let re887 = serialize(&on);
        assert!(!re887.contains("engine_lights") && !re887.contains("Lamp lights"));
        on.graphics.dynamic.local_lights = false;
        assert!(
            !on.graphics.dynamic.engine_lights_on(),
            "a part of Local lights"
        );
        on.graphics.dynamic.local_lights = true;
        on.graphics.dynamic.engine_lights = false;
        assert!(!on.graphics.dynamic.engine_lights_on());
        let text = serialize(&on);
        assert!(text.contains("#! dynamic_sun_moon = true\n# Lamp lights (Settings > Graphics > Dynamic lighting).\n#! dynamic_engine_lights = false\n\n[audio]\n"), "{text}");
        assert_eq!(text.replace("# Lamp lights (Settings > Graphics > Dynamic lighting).\n#! dynamic_engine_lights = false\n", ""), re887);
        assert_eq!(parse(&text).unwrap(), on);
        // Off alone (the switch at its default) writes only its own line.
        let mut only = d.clone();
        only.graphics.dynamic.engine_lights = false;
        let text = serialize(&only);
        assert!(
            !text.contains("dynamic_lighting")
                && text.contains("#! dynamic_engine_lights = false\n")
        );
        assert_eq!(parse(&text).unwrap(), only);
        assert!(parse("version = 1\n[graphics]\n#! dynamic_engine_lights = 2\n").is_err());
    }

    /// re890: the strengths default to twice re887's light, full shadows;
    /// each writes its own line only when not its default, bounds are
    /// refused, and the renderer gets them only while the switch is on.
    #[test]
    fn dynamic_strengths_write_only_when_changed_and_apply_only_when_on() {
        let d = Settings::default();
        let o = d.graphics.adapter();
        assert_eq!(
            (
                o.local_scale(),
                o.effect_scale(),
                o.range_scale(),
                o.shadow_scale()
            ),
            (2., 2., 1., 1.)
        );
        let mut on = d.clone();
        on.graphics.dynamic.enabled = true;
        let plain_on = serialize(&on);
        assert!(!plain_on.contains("strength") && !plain_on.contains("light_range"));
        on.graphics.dynamic.light_strength = 400;
        on.graphics.dynamic.shadow_strength = 50;
        let text = serialize(&on);
        assert!(text.contains("#! dynamic_sun_moon = true\n# Dynamic lighting strengths, in percent.\n#! dynamic_light_strength = 400\n#! dynamic_shadow_strength = 50\n\n[audio]\n"), "{text}");
        assert_eq!(parse(&text).unwrap(), on);
        let a = on.graphics.adapter();
        assert_eq!((a.local_scale(), a.shadow_scale()), (4., 0.5));
        // Switched off, the renderer keeps full shadows for the Shadows row,
        // and the file keeps the choices.
        on.graphics.dynamic.enabled = false;
        on.graphics.shadows = Shadows::Low;
        assert_eq!(on.graphics.adapter().shadow_scale(), 1.);
        assert_eq!(parse(&serialize(&on)).unwrap(), on);
        for bad in [
            "#! dynamic_light_strength = 25",
            "#! dynamic_light_strength = 401",
            "#! dynamic_light_range = 300",
            "#! dynamic_shadow_strength = 101",
            "#! dynamic_effect_strength = \"x\"",
            "#! dynamic_light_range = -10",
        ] {
            assert!(
                parse(&format!("version = 1\n[graphics]\n{bad}\n")).is_err(),
                "{bad}"
            );
        }
        let ok = parse("version = 1\n[graphics]\n#! dynamic_light_range = 200\n#! dynamic_shadow_strength = 0\n").unwrap();
        assert_eq!(
            (
                ok.graphics.dynamic.light_range,
                ok.graphics.dynamic.shadow_strength
            ),
            (200, 0)
        );
    }

    #[test]
    fn craft_limit_defaults_to_none_round_trips_and_older_parsers_load_it() {
        use world_core::crafting::CraftLimit;
        let d = Settings::default();
        assert_eq!(d.rules.craft_limit, CraftLimit::None);
        assert_eq!(d.rules.session_rules().craft_limit(), CraftLimit::None);
        let plain = serialize(&d);
        assert!(!plain.contains("craft_limit"));
        let mut retail = d.clone();
        retail.rules.craft_limit = CraftLimit::Retail;
        let text = serialize(&retail);
        assert!(text.ends_with(
            "auction_house = true\n# The craft skill limit: none or retail.\n#! craft_limit = \"retail\"\n"
        ));
        let back = parse(&text).unwrap();
        assert_eq!(back.rules, retail.rules);
        assert_eq!(back.rules.session_rules().craft_limit(), CraftLimit::Retail);
        // Every line the new build adds is a comment to an older reader: the
        // file without its comment lines is the default file.
        let older: String = text
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .map(|l| format!("{l}\n"))
            .collect();
        let plain_lines: String = plain
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .map(|l| format!("{l}\n"))
            .collect();
        assert_eq!(older, plain_lines);
        // Older files have no line: None. An explicit none reads too.
        assert_eq!(
            parse("version = 1\n[rules]\nskill_ups = 100\n")
                .unwrap()
                .rules
                .craft_limit,
            CraftLimit::None
        );
        assert_eq!(
            parse("version = 1\n[rules]\n#! craft_limit = \"none\"\n")
                .unwrap()
                .rules
                .craft_limit,
            CraftLimit::None
        );
        for bad in [
            "version = 1\n[rules]\n#! craft_limit = \"shared\"\n",
            "version = 1\n[rules]\n#! craft_limit = retail\n",
            "version = 1\n[gameplay]\n#! craft_limit = \"retail\"\n",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        // An ordinary comment that mentions it is still a comment.
        assert_eq!(
            parse("version = 1\n[rules]\n# craft_limit = \"retail\"\n")
                .unwrap()
                .rules
                .craft_limit,
            CraftLimit::None
        );
    }

    #[test]
    fn fishing_limit_defaults_to_none_round_trips_and_older_parsers_load_it() {
        use world_core::fishing::FatigueLimit;
        let d = Settings::default();
        assert_eq!(d.rules.fishing_limit, FatigueLimit::None);
        assert_eq!(d.rules.session_rules().fishing_limit(), FatigueLimit::None);
        let plain = serialize(&d);
        assert!(!plain.contains("fishing_limit"));
        let mut retail = d.clone();
        retail.rules.fishing_limit = FatigueLimit::Retail;
        let text = serialize(&retail);
        assert!(text.ends_with(
            "auction_house = true\n# The fishing daily limit: none or retail.\n#! fishing_limit = \"retail\"\n"
        ));
        let back = parse(&text).unwrap();
        assert_eq!(back.rules, retail.rules);
        assert_eq!(
            back.rules.session_rules().fishing_limit(),
            FatigueLimit::Retail
        );
        // Both limits together, each on its own directive line.
        let mut both = retail.clone();
        both.rules.craft_limit = world_core::crafting::CraftLimit::Retail;
        assert_eq!(parse(&serialize(&both)).unwrap().rules, both.rules);
        // An older reader sees only comments: the file without them is the
        // default file.
        let strip = |t: &str| -> String {
            t.lines()
                .filter(|l| !l.trim_start().starts_with('#'))
                .map(|l| format!("{l}\n"))
                .collect()
        };
        assert_eq!(strip(&text), strip(&plain));
        assert_eq!(
            parse("version = 1\n[rules]\n#! fishing_limit = \"none\"\n")
                .unwrap()
                .rules
                .fishing_limit,
            FatigueLimit::None
        );
        for bad in [
            "version = 1\n[rules]\n#! fishing_limit = \"daily\"\n",
            "version = 1\n[rules]\n#! fishing_limit = retail\n",
            "version = 1\n[gameplay]\n#! fishing_limit = \"retail\"\n",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    /// The Classic windows' layout choice: off by default and absent from
    /// a default file, round-trips through `interface.toml`, and older
    /// readers find the same values with or without it.
    #[test]
    fn engine_windows_default_off_round_trip_and_older_readers_ignore_it() {
        let default = GameplaySettings::default();
        assert!(!default.engine_windows);
        let plain = serialize_interface_file(&default);
        assert!(!plain.contains("classic_windows"));
        assert_eq!(parse_engine_windows(&plain), None);
        let on = GameplaySettings {
            engine_windows: true,
            ..default
        };
        let file = serialize_interface_file(&on);
        assert_eq!(parse_engine_windows(&file), Some(true));
        assert_eq!(
            parse_engine_windows("classic_windows = \"retail\"\n"),
            Some(false)
        );
        assert_eq!(parse_engine_windows("classic_windows = \"both\"\n"), None);
        let without: String = file
            .lines()
            .filter(|l| !l.contains("classic_windows") && !l.contains("Classic windows' layouts"))
            .map(|l| format!("{l}\n"))
            .collect();
        assert_eq!(without, plain);
        assert!(!serialize(&Settings {
            gameplay: on,
            ..Settings::default()
        })
        .contains("classic_windows"));
        let root = temp_root("engine-windows");
        let mut s = Settings::default();
        s.gameplay.engine_windows = true;
        save(&root, &s).unwrap();
        assert_eq!(load(&root).settings, s);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// The Classic hotbar: always shown by default and absent from a
    /// default file; held and off round-trip through `interface.toml`;
    /// older readers find the same values with or without the line, and
    /// files from builds that knew only on and off read as they meant.
    #[test]
    fn classic_hotbar_default_on_round_trips_and_older_readers_ignore_it() {
        let default = GameplaySettings::default();
        assert_eq!(default.classic_hotbar, HotbarShown::Always);
        assert!(default.classic_hotbar.on());
        let plain = serialize_interface_file(&default);
        assert!(!plain.contains("classic_hotbar"));
        // A file without the line reads as the default (always).
        assert_eq!(parse_classic_hotbar(&plain), None);
        for shown in [HotbarShown::Off, HotbarShown::Held] {
            let g = GameplaySettings {
                classic_hotbar: shown,
                ..default
            };
            let file = serialize_interface_file(&g);
            assert_eq!(parse_classic_hotbar(&file), Some(shown));
            let without: String = file
                .lines()
                .filter(|l| {
                    !l.contains("classic_hotbar") && !l.contains("Classic interface's hotbar")
                })
                .map(|l| format!("{l}\n"))
                .collect();
            assert_eq!(without, plain);
            assert!(!serialize(&Settings {
                gameplay: g,
                ..Settings::default()
            })
            .contains("classic_hotbar"));
        }
        let held = serialize_interface_file(&GameplaySettings {
            classic_hotbar: HotbarShown::Held,
            ..default
        });
        assert!(held.contains("classic_hotbar = \"held\""));
        // Every value a build has written: "off" and "on" (the on/off
        // builds), "always" and "held".
        assert_eq!(
            parse_classic_hotbar("classic_hotbar = \"off\"\n"),
            Some(HotbarShown::Off)
        );
        assert_eq!(
            parse_classic_hotbar("classic_hotbar = \"on\"\n"),
            Some(HotbarShown::Always)
        );
        assert_eq!(
            parse_classic_hotbar("classic_hotbar = \"always\"\n"),
            Some(HotbarShown::Always)
        );
        assert_eq!(
            parse_classic_hotbar("classic_hotbar = \"held\"\n"),
            Some(HotbarShown::Held)
        );
        assert_eq!(parse_classic_hotbar("classic_hotbar = \"maybe\"\n"), None);
        // An on/off build's reader returns nothing for "held" (it is not
        // "off"), so it keeps its default: the bar on.
        assert_ne!(
            parse_classic_hotbar("classic_hotbar = \"held\"\n"),
            Some(HotbarShown::Off)
        );
        let root = temp_root("classic-hotbar");
        let mut s = Settings::default();
        for shown in [HotbarShown::Off, HotbarShown::Held, HotbarShown::Always] {
            s.gameplay.classic_hotbar = shown;
            save(&root, &s).unwrap();
            assert_eq!(load(&root).settings, s);
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
