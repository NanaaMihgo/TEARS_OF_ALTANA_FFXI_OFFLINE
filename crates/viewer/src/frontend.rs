//! Front-end S1: the title menu and character select shown at interactive
//! launch, before any area loads. This is a pure state machine over a
//! read-only roster summary; the viewer performs the actions it returns
//! (world loading, the host-side selection/continue, the roster delete).
//!
//! Launch paths used by tests, native verifiers and packages that select a
//! verification target never construct this; see `main.rs`.
pub use asset_cache::ui_sounds::UiSound;
use std::{collections::HashMap, path::Path};
use ui::title::{title_nav_step, CreateStep, MenuItem, RosterRow, Screen, TitleHit, TitleModel};
use world_core::appearance::BodyKey;
use world_core::campaign::Campaign;
use world_core::jobs::Job;
use world_host::identity::{Appearance, CharacterEntry, Look, Profile};

pub const MENU: [&str; 4] = ["Continue", "New Character", "Delete Character", "Quit"];
const CONTINUE: usize = 0;
const NEW: usize = 1;
const DELETE: usize = 2;
#[cfg(test)]
const QUIT: usize = 3;
/// The lobby's Config entry (re693): the cursor position after [`MENU`].
pub const CONFIG: usize = MENU.len();
/// Title cursor positions: the menu items and Config.
const TITLE_ITEMS: usize = MENU.len() + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Escape,
    Other,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Continue,
    Delete,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Title,
    Roster(Purpose),
    Confirm(usize),
    /// Waiting for a world load, a selection or a continue to finish.
    Busy(String),
    /// The existing creation editor, drawn in the title frame.
    Creating,
    /// The Settings window from the lobby's Config entry.
    Settings,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    /// Turn the character select's model a step (Left and Right there).
    TurnModel {
        right: bool,
    },
    /// `journey` is false when the character has no saved journey yet; the
    /// caller then makes a fresh start with that character instead.
    Continue {
        name: String,
        journey: bool,
    },
    New,
    Delete {
        index: usize,
        name: String,
    },
    Quit,
    /// Owned creation confirmed: set the draft and submit it. `nation` is
    /// saved in the profile and chooses the character's campaign.
    Create {
        appearance: Appearance,
        look: Look,
        job: Job,
        nation: Campaign,
    },
    /// Owned creation left from its first step.
    CancelCreate,
    /// The Settings window changed a setting: apply and save these.
    ApplySettings(Box<crate::settings::Settings>),
}

/// The owned race rows (`chmkrace`, race ids 1..8).
pub const RACES: [&str; 8] = [
    "Hume male",
    "Hume female",
    "Elvaan male",
    "Elvaan female",
    "Tarutaru male",
    "Tarutaru female",
    "Mithra",
    "Galka",
];
/// Owned `chmkface` rows.
pub const FACES: usize = 8;
/// Owned `chmkhair` rows (Hair A, Hair B).
pub const HAIRS: usize = 2;
/// Owned `chmksize` rows (Small, Medium, Large).
pub const SIZES: [&str; 3] = ["Small", "Medium", "Large"];
/// Owned `chmktown` rows.
pub const NATIONS: [&str; 3] = ["San d'Oria", "Bastok", "Windurst"];
/// The campaign each owned nation row starts (row order = `Campaign::ALL`).
pub fn nation_campaign(nation: usize) -> Option<Campaign> {
    Campaign::ALL.get(nation).copied()
}
/// Without a catalog only San d'Oria is offered; [`FrontEnd::set_nations`]
/// enables every nation whose start zone the loaded catalog contains.
pub fn nation_ok(nation: usize) -> bool {
    nation == 0
}
/// Nations a catalog can start: San d'Oria always (it keeps the catalog-first
/// start), Bastok/Windurst when their start zone is one of `scenes`.
pub fn startable_nations(scenes: &[u64]) -> [bool; 3] {
    Campaign::ALL
        .map(|campaign| campaign == Campaign::SanDoria || scenes.contains(&campaign.start_scene()))
}
/// The look of owned face, hair and size rows.
pub fn look_for(face: usize, hair: usize, size: usize) -> Option<Look> {
    Look::decode(
        u8::try_from(face).ok()?,
        u8::try_from(hair).ok()?,
        u8::try_from(size).ok()?,
    )
    .ok()
}
/// The engine appearance for an owned race, face and hair row: the race's
/// body, with Hume male's Face 7 A/B as its two frozen heads.
pub fn appearance_for(race: usize, face: usize, hair: usize) -> Option<Appearance> {
    let body = *BodyKey::ALL.get(race)?;
    Some(body.appearance(look_for(face, hair, 1)?))
}

/// Owned creation progress (front end S2f). The draft itself is submitted
/// through the existing host-checked creation request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Create {
    pub step: CreateStep,
    race: usize,
    face: usize,
    hair: usize,
    size: usize,
    job: usize,
    nation: usize,
    /// Nation rows this catalog can start.
    nations: [bool; 3],
    yes: bool,
    /// Appearances this bundle offers.
    choices: Vec<Appearance>,
    /// Bodies whose every creation head this bundle offers; other bodies
    /// offer only the head they were built with.
    heads: Vec<BodyKey>,
}
impl Create {
    fn race_ok(&self, race: usize) -> bool {
        (0..FACES).any(|f| self.face_ok(race, f))
    }
    fn face_ok(&self, race: usize, face: usize) -> bool {
        (0..HAIRS).any(|h| self.head_ok(race, face, h))
    }
    /// A face and hair this bundle can present on the race's body.
    fn head_ok(&self, race: usize, face: usize, hair: usize) -> bool {
        let (Some(appearance), Some(look)) =
            (appearance_for(race, face, hair), look_for(face, hair, 1))
        else {
            return false;
        };
        self.choices.contains(&appearance)
            && (self.heads.contains(&appearance.body())
                || look.same_head(appearance.implied_look()))
    }
    /// Every size is one uniform root scale of an offered body.
    fn size_ok(&self, size: usize) -> bool {
        size < SIZES.len() && self.face_ok(self.race, self.face)
    }
    /// The chosen hair, or the face's first offered one.
    fn hair_for(&self, face: usize) -> usize {
        if self.head_ok(self.race, face, self.hair) {
            self.hair
        } else {
            (0..HAIRS)
                .find(|&h| self.head_ok(self.race, face, h))
                .unwrap_or(0)
        }
    }
    fn rows(&self) -> Vec<bool> {
        match self.step {
            CreateStep::Race => (0..RACES.len()).map(|r| self.race_ok(r)).collect(),
            CreateStep::Face => (0..FACES).map(|f| self.face_ok(self.race, f)).collect(),
            CreateStep::Hair => (0..HAIRS)
                .map(|h| self.head_ok(self.race, self.face, h))
                .collect(),
            CreateStep::Size => (0..SIZES.len()).map(|s| self.size_ok(s)).collect(),
            CreateStep::Job => vec![true; Job::ALL.len()],
            CreateStep::Nation => self.nations.to_vec(),
            _ => vec![],
        }
    }
    fn cursor(&mut self) -> Option<&mut usize> {
        match self.step {
            CreateStep::Race => Some(&mut self.race),
            CreateStep::Face => Some(&mut self.face),
            CreateStep::Hair => Some(&mut self.hair),
            CreateStep::Size => Some(&mut self.size),
            CreateStep::Job => Some(&mut self.job),
            CreateStep::Nation => Some(&mut self.nation),
            _ => None,
        }
    }
    pub fn appearance(&self) -> Option<Appearance> {
        appearance_for(self.race, self.face, self.hair)
    }
    pub fn look(&self) -> Option<Look> {
        look_for(self.face, self.hair, self.size)
    }
    pub fn job(&self) -> Job {
        Job::ALL[self.job]
    }
    pub fn nation(&self) -> Campaign {
        nation_campaign(self.nation).unwrap_or(Campaign::SanDoria)
    }
    /// The appearance the 3D preview shows: the highlighted race (with its
    /// first offered face) on the Race step, else the chosen race and the
    /// highlighted or chosen face. None when the highlighted race has no
    /// model yet; the preview then keeps the last one.
    pub fn preview(&self) -> Option<(Appearance, Look)> {
        let face = if self.step == CreateStep::Race {
            (0..FACES).find(|&f| self.face_ok(self.race, f))?
        } else {
            self.face
        };
        let hair = self.hair_for(face);
        if !self.head_ok(self.race, face, hair) {
            return None;
        }
        Some((
            appearance_for(self.race, face, hair)?,
            look_for(face, hair, self.size)?,
        ))
    }
    /// The original performer to show: highlighted race, face and hair.
    pub fn performer(&self) -> (usize, u32, u32) {
        (self.race, self.face as u32, self.hair as u32)
    }
    /// The original's creation music: the highlighted race's track, and the
    /// nation track once the preview is off.
    pub fn music_track(&self) -> u16 {
        if self.shows_preview() {
            asset_cache::ui_music::RACE_TRACKS[self.race]
        } else {
            asset_cache::ui_music::NATION_TRACK
        }
    }
    /// The original switches the 3D preview off when it leaves for Nation;
    /// Confirm follows Nation. One camera serves every preview step.
    pub fn shows_preview(&self) -> bool {
        !matches!(self.step, CreateStep::Nation | CreateStep::Confirm)
    }
}

