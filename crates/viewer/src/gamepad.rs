//! re743: gamepad (controller) input.
//!
//! The pad drives the same paths as the keyboard. Buttons become the engine
//! keys they stand for (so every menu, the title, lobby, creation, inventory
//! and dialogue take them unchanged), the left stick becomes an analog
//! movement intent and the right stick the follow camera's axes.
//!
//! The mapping, deadzone, intent box and repeat timing are pure functions
//! and are unit tested here; [`Pads`] is the thin `gilrs` backend.
use glam::Vec2;
use std::time::{Duration, Instant};
use viewer::settings::PadLock;
use winit::keyboard::KeyCode;

/// A pad button, by position on an Xbox-style pad.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    /// A (Cross).
    South,
    /// B (Circle).
    East,
    /// X (Square).
    West,
    /// Y (Triangle).
    North,
    LeftBumper,
    RightBumper,
    LeftTrigger,
    RightTrigger,
    /// Back / View / Select.
    Select,
    /// Start / Menu.
    Start,
    LeftStick,
    RightStick,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
}
impl Button {
    #[cfg(test)]
    pub const ALL: [Button; 16] = [
        Button::South,
        Button::East,
        Button::West,
        Button::North,
        Button::LeftBumper,
        Button::RightBumper,
        Button::LeftTrigger,
        Button::RightTrigger,
        Button::Select,
        Button::Start,
        Button::LeftStick,
        Button::RightStick,
        Button::DPadUp,
        Button::DPadDown,
        Button::DPadLeft,
        Button::DPadRight,
    ];
    fn dpad(self) -> bool {
        matches!(
            self,
            Button::DPadUp | Button::DPadDown | Button::DPadLeft | Button::DPadRight
        )
    }
}

/// Where a press lands: the buttons mean different keys in the field and in
/// a window, as the original's confirm/cancel pair does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Context {
    /// Playing in the world with no window, menu or text entry open.
    Field,
    /// Choosing a sub-target in the world (Tab/arrows/Enter/Esc are its).
    Choosing,
    /// The title, lobby, creation, a menu, inventory, dialogue, a cutscene.
    Menu,
}

/// An engine key a button press stands for; `shift` holds Shift for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    pub key: KeyCode,
    pub shift: bool,
}
const fn key(key: KeyCode) -> Option<Press> {
    Some(Press { key, shift: false })
}

/// The default layout (see the gamepad controls in docs/PLAYING.md). `None`: the
/// button does nothing there.
pub fn press_for(button: Button, context: Context) -> Option<Press> {
    use Button as B;
    match (button, context) {
        // Confirm: talk / interact, else the command menu; select in menus.
        (B::South, _) => key(KeyCode::Enter),
        // Cancel: in the field it releases the target (as the original's
        // Esc); everywhere else it backs out.
        (B::East, Context::Field) => key(KeyCode::Backspace),
        (B::East, _) => key(KeyCode::Escape),
        (B::West, Context::Field) => key(KeyCode::Space),
        (B::West, Context::Menu) => key(KeyCode::Backspace),
        (B::West, Context::Choosing) => None,
        // The original's main menu key (Numpad -).
        (B::North, Context::Field) => key(KeyCode::NumpadSubtract),
        (B::North, _) => key(KeyCode::Escape),
        (B::Start, _) => key(KeyCode::Escape),
        (B::Select, Context::Field) => key(KeyCode::KeyI),
        (B::Select, _) => None,
        (B::LeftBumper, Context::Menu) => key(KeyCode::PageUp),
        (B::RightBumper, Context::Menu) => key(KeyCode::PageDown),
        (B::LeftBumper, _) => Some(Press {
            key: KeyCode::Tab,
            shift: true,
        }),
        (B::RightBumper, _) => key(KeyCode::Tab),
        (B::LeftTrigger, Context::Field) => key(KeyCode::KeyC),
        (B::RightTrigger, Context::Field) => key(KeyCode::F1),
        (B::LeftTrigger | B::RightTrigger, _) => None,
        (B::LeftStick, Context::Field) => key(KeyCode::KeyQ),
        (B::RightStick, Context::Field) => key(KeyCode::Home),
        (B::LeftStick | B::RightStick, _) => None,
        (B::DPadUp, _) => key(KeyCode::ArrowUp),
        (B::DPadDown, _) => key(KeyCode::ArrowDown),
        (B::DPadLeft, _) => key(KeyCode::ArrowLeft),
        (B::DPadRight, _) => key(KeyCode::ArrowRight),
    }
}

