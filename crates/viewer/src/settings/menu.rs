//! The Settings menu (re693): five pages over one [`Settings`] value, shared
//! by the lobby's Config entry and the in-game Config panel. A pure state
//! machine: callers feed [`Input`]s (keyboard keys today; any pad backend
//! maps onto the same inputs) or pointer hits and apply the settings after
//! each [`Outcome::Changed`].
use super::*;
use ui::game::{Hit, Modal, SettingsRow};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Graphics,
    Audio,
    Controls,
    /// re754: the gameplay rates (experience, drops, gil, difficulty,
    /// movement, respawn).
    Gameplay,
    /// The HUD, battle log and cutscene options (re693's "Gameplay & UI").
    Interface,
    /// re843: the in-game Interface quick page (Ctrl+I): the interface
    /// settings changed most in play, the layout editor, the full window
    /// and Return to title. Not one of the full window's tabs.
    Quick,
}
impl Page {
    pub const ALL: [Page; 5] = [
        Page::Graphics,
        Page::Audio,
        Page::Controls,
        Page::Gameplay,
        Page::Interface,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Page::Graphics => "Graphics",
            Page::Audio => "Audio",
            Page::Controls => "Controls",
            Page::Gameplay => "Gameplay",
            Page::Interface => "Interface",
            Page::Quick => "Interface (quick)",
        }
    }
    fn index(self) -> usize {
        Self::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }
}

/// re843: what a quick-page action row asks the window's owner to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// Close the window and enter the HUD layout editor.
    EditLayout,
    /// Forget every moved element of the interface style in use.
    ResetLayout,
    /// Close the window and ask to return to the title screen.
    ReturnTitle,
}