/// A front-end key as a Settings window input.
fn settings_input_for(key: Key) -> Option<crate::settings::menu::Input> {
    use crate::settings::menu::Input;
    Some(match key {
        Key::Up => Input::Up,
        Key::Down => Input::Down,
        Key::Left => Input::Left,
        Key::Right => Input::Right,
        Key::Enter => Input::Confirm,
        Key::Escape => Input::Back,
        Key::Other => return None,
    })
}
/// Everything a key can move (see [`FrontEnd::signature`]).
type Signature = (
    Phase,
    usize,
    usize,
    bool,
    Option<Create>,
    Option<crate::settings::menu::Menu>,
);

/// One roster row with the facts the front end needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub profile: Profile,
    pub journey: bool,
    pub row: RosterRow,
    /// re902: the items the saved journey has equipped in the slots the
    /// field draws ([`outfit_from`]); all `None` without a journey.
    pub outfit: Outfit,
}

/// re902: the drawn equipment slots in the field's order: head, body,
/// hands, legs, feet, main, sub, ranged (`avatar::Equipped`).
pub type Outfit = [Option<world_core::inventory::Item>; 8];

/// re902: the drawn slots of an equipment lookup, in the field's order
/// (the main hand is the bag's weapon; ammo, jewellery, waist and back are
/// not drawn).
pub fn outfit_from(
    equipped: impl Fn(world_core::loadout::Slot) -> Option<world_core::inventory::Item>,
) -> Outfit {
    use world_core::loadout::Slot;
    [
        Slot::Head,
        Slot::Body,
        Slot::Hands,
        Slot::Legs,
        Slot::Feet,
        Slot::Main,
        Slot::Sub,
        Slot::Range,
    ]
    .map(equipped)
}