/// [`press_for`] with the player's lock-on button (Settings > Controls): in
/// the field it presses the lock-on key. R3 keeps recentring the camera while
/// nothing is targeted.
pub fn press_with_lock(
    button: Button,
    context: Context,
    lock: PadLock,
    targeted: bool,
) -> Option<Press> {
    let chosen = match lock {
        PadLock::R3 => targeted.then_some(Button::RightStick),
        PadLock::L3 => Some(Button::LeftStick),
        PadLock::Lt => Some(Button::LeftTrigger),
        PadLock::Lb => Some(Button::LeftBumper),
        PadLock::Back => Some(Button::Select),
        PadLock::Off => None,
    };
    if context == Context::Field && chosen == Some(button) {
        return key(KeyCode::NumpadMultiply);
    }
    press_for(button, context)
}

/// re843: the HUD layout editor's buttons, as the keys they stand for: the
/// D-pad (and the left stick) moves the window, LB/RB choose the window,
/// LT/RT shrink and grow it (Modern), X resets it, Select resets them all
/// (twice), A saves and B (or Start) undoes and leaves.
pub fn layout_edit_key(button: Button) -> Option<KeyCode> {
    use Button as B;
    Some(match button {
        B::South => KeyCode::Enter,
        B::East | B::Start => KeyCode::Escape,
        B::West => KeyCode::Backspace,
        B::Select => KeyCode::Home,
        B::LeftBumper => KeyCode::PageUp,
        B::RightBumper => KeyCode::PageDown,
        B::LeftTrigger => KeyCode::Minus,
        B::RightTrigger => KeyCode::Equal,
        B::DPadUp => KeyCode::ArrowUp,
        B::DPadDown => KeyCode::ArrowDown,
        B::DPadLeft => KeyCode::ArrowLeft,
        B::DPadRight => KeyCode::ArrowRight,
        B::North | B::LeftStick | B::RightStick => return None,
    })
}

/// re820: the Modern hotbar on a pad. While Right Trigger is held, the
/// D-pad (Left, Up, Right, Down) and the face buttons (West, North, East,
/// South) stand for hotbar keys 1..8 and the bumpers for 9 and 0: in the
/// field they run a slot, in an action list or the item window they place
/// the highlighted entry. Right Trigger alone does nothing in Modern.
pub fn hotbar_key(button: Button) -> Option<KeyCode> {
    use Button as B;
    Some(match button {
        B::DPadLeft => KeyCode::Digit1,
        B::DPadUp => KeyCode::Digit2,
        B::DPadRight => KeyCode::Digit3,
        B::DPadDown => KeyCode::Digit4,
        B::West => KeyCode::Digit5,
        B::North => KeyCode::Digit6,
        B::East => KeyCode::Digit7,
        B::South => KeyCode::Digit8,
        B::LeftBumper => KeyCode::Digit9,
        B::RightBumper => KeyCode::Digit0,
        _ => return None,
    })
}

/// re826: with Right Trigger held, Left Trigger shows the next hotbar set
/// (true) and Select the previous one.
pub fn hotbar_set_step(button: Button) -> Option<bool> {
    match button {
        Button::LeftTrigger => Some(true),
        Button::Select => Some(false),
        _ => None,
    }
}

/// Scaled radial deadzone. `raw` is the stick (each axis −1..1, y up);
/// `zone` the deadzone fraction. Inside the zone the stick reads zero;
/// past it the deflection rescales from 0 at the zone's edge to 1 at full
/// throw, so no reading is lost and none ever exceeds length 1 (a square
/// gate's corners are clamped to the circle).
pub fn deadzone(raw: Vec2, zone: f32) -> Vec2 {
    if !raw.is_finite() {
        return Vec2::ZERO;
    }
    let raw = raw.clamp(Vec2::splat(-1.), Vec2::splat(1.));
    let zone = zone.clamp(0., 0.95);
    let length = raw.length();
    if length <= zone {
        return Vec2::ZERO;
    }
    let scaled = (length.min(1.) - zone) / (1. - zone);
    raw / length * scaled
}