/// Menu navigation, independent of the device that produced it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
    NextPage,
    PrevPage,
    /// Any other key: only meaningful while a binding waits for a key.
    Key(KeyCode),
}
/// The keyboard's menu inputs: arrows, Enter, Esc, Tab / Page Up / Page Down.
pub fn input_for(key: KeyCode) -> Input {
    match key {
        KeyCode::ArrowUp => Input::Up,
        KeyCode::ArrowDown => Input::Down,
        KeyCode::ArrowLeft => Input::Left,
        KeyCode::ArrowRight => Input::Right,
        KeyCode::Enter | KeyCode::NumpadEnter => Input::Confirm,
        KeyCode::Escape => Input::Back,
        KeyCode::Tab | KeyCode::PageDown => Input::NextPage,
        KeyCode::PageUp => Input::PrevPage,
        other => Input::Key(other),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing happened (silent).
    None,
    /// The cursor, page or capture state moved.
    Moved,
    /// The settings changed: apply and save [`Menu::settings`].
    Changed,
    /// The input was refused; [`Menu::status`] says why.
    Refused,
    /// The menu closed.
    Closed,
    /// re843: a quick-page action for the owner.
    Request(Request),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Where {
    Lobby,
    Game,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Resolution,
    Mode,
    Vsync,
    Preset,
    Rim,
    AntiAliasing,
    Shadows,
    Occlusion,
    Bloom,
    BloomIntensity,
    IndoorLight,
    /// How far other actors are drawn.
    DrawDistance,
    Weather,
    Sky,
    Clouds,
    /// re786.
    BakedShading,
    /// re887: Dynamic lighting's switch and its four parts; re890: Lamp
    /// lights, a part of Local lights.
    Dynamic,
    DynamicLocal,
    DynamicLamps,
    DynamicEffects,
    DynamicShadows,
    DynamicSun,
    DynamicNatural,
    DynamicAtmospherics,
    DynamicMaterials,
    DynamicWater,
    /// re890: Dynamic lighting's strengths (shown while it is on).
    LightStrength,
    LightRange,
    ShadowStrength,
    EffectStrength,
    Master,
    Music,
    Effects,
    Voice,
    Binding(Action),
    CameraSpeed,
    InvertX,
    InvertY,
    Mouse,
    /// Which Tab order applies (Classic uses Auto-target below it).
    TargetSystem,
    /// How far Tab and <st> reach.
    TargetRange,
    /// Whether Tab also locks the camera on its target.
    TabLock,
    AutoTarget,
    AutoRecentre,
    Smoothing,
    FieldOfView,
    StickDeadzone,
    StickInvertY,
    /// The gamepad button that locks the camera on the target.
    PadLock,
    InterfaceStyle,
    /// re900: the field key that switches the style (Ctrl+Insert or Insert).
    StyleSwitch,
    FieldPanels,
    /// The Classic windows: the client's own, or the engine's layouts.
    ClassicWindows,
    /// The Classic interface's hotbar (on or off).
    ClassicHotbar,
    /// Modern's Ctrl and Alt hotbar rows.
    HotbarRows,
    /// The lines from monsters to the ones they are after.
    TargetLines,
    /// The dotted lines across an area's exits.
    ExitLines,
    /// re868: the text font (game or engine).
    TextFont,
    /// re912: the outline font's HUD figures (Modern gauges, experience,
    /// party, target, recasts) and damage numbers, upright or italic (only
    /// with Text font = Engine (sharp)).
    FigureStyle,
    DamageNumbers,
    NamePlates,
    EnemyLevels,
    HudScale,
    LogView,
    LogWording,
    CutsceneSkip,
    SkipSeenOnly,
    /// re843: the Classic log's rows and hold.
    LogLines,
    LogHold,
    LogText,
    LogColour(crate::log_colours::Tone),
    /// re896: the field map's view range.
    MinimapRange,
    /// Which way the field maps turn.
    MinimapRotation,
    /// re843: the quick page's actions.
    EditLayout,
    ResetLayout,
    AllSettings,
    ReturnTitle,
    Experience,
    Drops,
    Gil,
    Difficulty,
    EnemyDamage,
    /// re809.
    EnemyHp,
    NmHp,
    AbilityWait,
    BurstWindow,
    NmSpawns,
    MarkPlaceholders,
    MonsterGil,
    SaveResting,
    Autosave,
    Movement,
    Respawn,
    /// re760.
    SkillUps,
    /// re774.
    Aggression,
    /// re775.
    RetailShops,
    AuctionHouse,
    /// re877.
    CraftLimit,
    /// re916.
    FishingLimit,
    /// Advanced jobs behind their original quests (`world_core::quest_log`).
    JobQuests,
    /// An area's own map needed for its F2 map (`world_core::map_vendors`).
    OwnedMaps,
    Defaults,
}

/// Rows shown at once; longer pages scroll.
pub const VISIBLE_ROWS: usize = 10;

/// The page's rows for these settings: re890's strength rows show only
/// while Dynamic lighting is on.
fn rows(page: Page, s: &Settings) -> Vec<Row> {
    let mut all = page_rows(page);
    if !s.graphics.dynamic.enabled {
        all.retain(|r| {
            !matches!(
                r,
                Row::LightStrength | Row::LightRange | Row::ShadowStrength | Row::EffectStrength
            )
        });
    }
    all
}

fn page_rows(page: Page) -> Vec<Row> {
    match page {
        Page::Graphics => vec![
            Row::Resolution,
            Row::Mode,
            Row::Vsync,
            Row::Preset,
            Row::Rim,
            Row::AntiAliasing,
            Row::Shadows,
            Row::Occlusion,
            Row::Bloom,
            Row::BloomIntensity,
            Row::IndoorLight,
            Row::DrawDistance,
            Row::Weather,
            Row::Sky,
            Row::Clouds,
            Row::BakedShading,
            Row::Dynamic,
            Row::DynamicLocal,
            Row::DynamicLamps,
            Row::DynamicEffects,
            Row::DynamicShadows,
            Row::DynamicSun,
            Row::DynamicNatural,
            Row::DynamicAtmospherics,
            Row::DynamicMaterials,
            Row::DynamicWater,
            Row::LightStrength,
            Row::LightRange,
            Row::ShadowStrength,
            Row::EffectStrength,
            Row::Defaults,
        ],
        Page::Audio => vec![
            Row::Master,
            Row::Music,
            Row::Effects,
            Row::Voice,
            Row::Defaults,
        ],
        Page::Controls => {
            let mut rows: Vec<Row> = Action::ALL.into_iter().map(Row::Binding).collect();
            rows.extend([
                Row::CameraSpeed,
                Row::InvertX,
                Row::InvertY,
                Row::Mouse,
                Row::TargetSystem,
                Row::TargetRange,
                Row::TabLock,
                Row::AutoTarget,
                Row::AutoRecentre,
                Row::Smoothing,
                Row::FieldOfView,
                Row::StickDeadzone,
                Row::StickInvertY,
                Row::PadLock,
                Row::Defaults,
            ]);
            rows
        }
        Page::Gameplay => vec![
            Row::Experience,
            Row::Drops,
            Row::Gil,
            Row::Difficulty,
            Row::EnemyDamage,
            Row::EnemyHp,
            Row::NmHp,
            Row::AbilityWait,
            Row::Movement,
            Row::Respawn,
            Row::NmSpawns,
            Row::MarkPlaceholders,
            Row::SkillUps,
            Row::BurstWindow,
            Row::MonsterGil,
            Row::Aggression,
            Row::RetailShops,
            Row::AuctionHouse,
            Row::CraftLimit,
            Row::FishingLimit,
            Row::JobQuests,
            Row::OwnedMaps,
            Row::SaveResting,
            Row::Autosave,
            Row::Defaults,
        ],
        Page::Interface => [
            Row::DamageNumbers,
            Row::NamePlates,
            Row::HudScale,
            Row::LogView,
            Row::LogWording,
            Row::CutsceneSkip,
            Row::SkipSeenOnly,
            Row::InterfaceStyle,
            Row::StyleSwitch,
            Row::FieldPanels,
            Row::ClassicWindows,
            Row::TextFont,
            Row::FigureStyle,
            Row::LogLines,
            Row::LogHold,
            Row::LogText,
            Row::MinimapRange,
            Row::MinimapRotation,
            Row::ClassicHotbar,
            Row::HotbarRows,
            Row::EnemyLevels,
            Row::TargetLines,
            Row::ExitLines,
        ]
        .into_iter()
        .chain(crate::log_colours::Tone::ALL.map(Row::LogColour))
        .chain([Row::Defaults])
        .collect(),
        Page::Quick => vec![
            Row::InterfaceStyle,
            Row::EditLayout,
            Row::ResetLayout,
            Row::HudScale,
            Row::FieldPanels,
            Row::ClassicWindows,
            Row::TextFont,
            Row::NamePlates,
            Row::DamageNumbers,
            Row::LogLines,
            Row::LogHold,
            Row::LogText,
            Row::LogWording,
            Row::CameraSpeed,
            Row::FieldOfView,
            Row::AutoRecentre,
            Row::TabLock,
            Row::AllSettings,
            Row::ReturnTitle,
        ],
    }
}

fn cycle<T: Copy + PartialEq>(all: &[T], now: T, forward: bool) -> T {
    let i = all.iter().position(|v| *v == now).unwrap_or(0);
    let n = all.len();
    all[if forward {
        (i + 1) % n
    } else {
        (i + n - 1) % n
    }]
}
fn step(value: u16, (lo, hi, by): (u16, u16, u16), forward: bool) -> u16 {
    if forward {
        value.saturating_add(by).min(hi)
    } else {
        value.saturating_sub(by).max(lo)
    }
}
/// re890: a percent as a multiplier ("2.25x").
fn times(percent: u16) -> String {
    let s = format!("{:.2}", f32::from(percent) / 100.);
    format!("{}x", s.trim_end_matches('0').trim_end_matches('.'))
}
fn on(v: bool) -> String {
    if v { "On" } else { "Off" }.into()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Menu {
    page: Page,
    row: usize,
    top: usize,
    settings: Settings,
    /// A binding waiting for its key.
    capture: Option<Action>,
    /// A conflicting key pressed once; pressing it again swaps.
    swap: Option<(Action, KeyCode)>,
    status: Option<String>,
    place: Where,
    /// Whether `FFXI_DAMAGE_NUMBERS` turns numbers on.
    numbers_env: bool,
}

/// re843: the next log hold choice.
fn hold_step(now: u16, forward: bool) -> u16 {
    let i = LOG_HOLDS.iter().position(|h| *h == now).unwrap_or(2);
    LOG_HOLDS[if forward {
        (i + 1).min(LOG_HOLDS.len() - 1)
    } else {
        i.saturating_sub(1)
    }]
}

impl Menu {
    /// `notice` is the load message (defaults used and why), if any.
    pub fn new(settings: Settings, place: Where, notice: Option<String>) -> Self {
        Self {
            page: Page::Graphics,
            row: 0,
            top: 0,
            settings,
            capture: None,
            swap: None,
            status: notice,
            place,
            numbers_env: environment_numbers(),
        }
    }
    /// re843: the in-game Interface quick page.
    pub fn quick(settings: Settings, notice: Option<String>) -> Self {
        Self {
            page: Page::Quick,
            ..Self::new(settings, Where::Game, notice)
        }
    }
    pub fn settings(&self) -> &Settings {
        &self.settings
    }
    pub fn page(&self) -> Page {
        self.page
    }
    pub fn row(&self) -> usize {
        self.row
    }
    pub fn capturing(&self) -> Option<Action> {
        self.capture
    }
    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }
    /// The caller's result of saving (shown on the status line).
    pub fn set_status(&mut self, status: Option<String>) {
        self.status = status;
    }
    fn current(&self) -> Row {
        let all = rows(self.page, &self.settings);
        all[self.row.min(all.len() - 1)]
    }
    fn select(&mut self, row: usize) {
        let n = rows(self.page, &self.settings).len();
        self.row = row.min(n - 1);
        if self.row < self.top {
            self.top = self.row;
        } else if self.row >= self.top + VISIBLE_ROWS {
            self.top = self.row + 1 - VISIBLE_ROWS;
        }
    }
    fn set_page(&mut self, page: Page) {
        if page != self.page {
            self.page = page;
            self.row = 0;
            self.top = 0;
            self.status = None;
        }
    }
    /// One navigation input.
    pub fn input(&mut self, input: Input) -> Outcome {
        if let Some(action) = self.capture {
            return self.capture_key(action, input);
        }
        let n = rows(self.page, &self.settings).len();
        match input {
            Input::Up => {
                self.select((self.row + n - 1) % n);
                if self.row == n - 1 {
                    self.top = n.saturating_sub(VISIBLE_ROWS);
                }
                Outcome::Moved
            }
            Input::Down => {
                self.select((self.row + 1) % n);
                if self.row == 0 {
                    self.top = 0;
                }
                Outcome::Moved
            }
            Input::NextPage | Input::PrevPage if self.page == Page::Quick => Outcome::None,
            Input::NextPage | Input::PrevPage => {
                let i = self.page.index();
                let next = if input == Input::NextPage {
                    (i + 1) % Page::ALL.len()
                } else {
                    (i + Page::ALL.len() - 1) % Page::ALL.len()
                };
                self.set_page(Page::ALL[next]);
                Outcome::Moved
            }
            Input::Left => self.adjust(false),
            Input::Right => self.adjust(true),
            Input::Confirm => self.activate(),
            Input::Back => Outcome::Closed,
            Input::Key(_) => Outcome::None,
        }
    }
    fn capture_key(&mut self, action: Action, input: Input) -> Outcome {
        let key = match input {
            Input::Back => {
                self.capture = None;
                self.swap = None;
                self.status = Some("Binding unchanged.".into());
                return Outcome::Moved;
            }
            Input::Up => KeyCode::ArrowUp,
            Input::Down => KeyCode::ArrowDown,
            Input::Left => KeyCode::ArrowLeft,
            Input::Right => KeyCode::ArrowRight,
            Input::NextPage => KeyCode::Tab,
            Input::Key(key) => key,
            Input::Confirm | Input::PrevPage => {
                self.status = Some(format!(
                    "That key has a fixed engine function. Press another key for {} (Esc cancels).",
                    action.label()
                ));
                return Outcome::Refused;
            }
        };
        let bindings = &mut self.settings.controls.bindings;
        match bindings.check(action, key) {
            Ok(()) => {
                let changed = bindings.key(action) != key;
                bindings.bind(action, key).unwrap();
                self.capture = None;
                self.swap = None;
                self.status = Some(format!("{}: {}.", action.label(), key_label(key)));
                if changed {
                    Outcome::Changed
                } else {
                    Outcome::Moved
                }
            }
            Err(Conflict::Action(other)) if self.swap == Some((action, key)) => {
                bindings.swap(action, key).unwrap();
                self.capture = None;
                self.swap = None;
                self.status = Some(format!(
                    "{}: {}; {} now uses {}.",
                    action.label(),
                    key_label(key),
                    other.label(),
                    key_label(bindings.key(other))
                ));
                Outcome::Changed
            }
            Err(Conflict::Action(other)) => {
                self.swap = Some((action, key));
                self.status = Some(format!(
                    "{} is already {}. Press it again to swap, another key, or Esc.",
                    key_label(key),
                    other.label()
                ));
                Outcome::Refused
            }
            Err(Conflict::Reserved) => {
                self.status = Some(format!(
                    "{} has a fixed engine function. Press another key (Esc cancels).",
                    key_label(key)
                ));
                Outcome::Refused
            }
            Err(Conflict::Unsupported) => {
                self.status = Some(format!(
                    "{} cannot be bound. Press another key (Esc cancels).",
                    key_label(key)
                ));
                Outcome::Refused
            }
        }
    }
    /// Left/Right: step a value or cycle a choice.
    fn adjust(&mut self, forward: bool) -> Outcome {
        let before = self.settings.clone();
        let row = self.current();
        let s = &mut self.settings;
        match row {
            Row::Resolution => {
                let now = s.display.resolution;
                let i = RESOLUTIONS.iter().position(|r| *r == now);
                s.display.resolution = match (i, forward) {
                    (Some(i), true) => RESOLUTIONS[(i + 1).min(RESOLUTIONS.len() - 1)],
                    (Some(i), false) => RESOLUTIONS[i.saturating_sub(1)],
                    (None, _) => DEFAULT_RESOLUTION,
                };
            }
            Row::Mode => {
                s.display.mode = cycle(
                    &[
                        DisplayMode::Windowed,
                        DisplayMode::Borderless,
                        DisplayMode::Fullscreen,
                    ],
                    s.display.mode,
                    forward,
                )
            }
            Row::Vsync => s.display.vsync = !s.display.vsync,
            Row::Preset => {
                let now = Preset::of(&s.graphics);
                let next = if now == Preset::Custom {
                    if forward {
                        Preset::Original
                    } else {
                        Preset::High
                    }
                } else {
                    cycle(&Preset::CHOICES, now, forward)
                };
                // The bloom intensity is a fine-tune the presets keep, and
                // dynamic lighting (re887) has its own switch.
                let intensity = s.graphics.bloom_intensity;
                let indoor = s.graphics.indoor_light;
                let dynamic = s.graphics.dynamic;
                s.graphics = next.graphics().unwrap();
                s.graphics.bloom_intensity = intensity;
                s.graphics.indoor_light = indoor;
                s.graphics.dynamic = dynamic;
            }
            Row::Rim => s.graphics.rim_lighting = !s.graphics.rim_lighting,
            Row::AntiAliasing => {
                s.graphics.anti_aliasing = cycle(
                    &[AntiAliasing::Off, AntiAliasing::Fxaa],
                    s.graphics.anti_aliasing,
                    forward,
                )
            }
            Row::Shadows => {
                s.graphics.shadows = cycle(
                    &[Shadows::Off, Shadows::Low, Shadows::High],
                    s.graphics.shadows,
                    forward,
                )
            }
            Row::Occlusion => s.graphics.ambient_occlusion = !s.graphics.ambient_occlusion,
            Row::Bloom => s.graphics.bloom = !s.graphics.bloom,
            Row::BloomIntensity => {
                s.graphics.bloom_intensity =
                    step(s.graphics.bloom_intensity, BLOOM_INTENSITY_RANGE, forward)
            }
            Row::IndoorLight => {
                s.graphics.indoor_light = step(s.graphics.indoor_light, INDOOR_LIGHT_RANGE, forward)
            }
            Row::DrawDistance => {
                s.draw_distance = cycle(&DrawDistance::ALL, s.draw_distance, forward)
            }
            Row::Weather => {
                s.atmosphere.weather = cycle(&WeatherEffects::ALL, s.atmosphere.weather, forward)
            }
            Row::Sky => s.atmosphere.sky = cycle(&SkyStyle::ALL, s.atmosphere.sky, forward),
            Row::Clouds => {
                s.atmosphere.clouds = cycle(&CloudQuality::ALL, s.atmosphere.clouds, forward)
            }
            Row::BakedShading => s.atmosphere.baked_shading = !s.atmosphere.baked_shading,
            Row::Dynamic => s.graphics.dynamic.enabled = !s.graphics.dynamic.enabled,
            Row::DynamicLocal => s.graphics.dynamic.local_lights = !s.graphics.dynamic.local_lights,
            Row::DynamicLamps => {
                s.graphics.dynamic.engine_lights = !s.graphics.dynamic.engine_lights
            }
            Row::DynamicEffects => {
                s.graphics.dynamic.effect_lights = !s.graphics.dynamic.effect_lights
            }
            Row::DynamicShadows => {
                s.graphics.dynamic.shadows =
                    cycle(&Shadows::ALL, s.graphics.dynamic.shadows, forward)
            }
            Row::DynamicSun => s.graphics.dynamic.sun_moon = !s.graphics.dynamic.sun_moon,
            Row::DynamicNatural => {
                s.graphics.dynamic.natural_light = !s.graphics.dynamic.natural_light
            }
            Row::DynamicAtmospherics => {
                s.graphics.dynamic.atmospherics = !s.graphics.dynamic.atmospherics
            }
            Row::DynamicMaterials => s.graphics.dynamic.materials = !s.graphics.dynamic.materials,
            Row::DynamicWater => s.graphics.dynamic.water = !s.graphics.dynamic.water,
            Row::LightStrength => {
                s.graphics.dynamic.light_strength = step(
                    s.graphics.dynamic.light_strength,
                    LIGHT_STRENGTH_STEPS,
                    forward,
                )
            }
            Row::LightRange => {
                s.graphics.dynamic.light_range =
                    step(s.graphics.dynamic.light_range, LIGHT_RANGE_STEPS, forward)
            }
            Row::ShadowStrength => {
                s.graphics.dynamic.shadow_strength = step(
                    s.graphics.dynamic.shadow_strength,
                    SHADOW_STRENGTH_STEPS,
                    forward,
                )
            }
            Row::EffectStrength => {
                s.graphics.dynamic.effect_strength = step(
                    s.graphics.dynamic.effect_strength,
                    LIGHT_STRENGTH_STEPS,
                    forward,
                )
            }
            Row::Master => {
                s.audio.master = step(s.audio.master.into(), VOLUME_RANGE, forward) as u8
            }
            Row::Music => s.audio.music = step(s.audio.music.into(), VOLUME_RANGE, forward) as u8,
            Row::Effects => {
                s.audio.effects = step(s.audio.effects.into(), VOLUME_RANGE, forward) as u8
            }
            Row::Voice => s.audio.voice = step(s.audio.voice.into(), VOLUME_RANGE, forward) as u8,
            Row::Binding(_)
            | Row::Defaults
            | Row::EditLayout
            | Row::ResetLayout
            | Row::AllSettings
            | Row::ReturnTitle => return Outcome::None,
            Row::LogLines => {
                s.gameplay.log_lines = step(s.gameplay.log_lines.into(), (1, 8, 1), forward) as u8
            }
            Row::LogHold => s.gameplay.log_hold = hold_step(s.gameplay.log_hold, forward),
            Row::LogText => {
                use ui::placement::{LOG_TEXT, LOG_TEXT_STEP};
                let range = (LOG_TEXT.0.into(), LOG_TEXT.1.into(), LOG_TEXT_STEP.into());
                s.gameplay.log_text = step(s.gameplay.log_text.into(), range, forward) as u8
            }
            Row::LogColour(tone) => {
                let next = s.gameplay.log_colours.get(tone).step(forward);
                s.gameplay.log_colours.set(tone, next);
            }
            Row::CameraSpeed => {
                s.controls.camera_speed = step(s.controls.camera_speed, CAMERA_SPEED_RANGE, forward)
            }
            Row::InvertX => s.controls.invert_x = !s.controls.invert_x,
            Row::InvertY => s.controls.invert_y = !s.controls.invert_y,
            Row::Mouse => {
                s.controls.mouse_sensitivity =
                    step(s.controls.mouse_sensitivity, MOUSE_RANGE, forward)
            }
            Row::AutoRecentre => s.controls.auto_recentre = !s.controls.auto_recentre,
            Row::TabLock => s.controls.tab_lock = !s.controls.tab_lock,
            Row::Smoothing => {
                s.controls.camera_smoothing =
                    step(s.controls.camera_smoothing, SMOOTHING_RANGE, forward)
            }
            Row::FieldOfView => {
                s.controls.field_of_view = step(s.controls.field_of_view, FOV_RANGE, forward)
            }
            Row::StickDeadzone => {
                s.controls.stick_deadzone = step(s.controls.stick_deadzone, DEADZONE_RANGE, forward)
            }
            Row::StickInvertY => s.controls.stick_invert_y = !s.controls.stick_invert_y,
            Row::PadLock => {
                s.controls.pad_lock = cycle(&PadLock::ALL, s.controls.pad_lock, forward)
            }
            Row::TargetSystem => {
                s.controls.target_system =
                    cycle(&TargetSystem::ALL, s.controls.target_system, forward)
            }
            Row::TargetRange => {
                s.controls.target_range = cycle(&TargetRange::ALL, s.controls.target_range, forward)
            }
            // Greyed (and left as it is) under Modern, which does not read it.
            Row::AutoTarget if s.controls.target_system == TargetSystem::Classic => {
                s.controls.auto_target = cycle(&AutoTarget::ALL, s.controls.auto_target, forward)
            }
            Row::AutoTarget => {}
            Row::DamageNumbers => {
                s.gameplay.damage_numbers = cycle(
                    &[
                        DamageNumbers::Environment,
                        DamageNumbers::Off,
                        DamageNumbers::On,
                    ],
                    s.gameplay.damage_numbers,
                    forward,
                )
            }
            Row::NamePlates => s.gameplay.name_plates = !s.gameplay.name_plates,
            Row::EnemyLevels => s.gameplay.enemy_levels = !s.gameplay.enemy_levels,
            Row::InterfaceStyle => {
                s.gameplay.interface = s.gameplay.interface.toggled();
            }
            Row::StyleSwitch => s.gameplay.bare_insert = !s.gameplay.bare_insert,
            Row::FieldPanels => s.gameplay.field_panels = s.gameplay.field_panels.toggled(),
            Row::ClassicWindows => s.gameplay.engine_windows = !s.gameplay.engine_windows,
            Row::HotbarRows => s.gameplay.hotbar_rows = !s.gameplay.hotbar_rows,
            Row::TargetLines => {
                s.gameplay.target_lines = cycle(&TargetLines::ALL, s.gameplay.target_lines, forward)
            }
            Row::ExitLines => s.gameplay.exit_lines = !s.gameplay.exit_lines,
            Row::ClassicHotbar => {
                s.gameplay.classic_hotbar =
                    cycle(&HotbarShown::ALL, s.gameplay.classic_hotbar, forward)
            }
            Row::TextFont => {
                s.gameplay.text_font = cycle(&TextFont::ALL, s.gameplay.text_font, forward)
            }
            // re912: greyed (and left as it is) unless the outline font draws.
            Row::FigureStyle if s.gameplay.text_font != TextFont::Engine => {}
            Row::FigureStyle => {
                s.gameplay.figure_style = cycle(&FigureStyle::ALL, s.gameplay.figure_style, forward)
            }
            Row::MinimapRange => {
                s.gameplay.minimap_range =
                    cycle(&MinimapRange::choices(), s.gameplay.minimap_range, forward)
            }
            Row::MinimapRotation => {
                s.gameplay.minimap_rotation =
                    cycle(&MinimapRotation::ALL, s.gameplay.minimap_rotation, forward)
            }
            Row::HudScale => {
                s.gameplay.hud_scale = step(s.gameplay.hud_scale, HUD_SCALE_RANGE, forward)
            }
            Row::LogView => {
                s.gameplay.battle_log_view = match s.gameplay.battle_log_view {
                    BattleLogView::Battle => BattleLogView::Chat,
                    BattleLogView::Chat => BattleLogView::Battle,
                }
            }
            Row::LogWording => {
                s.gameplay.battle_log_wording = match s.gameplay.battle_log_wording {
                    BattleLogWording::Original => BattleLogWording::Engine,
                    BattleLogWording::Engine => BattleLogWording::Original,
                }
            }
            Row::CutsceneSkip => s.gameplay.cutscene_skip = !s.gameplay.cutscene_skip,
            Row::SkipSeenOnly => s.gameplay.skip_seen_only = !s.gameplay.skip_seen_only,
            Row::Experience => s.rules.experience = rate_step(s.rules.experience, forward),
            Row::Drops => s.rules.drops = rate_step(s.rules.drops, forward),
            Row::Gil => s.rules.gil = rate_step(s.rules.gil, forward),
            Row::Difficulty => {
                let now = s.rules.difficulty();
                let next = if now == Difficulty::Custom {
                    if forward {
                        Difficulty::Easy
                    } else {
                        Difficulty::VeryHard
                    }
                } else {
                    cycle(&Difficulty::CHOICES, now, forward)
                };
                s.rules.enemy_damage = next.enemy_damage().unwrap();
            }
            Row::EnemyDamage => {
                s.rules.enemy_damage = step(s.rules.enemy_damage, ENEMY_DAMAGE_RANGE, forward)
            }
            Row::EnemyHp => s.rules.enemy_hp = step(s.rules.enemy_hp, ENEMY_HP_RANGE, forward),
            Row::NmHp => s.rules.nm_hp = step(s.rules.nm_hp, ENEMY_HP_RANGE, forward),
            Row::AbilityWait => {
                s.rules.ability_wait = step(s.rules.ability_wait, ABILITY_WAIT_RANGE, forward)
            }
            Row::BurstWindow => {
                s.rules.burst_window = step(s.rules.burst_window, BURST_WINDOW_RANGE, forward)
            }
            Row::NmSpawns => {
                use world_core::area_combat::NmSpawns;
                let all = NmSpawns::ALL;
                let at = all
                    .iter()
                    .position(|n| *n == s.rules.nm_spawns)
                    .unwrap_or(0);
                let by = if forward { 1 } else { all.len() - 1 };
                s.rules.nm_spawns = all[(at + by) % all.len()];
            }
            Row::MarkPlaceholders => s.rules.mark_placeholders = !s.rules.mark_placeholders,
            Row::MonsterGil => s.rules.all_gil = !s.rules.all_gil,
            Row::SaveResting => s.rules.save_resting = !s.rules.save_resting,
            Row::Autosave => {
                let all = crate::settings::AUTOSAVE_MINUTES;
                let at = all.iter().position(|n| *n == s.rules.autosave).unwrap_or(0);
                let by = if forward { 1 } else { all.len() - 1 };
                s.rules.autosave = all[(at + by) % all.len()];
            }
            Row::Movement => s.rules.movement = step(s.rules.movement, MOVEMENT_RANGE, forward),
            Row::Respawn => s.rules.respawn = step(s.rules.respawn, RESPAWN_RANGE, forward),
            Row::SkillUps => s.rules.skill_ups = rate_step(s.rules.skill_ups, forward),
            Row::Aggression => s.rules.aggression = !s.rules.aggression,
            Row::JobQuests => s.rules.job_quests = !s.rules.job_quests,
            Row::OwnedMaps => s.rules.owned_maps = !s.rules.owned_maps,
            Row::RetailShops => s.rules.retail_shops = !s.rules.retail_shops,
            Row::AuctionHouse => s.rules.auction_house = !s.rules.auction_house,
            Row::CraftLimit => {
                use world_core::crafting::CraftLimit;
                s.rules.craft_limit = match s.rules.craft_limit {
                    CraftLimit::None => CraftLimit::Retail,
                    CraftLimit::Retail => CraftLimit::None,
                }
            }
            Row::FishingLimit => {
                use world_core::fishing::FatigueLimit;
                s.rules.fishing_limit = match s.rules.fishing_limit {
                    FatigueLimit::None => FatigueLimit::Retail,
                    FatigueLimit::Retail => FatigueLimit::None,
                }
            }
        }
        if self.settings == before {
            Outcome::None
        } else {
            self.status = None;
            Outcome::Changed
        }
    }
    /// Enter: toggle or cycle forward, start a binding, or restore defaults.
    fn activate(&mut self) -> Outcome {
        match self.current() {
            Row::Binding(action) => {
                self.capture = Some(action);
                self.swap = None;
                self.status = Some(format!("Press a key for {} (Esc cancels).", action.label()));
                Outcome::Moved
            }
            Row::EditLayout => Outcome::Request(Request::EditLayout),
            Row::ResetLayout => {
                self.status = Some("HUD layout reset to the style's own places.".into());
                Outcome::Request(Request::ResetLayout)
            }
            Row::ReturnTitle => Outcome::Request(Request::ReturnTitle),
            Row::AllSettings => {
                self.set_page(Page::Interface);
                Outcome::Moved
            }
            Row::Defaults => {
                let defaults = Settings::default();
                let before = self.settings.clone();
                match self.page {
                    Page::Graphics => {
                        self.settings.display = defaults.display;
                        self.settings.graphics = defaults.graphics;
                        self.settings.atmosphere = defaults.atmosphere;
                        self.settings.draw_distance = defaults.draw_distance;
                    }
                    Page::Audio => self.settings.audio = defaults.audio,
                    Page::Controls => self.settings.controls = defaults.controls,
                    Page::Gameplay => self.settings.rules = defaults.rules,
                    Page::Interface | Page::Quick => self.settings.gameplay = defaults.gameplay,
                }
                self.status = Some(format!("{} restored to defaults.", self.page.label()));
                // re890: hidden rows may have gone; stay on Defaults (last).
                self.select(rows(self.page, &self.settings).len() - 1);
                if self.settings == before {
                    Outcome::Moved
                } else {
                    Outcome::Changed
                }
            }
            Row::Master
            | Row::BloomIntensity
            | Row::IndoorLight
            | Row::LightStrength
            | Row::LightRange
            | Row::ShadowStrength
            | Row::EffectStrength
            | Row::Music
            | Row::Effects
            | Row::Voice
            | Row::CameraSpeed
            | Row::Mouse
            | Row::Smoothing
            | Row::FieldOfView
            | Row::StickDeadzone
            | Row::HudScale
            | Row::LogLines
            | Row::LogText
            | Row::Experience
            | Row::Drops
            | Row::Gil
            | Row::EnemyDamage
            | Row::EnemyHp
            | Row::NmHp
            | Row::AbilityWait
            | Row::BurstWindow
            | Row::Movement
            | Row::Respawn
            | Row::SkillUps
            | Row::Resolution => {
                self.status = Some("Use Left/Right to change this value.".into());
                Outcome::Refused
            }
            _ => self.adjust(true),
        }
    }
    /// A pointer hit on the shown panel. `click` activates; a hover only
    /// moves the cursor.
    pub fn hit(&mut self, hit: Hit, click: bool) -> Outcome {
        if self.capture.is_some() {
            return match hit {
                Hit::SettingsClose if click => self.input(Input::Back),
                _ => Outcome::None,
            };
        }
        match hit {
            Hit::SettingsTab(_) if self.page == Page::Quick => Outcome::None,
            Hit::SettingsTab(p) => match Page::ALL.get(usize::from(p)) {
                Some(&page) if page != self.page => {
                    self.set_page(page);
                    Outcome::Moved
                }
                _ => Outcome::None,
            },
            Hit::SettingsRow(id) if usize::from(id) < rows(self.page, &self.settings).len() => {
                let moved = usize::from(id) != self.row;
                self.select(usize::from(id));
                if click {
                    self.activate()
                } else if moved {
                    Outcome::Moved
                } else {
                    Outcome::None
                }
            }
            Hit::SettingsAdjust(id, forward)
                if click && usize::from(id) < rows(self.page, &self.settings).len() =>
            {
                self.select(usize::from(id));
                self.adjust(forward)
            }
            Hit::SettingsClose if click => Outcome::Closed,
            _ => Outcome::None,
        }
    }
    fn label(&self, row: Row) -> String {
        match row {
            Row::Resolution => "Resolution".into(),
            Row::Mode => "Display mode".into(),
            Row::Vsync => "VSync".into(),
            Row::Preset => "Quality preset".into(),
            Row::Rim => "Rim lighting".into(),
            Row::AntiAliasing => "Anti-aliasing".into(),
            Row::Shadows => "Shadows".into(),
            Row::Occlusion => "Ambient occlusion".into(),
            Row::Bloom => "Bloom".into(),
            Row::DrawDistance => "Draw distance".into(),
            Row::BloomIntensity => "Bloom intensity".into(),
            Row::IndoorLight => "Indoor light".into(),
            Row::Weather => "Weather effects".into(),
            Row::Sky => "Sky".into(),
            Row::Clouds => "Modern cloud quality".into(),
            Row::BakedShading => "Baked shading".into(),
            Row::Dynamic => "Dynamic lighting".into(),
            Row::DynamicLocal => "  Local lights".into(),
            Row::DynamicLamps => "    Lamp lights".into(),
            Row::DynamicEffects => "  Effect lights".into(),
            Row::DynamicShadows => "  Sun and moon shadows".into(),
            Row::DynamicSun => "  Sun and moon direction".into(),
            Row::DynamicNatural => "  Natural light".into(),
            Row::DynamicAtmospherics => "  Atmospherics".into(),
            Row::DynamicMaterials => "  Surface materials".into(),
            Row::DynamicWater => "  Water".into(),
            Row::LightStrength => "  Light strength".into(),
            Row::LightRange => "  Light range".into(),
            Row::ShadowStrength => "  Shadow strength".into(),
            Row::EffectStrength => "  Effect light strength".into(),
            Row::Master => "Master volume".into(),
            Row::Music => "Music volume".into(),
            Row::Effects => "Effects volume".into(),
            Row::Voice => "Voice volume".into(),
            Row::Binding(action) => action.label().into(),
            Row::CameraSpeed => "Camera speed".into(),
            Row::InvertX => "Invert camera X".into(),
            Row::InvertY => "Invert camera Y".into(),
            Row::Mouse => "Mouse sensitivity".into(),
            Row::TargetSystem => "Target system".into(),
            Row::TargetRange => "Target range".into(),
            Row::TabLock => "Tab locks camera on target".into(),
            Row::AutoTarget => "Auto-target".into(),
            Row::AutoRecentre => "Auto-recentre camera".into(),
            Row::Smoothing => "Camera smoothing".into(),
            Row::FieldOfView => "Field of view".into(),
            Row::StickDeadzone => "Gamepad stick deadzone".into(),
            Row::StickInvertY => "Invert gamepad camera Y".into(),
            Row::PadLock => "Gamepad lock-on button".into(),
            Row::DamageNumbers => "Damage numbers".into(),
            Row::NamePlates => "Name plates".into(),
            Row::EnemyLevels => "Enemy levels".into(),
            Row::InterfaceStyle => "Interface style".into(),
            Row::StyleSwitch => "Style switch key".into(),
            Row::FieldPanels => "Classic field panels".into(),
            Row::ClassicWindows => "Classic windows".into(),
            Row::ClassicHotbar => "Classic hotbar".into(),
            Row::HotbarRows => "Modern Ctrl/Alt hotbars".into(),
            Row::TargetLines => "Target lines".into(),
            Row::ExitLines => "Lines across exits".into(),
            Row::TextFont => "Text font".into(),
            Row::FigureStyle => "Figure style".into(),
            Row::HudScale => "HUD scale".into(),
            Row::LogView => "Battle log start view".into(),
            Row::LogWording => "Battle log wording".into(),
            Row::CutsceneSkip => "Allow cutscene skip".into(),
            Row::SkipSeenOnly => "Skip only cutscenes already seen".into(),
            Row::LogLines => "Classic log lines".into(),
            Row::LogHold => "Classic log stays open".into(),
            Row::LogText => "Log text size".into(),
            Row::LogColour(tone) => tone.label().into(),
            Row::MinimapRange => "Map range".into(),
            Row::MinimapRotation => "Map rotation".into(),
            Row::EditLayout => "Edit HUD layout".into(),
            Row::ResetLayout => "Reset HUD layout".into(),
            Row::AllSettings => "All settings".into(),
            Row::ReturnTitle => "Return to title".into(),
            Row::Experience => "Experience rate".into(),
            Row::Drops => "Item drop rate".into(),
            Row::Gil => "Gil rate".into(),
            Row::Difficulty => "Enemy difficulty".into(),
            Row::EnemyDamage => "Enemy damage".into(),
            Row::EnemyHp => "Enemy health".into(),
            Row::NmHp => "Notorious monster health".into(),
            Row::AbilityWait => "Job ability wait".into(),
            Row::BurstWindow => "Magic burst window".into(),
            Row::NmSpawns => "Notorious monster spawns".into(),
            Row::MarkPlaceholders => "Wide Scan marks placeholders".into(),
            Row::MonsterGil => "Every monster drops gil".into(),
            Row::SaveResting => "Save only while resting".into(),
            Row::Autosave => "Autosave".into(),
            Row::Movement => "Movement speed".into(),
            Row::Respawn => "Enemy respawn time".into(),
            Row::SkillUps => "Skill-up rate".into(),
            Row::Aggression => "Monster aggression".into(),
            Row::RetailShops => "Town shops (song, ninja, guild)".into(),
            Row::AuctionHouse => "Auction House".into(),
            Row::CraftLimit => "Craft skill limit".into(),
            Row::FishingLimit => "Fishing daily limit".into(),
            Row::JobQuests => "Job quests".into(),
            Row::OwnedMaps => "Maps must be owned".into(),
            Row::Defaults => format!("Restore {} defaults", self.page.label()),
        }
    }
    fn value(&self, row: Row) -> String {
        let s = &self.settings;
        match row {
            Row::Resolution => format!("{} x {}", s.display.resolution.0, s.display.resolution.1),
            Row::Mode => match s.display.mode {
                DisplayMode::Windowed => "Window",
                DisplayMode::Borderless => "Borderless",
                DisplayMode::Fullscreen => "Fullscreen",
            }
            .into(),
            Row::Vsync => on(s.display.vsync),
            Row::Preset => Preset::of(&s.graphics).label().into(),
            Row::Rim => on(s.graphics.rim_lighting),
            Row::AntiAliasing => match s.graphics.anti_aliasing {
                AntiAliasing::Off => "Off",
                AntiAliasing::Fxaa => "FXAA",
            }
            .into(),
            Row::Shadows => match s.graphics.shadows {
                Shadows::Off => "Off",
                Shadows::Low => "Low",
                Shadows::High => "High",
            }
            .into(),
            Row::Occlusion => on(s.graphics.ambient_occlusion),
            Row::Bloom => on(s.graphics.bloom),
            Row::BloomIntensity => format!("{}%", s.graphics.bloom_intensity),
            Row::IndoorLight => match s.graphics.indoor_light {
                0 => "Original".into(),
                n => format!("{n}%"),
            },
            Row::DrawDistance => s.draw_distance.label().into(),
            Row::Weather => s.atmosphere.weather.label().into(),
            Row::Sky => s.atmosphere.sky.label().into(),
            Row::Clouds => s.atmosphere.clouds.label().into(),
            Row::BakedShading => on(s.atmosphere.baked_shading),
            Row::Dynamic => on(s.graphics.dynamic.enabled),
            Row::DynamicLocal => on(s.graphics.dynamic.local_lights),
            Row::DynamicLamps => on(s.graphics.dynamic.engine_lights),
            Row::DynamicEffects => on(s.graphics.dynamic.effect_lights),
            Row::DynamicShadows => match s.graphics.dynamic.shadows {
                Shadows::Off => "Off",
                Shadows::Low => "Low",
                Shadows::High => "High",
            }
            .into(),
            Row::DynamicSun => on(s.graphics.dynamic.sun_moon),
            Row::DynamicNatural => on(s.graphics.dynamic.natural_light),
            Row::DynamicAtmospherics => on(s.graphics.dynamic.atmospherics),
            Row::DynamicMaterials => on(s.graphics.dynamic.materials),
            Row::DynamicWater => on(s.graphics.dynamic.water),
            Row::LightStrength => times(s.graphics.dynamic.light_strength),
            Row::LightRange => times(s.graphics.dynamic.light_range),
            Row::ShadowStrength => format!("{}%", s.graphics.dynamic.shadow_strength),
            Row::EffectStrength => times(s.graphics.dynamic.effect_strength),
            Row::Master => format!("{}%", s.audio.master),
            Row::Music => format!("{}%", s.audio.music),
            Row::Effects => format!("{}%", s.audio.effects),
            Row::Voice => format!("{}%", s.audio.voice),
            Row::Binding(action) if self.capture == Some(action) => "Press a key...".into(),
            Row::Binding(action) => key_label(s.controls.bindings.key(action)),
            Row::CameraSpeed => format!("{}%", s.controls.camera_speed),
            Row::InvertX => on(s.controls.invert_x),
            Row::InvertY => on(s.controls.invert_y),
            Row::Mouse => format!("{}%", s.controls.mouse_sensitivity),
            Row::TargetSystem => s.controls.target_system.label().into(),
            Row::TargetRange => s.controls.target_range.label().into(),
            Row::TabLock => on(s.controls.tab_lock),
            Row::AutoTarget => s.controls.auto_target.label().into(),
            Row::AutoRecentre => on(s.controls.auto_recentre),
            Row::Smoothing if s.controls.camera_smoothing == 0 => "Off".into(),
            Row::Smoothing => format!("{}%", s.controls.camera_smoothing),
            Row::FieldOfView => format!("{} degrees", s.controls.field_of_view),
            Row::StickDeadzone => format!("{}%", s.controls.stick_deadzone),
            Row::StickInvertY => on(s.controls.stick_invert_y),
            Row::PadLock => s.controls.pad_lock.label().into(),
            Row::DamageNumbers => match s.gameplay.damage_numbers {
                DamageNumbers::Environment => format!(
                    "Follow env ({})",
                    if self.numbers_env { "on" } else { "off" }
                ),
                DamageNumbers::Off => "Off".into(),
                DamageNumbers::On => "On".into(),
            },
            Row::InterfaceStyle => s.gameplay.interface.label().into(),
            Row::StyleSwitch => if s.gameplay.bare_insert {
                "Insert"
            } else {
                "Ctrl+Insert"
            }
            .into(),
            Row::FieldPanels => s.gameplay.field_panels.label().into(),
            Row::ClassicWindows => if s.gameplay.engine_windows {
                "Engine"
            } else {
                "Retail"
            }
            .into(),
            Row::ClassicHotbar => s.gameplay.classic_hotbar.label().into(),
            Row::TargetLines => s.gameplay.target_lines.label().into(),
            Row::ExitLines => on(s.gameplay.exit_lines),
            Row::HotbarRows => if s.gameplay.hotbar_rows {
                "Shown"
            } else {
                "Hidden"
            }
            .into(),
            Row::TextFont => s.gameplay.text_font.label().into(),
            Row::FigureStyle => s.gameplay.figure_style.label().into(),
            Row::EnemyLevels => if s.gameplay.enemy_levels {
                "Shown"
            } else {
                "Hidden"
            }
            .into(),
            Row::NamePlates => if s.gameplay.name_plates {
                "Shown"
            } else {
                "Hidden"
            }
            .into(),
            Row::HudScale => format!("{}%", s.gameplay.hud_scale),
            Row::LogView => match s.gameplay.battle_log_view {
                BattleLogView::Battle => "Battle log",
                BattleLogView::Chat => "Local chat",
            }
            .into(),
            Row::LogWording => match s.gameplay.battle_log_wording {
                BattleLogWording::Original => "Original messages",
                BattleLogWording::Engine => "Engine text",
            }
            .into(),
            Row::LogLines => s.gameplay.log_lines.clamp(1, 8).to_string(),
            Row::LogHold if s.gameplay.log_hold == 0 => "Always".into(),
            Row::LogHold => format!("{} seconds", s.gameplay.log_hold),
            Row::LogText => format!("{}%", s.gameplay.log_text),
            Row::LogColour(tone) => s.gameplay.log_colours.get(tone).label().into(),
            Row::MinimapRange => s.gameplay.minimap_range.label(),
            Row::MinimapRotation => s.gameplay.minimap_rotation.label().into(),
            Row::EditLayout => "Ctrl+L".into(),
            Row::ResetLayout => format!("{} style", s.gameplay.interface.label()),
            Row::AllSettings => "Graphics, audio, controls...".into(),
            Row::ReturnTitle => "Saves first".into(),
            Row::CutsceneSkip => on(s.gameplay.cutscene_skip),
            Row::SkipSeenOnly => if s.gameplay.skip_seen_only {
                "Seen only"
            } else {
                "Any cutscene"
            }
            .into(),
            Row::Experience => rate_label(s.rules.experience),
            Row::Drops => rate_label(s.rules.drops),
            Row::Gil => rate_label(s.rules.gil),
            Row::Difficulty => s.rules.difficulty().label().into(),
            Row::EnemyDamage => rate_label(s.rules.enemy_damage),
            Row::EnemyHp => rate_label(s.rules.enemy_hp),
            Row::NmHp => rate_label(s.rules.nm_hp),
            Row::AbilityWait => format!("{}%", s.rules.ability_wait),
            Row::BurstWindow => format!("{} seconds", s.rules.burst_window),
            Row::NmSpawns => {
                use world_core::area_combat::NmSpawns;
                match s.rules.nm_spawns {
                    NmSpawns::Retail => "Retail".into(),
                    NmSpawns::Standard => "Standard".into(),
                    NmSpawns::Fast => "Fast".into(),
                }
            }
            Row::MarkPlaceholders => on(s.rules.mark_placeholders),
            Row::MonsterGil => on(s.rules.all_gil),
            Row::SaveResting => on(s.rules.save_resting),
            Row::Autosave => match s.rules.autosave {
                0 => "Off".into(),
                n => format!("Every {n} minutes"),
            },
            Row::Movement => rate_label(s.rules.movement),
            Row::Respawn => match s.rules.respawn {
                100 => "100%".into(),
                25 => "25% (4x as fast)".into(),
                50 => "50% (2x as fast)".into(),
                p => format!("{p}%"),
            },
            Row::SkillUps => rate_label(s.rules.skill_ups),
            Row::Aggression => on(s.rules.aggression),
            Row::RetailShops => on(s.rules.retail_shops),
            Row::AuctionHouse => on(s.rules.auction_house),
            Row::CraftLimit => s.rules.craft_limit.short_label().into(),
            Row::FishingLimit => s.rules.fishing_limit.short_label().into(),
            Row::JobQuests => on(s.rules.job_quests),
            Row::OwnedMaps => on(s.rules.owned_maps),
            Row::Defaults => String::new(),
        }
    }
    /// How the highlighted row takes effect.
    fn note(&self, row: Row) -> String {
        match row {
            Row::Resolution | Row::Mode | Row::Vsync => "Applies now to the window.".into(),
            Row::Preset => {
                "Applies now. Sets the five enhancements below (engine enhancements, not retail; all off is the original look)."
                    .into()
            }
            Row::AntiAliasing => {
                "Applies now. FXAA only: the renderer has no multisampled (MSAA) pipelines.".into()
            }
            Row::Rim | Row::Shadows | Row::Occlusion | Row::Bloom => {
                "Applies now. An FFXI_GFX_* variable, when set, overrides it (for testing).".into()
            }
            Row::BloomIntensity => {
                "Applies now while Bloom is on. 100% is the default glow, 0% none, 200% twice as strong."
                    .into()
            }
            Row::IndoorLight => {
                "Applies now. How much brighter than the original caves, dungeons and halls are drawn. Original is the game's own light; 300% is three times the usual lift."
                    .into()
            }
            Row::DrawDistance => {
                "Applies now. How far away people and monsters are drawn; they fade in and out at the edge. Standard is the original's 50 units; Far and Very far are engine choices and use more memory. Targeting still reaches 50 at most."
                    .into()
            }
            Row::Weather => {
                "Applies now. Classic: the client's own weather (owned cache). Modern: engine GPU rain, snow, wet ground, lightning and fog. Presentation only."
                    .into()
            }
            Row::Sky => {
                "Applies now. Classic: the zone's own sky. Modern: engine sky scattering and volumetric clouds that follow the hour and weather."
                    .into()
            }
            Row::Clouds => "Applies now to the Modern sky: Low is cheapest, High is sharpest.".into(),
            Row::BakedShading => {
                "Applies now. On: the zones' own vertex shading, as the original client draws it. Off: flat, unshaded textures."
                    .into()
            }
            Row::Dynamic => {
                "Applies now. An engine enhancement (not retail): the parts below, each switchable. Off is the original look."
                    .into()
            }
            Row::DynamicLocal => {
                "Applies now while Dynamic lighting is on. The zones' own lamps, torches and crystals light nearby walls, ground and characters."
                    .into()
            }
            Row::DynamicLamps => {
                "Applies now while Local lights is on. Lamps and torches the zone keeps no light for get an engine light like their lit twins (not retail)."
                    .into()
            }
            Row::DynamicEffects => {
                "Applies now while Dynamic lighting is on. Spells, weapon skills and fire effects briefly light their surroundings."
                    .into()
            }
            Row::DynamicShadows => {
                "Applies now while Dynamic lighting is on. Low: 1024 map over 96 units; High: 2048 over 128. The higher of this and Shadows is used."
                    .into()
            }
            Row::DynamicSun => {
                "Applies now while Dynamic lighting is on. The sun and moon cross the sky with the hour (moon light by its phase), keeping the zone's own light colours. No sun indoors."
                    .into()
            }
            Row::DynamicNatural => {
                "Applies now outdoors with Sun and moon direction on. Sunlight is golden low in the sky, white at noon, cool by moonlight; faces toward the sun are brighter."
                    .into()
            }
            Row::DynamicAtmospherics => {
                "Applies now while Dynamic lighting is on. Haze that gathers low down and far off, glowing toward the sun or moon; with shadows, light shafts through trees and arches."
                    .into()
            }
            Row::DynamicMaterials => {
                "Applies now while Dynamic lighting is on. Texture detail catches the light as relief, and stone and metal take a highlight from the sun, moon and lamps."
                    .into()
            }
            Row::DynamicWater => {
                "Applies now while Dynamic lighting is on. Rivers, ponds and the sea ripple, reflect the sky more the flatter you look across them, and glint in the sun, moon and lamps."
                    .into()
            }
            Row::LightStrength => {
                "Applies now. How bright lamps, torches and crystals light their surroundings: 1x is the first look, 2x the default; bright stone rolls off instead of turning white."
                    .into()
            }
            Row::LightRange => {
                "Applies now. How far every dynamic light reaches (0.5x to 2x)."
                    .into()
            }
            Row::ShadowStrength => {
                "Applies now. How dark the sun and moon shadows get: 0% none, 100% full. Lamp light is never shadowed."
                    .into()
            }
            Row::EffectStrength => {
                "Applies now while Effect lights is on. How bright spells and weapon skills light their surroundings (2x default)."
                    .into()
            }
            Row::Master | Row::Music | Row::Effects | Row::Voice => {
                "Applies now, over the F6/F7 stream volume. Voice = action and ambience voices."
                    .into()
            }
            Row::Binding(_) => {
                "Enter, then press the new key. Applies now in the field; fixed keys cannot be taken."
                    .into()
            }
            Row::CameraSpeed | Row::InvertX | Row::InvertY => {
                "Applies now to the arrow-key camera (invert also to mouse drag).".into()
            }
            Row::Mouse => "Applies now to right-drag camera orbit.".into(),
            Row::TargetSystem => {
                "Applies now to Tab and <st>. Modern takes the closest actor in front of you; one off to the side or behind the camera has to be nearer to be taken first. Classic uses the Auto-target order below."
                    .into()
            }
            Row::TargetRange => {
                "Applies now to Tab and <st>, in either target system. Close 12 units, Standard 25, Original the 50 the game's own actions use. Anything beyond it is not offered at all."
                    .into()
            }
            Row::TabLock => {
                "Applies now. On: Tab and Shift+Tab also turn the camera onto the target and you face it as you move. Off: Tab only selects (as the original does); clicking a name plate still locks."
                    .into()
            }
            Row::AutoTarget => {
                "Classic only. Any direction: nearest first, then outward. In view only: the original's front and left-to-right order."
                    .into()
            }
            Row::AutoRecentre => {
                "Applies now. On (the original): the camera swings behind you while you run, unless you are running toward it or just turned it."
                    .into()
            }
            Row::Smoothing => {
                "Applies now. 100% is the original's camera follow, zoom and wall ease; Off snaps; 200% is twice as slow."
                    .into()
            }
            Row::FieldOfView => {
                "Applies now as the rest zoom (the wheel still zooms from it). 57 degrees is the original's."
                    .into()
            }
            Row::StickDeadzone => {
                "Applies now to both gamepad sticks: deflection inside it is ignored. Past it, a part push walks and a full push runs."
                    .into()
            }
            Row::StickInvertY => {
                "Applies now to the right stick's camera height (the keyboard and mouse keep Invert camera Y)."
                    .into()
            }
            Row::PadLock => {
                "Applies now in the field: locks the camera on your target, or lets it go. The button gives up its usual action; R3 still recentres the camera while you have no target."
                    .into()
            }
            Row::DamageNumbers => "Applies now. Follow env = FFXI_DAMAGE_NUMBERS (1 or 2 shows numbers).".into(),
            Row::NamePlates => "Applies now. Hidden plates can still be clicked to target.".into(),
            Row::EnemyLevels => "Applies now. A monster's level stands beside its name (\"Walking Sapling Lv. 4\"), on its plate and in the target window. An engine addition.".into(),
            Row::InterfaceStyle => {
                "Applies now. Classic is the original layout; Modern adds a hotbar (keys 1-0), large gauges and a round map. Ctrl+Insert switches in the field (see Style switch key)."
                    .into()
            }
            Row::StyleSwitch => {
                "Applies now. The field key that switches Classic/Modern: Ctrl+Insert (the default, away from Home), or bare Insert as before."
                    .into()
            }
            Row::FieldPanels => {
                "Applies now. Retail is the original field (party list, target, status icons, a log that opens with new lines); Developer adds the objective panel, self gauges and the terrain map. F2 or the menu's Map opens the map in either."
                    .into()
            }
            Row::ClassicWindows => {
                "Applies now. Retail draws menus, shops, storage, talk and the rest on the client's own windows where it has them, and the engine's other windows with its parts; Engine keeps the engine's own layouts."
                    .into()
            }
            Row::TargetLines => {
                "Applies now. A thin red arc runs from each monster in a fight to the one it is after; with you, a blue one runs from you to your target."
                    .into()
            }
            Row::ExitLines => {
                "Applies now. A dotted line lies across every way out of the area near you, with the name of the place beyond."
                    .into()
            }
            Row::HotbarRows => {
                "Applies now. Two more rows over the Modern hotbar, on Ctrl+1-0 and Alt+1-0. With a list open, those keys place its highlighted entry. An empty slot leaves its keys to the hotbar sets and macros, as without the rows."
                    .into()
            }
            Row::ClassicHotbar => {
                "Applies now. A ten-slot bar in Classic: fill a slot from an open list with 1-0, run it with 1-0 or a click. Ctrl or Alt held: shown while either is held or a list is open; 1-0 work hidden too. Off: the fixed keys only."
                    .into()
            }
            Row::TextFont => {
                "Applies now to all text and HUD figures. Engine: a modern outline font at your screen's size. Classic (game): the original font and art, drawn clean at any size."
                    .into()
            }
            Row::FigureStyle if self.settings.gameplay.text_font != TextFont::Engine => {
                "Only with Text font = Engine (sharp): the Classic fonts draw the original figures."
                    .into()
            }
            Row::FigureStyle => {
                "Applies now to the Modern HUD figures (HP, MP, TP, experience, party, target, recasts) and the damage and heal numbers. Labels stay as they are; Classic figures are already italic."
                    .into()
            }
            Row::HudScale => "Applies now to the HUD windows.".into(),
            Row::LogView => "Takes effect at the next area load (F3 still switches now).".into(),
            Row::LogWording => "Applies now to the battle log.".into(),
            Row::LogLines => {
                "Applies now to the Classic field log: the most lines it opens to when new lines arrive (8 is the original's)."
                    .into()
            }
            Row::LogHold => {
                "Applies now to the Classic field log: how long it stays open after a new line before it closes line by line (15 seconds by default; Always keeps it open)."
                    .into()
            }
            Row::LogText => {
                "Applies now to the log in both styles: the size of its text (100% is the usual size). Larger text makes the log taller."
                    .into()
            }
            Row::LogColour(_) => {
                "Applies now to the log in both styles: the color of these lines. Normal is the log's own color."
                    .into()
            }
            Row::MinimapRange => {
                "Applies now to the field map in both styles: metres across, or the whole area. Style default is 64 m (Classic) and 96 m (Modern). The mouse wheel over the map or Ctrl+Page Up/Down zooms in the field too."
                    .into()
            }
            Row::MinimapRotation => {
                "Applies now to the field map in both styles: north at the top, or turned so where the camera looks or your character faces is at the top. N marks north."
                    .into()
            }
            Row::EditLayout => {
                "Enter: move the HUD's windows (drag, or arrows / D-pad), Tab or LB/RB to choose, +/- or LT/RT to size (Modern). Ctrl+L in the field too."
                    .into()
            }
            Row::ResetLayout => {
                "Enter puts every window of the interface style in use back in its own place.".into()
            }
            Row::AllSettings => "Enter opens the full Settings window on its Interface page.".into(),
            Row::ReturnTitle => {
                "Enter asks to save and return to the title screen (the character list), from where you can enter play again."
                    .into()
            }
            Row::CutsceneSkip => {
                "Esc during a cutscene asks to skip it. The script still runs to its end; choices are still asked."
                    .into()
            }
            Row::SkipSeenOnly => {
                "Offer the skip only for cutscenes this character has already seen.".into()
            }
            Row::Experience => {
                "Applies now. The job EXP a won fight gives. 1x is the engine's own curve; the host applies it."
                    .into()
            }
            Row::Drops => {
                "Applies now. Scales every chance-based enemy drop, capped at certain. Certain drops stay certain."
                    .into()
            }
            Row::Gil => "Applies now. The gil an enemy pays (after Gilfinder).".into(),
            Row::Difficulty => {
                "Applies now. Enemy damage presets: Easy 0.5x, Normal 1x, Hard 1.5x, Very Hard 2x. Health has its own rows below."
                    .into()
            }
            Row::EnemyDamage => {
                "Applies now. The damage enemies deal to you and your companions (Custom when not a preset)."
                    .into()
            }
            Row::EnemyHp => {
                "Applies to monsters that appear after you change it. The maximum HP of ordinary enemies, battlefield and mission bosses included."
                    .into()
            }
            Row::AbilityWait => {
                "Applies now. How long a job ability takes to be ready again: a share of its normal wait. Two-hour abilities, spells and companions keep theirs."
                    .into()
            }
            Row::BurstWindow => {
                "Applies to the next skillchain. How long after a skillchain a spell of its element can magic burst. The original game's is 10 seconds."
                    .into()
            }
            Row::NmSpawns => {
                "Applies now. Standard: back within 2 hours of play, and each placeholder that brings nothing raises the chance. Fast: half the wait, twice the chance. Retail: the original waits and chances."
                    .into()
            }
            Row::MarkPlaceholders => {
                "Applies now. Wide Scan's list says whose placeholder a monster is: defeat that one, and when it comes back the notorious monster may come instead."
                    .into()
            }
            Row::MonsterGil => {
                "Applies now. A monster that carries no gil pays some for its level. The Gil rate counts too."
                    .into()
            }
            Row::Autosave => {
                "Applies now. The game saves by itself this often, at the first quiet moment out of a fight. With Save only while resting on, it waits for a rest."
                    .into()
            }
            Row::SaveResting => {
                "Applies now. F5 and the game menu's Save work only while you rest (H), or with full HP and MP out of a fight. Leaving the game still saves."
                    .into()
            }
            Row::NmHp => {
                "Applies to monsters that appear after you change it. The maximum HP of notorious monsters: field NMs and quest monsters an event calls up."
                    .into()
            }
            Row::Movement => {
                "Applies now. Your walk and run speed together; walking stays a third of running. Events keep their pace."
                    .into()
            }
            Row::Respawn => {
                "Applies now. Lower is faster: at 50% a defeated enemy is back in half the normal time, at 25% in a quarter. Notorious monsters too."
                    .into()
            }
            Row::SkillUps => {
                "Applies now. How often and how much combat skills rise (capped by your job and level), and how often crafts rise (capped by guild rank)."
                    .into()
            }
            Row::JobQuests => {
                "Applies now. An advanced job is chosen only after its original quest (F4 lists quests). A job you already have experience in is kept. Off: every job is open."
                    .into()
            }
            Row::OwnedMaps => {
                "Applies now. The F2 map of an area shows only once you hold its map: its own (most dungeons) or its region's. Towns always show. Map vendors sell them."
                    .into()
            }
            Row::Aggression => {
                "Applies now. Aggressive field monsters attack when they see or hear you, and linking monsters join their kin's fights."
                    .into()
            }
            Row::RetailShops => {
                "Applies now. LandSandBoat's song, ninja tool, guild and other town shops (more places to buy; guild shops keep their hours)."
                    .into()
            }
            Row::AuctionHouse => {
                "Applies now. A single-player Auction House at every counter: fixed stock, buys your items at twice the NPC price."
                    .into()
            }
            Row::CraftLimit => {
                "Applies to the next synthesis. None (all crafts to 110): each guild rank still caps its craft. Retail (40 shared points past 70): a rise past them lowers your highest other craft; renouncing is offered."
                    .into()
            }
            Row::FishingLimit => {
                "Applies to the next cast. None: fish all day. Retail: 200 catches and 20,000 fatigue a day (reset at midnight JST); past either, nothing bites."
                    .into()
            }
            Row::Defaults => "Enter restores this page's defaults (today's engine behaviour).".into(),
        }
    }
    /// The panel to paint.
    pub fn modal(&self) -> Modal {
        let all = rows(self.page, &self.settings);
        let end = (self.top + VISIBLE_ROWS).min(all.len());
        let rows = (self.top..end)
            .map(|i| {
                let row = all[i];
                SettingsRow {
                    id: i as u8,
                    label: self.label(row),
                    value: self.value(row),
                    // re912: Figure style is greyed with the Classic fonts;
                    // Auto-target with the Modern target system, which does
                    // not read it.
                    enabled: !(row == Row::FigureStyle
                        && self.settings.gameplay.text_font != TextFont::Engine)
                        && !(row == Row::AutoTarget
                            && self.settings.controls.target_system != TargetSystem::Classic),
                    adjustable: !matches!(
                        row,
                        Row::Binding(_)
                            | Row::Defaults
                            | Row::EditLayout
                            | Row::ResetLayout
                            | Row::AllSettings
                            | Row::ReturnTitle
                    ),
                }
            })
            .collect();
        let status = self.status.clone().unwrap_or_else(|| {
            match (self.place, self.page) {
                (_, Page::Quick) => "Up/Down choose | Left/Right change | Enter toggle | Esc close",
                (Where::Lobby, _) => {
                    "Up/Down choose | Left/Right change | Enter toggle | Tab page | Esc back"
                }
                (Where::Game, _) => {
                    "Up/Down choose | Left/Right change | Enter toggle | Tab page | Esc Config"
                }
            }
            .into()
        });
        let tabs = if self.page == Page::Quick {
            vec![Page::Quick.label().to_owned()]
        } else {
            Page::ALL.iter().map(|p| p.label().to_owned()).collect()
        };
        Modal::Settings {
            tabs,
            page: self.page.index() as u8,
            selected: self.row as u8,
            rows,
            more_above: self.top > 0,
            more_below: end < all.len(),
            note: self.note(self.current()),
            status,
        }
    }
}

/// `FFXI_DAMAGE_NUMBERS` = 1 or 2 turns numbers on; otherwise off.
pub fn environment_numbers() -> bool {
    matches!(
        std::env::var("FFXI_DAMAGE_NUMBERS").as_deref(),
        Ok("1") | Ok("2")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu() -> Menu {
        Menu::new(Settings::default(), Where::Lobby, None)
    }
    fn shown(menu: &Menu) -> (u8, u8, Vec<String>, bool, bool) {
        match menu.modal() {
            Modal::Settings {
                page,
                selected,
                rows,
                more_above,
                more_below,
                ..
            } => (
                page,
                selected,
                rows.iter()
                    .map(|r| format!("{}={}", r.label, r.value))
                    .collect(),
                more_above,
                more_below,
            ),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn navigation_moves_pages_rows_and_scrolls_without_changing_settings() {
        let mut m = menu();
        assert_eq!(m.page(), Page::Graphics);
        let (page, selected, rows, above, below) = shown(&m);
        // 20 rows since re887 (re725 weather, sky, cloud quality; re740 bloom
        // intensity; re786 baked shading; re887 dynamic lighting and its
        // four parts): it scrolls.
        assert_eq!((page, selected, above, below), (0, 0, false, true));
        assert_eq!(rows[0], "Resolution=1280 x 720");
        assert_eq!(rows[3], "Quality preset=Original (all off)");
        assert_eq!(rows.len(), 10);
        // Up wraps to the last row; Down wraps back.
        assert_eq!(m.input(Input::Up), Outcome::Moved);
        // re890: 21 with Lamp lights (the strength rows show only while
        // Dynamic lighting is on); 24 with natural light, atmospherics and
        // surface materials; 25 with Draw distance; 26 with Water; 27 with
        // Indoor light.
        assert_eq!(m.row(), 26);
        let (_, _, rows, _, _) = shown(&m);
        assert_eq!(
            &rows[..],
            [
                "  Local lights=On",
                "    Lamp lights=On",
                "  Effect lights=On",
                "  Sun and moon shadows=Low",
                "  Sun and moon direction=On",
                "  Natural light=On",
                "  Atmospherics=On",
                "  Surface materials=On",
                "  Water=On",
                "Restore Graphics defaults="
            ]
        );
        assert_eq!(m.input(Input::Down), Outcome::Moved);
        assert_eq!(m.row(), 0);
        // Pages: Tab/PageDown forward, PageUp back, both wrap.
        assert_eq!(m.input(input_for(KeyCode::Tab)), Outcome::Moved);
        assert_eq!(m.page(), Page::Audio);
        assert_eq!(m.input(input_for(KeyCode::PageUp)), Outcome::Moved);
        assert_eq!(m.input(input_for(KeyCode::PageUp)), Outcome::Moved);
        assert_eq!(m.page(), Page::Interface);
        assert_eq!(m.input(input_for(KeyCode::PageDown)), Outcome::Moved);
        assert_eq!(m.page(), Page::Graphics);
        // Controls has 27 rows (re728 added three, re743 two): the window scrolls with the cursor.
        m.input(Input::PrevPage);
        m.input(Input::PrevPage);
        m.input(Input::PrevPage);
        assert_eq!(m.page(), Page::Controls);
        for _ in 0..12 {
            m.input(Input::Down);
        }
        let (_, selected, rows, above, below) = shown(&m);
        assert_eq!(selected, 12);
        assert!(above && below);
        assert_eq!(rows.len(), VISIBLE_ROWS);
        assert_eq!(rows.last().unwrap(), "Clear target=Backspace");
        m.input(Input::Up);
        m.input(Input::Up);
        m.input(Input::Up);
        assert_eq!(m.row(), 9);
        let (_, _, rows, _, _) = shown(&m);
        assert_eq!(
            rows[6], "Camera down=Down arrow",
            "the window keeps its scroll"
        );
        // Up from the top wraps to the bottom and shows it.
        for _ in 0..9 {
            m.input(Input::Up);
        }
        assert_eq!(m.row(), 0);
        m.input(Input::Up);
        let (_, selected, rows, above, below) = shown(&m);
        assert_eq!(usize::from(selected), controls_row(Row::Defaults));
        assert!(above && !below);
        assert_eq!(rows.last().unwrap(), "Restore Controls defaults=");
        // Pointer: a tab click changes page, a hover moves the cursor.
        assert_eq!(m.hit(Hit::SettingsTab(1), true), Outcome::Moved);
        assert_eq!(m.page(), Page::Audio);
        assert_eq!(m.hit(Hit::SettingsRow(2), false), Outcome::Moved);
        assert_eq!(m.row(), 2);
        assert_eq!(m.hit(Hit::SettingsRow(2), false), Outcome::None);
        assert_eq!(m.hit(Hit::SettingsRow(40), true), Outcome::None);
        assert_eq!(m.settings(), &Settings::default(), "navigation is free");
        assert_eq!(m.input(Input::Back), Outcome::Closed);
        assert_eq!(m.hit(Hit::SettingsClose, true), Outcome::Closed);
    }

    #[test]
    fn values_step_cycle_and_restore_defaults() {
        use crate::log_colours::{Colour, Tone};
        let mut m = menu();
        m.input(Input::NextPage);
        // Master: 100 is the top; Left steps 5.
        assert_eq!(m.input(Input::Right), Outcome::None);
        assert_eq!(m.input(Input::Left), Outcome::Changed);
        assert_eq!(m.settings().audio.master, 95);
        assert_eq!(
            m.input(Input::Confirm),
            Outcome::Refused,
            "sliders use arrows"
        );
        assert_eq!(m.hit(Hit::SettingsAdjust(1, false), true), Outcome::Changed);
        assert_eq!(m.settings().audio.music, 95);
        for _ in 0..30 {
            m.input(Input::Left);
        }
        assert_eq!(m.settings().audio.music, 0);
        m.select(4);
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert_eq!(m.settings().audio, AudioSettings::default());
        assert_eq!(m.status(), Some("Audio restored to defaults."));
        // Graphics: preset sets the toggles; a toggle makes it Custom.
        m.input(Input::PrevPage);
        m.select(3);
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(Preset::of(&m.settings().graphics), Preset::Balanced);
        m.select(8);
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert!(m.settings().graphics.bloom);
        assert_eq!(Preset::of(&m.settings().graphics), Preset::Custom);
        // Anti-aliasing offers only what the renderer draws: Off and FXAA.
        m.select(5);
        m.input(Input::Right);
        assert_eq!(m.settings().graphics.anti_aliasing, AntiAliasing::Off);
        m.input(Input::Right);
        assert_eq!(m.settings().graphics.anti_aliasing, AntiAliasing::Fxaa);
        assert_eq!(shown(&m).2[5], "Anti-aliasing=FXAA");
        match m.modal() {
            Modal::Settings { note, .. } => {
                assert!(note.contains("Applies now") && note.contains("no multisampled"))
            }
            other => panic!("{other:?}"),
        }
        m.input(Input::Right);
        assert_eq!(m.settings().graphics.anti_aliasing, AntiAliasing::Off);
        m.select(0);
        m.input(Input::Right);
        assert_eq!(m.settings().display.resolution, (1366, 768));
        m.select(1);
        m.input(Input::Left);
        assert_eq!(m.settings().display.mode, DisplayMode::Fullscreen);
        // Bloom intensity (re740): 10 % steps from 0 to 200, default 100;
        // a slider (arrows only); presets keep it and ignore it.
        m.select(9);
        assert!(shown(&m).2.iter().any(|r| r == "Bloom intensity=100%"));
        assert_eq!(
            m.input(Input::Confirm),
            Outcome::Refused,
            "sliders use arrows"
        );
        assert_eq!(m.input(Input::Left), Outcome::Changed);
        assert_eq!(m.settings().graphics.bloom_intensity, 90);
        for _ in 0..30 {
            m.input(Input::Right);
        }
        assert_eq!(m.settings().graphics.bloom_intensity, 200);
        assert_eq!(m.input(Input::Right), Outcome::None);
        for _ in 0..30 {
            m.input(Input::Left);
        }
        assert_eq!(m.settings().graphics.bloom_intensity, 0);
        for _ in 0..5 {
            m.input(Input::Right);
        }
        assert_eq!(m.settings().graphics.adapter().bloom_intensity, 50);
        match m.modal() {
            Modal::Settings { note, .. } => assert!(note.contains("while Bloom is on")),
            other => panic!("{other:?}"),
        }
        m.select(3);
        m.input(Input::Right);
        assert_eq!(m.settings().graphics.bloom_intensity, 50, "preset keeps it");
        m.select(8);
        m.input(Input::Confirm);
        assert!(m.settings().graphics.bloom);
        // Indoor light: a slider, 100 % by default; 0 is the original.
        m.select(10);
        assert!(shown(&m).2.iter().any(|r| r == "Indoor light=100%"));
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(m.settings().graphics.indoor_light, 125);
        for _ in 0..5 {
            assert_eq!(m.input(Input::Left), Outcome::Changed);
        }
        assert_eq!(m.input(Input::Left), Outcome::None);
        assert_eq!(m.settings().graphics.indoor_light, 0);
        assert!(shown(&m).2.iter().any(|r| r == "Indoor light=Original"));
        // Draw distance: Far by default, and cycles.
        m.select(11);
        assert!(shown(&m).2.iter().any(|r| r == "Draw distance=Far (80)"));
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(m.settings().draw_distance, DrawDistance::VeryFar);
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(m.settings().draw_distance, DrawDistance::Standard);
        match m.modal() {
            Modal::Settings { note, .. } => assert!(note.contains("fade in and out")),
            other => panic!("{other:?}"),
        }
        // Weather and sky (re725) cycle independently of the preset; the
        // weather starts at its re731 default, Classic.
        m.select(12);
        m.input(Input::Right);
        assert_eq!(m.settings().atmosphere.weather, WeatherEffects::Modern);
        m.input(Input::Right);
        assert_eq!(m.settings().atmosphere.weather, WeatherEffects::Off);
        m.select(13);
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert_eq!(m.settings().atmosphere.sky, SkyStyle::Modern);
        m.select(14);
        m.input(Input::Left);
        assert_eq!(m.settings().atmosphere.clouds, CloudQuality::Low);
        assert_eq!(Preset::of(&m.settings().graphics), Preset::Custom);
        // re786: baked shading starts on (the client's look) and toggles.
        m.select(15);
        assert!(shown(&m).2.iter().any(|r| r == "Baked shading=On"));
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert!(!m.settings().atmosphere.baked_shading);
        match m.modal() {
            Modal::Settings { note, .. } => assert!(note.contains("vertex shading")),
            other => panic!("{other:?}"),
        }
        // re887: dynamic lighting's switch and parts; the preset keeps them.
        m.select(16);
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert!(m.settings().graphics.dynamic.enabled);
        assert!(m.settings().graphics.adapter().local_lights);
        match m.modal() {
            Modal::Settings { note, .. } => assert!(note.contains("engine enhancement")),
            other => panic!("{other:?}"),
        }
        assert!(m.settings().graphics.dynamic.engine_lights_on());
        m.select(17);
        m.input(Input::Confirm);
        assert!(!m.settings().graphics.adapter().local_lights);
        assert!(!m.settings().graphics.dynamic.engine_lights_on());
        // re890: Lamp lights, under Local lights.
        m.select(18);
        assert!(shown(&m).2.iter().any(|r| r == "    Lamp lights=On"));
        m.input(Input::Confirm);
        assert!(!m.settings().graphics.dynamic.engine_lights);
        match m.modal() {
            Modal::Settings { note, .. } => assert!(note.contains("lit twins")),
            other => panic!("{other:?}"),
        }
        m.select(19);
        m.input(Input::Confirm);
        assert!(!m.settings().graphics.adapter().effect_lights);
        m.select(20);
        m.input(Input::Right);
        assert_eq!(m.settings().graphics.dynamic.shadows, Shadows::High);
        m.input(Input::Right);
        assert_eq!(m.settings().graphics.dynamic.shadows, Shadows::Off);
        m.select(21);
        m.input(Input::Confirm);
        assert!(!m.settings().graphics.dynamic.sun_moon_on());
        // The natural light, atmospherics, materials and water parts.
        for (row, part) in [(22, 0), (23, 1), (24, 2), (25, 3)] {
            m.select(row);
            m.input(Input::Confirm);
            let d = m.settings().graphics.dynamic;
            assert!(![d.natural_light, d.atmospherics, d.materials, d.water][part]);
            m.input(Input::Confirm);
        }
        let adapter = m.settings().graphics.adapter();
        assert!(adapter.natural_light && adapter.atmospherics && adapter.materials);
        assert!(adapter.water);
        // re890: the strengths, shown while Dynamic lighting is on.
        m.select(26);
        assert!(
            shown(&m).2.iter().any(|r| r == "  Light strength=2x"),
            "{:?}",
            shown(&m).2
        );
        m.input(Input::Right);
        assert_eq!(m.settings().graphics.dynamic.light_strength, 225);
        assert!(shown(&m).2.iter().any(|r| r == "  Light strength=2.25x"));
        assert_eq!(m.settings().graphics.adapter().local_scale(), 2.25);
        m.select(27);
        m.input(Input::Left);
        assert_eq!(m.settings().graphics.dynamic.light_range, 90);
        m.select(28);
        m.input(Input::Left);
        assert_eq!(m.settings().graphics.adapter().shadow_strength, 90);
        m.select(29);
        m.input(Input::Right);
        assert_eq!(m.settings().graphics.dynamic.effect_strength, 225);
        match m.modal() {
            Modal::Settings { note, .. } => assert!(note.contains("spells")),
            other => panic!("{other:?}"),
        }
        m.select(3);
        m.input(Input::Right);
        assert!(m.settings().graphics.dynamic.enabled, "a preset keeps it");
        m.select(30);
        m.input(Input::Confirm);
        assert_eq!(m.settings().display, DisplaySettings::default());
        assert!(m.settings().graphics.is_original());
        assert!(!m.settings().graphics.dynamic.enabled);
        // re890: switched off, its strength rows are hidden again.
        assert_eq!(rows(Page::Graphics, m.settings()).len(), 27);
        assert_eq!(m.current(), Row::Defaults);
        assert_eq!(m.settings().atmosphere, AtmosphereSettings::default());
        assert_eq!(m.settings().draw_distance, DrawDistance::default());
        // Interface: damage numbers cycle Environment -> Off -> On.
        m.input(Input::PrevPage);
        assert_eq!(m.page(), Page::Interface);
        m.input(Input::Confirm);
        assert_eq!(m.settings().gameplay.damage_numbers, DamageNumbers::Off);
        m.input(Input::Confirm);
        assert_eq!(m.settings().gameplay.damage_numbers, DamageNumbers::On);
        m.select(2);
        for _ in 0..20 {
            m.input(Input::Right);
        }
        assert_eq!(m.settings().gameplay.hud_scale, 150);
        match m.modal() {
            Modal::Settings { note, .. } => assert!(note.contains("Applies now")),
            other => panic!("{other:?}"),
        }
        m.select(3);
        match m.modal() {
            Modal::Settings { note, .. } => assert!(note.contains("next area load")),
            other => panic!("{other:?}"),
        }
        // re695 cutscene skip: on by default, any cutscene; both toggle.
        assert_eq!(shown(&m).2[5], "Allow cutscene skip=On");
        assert_eq!(
            shown(&m).2[6],
            "Skip only cutscenes already seen=Any cutscene"
        );
        m.select(5);
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert!(!m.settings().gameplay.cutscene_skip);
        m.select(6);
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert!(m.settings().gameplay.skip_seen_only);
        // re820: Interface style, Classic by default; Confirm or an arrow
        // switches it, the page's defaults restore Classic.
        assert_eq!(shown(&m).2[7], "Interface style=Classic");
        m.select(7);
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert_eq!(m.settings().gameplay.interface, InterfaceStyle::Modern);
        assert_eq!(m.input(Input::Left), Outcome::Changed);
        assert_eq!(m.settings().gameplay.interface, InterfaceStyle::Classic);
        m.input(Input::Right);
        // re900: the style switch key, Ctrl+Insert by default; bare Insert
        // only when chosen.
        assert_eq!(shown(&m).2[8], "Style switch key=Ctrl+Insert");
        m.select(8);
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert!(m.settings().gameplay.bare_insert);
        assert_eq!(shown(&m).2[8], "Style switch key=Insert");
        // re837: Classic field panels, Retail by default.
        assert_eq!(shown(&m).2[9], "Classic field panels=Retail");
        m.select(9);
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert_eq!(m.settings().gameplay.field_panels, FieldPanels::Developer);
        // The Classic windows: Retail by default.
        m.select(10);
        assert!(shown(&m).2.iter().any(|r| r == "Classic windows=Retail"));
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert!(m.settings().gameplay.engine_windows);
        assert!(shown(&m).2.iter().any(|r| r == "Classic windows=Engine"));
        // re868: the text font; re908: Engine (sharp) by default, Confirm
        // or an arrow steps to Classic (game) (re913: the only other one).
        // (re900: past the ten rows shown, so found once selected.)
        m.select(11);
        assert!(shown(&m).2.iter().any(|r| r == "Text font=Engine (sharp)"));
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert_eq!(m.settings().gameplay.text_font, TextFont::Game);
        assert!(shown(&m).2.iter().any(|r| r == "Text font=Classic (game)"));
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(m.settings().gameplay.text_font, TextFont::Engine);
        assert_eq!(m.input(Input::Left), Outcome::Changed);
        assert_eq!(m.settings().gameplay.text_font, TextFont::Game);
        // re912: Figure style, directly under Text font: greyed with a
        // help line and unchanged by keys while a Classic font is chosen;
        // with Engine (sharp) it steps Upright <-> Italic.
        let figure_row = |m: &Menu| match m.modal() {
            Modal::Settings { rows, note, .. } => {
                let row = rows
                    .iter()
                    .find(|r| r.label == "Figure style")
                    .cloned()
                    .unwrap();
                (row.value, row.enabled, note)
            }
            other => panic!("{other:?}"),
        };
        m.select(12);
        let (value, enabled, note) = figure_row(&m);
        assert_eq!((value.as_str(), enabled), ("Upright", false));
        assert!(
            note.contains("Only with Text font = Engine (sharp)"),
            "{note}"
        );
        assert_eq!(m.input(Input::Right), Outcome::None);
        assert_eq!(m.input(Input::Confirm), Outcome::None);
        assert_eq!(m.settings().gameplay.figure_style, FigureStyle::Upright);
        m.select(11);
        assert_eq!(m.input(Input::Left), Outcome::Changed);
        assert_eq!(m.settings().gameplay.text_font, TextFont::Engine);
        m.select(12);
        let (_, enabled, note) = figure_row(&m);
        assert!(
            enabled && note.contains("damage and heal numbers"),
            "{note}"
        );
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(m.settings().gameplay.figure_style, FigureStyle::Italic);
        assert_eq!(figure_row(&m).0, "Italic");
        assert_eq!(m.input(Input::Left), Outcome::Changed);
        assert_eq!(m.settings().gameplay.figure_style, FigureStyle::Upright);
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert_eq!(m.settings().gameplay.figure_style, FigureStyle::Italic);
        // A Classic font keeps the choice (greyed) for when Engine returns.
        m.select(11);
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(m.settings().gameplay.text_font, TextFont::Game);
        let (value, enabled, _) = figure_row(&m);
        assert_eq!((value.as_str(), enabled), ("Italic", false));
        // re843: the Classic log's lines and hold, then the defaults at 15.
        m.select(13);
        assert_eq!(m.input(Input::Left), Outcome::Changed);
        assert_eq!(m.settings().gameplay.log_lines, 7);
        assert_eq!(m.input(Input::Confirm), Outcome::Refused);
        m.select(14);
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(m.settings().gameplay.log_hold, 30);
        // The log's text size.
        m.select(15);
        assert_eq!(m.current(), Row::LogText);
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(m.settings().gameplay.log_text, 110);
        // re896: the map range, Style default first; then the rotation, and
        // the defaults at 18.
        m.select(16);
        assert!(shown(&m).2.iter().any(|r| r == "Map range=Style default"));
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(
            m.settings().gameplay.minimap_range,
            MinimapRange::Metres(32)
        );
        assert_eq!(m.input(Input::Left), Outcome::Changed);
        assert_eq!(m.input(Input::Left), Outcome::Changed);
        assert_eq!(m.settings().gameplay.minimap_range, MinimapRange::Area);
        assert!(shown(&m).2.iter().any(|r| r == "Map range=Whole area"));
        // The map rotation: North up, then turning with the camera.
        m.select(17);
        assert!(shown(&m).2.iter().any(|r| r == "Map rotation=North up"));
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(
            m.settings().gameplay.minimap_rotation,
            MinimapRotation::Camera
        );
        // The Classic hotbar: always shown by default; Confirm shows it
        // only while Ctrl or Alt is held, Right then turns it off.
        m.select(18);
        assert!(shown(&m).2.iter().any(|r| r == "Classic hotbar=Always"));
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert_eq!(m.settings().gameplay.classic_hotbar, HotbarShown::Held);
        assert!(shown(&m)
            .2
            .iter()
            .any(|r| r == "Classic hotbar=Ctrl or Alt held"));
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(m.settings().gameplay.classic_hotbar, HotbarShown::Off);
        assert!(shown(&m).2.iter().any(|r| r == "Classic hotbar=Off"));
        // Enemy levels: shown by default, Enter hides them.
        m.select(19);
        assert_eq!(m.current(), Row::HotbarRows);
        assert!(shown(&m)
            .2
            .iter()
            .any(|r| r == "Modern Ctrl/Alt hotbars=Shown"));
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert!(!m.settings().gameplay.hotbar_rows);
        m.select(20);
        assert_eq!(m.current(), Row::EnemyLevels);
        assert!(shown(&m).2.iter().any(|r| r == "Enemy levels=Shown"));
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert!(!m.settings().gameplay.enemy_levels);
        // The lines in the world: monsters' and exits' are on by default.
        m.select(21);
        assert_eq!(m.current(), Row::TargetLines);
        assert!(shown(&m).2.iter().any(|r| r == "Target lines=Monsters"));
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(m.settings().gameplay.target_lines, TargetLines::Both);
        m.select(22);
        assert_eq!(m.current(), Row::ExitLines);
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert!(!m.settings().gameplay.exit_lines);
        // The log's colours, one row per kind of line, round the list.
        m.select(26);
        assert_eq!(m.current(), Row::LogColour(Tone::Taken));
        assert!(shown(&m)
            .2
            .iter()
            .any(|r| r == "Log color: hits on you=Red"));
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(
            m.settings().gameplay.log_colours.get(Tone::Taken),
            Colour::Orange
        );
        m.select(23 + Tone::ALL.len());
        assert_eq!(m.current(), Row::Defaults);
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert!(m.settings().gameplay.enemy_levels);
        assert_eq!(m.settings().gameplay.classic_hotbar, HotbarShown::Always);
        assert_eq!(
            m.settings().gameplay.minimap_rotation,
            MinimapRotation::North
        );
        assert_eq!(m.settings().gameplay.minimap_range, MinimapRange::Default);
        assert!(!m.settings().gameplay.bare_insert);
        assert_eq!(m.settings().gameplay.text_font, TextFont::Engine);
        assert_eq!(m.settings().gameplay.figure_style, FigureStyle::Upright);
        assert!(m.settings().gameplay.cutscene_skip && !m.settings().gameplay.skip_seen_only);
        assert_eq!(m.settings().gameplay.interface, InterfaceStyle::Classic);
        assert_eq!(m.settings().gameplay.field_panels, FieldPanels::Retail);
        assert_eq!(
            (
                m.settings().gameplay.log_lines,
                m.settings().gameplay.log_hold
            ),
            (8, 15)
        );
    }

    /// re843: the Interface quick page: one tab, no page turning, the
    /// interface rows change settings live, the action rows ask the owner,
    /// All settings opens the full window's Interface page.
    #[test]
    fn quick_page_changes_interface_settings_and_asks_for_actions() {
        let mut m = Menu::quick(Settings::default(), None);
        assert_eq!(m.page(), Page::Quick);
        match m.modal() {
            Modal::Settings { tabs, status, .. } => {
                assert_eq!(tabs, ["Interface (quick)"]);
                assert!(status.contains("Esc close"));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(m.input(Input::NextPage), Outcome::None);
        assert_eq!(m.hit(Hit::SettingsTab(1), true), Outcome::None);
        assert_eq!(m.page(), Page::Quick);
        let (_, _, rows, _, below) = shown(&m);
        assert_eq!(rows[0], "Interface style=Classic");
        assert_eq!(rows[1], "Edit HUD layout=Ctrl+L");
        assert_eq!(rows[2], "Reset HUD layout=Classic style");
        assert!(below, "19 rows scroll");
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(m.settings().gameplay.interface, InterfaceStyle::Modern);
        m.select(1);
        assert_eq!(m.input(Input::Right), Outcome::None);
        assert_eq!(
            m.input(Input::Confirm),
            Outcome::Request(Request::EditLayout)
        );
        m.select(2);
        assert_eq!(
            m.input(Input::Confirm),
            Outcome::Request(Request::ResetLayout)
        );
        m.select(3);
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(m.settings().gameplay.hud_scale, 105);
        // The Classic windows beside the field panels, then the text font.
        m.select(5);
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert!(m.settings().gameplay.engine_windows);
        m.select(6);
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(m.settings().gameplay.text_font, TextFont::Game);
        m.select(10);
        assert_eq!(m.input(Input::Left), Outcome::Changed);
        assert_eq!(m.settings().gameplay.log_hold, 10);
        for _ in 0..8 {
            m.input(Input::Right);
        }
        assert_eq!(m.settings().gameplay.log_hold, 0, "Always is the last");
        // Whether Tab locks the camera, beside the other camera rows.
        m.select(16);
        assert!(shown(&m)
            .2
            .iter()
            .any(|r| r == "Tab locks camera on target=On"));
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert!(!m.settings().controls.tab_lock);
        m.select(18);
        assert_eq!(
            m.input(Input::Confirm),
            Outcome::Request(Request::ReturnTitle)
        );
        assert_eq!(
            m.hit(Hit::SettingsRow(18), true),
            Outcome::Request(Request::ReturnTitle)
        );
        m.select(17);
        assert_eq!(m.input(Input::Confirm), Outcome::Moved);
        assert_eq!(m.page(), Page::Interface);
        assert_eq!(m.input(Input::NextPage), Outcome::Moved);
        assert_eq!(m.page(), Page::Graphics);
        assert_eq!(m.input(Input::Back), Outcome::Closed);
    }

    #[test]
    fn controls_auto_target_row_toggles_both_modes_and_restores_any_direction() {
        let mut m = menu();
        m.input(Input::NextPage);
        m.input(Input::NextPage);
        assert_eq!(m.page(), Page::Controls);
        let (system_row, row) = (
            controls_row(Row::TargetSystem),
            controls_row(Row::AutoTarget),
        );
        let shown_row = |m: &Menu, row: usize| match m.modal() {
            Modal::Settings { rows, note, .. } => (
                rows.iter()
                    .find(|r| usize::from(r.id) == row)
                    .map(|r| format!("{}={}", r.label, r.value)),
                note,
                rows.iter()
                    .find(|r| usize::from(r.id) == row)
                    .is_some_and(|r| r.enabled),
            ),
            other => panic!("{other:?}"),
        };
        // The target system comes first, and modern is the default.
        m.select(system_row);
        let (text, note, enabled) = shown_row(&m, system_row);
        assert_eq!(text.as_deref(), Some("Target system=Modern (weighed)"));
        assert!(note.contains("Tab") && note.contains("behind the camera"));
        assert!(enabled);
        // Auto-target is greyed under Modern, which does not read it.
        m.select(row);
        assert!(!shown_row(&m, row).2, "Auto-target is greyed under Modern");
        m.select(system_row);
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert_eq!(m.settings().controls.target_system, TargetSystem::Classic);
        assert_eq!(
            shown_row(&m, system_row).0.as_deref(),
            Some("Target system=Classic (front first)")
        );
        // Classic hands Tab back to the re719 order below it.
        m.select(row);
        assert!(
            shown_row(&m, row).2,
            "Auto-target is adjustable under Classic"
        );
        let (text, note, _) = shown_row(&m, row);
        assert_eq!(text.as_deref(), Some("Auto-target=Any direction"));
        assert!(note.contains("Classic only"));
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert_eq!(m.settings().controls.auto_target, AutoTarget::InView);
        assert_eq!(
            shown_row(&m, row).0.as_deref(),
            Some("Auto-target=In view only")
        );
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(m.settings().controls.auto_target, AutoTarget::AnyDirection);
        m.input(Input::Left);
        assert_eq!(m.settings().controls.auto_target, AutoTarget::InView);
        // re728: three camera rows and the gamepad rows sit between
        // Auto-target and the defaults.
        m.select(controls_row(Row::Defaults));
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert_eq!(m.settings().controls.auto_target, AutoTarget::AnyDirection);
        // Restoring the page's defaults is the new default: Modern, with the
        // Classic choice kept for when it is switched back.
        assert_eq!(m.settings().controls.target_system, TargetSystem::Modern);
        assert_eq!(m.settings().controls.auto_target, AutoTarget::AnyDirection);
        m.select(system_row);
        assert_eq!(
            shown_row(&m, system_row).0.as_deref(),
            Some("Target system=Modern (weighed)")
        );
    }

    #[test]
    fn rebinding_captures_a_key_refuses_conflicts_and_swaps_on_repeat() {
        let mut m = menu();
        m.input(Input::NextPage);
        m.input(Input::NextPage);
        assert_eq!(m.page(), Page::Controls);
        // Move forward: Enter starts capture, the panel says so.
        assert_eq!(m.input(Input::Confirm), Outcome::Moved);
        assert_eq!(m.capturing(), Some(Action::MoveForward));
        assert_eq!(shown(&m).2[0], "Move forward=Press a key...");
        // Reserved and modifier keys are refused; capture continues.
        assert_eq!(m.input(input_for(KeyCode::KeyK)), Outcome::Refused);
        assert!(m.status().unwrap().contains("fixed engine function"));
        assert_eq!(m.input(input_for(KeyCode::Enter)), Outcome::Refused);
        assert_eq!(m.input(input_for(KeyCode::ControlLeft)), Outcome::Refused);
        assert_eq!(m.capturing(), Some(Action::MoveForward));
        // A bound key is a conflict; pressing it again swaps.
        assert_eq!(m.input(input_for(KeyCode::ArrowUp)), Outcome::Refused);
        assert!(m.status().unwrap().contains("already Camera up"));
        assert_eq!(m.settings(), &Settings::default());
        assert_eq!(m.input(input_for(KeyCode::ArrowUp)), Outcome::Changed);
        let b = &m.settings().controls.bindings;
        assert_eq!(b.key(Action::MoveForward), KeyCode::ArrowUp);
        assert_eq!(b.key(Action::CameraUp), KeyCode::KeyW);
        assert_eq!(m.capturing(), None);
        // A free key binds at once; Esc cancels a capture unchanged.
        m.input(Input::Down);
        m.input(Input::Confirm);
        assert_eq!(m.input(input_for(KeyCode::Digit9)), Outcome::Changed);
        assert_eq!(
            m.settings().controls.bindings.key(Action::MoveBack),
            KeyCode::Digit9
        );
        m.input(Input::Confirm);
        assert_eq!(
            m.input(Input::Back),
            Outcome::Moved,
            "Esc ends capture only"
        );
        assert_eq!(m.capturing(), None);
        assert_eq!(
            m.settings().controls.bindings.key(Action::MoveBack),
            KeyCode::Digit9
        );
        // Restore defaults on the page.
        m.select(controls_row(Row::Defaults));
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert!(m.settings().controls.bindings.is_default());
    }

    /// The Gameplay page's row number for `row`.
    fn gameplay_row(row: Row) -> usize {
        rows(Page::Gameplay, &Settings::default())
            .iter()
            .position(|r| *r == row)
            .unwrap_or_else(|| panic!("{row:?} is not on the Gameplay page"))
    }
    /// The Controls page's row number for `row`. The page gains rows, so the
    /// tests that move the cursor find them by name instead of by count.
    fn controls_row(row: Row) -> usize {
        rows(Page::Controls, &Settings::default())
            .iter()
            .position(|r| *r == row)
            .unwrap_or_else(|| panic!("{row:?} is not on the Controls page"))
    }

    #[test]
    fn gamepad_rows_step_the_deadzone_and_toggle_stick_invert() {
        // re743: the gamepad rows sit just above the page's defaults.
        let mut m = menu();
        m.input(Input::NextPage);
        m.input(Input::NextPage);
        assert_eq!(m.page(), Page::Controls);
        m.select(controls_row(Row::StickDeadzone));
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(m.settings().controls.stick_deadzone, 25);
        for _ in 0..20 {
            m.input(Input::Left);
        }
        assert_eq!(m.settings().controls.stick_deadzone, DEADZONE_RANGE.0);
        assert_eq!(m.input(Input::Confirm), Outcome::Refused, "Left/Right only");
        m.select(controls_row(Row::StickInvertY));
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert!(m.settings().controls.stick_invert_y);
        assert!(!m.settings().controls.invert_y, "keyboard/mouse unchanged");
        m.select(controls_row(Row::PadLock));
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(m.settings().controls.pad_lock, PadLock::L3);
        m.select(controls_row(Row::Defaults));
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert_eq!(m.settings().controls, ControlSettings::default());
    }

    #[test]
    fn gameplay_rates_step_clamp_preset_and_restore_defaults() {
        let mut m = menu();
        for _ in 0..3 {
            m.input(Input::NextPage);
        }
        assert_eq!(m.page(), Page::Gameplay);
        assert_eq!(
            shown(&m).2,
            [
                "Experience rate=1x",
                "Item drop rate=1x",
                "Gil rate=1x",
                "Enemy difficulty=Normal",
                "Enemy damage=1x",
                "Enemy health=1x",
                "Notorious monster health=1x",
                "Job ability wait=100%",
                "Movement speed=1x",
                // Ten rows shown; the rest and Restore scroll in below.
                "Enemy respawn time=100%",
            ]
        );
        // The shown value of the row labelled `label`.
        let value = |m: &Menu, label: &str| {
            shown(m)
                .2
                .iter()
                .find_map(|r| r.strip_prefix(&format!("{label}=")).map(str::to_owned))
                .unwrap_or_else(|| panic!("{label} not shown"))
        };
        // Experience: the steps up to 10x, and no further.
        let mut seen = Vec::new();
        while m.input(Input::Right) == Outcome::Changed {
            seen.push(m.settings().rules.experience);
        }
        assert_eq!(seen, [125, 150, 200, 250, 300, 400, 500, 750, 1000]);
        assert_eq!(shown(&m).2[0], "Experience rate=10x");
        for _ in 0..20 {
            m.input(Input::Left);
        }
        assert_eq!(m.settings().rules.experience, 50);
        assert_eq!(shown(&m).2[0], "Experience rate=0.5x");
        assert_eq!(m.input(Input::Confirm), Outcome::Refused);
        // Drops and gil step on the same table.
        m.select(gameplay_row(Row::Drops));
        m.input(Input::Right);
        assert_eq!(m.settings().rules.drops, 125);
        assert_eq!(shown(&m).2[1], "Item drop rate=1.25x");
        m.select(gameplay_row(Row::Gil));
        m.input(Input::Left);
        assert_eq!(m.settings().rules.gil, 75);
        // Difficulty presets set the enemy damage; a custom value is Custom.
        m.select(gameplay_row(Row::Difficulty));
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert_eq!(m.settings().rules.enemy_damage, 150);
        assert_eq!(shown(&m).2[3], "Enemy difficulty=Hard");
        m.input(Input::Right);
        assert_eq!(m.settings().rules.enemy_damage, 200);
        assert_eq!(shown(&m).2[3], "Enemy difficulty=Very Hard");
        m.input(Input::Right);
        assert_eq!(m.settings().rules.enemy_damage, 50);
        m.select(gameplay_row(Row::EnemyDamage));
        m.input(Input::Right);
        assert_eq!(m.settings().rules.enemy_damage, 75);
        assert_eq!(shown(&m).2[3], "Enemy difficulty=Custom");
        assert_eq!(shown(&m).2[4], "Enemy damage=0.75x");
        for _ in 0..20 {
            m.input(Input::Right);
        }
        assert_eq!(m.settings().rules.enemy_damage, 300);
        // re809: the HP rates step 0.25x..5x on 25% steps, independent of
        // the Difficulty (which sets the enemy damage only).
        m.select(gameplay_row(Row::EnemyHp));
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(m.settings().rules.enemy_hp, 125);
        assert_eq!(value(&m, "Enemy health"), "1.25x");
        assert_eq!(m.input(Input::Confirm), Outcome::Refused);
        for _ in 0..30 {
            m.input(Input::Right);
        }
        assert_eq!(m.settings().rules.enemy_hp, 500);
        assert_eq!(value(&m, "Enemy health"), "5x");
        assert_eq!(m.input(Input::Right), Outcome::None);
        for _ in 0..30 {
            m.input(Input::Left);
        }
        assert_eq!(m.settings().rules.enemy_hp, 25);
        assert_eq!(value(&m, "Enemy health"), "0.25x");
        m.select(gameplay_row(Row::NmHp));
        m.input(Input::Right);
        m.input(Input::Right);
        assert_eq!(m.settings().rules.nm_hp, 150);
        assert_eq!(value(&m, "Notorious monster health"), "1.5x");
        assert_eq!(m.settings().rules.enemy_damage, 300, "damage untouched");
        let help = |m: &Menu| match m.modal() {
            Modal::Settings { note, .. } => note,
            other => panic!("{other:?}"),
        };
        assert!(help(&m).starts_with("Applies to monsters that appear after you change it."));
        m.select(gameplay_row(Row::Difficulty));
        m.input(Input::Right);
        assert_eq!(m.settings().rules.enemy_damage, 50);
        assert_eq!(
            (m.settings().rules.enemy_hp, m.settings().rules.nm_hp),
            (25, 150),
            "a Difficulty preset leaves health alone"
        );
        let rules = m.settings().rules.session_rules();
        assert_eq!(
            (
                rules.enemy_damage_percent(),
                rules.enemy_hp_percent(),
                rules.nm_hp_percent()
            ),
            (50, 25, 150)
        );
        // Movement 0.5x..2x, respawn 25%..100%.
        m.select(gameplay_row(Row::Movement));
        for _ in 0..20 {
            m.input(Input::Right);
        }
        assert_eq!(m.settings().rules.movement, 200);
        assert_eq!(value(&m, "Movement speed"), "2x");
        for _ in 0..20 {
            m.input(Input::Left);
        }
        assert_eq!(m.settings().rules.movement, 50);
        m.select(gameplay_row(Row::Respawn));
        assert_eq!(m.input(Input::Right), Outcome::None);
        for _ in 0..5 {
            m.input(Input::Left);
        }
        assert_eq!(m.settings().rules.respawn, 25);
        // re760: skill-ups step on the rate table, 0.5x..10x.
        m.select(gameplay_row(Row::SkillUps));
        m.input(Input::Right);
        assert_eq!(m.settings().rules.skill_ups, 125);
        assert_eq!(value(&m, "Skill-up rate"), "1.25x");
        for _ in 0..20 {
            m.input(Input::Right);
        }
        assert_eq!(m.settings().rules.skill_ups, 1000);
        assert_eq!(value(&m, "Skill-up rate"), "10x");
        assert_eq!(m.input(Input::Confirm), Outcome::Refused);
        for _ in 0..20 {
            m.input(Input::Left);
        }
        assert_eq!(m.settings().rules.skill_ups, 50);
        // The host receives the clamped rule set.
        let rules = m.settings().rules.session_rules();
        assert_eq!(
            (
                rules.experience_percent(),
                rules.movement_percent(),
                rules.respawn_percent(),
                rules.skill_up_percent()
            ),
            (50, 50, 25, 50)
        );
        // The magic burst window: 3 to 30 seconds, the original's 10 first.
        m.select(gameplay_row(Row::BurstWindow));
        assert_eq!(value(&m, "Magic burst window"), "10 seconds");
        for (key, seconds) in [(Input::Left, 3), (Input::Right, 30)] {
            for _ in 0..40 {
                m.input(key);
            }
            assert_eq!(m.settings().rules.session_rules().burst_seconds(), seconds);
        }
        // Notorious monster spawns: Standard first, three choices round.
        m.select(gameplay_row(Row::NmSpawns));
        for (shown, spawns) in [
            ("Standard", world_core::area_combat::NmSpawns::Standard),
            ("Fast", world_core::area_combat::NmSpawns::Fast),
            ("Retail", world_core::area_combat::NmSpawns::Retail),
        ] {
            assert_eq!(value(&m, "Notorious monster spawns"), shown);
            assert_eq!(m.settings().rules.session_rules().nm_spawns(), spawns);
            m.input(Input::Right);
        }
        assert_eq!(value(&m, "Notorious monster spawns"), "Standard");
        m.select(gameplay_row(Row::MarkPlaceholders));
        assert_eq!(value(&m, "Wide Scan marks placeholders"), "On");
        m.input(Input::Right);
        assert_eq!(value(&m, "Wide Scan marks placeholders"), "Off");
        // re774: Monster aggression toggles (on by default).
        m.select(gameplay_row(Row::Aggression));
        assert_eq!(value(&m, "Monster aggression"), "On");
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert!(!m.settings().rules.aggression);
        assert!(!m.settings().rules.session_rules().aggression());
        assert_eq!(value(&m, "Monster aggression"), "Off");
        // re775: the two town services switch off and on.
        m.select(gameplay_row(Row::RetailShops));
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        m.select(gameplay_row(Row::AuctionHouse));
        assert_eq!(m.input(Input::Right), Outcome::Changed);
        assert_eq!(
            m.settings().rules.session_rules().services(),
            (false, false)
        );
        // re877: the craft skill limit: None by default, Retail on a step.
        m.select(gameplay_row(Row::CraftLimit));
        assert_eq!(value(&m, "Craft skill limit"), "None (all to 110)");
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert_eq!(
            m.settings().rules.session_rules().craft_limit(),
            world_core::crafting::CraftLimit::Retail
        );
        assert_eq!(value(&m, "Craft skill limit"), "Retail (40 past 70)");
        // Restore puts back today's rates (aggression on, services on, both
        // HP rates 1x, no craft limit, re916: no fishing limit) and leaves
        // the other pages alone. Job quests are on again.
        m.select(gameplay_row(Row::Defaults));
        assert_eq!(m.input(Input::Confirm), Outcome::Changed);
        assert_eq!(m.settings().rules, RulesSettings::default());
        assert_eq!(
            m.settings().rules.session_rules(),
            world_core::session_rules::Rules::DEFAULT
                .with_aggression(true)
                .with_job_quests(true)
                .with_burst_window(10)
                .with_nm_spawns(world_core::area_combat::NmSpawns::Standard)
        );
        assert_eq!(*m.settings(), Settings::default());
    }

    /// re841: every label, value, note and help line of the Settings
    /// window fits its box when measured with the client's own text-font
    /// advances (the metrics fixture, no owned data), in the lobby and in
    /// the game, at 1280x720 and at 2560x1440 with the retail field's 2x.
    #[test]
    fn every_settings_string_fits_its_box_with_the_clients_font_metrics() {
        let font = ui::font::metrics_fixture().encode().unwrap();
        let mut hud = ui::game::GameHud::new(font).unwrap();
        let mut clipped = std::collections::BTreeSet::new();
        // re877: and the non-default craft skill limit's value.
        let mut retail = Settings::default();
        retail.rules.craft_limit = world_core::crafting::CraftLimit::Retail;
        for (place, settings) in [
            (Where::Lobby, Settings::default()),
            (Where::Game, Settings::default()),
            (Where::Game, retail),
        ] {
            let mut m = Menu::new(settings, place, None);
            for _ in Page::ALL {
                for _ in 0..rows(m.page(), m.settings()).len() {
                    for (screen, retail) in [((1280, 720), None), ((2560, 1440), Some(200))] {
                        hud.set_retail_field(retail.map(|ui_percent| ui::field::RetailField {
                            log_rows: 0,
                            ui_percent,
                        }));
                        hud.update(ui::game::panel_model(m.modal()), screen, 1.);
                        clipped.extend(hud.clipped_texts().iter().cloned());
                    }
                    m.input(Input::Down);
                }
                m.input(Input::NextPage);
            }
        }
        assert!(clipped.is_empty(), "clipped: {clipped:#?}");
    }

    #[test]
    fn load_notice_is_shown_until_the_player_acts() {
        let m = Menu::new(
            Settings::default(),
            Where::Game,
            Some("settings.toml is version 9; using default settings.".into()),
        );
        match m.modal() {
            Modal::Settings { status, tabs, .. } => {
                assert!(status.contains("using default settings"));
                assert_eq!(
                    tabs,
                    ["Graphics", "Audio", "Controls", "Gameplay", "Interface"]
                );
            }
            other => panic!("{other:?}"),
        }
    }
}