/// re902: what the character select draws for a roster row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LobbyLook {
    pub appearance: Appearance,
    pub look: Look,
    pub outfit: Outfit,
}
impl Entry {
    /// re902: the save's body, creation look and drawn equipment.
    pub fn lobby_look(&self) -> LobbyLook {
        LobbyLook {
            appearance: self.profile.appearance,
            look: self.profile.look,
            outfit: self.outfit,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub entries: Vec<Entry>,
    pub selected: Option<usize>,
    /// A damaged or incompatible roster: the front end then only offers Quit
    /// and New (which the existing entry code refuses with this message).
    pub error: Option<String>,
}

/// Read-only roster summary: no file or directory is created. `areas` maps
/// saved scene identities to catalog names.
pub fn summary(root: &Path, areas: &HashMap<u64, String>) -> Summary {
    let entry = CharacterEntry::load(root);
    let view = entry.view();
    let entries = view
        .profiles
        .iter()
        .map(|profile| {
            let store = world_host::journal::Store::new(root, profile);
            let saved = store
                .as_ref()
                .ok()
                .and_then(|s| std::fs::metadata(s.path()).ok())
                .and_then(|m| m.modified().ok())
                .map(saved_label);
            let journal = store.and_then(|s| s.load());
            let mut outfit = [None; 8];
            let (journey, job, area) = match &journal {
                Ok(Some(journal)) => {
                    let active = journal.active();
                    // re902: the drawn equipment (read only, as the rest).
                    outfit = outfit_from(|slot| active.inventory.equipped(slot));
                    let career = active.career;
                    let job = career.main().map_or("Training".to_string(), |main| {
                        world_core::job_content::rules_for(career)
                            .and_then(|rules| career.progress(main, rules))
                            .map_or(main.label().to_string(), |p| {
                                format!("{} Lv {}", main.label(), p.level)
                            })
                    });
                    let area = areas
                        .get(&active.zone)
                        .cloned()
                        .unwrap_or_else(|| "Saved journey".into());
                    (true, job, area)
                }
                Ok(None) => (
                    false,
                    profile.starting_job.map_or("Training".to_string(), |job| {
                        format!("{} Lv 1", job.label())
                    }),
                    "No journey yet (fresh start)".into(),
                ),
                Err(error) => (false, "Journey unreadable".into(), error.clone()),
            };
            Entry {
                profile: profile.clone(),
                journey,
                row: RosterRow {
                    name: profile.name.clone(),
                    body: body_label(profile),
                    look: look_label(profile.look),
                    job,
                    area,
                    nation: profile.nation.label().into(),
                    // re886: the save format has no play-time field; the
                    // journey file's own modification time (read only).
                    time: saved.filter(|_| journey),
                },
                outfit,
            }
        })
        .collect();
    Summary {
        selected: view
            .profile
            .as_ref()
            .and_then(|p| view.profiles.iter().position(|q| q == p)),
        entries,
        error: if view.profiles.is_empty() {
            view.error.clone()
        } else {
            None
        },
    }
}

/// re886: "Hume male" (the race and gender without the engine's head tag).
pub fn body_label(profile: &Profile) -> String {
    let body = profile.appearance.label();
    body.split(" / ").next().unwrap_or(body).to_string()
}
/// re886: "Face 7B, Medium".
pub fn look_label(look: Look) -> String {
    format!(
        "Face {}{}, {}",
        look.face() + 1,
        ['A', 'B'][look.hair() as usize],
        SIZES[look.size() as usize]
    )
}
/// re886: a journey file's modification time in local time,
/// "2026-11-26 11:36" ("... UTC" where the local offset is unknown).
pub fn saved_label(time: std::time::SystemTime) -> String {
    match local_offset(time) {
        Some(offset) => stamp_label(time, offset, ""),
        None => stamp_label(time, 0, " UTC"),
    }
}
/// `time` shifted by `offset` seconds as "YYYY-MM-DD HH:MM" + `zone`.
pub fn stamp_label(time: std::time::SystemTime, offset: i64, zone: &str) -> String {
    let shift = std::time::Duration::from_secs(offset.unsigned_abs());
    let local = if offset >= 0 {
        time.checked_add(shift)
    } else {
        time.checked_sub(shift)
    }
    .unwrap_or(time);
    let stamp = world_host::roster::utc_stamp(local);
    let d = |r: std::ops::Range<usize>| stamp.get(r).unwrap_or("");
    format!(
        "{}-{}-{} {}:{}{zone}",
        d(0..4),
        d(4..6),
        d(6..8),
        d(9..11),
        d(11..13)
    )
}
/// The local UTC offset (seconds) at `time`, from the C library.
#[cfg(unix)]
fn local_offset(time: std::time::SystemTime) -> Option<i64> {
    let secs = time.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    let t = libc::time_t::try_from(secs).ok()?;
    // SAFETY: `localtime_r` writes only into `tm`, which outlives the call;
    // `t` is a valid time_t.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&t, &mut tm).is_null() };
    // c_long: i64 here, i32 on 32-bit targets.
    #[allow(clippy::useless_conversion)]
    ok.then_some(i64::from(tm.tm_gmtoff))
}
#[cfg(not(unix))]
fn local_offset(_: std::time::SystemTime) -> Option<i64> {
    None
}

/// re886: the roster cursor one row up or down, wrapping at the ends.
pub fn roster_step(cursor: usize, rows: usize, down: bool) -> usize {
    if rows == 0 {
        return 0;
    }
    let cursor = cursor.min(rows - 1);
    if down {
        (cursor + 1) % rows
    } else {
        (cursor + rows - 1) % rows
    }
}

pub struct FrontEnd {
    pub phase: Phase,
    title_cursor: usize,
    roster_cursor: usize,
    confirm_yes: bool,
    summary: Summary,
    pub message: Option<String>,
    /// Owned creation, when the owned lobby layouts are in use.
    pub create: Option<Create>,
    /// Nation rows the loaded catalog can start.
    nations: [bool; 3],
    /// The settings in force and an unshown load notice.
    settings: crate::settings::Settings,
    settings_notice: Option<String>,
    /// The open Settings window.
    settings_menu: Option<crate::settings::menu::Menu>,
    /// re886: a gamepad is connected: hints name its buttons.
    pad: bool,
}
impl FrontEnd {
    pub fn new(summary: Summary) -> Self {
        let mut front = Self {
            phase: Phase::Title,
            title_cursor: 0,
            roster_cursor: 0,
            confirm_yes: false,
            summary: Summary::default(),
            message: None,
            create: None,
            nations: [true, false, false],
            settings: Default::default(),
            settings_notice: None,
            settings_menu: None,
            pad: false,
        };
        front.refresh(summary);
        front.title_cursor = if front.enabled(CONTINUE) {
            CONTINUE
        } else {
            NEW
        };
        front
    }
    /// The settings in force; `notice` (a load fallback) shows once, the
    /// next time the Settings window opens.
    pub fn set_settings(&mut self, settings: crate::settings::Settings, notice: Option<String>) {
        self.settings = settings;
        if notice.is_some() {
            self.settings_notice = notice;
        }
    }
    /// re886: hints name the gamepad's buttons while one is connected.
    pub fn set_pad(&mut self, connected: bool) {
        self.pad = connected;
    }
    /// The open Settings window.
    pub fn settings_menu(&mut self) -> Option<&mut crate::settings::menu::Menu> {
        self.settings_menu.as_mut()
    }
    /// One raw key in the Settings window, with its interface sound.
    pub fn settings_key(&mut self, key: winit::keyboard::KeyCode) -> (Action, Option<UiSound>) {
        self.settings_input(|menu| menu.input(crate::settings::menu::input_for(key)))
    }
    fn settings_input(
        &mut self,
        f: impl FnOnce(&mut crate::settings::menu::Menu) -> crate::settings::menu::Outcome,
    ) -> (Action, Option<UiSound>) {
        use crate::settings::menu::Outcome;
        let Some(menu) = self.settings_menu.as_mut() else {
            return (Action::None, None);
        };
        match f(menu) {
            Outcome::None => (Action::None, None),
            Outcome::Moved => (Action::None, Some(UiSound::Cursor)),
            // re843: the quick page's actions exist only in play.
            Outcome::Refused | Outcome::Request(_) => (Action::None, Some(UiSound::Error)),
            Outcome::Changed => {
                self.settings = menu.settings().clone();
                (
                    Action::ApplySettings(Box::new(self.settings.clone())),
                    Some(UiSound::Confirm),
                )
            }
            Outcome::Closed => {
                self.settings_menu = None;
                self.phase = Phase::Title;
                (Action::None, Some(UiSound::Cancel))
            }
        }
    }
    /// Offer the nations whose start zone the loaded catalog contains.
    pub fn set_nations(&mut self, nations: [bool; 3]) {
        self.nations = nations;
        if let Some(create) = &mut self.create {
            create.nations = nations;
        }
    }
    pub fn refresh(&mut self, summary: Summary) {
        self.roster_cursor = summary
            .selected
            .unwrap_or(0)
            .min(summary.entries.len().saturating_sub(1));
        self.message = summary.error.clone();
        self.summary = summary;
        if matches!(self.phase, Phase::Roster(_) | Phase::Confirm(_))
            && self.summary.entries.is_empty()
        {
            self.phase = Phase::Title;
        }
    }
    pub fn entries(&self) -> &[Entry] {
        &self.summary.entries
    }
    pub fn roster_cursor(&self) -> usize {
        self.roster_cursor
    }
    pub fn title_cursor(&self) -> usize {
        self.title_cursor
    }
    fn enabled(&self, item: usize) -> bool {
        let count = self.summary.entries.len();
        match item {
            CONTINUE | DELETE => count > 0,
            NEW => count < world_host::roster::MAX_CHARACTERS,
            _ => true,
        }
    }
    pub fn busy(&mut self, label: impl Into<String>) {
        self.phase = Phase::Busy(label.into());
    }
    /// Keyboard parity: Up/Down move, Enter selects, Esc goes back (Quit on
    /// the title menu). Repeats are the caller's to filter.
    pub fn key(&mut self, key: Key) -> Action {
        match self.phase.clone() {
            Phase::Creating => self.create_key(key),
            Phase::Busy(_) => Action::None,
            Phase::Settings => {
                let Some(input) = settings_input_for(key) else {
                    return Action::None;
                };
                self.settings_input(|menu| menu.input(input)).0
            }
            Phase::Title => match key {
                Key::Up | Key::Down => {
                    // On-screen order (re854): Config sits before Quit (Back).
                    self.title_cursor =
                        title_nav_step(self.title_cursor, MENU.len(), true, key == Key::Down);
                    Action::None
                }
                Key::Enter => self.activate_title(self.title_cursor),
                Key::Escape => Action::Quit,
                _ => Action::None,
            },
            Phase::Roster(purpose) => match key {
                // re886: the list wraps at its ends, as the title menu does.
                Key::Up | Key::Down => {
                    self.roster_cursor = roster_step(
                        self.roster_cursor,
                        self.summary.entries.len(),
                        key == Key::Down,
                    );
                    Action::None
                }
                Key::Enter => self.activate_row(purpose, self.roster_cursor),
                Key::Escape => {
                    self.phase = Phase::Title;
                    self.message = None;
                    Action::None
                }
                // The highlighted character's model turns on its stage.
                Key::Left => Action::TurnModel { right: false },
                Key::Right => Action::TurnModel { right: true },
                Key::Other => Action::None,
            },
            Phase::Confirm(index) => match key {
                Key::Up | Key::Down | Key::Left | Key::Right => {
                    self.confirm_yes = !self.confirm_yes;
                    Action::None
                }
                Key::Enter => self.confirm(index, self.confirm_yes),
                Key::Escape => self.confirm(index, false),
                Key::Other => Action::None,
            },
        }
    }
    /// Everything a key can move: phase, cursors and the creation draft.
    fn signature(&self) -> Signature {
        (
            self.phase.clone(),
            self.title_cursor,
            self.roster_cursor,
            self.confirm_yes,
            self.create.clone(),
            self.settings_menu.clone(),
        )
    }
    /// Stage G1: the original's interface sound for one input, from what it
    /// did. A refused activation (it leaves only an explanation) is the
    /// error sound; Escape cancels; other activations confirm; a moved
    /// cursor ticks; a key that changed nothing is silent.
    fn sound_for(&self, before: &Signature, key: Key, action: &Action) -> Option<UiSound> {
        let changed = *before != self.signature() || *action != Action::None;
        match key {
            Key::Escape if changed => Some(UiSound::Cancel),
            Key::Enter if !changed && self.message.is_some() => Some(UiSound::Error),
            Key::Enter if changed => Some(UiSound::Confirm),
            Key::Up | Key::Down | Key::Left | Key::Right if changed => Some(UiSound::Cursor),
            _ => None,
        }
    }
    /// [`Self::key`] and the interface sound it makes.
    pub fn key_with_sound(&mut self, key: Key) -> (Action, Option<UiSound>) {
        if self.phase == Phase::Settings {
            let Some(input) = settings_input_for(key) else {
                return (Action::None, None);
            };
            return self.settings_input(|menu| menu.input(input));
        }
        let before = self.signature();
        let action = self.key(key);
        let sound = self.sound_for(&before, key, &action);
        (action, sound)
    }
    /// [`Self::pointer`] and the interface sound it makes: a hover that
    /// moves the cursor ticks; a click sounds as Enter.
    pub fn pointer_with_sound(&mut self, hit: TitleHit, click: bool) -> (Action, Option<UiSound>) {
        if let (Phase::Settings, TitleHit::Game(hit)) = (&self.phase, hit) {
            return self.settings_input(|menu| menu.hit(hit, click));
        }
        let before = self.signature();
        let action = self.pointer(hit, click);
        let key = if click { Key::Enter } else { Key::Down };
        let sound = self.sound_for(&before, key, &action);
        (action, sound)
    }
    /// Mouse parity: hovering moves the cursor; a click activates.
    pub fn pointer(&mut self, hit: TitleHit, click: bool) -> Action {
        match (self.phase.clone(), hit) {
            (Phase::Settings, TitleHit::Game(hit)) => {
                return self.settings_input(|menu| menu.hit(hit, click)).0;
            }
            (Phase::Title, TitleHit::Item(i)) if i < TITLE_ITEMS => {
                self.title_cursor = i;
                if click {
                    return self.activate_title(i);
                }
            }
            (Phase::Roster(purpose), TitleHit::Row(i)) if i < self.summary.entries.len() => {
                self.roster_cursor = i;
                if click {
                    return self.activate_row(purpose, i);
                }
            }
            (Phase::Creating, TitleHit::Row(i)) => {
                let Some(create) = &mut self.create else {
                    return Action::None;
                };
                if i >= create.rows().len() {
                    return Action::None;
                }
                if let Some(cursor) = create.cursor() {
                    *cursor = i;
                }
                if click {
                    return self.create_key(Key::Enter);
                }
            }
            (Phase::Creating, TitleHit::Yes | TitleHit::No) => {
                let Some(create) = &mut self.create else {
                    return Action::None;
                };
                if create.step != CreateStep::Confirm {
                    return Action::None;
                }
                create.yes = hit == TitleHit::Yes;
                if click {
                    return self.create_key(Key::Enter);
                }
            }
            (Phase::Confirm(index), TitleHit::Yes | TitleHit::No) => {
                self.confirm_yes = hit == TitleHit::Yes;
                if click {
                    return self.confirm(index, self.confirm_yes);
                }
            }
            _ => {}
        }
        Action::None
    }
    /// Start owned creation over the bundle's appearance `choices`, each
    /// with only the head it was built with.
    pub fn begin_create(&mut self, choices: Vec<Appearance>) {
        self.begin_create_with_heads(choices, Vec::new());
    }
    /// Start owned creation; `heads` lists the bodies whose every face and
    /// hair the bundle can present.
    pub fn begin_create_with_heads(&mut self, choices: Vec<Appearance>, heads: Vec<BodyKey>) {
        let mut create = Create {
            step: CreateStep::Race,
            race: 0,
            face: 0,
            hair: 0,
            size: 1,
            job: 0,
            nation: 0,
            nations: self.nations,
            yes: true,
            choices,
            heads,
        };
        create.race = (0..RACES.len()).find(|&r| create.race_ok(r)).unwrap_or(0);
        self.message = None;
        self.create = Some(create);
        self.phase = Phase::Creating;
    }
    /// Owned creation keys. `name` is the session's draft (typed there).
    fn create_key(&mut self, key: Key) -> Action {
        let Some(create) = &mut self.create else {
            return Action::None;
        };
        let rows = create.rows();
        match (create.step, key) {
            (CreateStep::Confirm, Key::Up | Key::Down | Key::Left | Key::Right) => {
                create.yes = !create.yes;
            }
            (_, Key::Up | Key::Down) if !rows.is_empty() => {
                let n = rows.len();
                if let Some(cursor) = create.cursor() {
                    *cursor = if key == Key::Up {
                        (*cursor + n - 1) % n
                    } else {
                        (*cursor + 1) % n
                    };
                }
            }
            (step, Key::Enter) => {
                let chosen = |c: &mut Create| c.cursor().map_or(0, |v| *v);
                if !rows.is_empty() && !rows.get(chosen(create)).copied().unwrap_or(false) {
                    self.message = Some("That choice is not available in this bundle yet.".into());
                    return Action::None;
                }
                self.message = None;
                match step {
                    CreateStep::Race => {
                        let race = create.race;
                        create.face = (0..FACES).find(|&f| create.face_ok(race, f)).unwrap_or(0);
                        create.hair = create.hair_for(create.face);
                        create.step = CreateStep::Face;
                    }
                    CreateStep::Face => {
                        create.hair = create.hair_for(create.face);
                        create.step = CreateStep::Hair;
                    }
                    CreateStep::Hair => create.step = CreateStep::Size,
                    CreateStep::Size => create.step = CreateStep::Job,
                    CreateStep::Job => create.step = CreateStep::Name,
                    CreateStep::Name => create.step = CreateStep::Nation,
                    CreateStep::Nation => {
                        create.yes = true;
                        create.step = CreateStep::Confirm;
                    }
                    CreateStep::Confirm if create.yes => {
                        if let (Some(appearance), Some(look)) = (create.appearance(), create.look())
                        {
                            return Action::Create {
                                appearance,
                                look,
                                job: create.job(),
                                nation: create.nation(),
                            };
                        }
                    }
                    CreateStep::Confirm => create.step = CreateStep::Nation,
                }
            }
            (step, Key::Escape) => {
                self.message = None;
                create.step = match step {
                    CreateStep::Race => {
                        self.create = None;
                        self.phase = Phase::Title;
                        return Action::CancelCreate;
                    }
                    CreateStep::Face => CreateStep::Race,
                    CreateStep::Hair => CreateStep::Face,
                    CreateStep::Size => CreateStep::Hair,
                    CreateStep::Job => CreateStep::Size,
                    CreateStep::Name => CreateStep::Job,
                    CreateStep::Nation => CreateStep::Name,
                    CreateStep::Confirm => CreateStep::Nation,
                };
            }
            _ => {}
        }
        Action::None
    }
    fn activate_title(&mut self, item: usize) -> Action {
        if !self.enabled(item) {
            self.message = Some(match item {
                NEW => "The roster is full (8 characters). Delete one first.".into(),
                _ => "No characters yet. Choose New Character.".into(),
            });
            return Action::None;
        }
        self.message = None;
        match item {
            CONFIG => {
                self.settings_menu = Some(crate::settings::menu::Menu::new(
                    self.settings.clone(),
                    crate::settings::menu::Where::Lobby,
                    self.settings_notice.take(),
                ));
                self.phase = Phase::Settings;
                Action::None
            }
            CONTINUE => {
                self.phase = Phase::Roster(Purpose::Continue);
                Action::None
            }
            NEW => Action::New,
            DELETE => {
                self.phase = Phase::Roster(Purpose::Delete);
                Action::None
            }
            _ => Action::Quit,
        }
    }
    fn activate_row(&mut self, purpose: Purpose, index: usize) -> Action {
        let Some(entry) = self.summary.entries.get(index) else {
            return Action::None;
        };
        self.message = None;
        match purpose {
            Purpose::Continue => Action::Continue {
                name: entry.profile.name.clone(),
                journey: entry.journey,
            },
            Purpose::Delete => {
                self.confirm_yes = false;
                self.phase = Phase::Confirm(index);
                Action::None
            }
        }
    }
    fn confirm(&mut self, index: usize, yes: bool) -> Action {
        self.phase = Phase::Roster(Purpose::Delete);
        match self.summary.entries.get(index) {
            Some(entry) if yes => Action::Delete {
                index,
                name: entry.profile.name.clone(),
            },
            _ => Action::None,
        }
    }
    /// `panel` is the creation editor's lines while `Creating`; `pending`
    /// overrides the busy label with the host's own wait message.
    pub fn model(&self, panel: Option<Vec<String>>, pending: Option<&str>) -> TitleModel {
        let (screen, hint) = match &self.phase {
            Phase::Title => (
                Screen::Title {
                    items: MENU
                        .iter()
                        .enumerate()
                        .map(|(i, label)| MenuItem {
                            label: (*label).into(),
                            enabled: self.enabled(i),
                        })
                        .collect(),
                    cursor: self.title_cursor,
                    config: true,
                },
                if self.pad {
                    "D-pad choose | A select | B quit"
                } else {
                    "Up/Down choose | Enter select | Esc quit"
                },
            ),
            Phase::Settings => (
                Screen::Settings(Box::new(
                    self.settings_menu
                        .as_ref()
                        .map(crate::settings::menu::Menu::modal)
                        .unwrap_or_else(|| {
                            crate::settings::menu::Menu::new(
                                self.settings.clone(),
                                crate::settings::menu::Where::Lobby,
                                None,
                            )
                            .modal()
                        }),
                )),
                "",
            ),
            Phase::Roster(purpose) => (
                Screen::Roster {
                    heading: match purpose {
                        Purpose::Continue => "Select Character".into(),
                        Purpose::Delete => "Delete Character".into(),
                    },
                    rows: self.summary.entries.iter().map(|e| e.row.clone()).collect(),
                    cursor: self.roster_cursor,
                },
                match (purpose, self.pad) {
                    (Purpose::Continue, false) => "Up/Down choose | Enter play | Esc back",
                    (Purpose::Delete, false) => "Up/Down choose | Enter delete | Esc back",
                    (Purpose::Continue, true) => "D-pad choose | A play | B back",
                    (Purpose::Delete, true) => "D-pad choose | A delete | B back",
                },
            ),
            Phase::Confirm(index) => {
                let name = self
                    .summary
                    .entries
                    .get(*index)
                    .map_or("", |e| e.profile.name.as_str());
                (
                    Screen::Confirm {
                        question: format!("Delete {name}?"),
                        detail: vec![
                            "The character and its journey move to a dated".into(),
                            "folder in deleted-characters/. Nothing is erased.".into(),
                        ],
                        yes: self.confirm_yes,
                        rows: self.summary.entries.iter().map(|e| e.row.clone()).collect(),
                        cursor: *index,
                    },
                    if self.pad {
                        "D-pad choose | A confirm | B cancel"
                    } else {
                        "Left/Right choose | Enter confirm | Esc cancel"
                    },
                )
            }
            Phase::Busy(label) => (Screen::Busy(pending.unwrap_or(label).into()), "Please wait"),
            Phase::Creating if self.create.is_some() => {
                // Owned creation: `panel` carries the session's draft name
                // first, then any creation error.
                let create = self.create.as_ref().unwrap();
                let panel = panel.unwrap_or_default();
                let name = panel.first().cloned().unwrap_or_default();
                let race = RACES[create.race];
                let summary = vec![
                    format!(
                        "Create {}?",
                        if name.is_empty() {
                            "this character"
                        } else {
                            &name
                        }
                    ),
                    format!(
                        "{race} | Face {}{} | {}",
                        create.face + 1,
                        ['A', 'B'][create.hair],
                        SIZES[create.size],
                    ),
                    format!("{} | {}", create.job().label(), NATIONS[create.nation]),
                    "Cure/Stone scrolls included; K opens character and magic.".into(),
                ];
                // Session errors (a refused name) matter where the name is.
                let message = matches!(create.step, CreateStep::Name | CreateStep::Confirm)
                    .then(|| panel.get(1).cloned())
                    .flatten()
                    .or_else(|| self.message.clone());
                let hint = match create.step {
                    CreateStep::Name => "Type a name | Backspace edit | Enter next | Esc back",
                    CreateStep::Confirm => "Left/Right choose | Enter confirm | Esc back",
                    _ => "Up/Down choose | Enter next | Esc back",
                };
                return TitleModel {
                    screen: match pending {
                        Some(label) => Screen::Busy(label.into()),
                        None => Screen::Create {
                            step: create.step,
                            cursor: match create.step {
                                CreateStep::Race => create.race,
                                CreateStep::Face => create.face,
                                CreateStep::Hair => create.hair,
                                CreateStep::Size => create.size,
                                CreateStep::Job => create.job,
                                CreateStep::Nation => create.nation,
                                _ => 0,
                            },
                            rows: create.rows(),
                            race: create.race,
                            nation: create.nation,
                            name,
                            yes: create.yes,
                            summary,
                        },
                    },
                    message,
                    hint: hint.into(),
                };
            }
            Phase::Creating => {
                // The editor's own Esc hint means "leave"; here Esc returns
                // to the title menu.
                let mut lines: Vec<String> = panel
                    .unwrap_or_default()
                    .into_iter()
                    .map(|line| line.replace("Esc Exit", "Esc Back"))
                    .collect();
                let heading = if lines.is_empty() {
                    "New Character".to_string()
                } else {
                    lines.remove(0)
                };
                (
                    Screen::Panel { heading, lines },
                    "Type a name | Left/Right body | Up/Down job | Enter create | Esc back",
                )
            }
        };
        TitleModel {
            screen,
            message: self.message.clone(),
            hint: hint.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_start_zones_enable_nations_and_creation_returns_the_choice() {
        use world_core::campaign::{BASTOK_MARKETS, WINDURST_WOODS};
        assert_eq!(startable_nations(&[]), [true, false, false]);
        assert_eq!(
            startable_nations(&[BASTOK_MARKETS, WINDURST_WOODS]),
            [true, true, true]
        );
        assert_eq!(nation_campaign(1), Some(Campaign::Bastok));
        assert_eq!(nation_campaign(3), None);
        let mut front = FrontEnd::new(Summary::default());
        front.set_nations(startable_nations(&[BASTOK_MARKETS]));
        front.begin_create(vec![Appearance::Default]);
        while front.create.as_ref().unwrap().step != CreateStep::Nation {
            front.key(Key::Enter);
        }
        // Windurst's start zone is not in this catalog: still dimmed.
        front.key(Key::Down);
        front.key(Key::Down);
        front.key(Key::Enter);
        assert_eq!(front.create.as_ref().unwrap().step, CreateStep::Nation);
        assert!(front.message.is_some());
        front.key(Key::Up);
        front.key(Key::Enter);
        assert_eq!(front.create.as_ref().unwrap().step, CreateStep::Confirm);
        match front.key(Key::Enter) {
            Action::Create { nation, .. } => assert_eq!(nation, Campaign::Bastok),
            other => panic!("{other:?}"),
        }
    }
    use ui::game::{Hit, Modal};
    use world_host::identity::Appearance;
    fn root() -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "ffxi-frontend-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&path).unwrap();
        path
    }
    fn names(front: &FrontEnd) -> Vec<String> {
        front
            .entries()
            .iter()
            .map(|e| e.profile.name.clone())
            .collect()
    }
    #[test]
    fn lobby_look_maps_the_saved_body_look_and_drawn_slots() {
        use world_core::appearance::{Hair, Size};
        use world_core::inventory::{Bag, Item};
        use world_core::loadout::Slot;
        // The field's drawn order; undrawn slots are left out.
        let outfit = outfit_from(|slot| match slot {
            Slot::Head => Some(Item::TrailToken),
            Slot::Feet => Some(Item::SoilRing),
            Slot::Main => Some(Item::RaiseScroll),
            Slot::Sub => Some(Item::LauanShield),
            Slot::Range => Some(Item::BreezeRing),
            Slot::Ammo | Slot::Neck | Slot::Back | Slot::RingLeft => Some(Item::ThunderRing),
            _ => None,
        });
        assert_eq!(
            outfit,
            [
                Some(Item::TrailToken),
                None,
                None,
                None,
                Some(Item::SoilRing),
                Some(Item::RaiseScroll),
                Some(Item::LauanShield),
                Some(Item::BreezeRing),
            ]
        );
        // The main hand is the bag's weapon, as the field draws it.
        let mut bag = Bag::default();
        bag.weapon = Some(Item::LauanShield);
        assert_eq!(
            outfit_from(|slot| bag.equipped(slot)),
            [
                None,
                None,
                None,
                None,
                None,
                Some(Item::LauanShield),
                None,
                None
            ]
        );
        // A roster row: its creation body and look; no journey, no gear.
        let root = root();
        let mut entry = CharacterEntry::load(&root);
        entry
            .create_with_starting_job("Alt".into(), Appearance::Alternate, None)
            .unwrap();
        entry.create("Plain".into()).unwrap();
        drop(entry);
        let before: Vec<_> = std::fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        let front = FrontEnd::new(summary(&root, &HashMap::new()));
        assert_eq!(
            front.entries()[0].lobby_look(),
            LobbyLook {
                appearance: Appearance::Alternate,
                look: Appearance::Alternate.implied_look(),
                outfit: [None; 8],
            }
        );
        let plain = &front.entries()[1];
        assert_eq!(plain.lobby_look().appearance, Appearance::Default);
        assert_eq!(plain.lobby_look().look, plain.profile.look);
        // Any creation look is carried as saved.
        let mut other = plain.clone();
        other.profile.look = Look::new(3, Hair::B, Size::Large).unwrap();
        assert_eq!(other.lobby_look().look, other.profile.look);
        // Reading the roster for the select writes nothing.
        let after: Vec<_> = std::fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(before, after);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn empty_save_dir_offers_new_and_reads_nothing_into_existence() {
        let root = root();
        let front = FrontEnd::new(summary(&root, &HashMap::new()));
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0);
        assert_eq!(front.title_cursor(), NEW);
        let Screen::Title { items, .. } = front.model(None, None).screen else {
            panic!()
        };
        assert_eq!(
            items.iter().map(|i| i.enabled).collect::<Vec<_>>(),
            [false, true, false, true]
        );
        let mut front = front;
        assert_eq!(front.key(Key::Up), Action::None);
        assert_eq!(front.key(Key::Enter), Action::None);
        assert!(front.message.is_some(), "disabled Continue explains itself");
        assert_eq!(front.phase, Phase::Title);
        front.key(Key::Down);
        assert_eq!(front.key(Key::Enter), Action::New);
        front.key(Key::Down);
        front.key(Key::Down);
        front.key(Key::Down);
        assert_eq!(front.title_cursor(), QUIT);
        assert_eq!(front.key(Key::Enter), Action::Quit);
        assert_eq!(front.key(Key::Escape), Action::Quit);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn roster_continue_delete_confirmation_and_mouse_parity() {
        let root = root();
        let mut entry = CharacterEntry::load(&root);
        entry.enter("Explorer".into()).unwrap();
        drop(entry);
        let mut entry = CharacterEntry::load(&root);
        entry
            .create_with_starting_job(
                "Adventurer".into(),
                Appearance::Alternate,
                Some(world_core::jobs::Job::BlackMage),
            )
            .unwrap();
        drop(entry);
        let mut front = FrontEnd::new(summary(&root, &HashMap::new()));
        assert_eq!(names(&front), ["Explorer", "Adventurer"]);
        assert_eq!(front.roster_cursor(), 1, "starts on the selected character");
        assert_eq!(front.entries()[1].row.job, "Black Mage Lv 1");
        assert_eq!(front.entries()[1].row.body, "Hume male");
        assert_eq!(front.entries()[1].row.look, "Face 7A, Medium");
        assert_eq!(front.entries()[1].row.nation, "San d'Oria");
        // No journey: no saved time.
        assert_eq!(front.entries()[1].row.time, None);
        assert!(!front.entries()[1].journey);
        assert_eq!(front.title_cursor(), CONTINUE);
        assert_eq!(front.key(Key::Enter), Action::None);
        assert_eq!(front.phase, Phase::Roster(Purpose::Continue));
        front.key(Key::Up);
        assert_eq!(
            front.key(Key::Enter),
            Action::Continue {
                name: "Explorer".into(),
                journey: false
            }
        );
        assert_eq!(front.key(Key::Escape), Action::None);
        assert_eq!(front.phase, Phase::Title);
        // Mouse: hover moves, click activates.
        assert_eq!(front.pointer(TitleHit::Item(2), false), Action::None);
        assert_eq!(front.title_cursor(), DELETE);
        assert_eq!(front.pointer(TitleHit::Item(2), true), Action::None);
        assert_eq!(front.phase, Phase::Roster(Purpose::Delete));
        assert_eq!(front.pointer(TitleHit::Row(9), true), Action::None);
        assert_eq!(front.pointer(TitleHit::Row(1), true), Action::None);
        assert_eq!(front.phase, Phase::Confirm(1));
        // The default answer is No; Escape and No both cancel.
        assert_eq!(front.key(Key::Enter), Action::None);
        assert_eq!(front.phase, Phase::Roster(Purpose::Delete));
        front.key(Key::Enter);
        front.key(Key::Right);
        assert_eq!(front.key(Key::Escape), Action::None);
        front.key(Key::Enter);
        front.key(Key::Left);
        let action = front.key(Key::Enter);
        assert_eq!(
            action,
            Action::Delete {
                index: 1,
                name: "Adventurer".into()
            }
        );
        // The caller performs the roster operation and refreshes.
        let mut entry = CharacterEntry::load(&root);
        let backup = entry.delete(1).unwrap();
        assert!(backup.join("DELETED.txt").is_file());
        drop(entry);
        front.refresh(summary(&root, &HashMap::new()));
        assert_eq!(names(&front), ["Explorer"]);
        assert_eq!(front.phase, Phase::Roster(Purpose::Delete));
        assert_eq!(front.pointer(TitleHit::Row(0), true), Action::None);
        assert_eq!(
            front.pointer(TitleHit::Yes, true),
            Action::Delete {
                index: 0,
                name: "Explorer".into()
            }
        );
        CharacterEntry::load(&root).delete(0).unwrap();
        front.refresh(summary(&root, &HashMap::new()));
        assert!(front.entries().is_empty());
        assert_eq!(
            front.phase,
            Phase::Title,
            "an empty roster returns to the title"
        );
        // Busy and creation phases ignore title navigation.
        front.busy("Loading");
        assert_eq!(front.key(Key::Enter), Action::None);
        let Screen::Busy(label) = front.model(None, Some("Entering world")).screen else {
            panic!()
        };
        assert_eq!(label, "Entering world");
        front.phase = Phase::Creating;
        let Screen::Panel { heading, lines } = front
            .model(
                Some(vec!["Create Character".into(), "Name: _".into()]),
                None,
            )
            .screen
        else {
            panic!()
        };
        assert_eq!((heading.as_str(), lines.len()), ("Create Character", 1));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn damaged_roster_is_reported_not_rewritten() {
        let root = root();
        std::fs::write(root.join("characters.roster"), b"broken roster").unwrap();
        let front = FrontEnd::new(summary(&root, &HashMap::new()));
        assert!(front.entries().is_empty());
        assert!(front.message.is_some());
        assert_eq!(
            std::fs::read(root.join("characters.roster")).unwrap(),
            b"broken roster"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn owned_creation_walks_the_owned_steps_over_available_choices() {
        let mut front = FrontEnd::new(Summary::default());
        front.begin_create(Appearance::LEGACY_CALIBRATED.to_vec());
        assert_eq!(front.phase, Phase::Creating);
        let screen = |f: &FrontEnd| f.model(Some(vec!["Newcomer".into()]), None).screen;
        // Race: Hume/Elvaan rows are available; Tarutaru, Mithra, Galka are not.
        match screen(&front) {
            Screen::Create {
                step: CreateStep::Race,
                rows,
                ..
            } => assert_eq!(rows, [true, true, true, true, false, false, false, false]),
            other => panic!("{other:?}"),
        }
        // The preview follows the highlighted race; no model keeps the last.
        front.key(Key::Down);
        front.key(Key::Down);
        let create = front.create.as_ref().unwrap();
        assert_eq!(
            create.preview(),
            Some((
                Appearance::ElvaanMale,
                Appearance::ElvaanMale.implied_look()
            ))
        );
        assert_eq!(create.music_track(), 132);
        assert_eq!(create.performer(), (2, 0, 0));
        assert_eq!(create.race, 2);
        assert!(create.shows_preview());
        front.key(Key::Down);
        front.key(Key::Down);
        assert_eq!(front.create.as_ref().unwrap().preview(), None);
        assert_eq!(front.key(Key::Enter), Action::None);
        assert!(front.message.is_some(), "Tarutaru is refused");
        assert_eq!(front.create.as_ref().unwrap().step, CreateStep::Race);
        for _ in 0..4 {
            front.key(Key::Up);
        }
        // Hume male without head caches: only Face 7, whose hair A and B are
        // the two frozen heads (face slot models 12 and 13).
        front.key(Key::Enter);
        match screen(&front) {
            Screen::Create {
                step: CreateStep::Face,
                rows,
                cursor: 6,
                ..
            } => assert_eq!(
                rows,
                [false, false, false, false, false, false, true, false]
            ),
            other => panic!("{other:?}"),
        }
        front.key(Key::Down);
        assert_eq!(front.key(Key::Enter), Action::None, "Face 8 is refused");
        front.key(Key::Up);
        front.key(Key::Enter);
        let create = front.create.as_ref().unwrap();
        assert_eq!(
            create.preview(),
            Some((Appearance::Alternate, Appearance::Alternate.implied_look()))
        );
        assert!(create.shows_preview());
        match screen(&front) {
            Screen::Create {
                step: CreateStep::Hair,
                rows,
                cursor: 0,
                ..
            } => assert_eq!(rows, [true, true]),
            other => panic!("{other:?}"),
        }
        front.key(Key::Down);
        assert_eq!(
            front.create.as_ref().unwrap().preview(),
            Some((Appearance::Default, Appearance::Default.implied_look()))
        );
        front.key(Key::Enter);
        // Size: starts on Medium; every size is a root scale.
        match screen(&front) {
            Screen::Create {
                step: CreateStep::Size,
                rows,
                cursor: 1,
                ..
            } => assert_eq!(rows, [true, true, true]),
            other => panic!("{other:?}"),
        }
        front.key(Key::Down);
        assert_eq!(
            front.create.as_ref().unwrap().preview().unwrap().1.size(),
            world_core::appearance::Size::Large
        );
        front.key(Key::Enter);
        // Job: Up from Warrior wraps to Thief.
        front.key(Key::Up);
        front.key(Key::Enter);
        // Name precedes Nation, as in the original.
        assert_eq!(front.create.as_ref().unwrap().step, CreateStep::Name);
        assert!(front.create.as_ref().unwrap().shows_preview());
        front.key(Key::Enter);
        // Nation: San d'Oria; the banner follows the nation row. The
        // original turns the 3D preview off from here.
        assert!(!front.create.as_ref().unwrap().shows_preview());
        assert_eq!(front.create.as_ref().unwrap().music_track(), 120);
        match screen(&front) {
            Screen::Create {
                step: CreateStep::Nation,
                rows,
                nation: 0,
                ..
            } => assert_eq!(rows, [true, false, false]),
            other => panic!("{other:?}"),
        }
        front.key(Key::Enter);
        assert_eq!(front.create.as_ref().unwrap().step, CreateStep::Confirm);
        assert!(!front.create.as_ref().unwrap().shows_preview());
        // Confirm defaults to Yes; No returns to the nation; Esc walks back.
        assert_eq!(
            front.key(Key::Enter),
            Action::Create {
                appearance: Appearance::Default,
                look: Look::new(
                    6,
                    world_core::appearance::Hair::B,
                    world_core::appearance::Size::Large
                )
                .unwrap(),
                job: Job::Thief,
                nation: Campaign::SanDoria,
            }
        );
        match front.model(Some(vec!["Newcomer".into()]), None).screen {
            Screen::Create { summary, .. } => {
                assert_eq!(summary[1], "Hume male | Face 7B | Large")
            }
            other => panic!("{other:?}"),
        }
        front.key(Key::Left);
        front.key(Key::Enter);
        assert_eq!(front.create.as_ref().unwrap().step, CreateStep::Nation);
        for _ in 0..6 {
            front.key(Key::Escape);
        }
        assert_eq!(front.create.as_ref().unwrap().step, CreateStep::Race);
        assert_eq!(front.key(Key::Escape), Action::CancelCreate);
        assert_eq!(front.phase, Phase::Title);
        assert!(front.create.is_none());
        // A pending request shows the busy screen.
        front.begin_create(vec![Appearance::Default]);
        assert!(matches!(
            front.model(None, Some("Creating character...")).screen,
            Screen::Busy(_)
        ));
        // Clicks: a row moves the cursor; clicking it advances.
        front.pointer(TitleHit::Row(0), true);
        assert_eq!(front.create.as_ref().unwrap().step, CreateStep::Face);
    }
    #[test]
    fn owned_creation_offers_every_face_hair_and_size_with_head_caches() {
        use world_core::appearance::{Hair, Size};
        let mut front = FrontEnd::new(Summary::default());
        front.begin_create_with_heads(Appearance::ALL.to_vec(), BodyKey::ALL.to_vec());
        let screen = |f: &FrontEnd| f.model(Some(vec!["Newcomer".into()]), None).screen;
        let rows = |f: &FrontEnd| match screen(f) {
            Screen::Create { rows, .. } => rows,
            other => panic!("{other:?}"),
        };
        assert_eq!(rows(&front), [true; 8]);
        // Galka, Face 5, hair B, Large.
        for _ in 0..7 {
            front.key(Key::Down);
        }
        front.key(Key::Enter);
        assert_eq!(rows(&front), [true; 8]);
        assert_eq!(front.create.as_ref().unwrap().face, 0, "Face 1 first");
        for _ in 0..4 {
            front.key(Key::Down);
        }
        front.key(Key::Enter);
        assert_eq!(rows(&front), [true, true]);
        front.key(Key::Down);
        assert_eq!(
            front.create.as_ref().unwrap().preview(),
            Some((
                Appearance::Galka,
                Look::new(4, Hair::B, Size::Medium).unwrap()
            ))
        );
        assert_eq!(front.create.as_ref().unwrap().performer(), (7, 4, 1));
        front.key(Key::Enter);
        assert_eq!(rows(&front), [true; 3]);
        front.key(Key::Down);
        for _ in 0..4 {
            front.key(Key::Enter);
        }
        assert_eq!(
            front.key(Key::Enter),
            Action::Create {
                appearance: Appearance::Galka,
                look: Look::new(4, Hair::B, Size::Large).unwrap(),
                job: Job::Warrior,
                nation: Campaign::SanDoria,
            }
        );
        // Hume male Face 8 hair A, Small: a separate head on the Default body.
        front.begin_create_with_heads(Appearance::ALL.to_vec(), BodyKey::ALL.to_vec());
        front.key(Key::Enter);
        for _ in 0..7 {
            front.key(Key::Down);
        }
        front.key(Key::Enter);
        front.key(Key::Enter);
        front.key(Key::Up);
        for _ in 0..4 {
            front.key(Key::Enter);
        }
        assert_eq!(
            front.key(Key::Enter),
            Action::Create {
                appearance: Appearance::Default,
                look: Look::new(7, Hair::A, Size::Small).unwrap(),
                job: Job::Warrior,
                nation: Campaign::SanDoria,
            }
        );
        // Only the bodies with head caches offer other faces.
        front.begin_create_with_heads(Appearance::ALL.to_vec(), vec![BodyKey::Galka]);
        front.key(Key::Enter);
        assert_eq!(
            rows(&front),
            [false, false, false, false, false, false, true, false]
        );
    }
    #[test]
    fn lobby_config_opens_settings_and_returns_to_the_title() {
        use crate::settings::{Settings, VERSION};
        let root = root();
        let mut front = FrontEnd::new(summary(&root, &HashMap::new()));
        front.set_settings(
            Settings::default(),
            Some(format!(
                "settings.toml is version {}; using default settings.",
                VERSION + 1
            )),
        );
        // Config sits between Delete and Quit on the title cursor (re854).
        let Screen::Title { items, config, .. } = front.model(None, None).screen else {
            panic!()
        };
        assert_eq!((items.len(), config), (4, true));
        assert_eq!(front.title_cursor(), NEW);
        front.key(Key::Down);
        assert_eq!(
            front.key_with_sound(Key::Down),
            (Action::None, Some(UiSound::Cursor))
        );
        assert_eq!(front.title_cursor(), CONFIG);
        let (action, sound) = front.key_with_sound(Key::Enter);
        assert_eq!((action, sound), (Action::None, Some(UiSound::Confirm)));
        assert_eq!(front.phase, Phase::Settings);
        let Screen::Settings(modal) = front.model(None, None).screen else {
            panic!("settings screen")
        };
        let Modal::Settings { status, page, .. } = *modal else {
            panic!("settings screen")
        };
        assert_eq!(page, 0);
        assert!(status.contains("using default settings"), "{status}");
        // Raw keys: Tab to Audio, Left lowers master and asks to apply.
        assert_eq!(
            front.settings_key(winit::keyboard::KeyCode::Tab),
            (Action::None, Some(UiSound::Cursor))
        );
        let (action, sound) = front.settings_key(winit::keyboard::KeyCode::ArrowLeft);
        assert_eq!(sound, Some(UiSound::Confirm));
        let Action::ApplySettings(applied) = action else {
            panic!("{action:?}")
        };
        assert_eq!(applied.audio.master, 95);
        // Pointer parity: a click on the close button returns to the title.
        let hit = TitleHit::Game(Hit::SettingsClose);
        assert_eq!(
            front.pointer_with_sound(hit, true),
            (Action::None, Some(UiSound::Cancel))
        );
        assert_eq!(front.phase, Phase::Title);
        // Reopened, the window shows the applied settings and no old notice.
        front.key(Key::Enter);
        front.settings_key(winit::keyboard::KeyCode::PageDown);
        let Screen::Settings(modal) = front.model(None, None).screen else {
            panic!()
        };
        let Modal::Settings { rows, status, .. } = *modal else {
            panic!()
        };
        assert_eq!(rows[0].value, "95%");
        assert!(!status.contains("using default settings"));
        // Esc on the window is Back, never Quit.
        assert_eq!(front.key(Key::Escape), Action::None);
        assert_eq!(front.phase, Phase::Title);
        assert_eq!(
            std::fs::read_dir(&root).unwrap().count(),
            0,
            "nothing written"
        );
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn roster_keys_wrap_and_hints_follow_the_pad() {
        // re886: the select list wraps at both ends like the title menu.
        assert_eq!(roster_step(0, 3, false), 2);
        assert_eq!(roster_step(2, 3, true), 0);
        assert_eq!(roster_step(1, 3, true), 2);
        assert_eq!(roster_step(1, 3, false), 0);
        assert_eq!(
            roster_step(5, 3, true),
            0,
            "an out-of-range cursor clamps first"
        );
        assert_eq!(roster_step(0, 0, true), 0);
        assert_eq!(roster_step(0, 1, true), 0);
        let root = root();
        let mut entry = CharacterEntry::load(&root);
        for name in ["Alpha", "Bravo", "Charlie"] {
            entry
                .create_with_starting_job(name.into(), Appearance::Default, Some(Job::Warrior))
                .unwrap();
        }
        drop(entry);
        let mut front = FrontEnd::new(summary(&root, &HashMap::new()));
        front.key(Key::Enter);
        assert_eq!(front.phase, Phase::Roster(Purpose::Continue));
        assert_eq!(front.roster_cursor(), 2);
        // Left and Right turn the model and leave the list alone.
        assert_eq!(front.key(Key::Left), Action::TurnModel { right: false });
        let (action, sound) = front.key_with_sound(Key::Right);
        assert_eq!(action, Action::TurnModel { right: true });
        assert_eq!(sound, Some(UiSound::Cursor));
        assert_eq!(front.roster_cursor(), 2);
        front.key(Key::Down);
        assert_eq!(front.roster_cursor(), 0, "Down from the last row wraps");
        front.key(Key::Up);
        assert_eq!(front.roster_cursor(), 2, "Up from the first row wraps");
        assert!(front.model(None, None).hint.starts_with("Up/Down"));
        front.set_pad(true);
        assert_eq!(
            front.model(None, None).hint,
            "D-pad choose | A play | B back"
        );
        // The confirmation carries the roster and the row asked about.
        front.key(Key::Escape);
        front.title_cursor = DELETE;
        front.key(Key::Enter);
        front.key(Key::Up);
        front.key(Key::Enter);
        match front.model(None, None).screen {
            Screen::Confirm {
                rows, cursor, yes, ..
            } => {
                assert_eq!(rows.len(), 3);
                assert_eq!((cursor, yes), (1, false));
            }
            other => panic!("expected the delete confirmation, got {other:?}"),
        }
        assert_eq!(
            front.model(None, None).hint,
            "D-pad choose | A confirm | B cancel"
        );
        // Local-time labels keep the stamp's shape.
        let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_795_000_000);
        assert_eq!(stamp_label(t, 0, " UTC"), "2026-11-18 11:06 UTC");
        assert_eq!(stamp_label(t, -7 * 3600, ""), "2026-11-18 04:06");
        std::fs::remove_dir_all(&root).ok();
    }
    #[test]
    fn title_keys_walk_the_menu_in_on_screen_order() {
        // re854: Select, Create, Delete, Config, Back, one entry per key,
        // wrapping both ways; Enter on the third Down opens Config.
        let root = root();
        let mut front = FrontEnd::new(summary(&root, &HashMap::new()));
        front.title_cursor = CONTINUE;
        let mut down = vec![front.title_cursor()];
        for _ in 0..5 {
            front.key(Key::Down);
            down.push(front.title_cursor());
        }
        assert_eq!(down, [CONTINUE, NEW, DELETE, CONFIG, QUIT, CONTINUE]);
        let mut up = vec![front.title_cursor()];
        for _ in 0..5 {
            front.key(Key::Up);
            up.push(front.title_cursor());
        }
        assert_eq!(up, [CONTINUE, QUIT, CONFIG, DELETE, NEW, CONTINUE]);
        for _ in 0..3 {
            front.key(Key::Down);
        }
        assert_eq!(front.title_cursor(), CONFIG);
        assert_eq!(front.key(Key::Enter), Action::None);
        assert_eq!(front.phase, Phase::Settings);
        // Mouse indices are unchanged: Item(3) is Quit, Item(4) Config.
        front.phase = Phase::Title;
        assert_eq!(front.pointer(TitleHit::Item(4), false), Action::None);
        assert_eq!(front.title_cursor(), CONFIG);
        assert_eq!(front.pointer(TitleHit::Item(3), true), Action::Quit);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn interface_sounds_follow_what_each_input_did() {
        let root = root();
        let mut front = FrontEnd::new(summary(&root, &HashMap::new()));
        // Disabled Continue: the cursor moves, Enter is refused.
        assert_eq!(
            front.key_with_sound(Key::Up),
            (Action::None, Some(UiSound::Cursor))
        );
        assert_eq!(
            front.key_with_sound(Key::Enter),
            (Action::None, Some(UiSound::Error))
        );
        assert_eq!(front.key_with_sound(Key::Other), (Action::None, None));
        front.key_with_sound(Key::Down);
        assert_eq!(
            front.key_with_sound(Key::Enter),
            (Action::New, Some(UiSound::Confirm))
        );
        assert_eq!(
            front.key_with_sound(Key::Escape),
            (Action::Quit, Some(UiSound::Cancel))
        );
        // Owned creation: moving, choosing, backing out.
        front.begin_create(vec![Appearance::Default]);
        let (_, s) = front.key_with_sound(Key::Enter);
        assert_eq!(s, Some(UiSound::Confirm));
        let (_, s) = front.key_with_sound(Key::Escape);
        assert_eq!(s, Some(UiSound::Cancel));
        let (action, s) = front.key_with_sound(Key::Escape);
        assert_eq!((action, s), (Action::CancelCreate, Some(UiSound::Cancel)));
        // Hovering the item already under the cursor is silent.
        let cursor = front.title_cursor();
        assert_eq!(
            front.pointer_with_sound(TitleHit::Item(cursor), false).1,
            None
        );
        assert_eq!(
            front
                .pointer_with_sound(TitleHit::Item((cursor + 1) % MENU.len()), false)
                .1,
            Some(UiSound::Cursor)
        );
    }
}