/// The deadzone fraction for a settings percent.
pub fn zone(percent: u16) -> f32 {
    f32::from(percent) / 100.
}

/// The movement intent for the left stick: deadzoned, then the walk toggle
/// shortens it into the walk band like the keyboard. The host reads its
/// length with the original's three steps (`stick_factor`): a short push
/// stops, a part push walks, a full push runs. Every component stays
/// inside the host's intent box (|x|, |y| <= 1).
pub fn move_intent(raw: Vec2, zone: f32, walking: bool) -> Vec2 {
    let v = deadzone(raw, zone);
    let v = if walking && v != Vec2::ZERO {
        v.normalize() * world_core::collision::WALK_INPUT
    } else {
        v
    };
    crate::play::slide::within_intent_box(v)
}

/// The follow camera's axes from the right stick: x orbits like the Left/
/// Right arrows (left is +yaw), y raises the eye like Up. `speed` and
/// `invert_x` follow the keyboard camera settings; `invert_y` is the pad's.
pub fn camera_axes(raw: Vec2, zone: f32, speed: f32, invert_x: bool, invert_y: bool) -> Vec2 {
    let v = deadzone(raw, zone);
    let x = if invert_x { v.x } else { -v.x };
    let y = if invert_y { -v.y } else { v.y };
    Vec2::new(x, y) * speed
}

/// A deflected left stick read as a D-pad direction (menus): the dominant
/// axis past `NAV_PUSH`, with the deadzone first.
pub const NAV_PUSH: f32 = 0.5;
pub fn nav_direction(raw: Vec2, zone: f32) -> Option<Button> {
    let v = deadzone(raw, zone);
    if v.length() < NAV_PUSH {
        return None;
    }
    Some(if v.x.abs() > v.y.abs() {
        if v.x > 0. {
            Button::DPadRight
        } else {
            Button::DPadLeft
        }
    } else if v.y > 0. {
        Button::DPadUp
    } else {
        Button::DPadDown
    })
}

/// D-pad hold repeat, as keyboard auto-repeat: the first repeat after
/// `REPEAT_DELAY`, then every `REPEAT_EVERY`.
pub const REPEAT_DELAY: Duration = Duration::from_millis(400);
pub const REPEAT_EVERY: Duration = Duration::from_millis(100);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Repeat {
    pub button: Button,
    next: Instant,
}
impl Repeat {
    pub fn start(button: Button, now: Instant) -> Self {
        Self {
            button,
            next: now + REPEAT_DELAY,
        }
    }
    /// Whether a repeat is due at `now` (at most one per call).
    pub fn due(&mut self, now: Instant) -> bool {
        if now < self.next {
            return false;
        }
        self.next += REPEAT_EVERY;
        if self.next <= now {
            // Polled late: one repeat now, the next a full step later.
            self.next = now + REPEAT_EVERY;
        }
        true
    }
}

/// One step of name entry by D-pad on the creation Name step: Up/Down turn
/// the last letter through the alphabet, Right adds a letter, Left removes
/// one. The first letter is a capital, the rest lower case (the session
/// only accepts letters).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    Backspace,
    Text(char),
}
pub fn name_edit(draft: &str, button: Button) -> Option<Vec<Edit>> {
    let letter = |index: usize, offset: u8| {
        let base = if index == 0 { b'A' } else { b'a' };
        char::from(base + offset % 26)
    };
    let len = draft.chars().count();
    let last = draft
        .chars()
        .last()
        .filter(char::is_ascii_alphabetic)
        .map(|c| c.to_ascii_lowercase() as u8 - b'a');
    match button {
        Button::DPadUp | Button::DPadDown => {
            let up = button == Button::DPadUp;
            Some(match last {
                None => vec![Edit::Text(letter(0, if up { 0 } else { 25 }))],
                Some(at) => {
                    let next = if up { at + 1 } else { at + 25 };
                    vec![Edit::Backspace, Edit::Text(letter(len - 1, next))]
                }
            })
        }
        Button::DPadRight if len < 24 => Some(vec![Edit::Text(letter(len, 0))]),
        Button::DPadRight => Some(Vec::new()),
        Button::DPadLeft => Some(vec![Edit::Backspace]),
        _ => None,
    }
}

/// A pad event for the viewer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Press { button: Button, repeat: bool },
    Release(Button),
}

fn button_of(button: gilrs::Button) -> Option<Button> {
    use gilrs::Button as G;
    Some(match button {
        G::South => Button::South,
        G::East => Button::East,
        G::West => Button::West,
        G::North => Button::North,
        G::LeftTrigger => Button::LeftBumper,
        G::RightTrigger => Button::RightBumper,
        G::LeftTrigger2 => Button::LeftTrigger,
        G::RightTrigger2 => Button::RightTrigger,
        G::Select => Button::Select,
        G::Start => Button::Start,
        G::LeftThumb => Button::LeftStick,
        G::RightThumb => Button::RightStick,
        G::DPadUp => Button::DPadUp,
        G::DPadDown => Button::DPadDown,
        G::DPadLeft => Button::DPadLeft,
        G::DPadRight => Button::DPadRight,
        _ => return None,
    })
}

/// The `gilrs` backend: the pad last used, its held buttons and repeats.
pub struct Pads {
    gilrs: gilrs::Gilrs,
    active: Option<gilrs::GamepadId>,
    held: Vec<Button>,
    repeat: Option<Repeat>,
    /// The left stick standing in for the D-pad in menus.
    nav: Option<Button>,
}
impl Pads {
    /// `None` when the platform has no gamepad support (logged once).
    pub fn open() -> Option<Self> {
        match gilrs::Gilrs::new() {
            Ok(gilrs) => {
                for (_, pad) in gilrs.gamepads() {
                    log::info!("gamepad connected: {}", pad.name());
                }
                Some(Self {
                    gilrs,
                    active: None,
                    held: Vec::new(),
                    repeat: None,
                    nav: None,
                })
            }
            Err(error) => {
                log::warn!("gamepad support unavailable: {error}");
                None
            }
        }
    }
    /// Whether `button` is held now.
    pub fn held(&self, button: Button) -> bool {
        self.held.contains(&button)
    }
    pub fn connected(&self) -> bool {
        self.gilrs.gamepads().next().is_some()
    }
    fn pad(&self) -> Option<gilrs::Gamepad<'_>> {
        self.active
            .and_then(|id| self.gilrs.connected_gamepad(id))
            .or_else(|| self.gilrs.gamepads().next().map(|(_, pad)| pad))
    }
    fn stick(&self, x: gilrs::Axis, y: gilrs::Axis) -> Vec2 {
        self.pad()
            .map_or(Vec2::ZERO, |pad| Vec2::new(pad.value(x), pad.value(y)))
    }
    /// The raw left stick (y up).
    pub fn left(&self) -> Vec2 {
        self.stick(gilrs::Axis::LeftStickX, gilrs::Axis::LeftStickY)
    }
    /// The raw right stick (y up).
    pub fn right(&self) -> Vec2 {
        self.stick(gilrs::Axis::RightStickX, gilrs::Axis::RightStickY)
    }
    /// Releases for every held button (focus loss, a disconnect).
    pub fn release_all(&mut self) -> Vec<Event> {
        self.repeat = None;
        self.nav = None;
        self.held.drain(..).map(Event::Release).collect()
    }
    fn press(&mut self, button: Button, now: Instant, out: &mut Vec<Event>) {
        if self.held.contains(&button) {
            return;
        }
        log::debug!("gamepad {button:?} pressed");
        self.held.push(button);
        if button.dpad() {
            self.repeat = Some(Repeat::start(button, now));
        }
        out.push(Event::Press {
            button,
            repeat: false,
        });
    }
    fn release(&mut self, button: Button, out: &mut Vec<Event>) {
        if let Some(i) = self.held.iter().position(|b| *b == button) {
            self.held.remove(i);
            if self.repeat.is_some_and(|r| r.button == button) {
                self.repeat = None;
            }
            out.push(Event::Release(button));
        }
    }
    /// Drain the pad's events. With `nav_zone`, the left stick also acts
    /// as the D-pad (menus) through that deadzone.
    pub fn poll(&mut self, now: Instant, nav_zone: Option<f32>) -> Vec<Event> {
        let mut out = Vec::new();
        while let Some(gilrs::Event { id, event, .. }) = self.gilrs.next_event() {
            match event {
                gilrs::EventType::ButtonPressed(b, _) => {
                    self.active = Some(id);
                    if let Some(b) = button_of(b) {
                        self.press(b, now, &mut out);
                    }
                }
                gilrs::EventType::ButtonReleased(b, _) => {
                    if let Some(b) = button_of(b) {
                        self.release(b, &mut out);
                    }
                }
                gilrs::EventType::AxisChanged(..) => self.active = Some(id),
                gilrs::EventType::Connected => {
                    if let Some(pad) = self.gilrs.connected_gamepad(id) {
                        log::info!("gamepad connected: {}", pad.name());
                    }
                }
                gilrs::EventType::Disconnected => {
                    log::info!("gamepad disconnected");
                    if self.active == Some(id) {
                        self.active = None;
                        out.extend(self.release_all());
                    }
                }
                _ => {}
            }
        }
        let wanted = nav_zone.and_then(|zone| nav_direction(self.left(), zone));
        if wanted != self.nav {
            if let Some(old) = self.nav.take() {
                self.release(old, &mut out);
            }
            if let Some(new) = wanted {
                if !self.held.contains(&new) {
                    self.nav = Some(new);
                    self.press(new, now, &mut out);
                }
            }
        }
        if let Some(repeat) = &mut self.repeat {
            if repeat.due(now) {
                out.push(Event::Press {
                    button: repeat.button,
                    repeat: true,
                });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::collision::{stick_factor, WALK_FACTOR};

    #[test]
    fn layout_maps_every_button_by_context() {
        let p = |b, c| press_for(b, c).map(|p| (p.key, p.shift));
        // Confirm and cancel.
        for c in [Context::Field, Context::Choosing, Context::Menu] {
            assert_eq!(p(Button::South, c), Some((KeyCode::Enter, false)));
            assert_eq!(p(Button::Start, c), Some((KeyCode::Escape, false)));
        }
        assert_eq!(
            p(Button::East, Context::Field),
            Some((KeyCode::Backspace, false))
        );
        assert_eq!(
            p(Button::East, Context::Menu),
            Some((KeyCode::Escape, false))
        );
        assert_eq!(
            p(Button::East, Context::Choosing),
            Some((KeyCode::Escape, false))
        );
        // The original's main menu key, target cycling, autorun, recentre.
        assert_eq!(
            p(Button::North, Context::Field),
            Some((KeyCode::NumpadSubtract, false))
        );
        assert_eq!(
            p(Button::RightBumper, Context::Field),
            Some((KeyCode::Tab, false))
        );
        assert_eq!(
            p(Button::LeftBumper, Context::Field),
            Some((KeyCode::Tab, true))
        );
        assert_eq!(
            p(Button::LeftBumper, Context::Choosing),
            Some((KeyCode::Tab, true))
        );
        assert_eq!(
            p(Button::LeftStick, Context::Field),
            Some((KeyCode::KeyQ, false))
        );
        assert_eq!(
            p(Button::RightStick, Context::Field),
            Some((KeyCode::Home, false))
        );
        assert_eq!(
            p(Button::West, Context::Field),
            Some((KeyCode::Space, false))
        );
        assert_eq!(
            p(Button::LeftTrigger, Context::Field),
            Some((KeyCode::KeyC, false))
        );
        assert_eq!(
            p(Button::Select, Context::Field),
            Some((KeyCode::KeyI, false))
        );
        // Menus page with the bumpers; field-only buttons do nothing there.
        assert_eq!(
            p(Button::LeftBumper, Context::Menu),
            Some((KeyCode::PageUp, false))
        );
        assert_eq!(
            p(Button::RightBumper, Context::Menu),
            Some((KeyCode::PageDown, false))
        );
        for b in [
            Button::LeftStick,
            Button::RightStick,
            Button::LeftTrigger,
            Button::RightTrigger,
            Button::Select,
        ] {
            assert_eq!(p(b, Context::Menu), None, "{b:?}");
        }
        // The D-pad is the arrow keys everywhere.
        for c in [Context::Field, Context::Choosing, Context::Menu] {
            assert_eq!(p(Button::DPadUp, c), Some((KeyCode::ArrowUp, false)));
            assert_eq!(p(Button::DPadDown, c), Some((KeyCode::ArrowDown, false)));
            assert_eq!(p(Button::DPadLeft, c), Some((KeyCode::ArrowLeft, false)));
            assert_eq!(p(Button::DPadRight, c), Some((KeyCode::ArrowRight, false)));
        }
        // No two field buttons share a key (each does one thing).
        let mut keys: Vec<_> = Button::ALL
            .iter()
            .filter_map(|b| press_for(*b, Context::Field))
            .map(|p| (p.key, p.shift))
            .collect();
        let n = keys.len();
        keys.sort_by_key(|k| format!("{k:?}"));
        keys.dedup();
        assert_eq!(keys.len(), n);
    }

    #[test]
    fn the_lock_button_locks_in_the_field_only() {
        let lock = key(KeyCode::NumpadMultiply);
        for (setting, button) in [
            (PadLock::R3, Button::RightStick),
            (PadLock::L3, Button::LeftStick),
            (PadLock::Lt, Button::LeftTrigger),
            (PadLock::Lb, Button::LeftBumper),
            (PadLock::Back, Button::Select),
        ] {
            for b in Button::ALL {
                for c in [Context::Field, Context::Choosing, Context::Menu] {
                    let want = if b == button && c == Context::Field {
                        lock
                    } else {
                        press_for(b, c)
                    };
                    assert_eq!(press_with_lock(b, c, setting, true), want);
                }
            }
        }
        // Without a target R3 recentres; off leaves every button alone.
        for setting in [PadLock::R3, PadLock::Off] {
            for b in Button::ALL {
                assert_eq!(
                    press_with_lock(b, Context::Field, setting, false),
                    press_for(b, Context::Field)
                );
            }
        }
    }

    #[test]
    fn deadzone_zeroes_rest_drift_and_rescales_past_it() {
        let z = zone(20);
        assert_eq!(deadzone(Vec2::new(0.15, -0.1), z), Vec2::ZERO);
        assert_eq!(deadzone(Vec2::new(0.2, 0.), z), Vec2::ZERO);
        // Just past the edge reads near zero; full throw reads 1.
        assert!(deadzone(Vec2::new(0.21, 0.), z).length() < 0.02);
        assert!((deadzone(Vec2::new(1., 0.), z) - Vec2::X).length() < 1e-6);
        assert!((deadzone(Vec2::new(0., -1.), z) - Vec2::NEG_Y).length() < 1e-6);
        // Direction is kept; halfway past the edge reads a half.
        let v = deadzone(Vec2::new(0.6, 0.), z);
        assert!((v.x - 0.5).abs() < 1e-6 && v.y == 0.);
        // Corners of a square gate and bad readings never exceed length 1.
        for raw in [
            Vec2::new(1., 1.),
            Vec2::new(-1., 1.),
            Vec2::new(3., -2.),
            Vec2::new(0.9, 0.9),
        ] {
            let v = deadzone(raw, z);
            assert!(v.length() <= 1. + 1e-6, "{raw}: {v}");
        }
        assert_eq!(deadzone(Vec2::new(f32::NAN, 0.5), z), Vec2::ZERO);
        // Every settings value is a usable zone.
        let (lo, hi, by) = viewer::settings::DEADZONE_RANGE;
        for percent in (lo..=hi).step_by(by.into()) {
            let z = zone(percent);
            assert_eq!(deadzone(Vec2::splat(z * 0.7), z), Vec2::ZERO);
            assert!((deadzone(Vec2::X, z).x - 1.).abs() < 1e-6);
        }
    }

    #[test]
    fn stick_intents_stay_inside_the_host_intent_box_and_walk_or_run_by_deflection() {
        let z = zone(20);
        // Sweep the whole square of stick readings (and beyond it).
        for i in -12..=12 {
            for j in -12..=12 {
                let raw = Vec2::new(i as f32, j as f32) / 10.;
                for walking in [false, true] {
                    let v = move_intent(raw, z, walking);
                    assert!(v.is_finite());
                    assert!(v.abs().max_element() <= 1., "{raw} walking={walking}: {v}");
                    if walking {
                        assert!(stick_factor(v.length()) <= WALK_FACTOR, "{raw}: {v}");
                    }
                }
            }
        }
        // Rest drift stops; a part push walks; a full push runs, diagonals too.
        assert_eq!(
            stick_factor(move_intent(Vec2::new(0.1, 0.1), z, false).length()),
            0.
        );
        assert_eq!(
            stick_factor(move_intent(Vec2::new(0., 0.6), z, false).length()),
            WALK_FACTOR
        );
        assert_eq!(
            stick_factor(move_intent(Vec2::new(0., 1.), z, false).length()),
            1.
        );
        let diagonal = Vec2::new(1., 1.).normalize();
        assert_eq!(stick_factor(move_intent(diagonal, z, false).length()), 1.);
        assert_eq!(stick_factor(move_intent(Vec2::ONE, z, false).length()), 1.);
        // The walk toggle walks even at full throw.
        assert_eq!(
            stick_factor(move_intent(Vec2::new(0., 1.), z, true).length()),
            WALK_FACTOR
        );
        // The wall-slide turn keeps the box for stick intents too.
        for raw in [Vec2::ONE, Vec2::new(-1., 1.), Vec2::new(0.3, -1.)] {
            let v = move_intent(raw, z, false);
            for degrees in [15f32, 45., 75.] {
                let turned = crate::play::slide::within_intent_box(
                    Vec2::from_angle(degrees.to_radians()).rotate(v),
                );
                assert!(turned.abs().max_element() <= 1. + 1e-6);
            }
        }
    }

    #[test]
    fn right_stick_orbits_like_the_arrows_with_inversion() {
        let z = zone(20);
        // Left is +yaw (the Left arrow), up raises the eye (Up arrow).
        let v = camera_axes(Vec2::new(-1., 0.), z, 1., false, false);
        assert!((v - Vec2::X).length() < 1e-6);
        let v = camera_axes(Vec2::new(0., 1.), z, 1., false, false);
        assert!((v - Vec2::Y).length() < 1e-6);
        let v = camera_axes(Vec2::new(0., 1.), z, 1., false, true);
        assert!((v - Vec2::NEG_Y).length() < 1e-6);
        let v = camera_axes(Vec2::new(-1., 0.), z, 2., true, false);
        assert!((v - Vec2::new(-2., 0.)).length() < 1e-6);
        assert_eq!(
            camera_axes(Vec2::new(0.1, -0.1), z, 1., false, false),
            Vec2::ZERO
        );
    }

    #[test]
    fn left_stick_navigates_menus_by_its_dominant_axis() {
        let z = zone(20);
        assert_eq!(nav_direction(Vec2::new(0.1, 0.1), z), None);
        assert_eq!(nav_direction(Vec2::new(0., 0.5), z), None);
        assert_eq!(nav_direction(Vec2::new(0., 0.9), z), Some(Button::DPadUp));
        assert_eq!(
            nav_direction(Vec2::new(0.2, -0.9), z),
            Some(Button::DPadDown)
        );
        assert_eq!(
            nav_direction(Vec2::new(-0.9, 0.3), z),
            Some(Button::DPadLeft)
        );
        assert_eq!(
            nav_direction(Vec2::new(0.9, 0.3), z),
            Some(Button::DPadRight)
        );
    }

    #[test]
    fn hotbar_chord_reaches_all_ten_slots_once() {
        let keys: Vec<KeyCode> = Button::ALL.iter().filter_map(|b| hotbar_key(*b)).collect();
        assert_eq!(keys.len(), 10);
        let unique: std::collections::HashSet<_> = keys.iter().collect();
        assert_eq!(unique.len(), 10);
        assert_eq!(hotbar_key(Button::RightTrigger), None);
        assert_eq!(hotbar_key(Button::DPadLeft), Some(KeyCode::Digit1));
        assert_eq!(hotbar_key(Button::RightBumper), Some(KeyCode::Digit0));
        // re826: the set chord never overlaps a slot.
        for b in Button::ALL {
            assert!(hotbar_set_step(b).is_none() || hotbar_key(b).is_none());
        }
        assert_eq!(hotbar_set_step(Button::LeftTrigger), Some(true));
        assert_eq!(hotbar_set_step(Button::Select), Some(false));
    }
    #[test]
    fn held_dpad_repeats_like_keyboard_auto_repeat() {
        let t = Instant::now();
        let mut r = Repeat::start(Button::DPadDown, t);
        assert!(!r.due(t));
        assert!(!r.due(t + Duration::from_millis(399)));
        assert!(r.due(t + REPEAT_DELAY));
        assert!(!r.due(t + REPEAT_DELAY + Duration::from_millis(50)));
        assert!(r.due(t + REPEAT_DELAY + REPEAT_EVERY));
        // A long stall yields one repeat, not a burst.
        let late = t + Duration::from_secs(5);
        assert!(r.due(late));
        assert!(!r.due(late));
    }

    #[test]
    fn dpad_spells_a_name_letter_by_letter() {
        let apply = |draft: &mut String, b: Button| {
            for edit in name_edit(draft, b).unwrap() {
                match edit {
                    Edit::Backspace => {
                        draft.pop();
                    }
                    Edit::Text(c) => draft.push(c),
                }
            }
        };
        let mut name = String::new();
        apply(&mut name, Button::DPadUp);
        assert_eq!(name, "A");
        apply(&mut name, Button::DPadDown);
        assert_eq!(name, "Z", "wraps");
        apply(&mut name, Button::DPadUp);
        assert_eq!(name, "A");
        apply(&mut name, Button::DPadUp);
        apply(&mut name, Button::DPadUp);
        assert_eq!(name, "C");
        apply(&mut name, Button::DPadRight);
        assert_eq!(name, "Ca");
        apply(&mut name, Button::DPadDown);
        assert_eq!(name, "Cz");
        apply(&mut name, Button::DPadLeft);
        assert_eq!(name, "C");
        let mut empty = String::new();
        apply(&mut empty, Button::DPadDown);
        assert_eq!(empty, "Z");
        let mut long = "Abcdefghijklmnopqrstuvwx".to_string();
        apply(&mut long, Button::DPadRight);
        assert_eq!(long.len(), 24, "the session's limit");
        assert_eq!(name_edit("A", Button::South), None);
        // Every edit is a letter the session accepts.
        for b in [Button::DPadUp, Button::DPadDown, Button::DPadRight] {
            for draft in ["", "Q", "Qz", "Za"] {
                for edit in name_edit(draft, b).unwrap() {
                    if let Edit::Text(c) = edit {
                        assert!(c.is_ascii_alphabetic());
                    }
                }
            }
        }
    }
    /// re843: in the layout editor every button but Y and the stick
    /// clicks presses an editor key.
    #[test]
    fn layout_editor_buttons_press_the_editor_keys() {
        assert_eq!(layout_edit_key(Button::South), Some(KeyCode::Enter));
        assert_eq!(layout_edit_key(Button::East), Some(KeyCode::Escape));
        assert_eq!(layout_edit_key(Button::West), Some(KeyCode::Backspace));
        assert_eq!(layout_edit_key(Button::Select), Some(KeyCode::Home));
        assert_eq!(layout_edit_key(Button::RightTrigger), Some(KeyCode::Equal));
        assert_eq!(layout_edit_key(Button::LeftBumper), Some(KeyCode::PageUp));
        assert_eq!(layout_edit_key(Button::DPadLeft), Some(KeyCode::ArrowLeft));
        assert_eq!(layout_edit_key(Button::North), None);
        for b in Button::ALL {
            if let Some(key) = layout_edit_key(b) {
                assert!(viewer::hud_layout::key_input(key, false).is_some(), "{b:?}");
            }
        }
    }
}
