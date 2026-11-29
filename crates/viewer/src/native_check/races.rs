//! Stage S3p `--verify-races`: create, enter, walk, emote, engage, swing,
//! stow, rest, save and Continue each original-avatar body (Tarutaru male,
//! Tarutaru female, Mithra, Galka) through ordinary play input in the
//! catalog's first area. The area's content must offer race attributes
//! (revision two) and hostile enemies; the registry must hold the bodies.
use super::*;
use asset_cache::{character::Gesture, character::Locomotion, original_armory::Stance};
use world_core::{appearance::Appearance, emote::Kind, practice::Outcome};

const RACES: [(Appearance, &str, [&str; 9]); 4] = [
    (
        Appearance::TarutaruMale,
        "RaceTarum",
        [
            "race-tarutaru-male-entered.png",
            "race-tarutaru-male-walk.png",
            "race-tarutaru-male-wave.png",
            "race-tarutaru-male-bow.png",
            "race-tarutaru-male-cheer.png",
            "race-tarutaru-male-swing.png",
            "race-tarutaru-male-stow.png",
            "race-tarutaru-male-rest.png",
            "race-tarutaru-male-continued.png",
        ],
    ),
    (
        Appearance::TarutaruFemale,
        "RaceTaruf",
        [
            "race-tarutaru-female-entered.png",
            "race-tarutaru-female-walk.png",
            "race-tarutaru-female-wave.png",
            "race-tarutaru-female-bow.png",
            "race-tarutaru-female-cheer.png",
            "race-tarutaru-female-swing.png",
            "race-tarutaru-female-stow.png",
            "race-tarutaru-female-rest.png",
            "race-tarutaru-female-continued.png",
        ],
    ),
    (
        Appearance::Mithra,
        "RaceMithra",
        [
            "race-mithra-entered.png",
            "race-mithra-walk.png",
            "race-mithra-wave.png",
            "race-mithra-bow.png",
            "race-mithra-cheer.png",
            "race-mithra-swing.png",
            "race-mithra-stow.png",
            "race-mithra-rest.png",
            "race-mithra-continued.png",
        ],
    ),
    (
        Appearance::Galka,
        "RaceGalka",
        [
            "race-galka-entered.png",
            "race-galka-walk.png",
            "race-galka-wave.png",
            "race-galka-bow.png",
            "race-galka-cheer.png",
            "race-galka-swing.png",
            "race-galka-stow.png",
            "race-galka-rest.png",
            "race-galka-continued.png",
        ],
    ),
];
const ENTERED: usize = 0;
const WALK: usize = 1;
const WAVE: usize = 2;
const BOW: usize = 3;
const CHEER: usize = 4;
const SWING: usize = 5;
const STOW: usize = 6;
const REST: usize = 7;
const CONTINUED: usize = 8;

pub(super) struct RaceCheck {
    pub(super) race: usize,
    pub(super) stage: u8,
    entry: EntryCheck,
    frame: u64,
    start: Vec3,
    walk_target: Vec3,
    seen: bool,
    drew: bool,
    presses: u8,
    target: Option<u32>,
    saved: Option<save::Snapshot>,
    disk: Vec<u8>,
    proven: Vec<String>,
    /// Gate S4f: the owned-HUD menu checks ran (first body, cache only).
    hud_field: bool,
    hud_fight: bool,
}

/// Gate S4f: whether the owned HUD is drawn, the open HUD menu and whether
/// the full log is open.
fn owned_hud(app: &App) -> (bool, Option<(ui::field::MenuKind, usize)>, bool) {
    let Some(Mode::Play { state, hud, .. }) = &app.mode else {
        return (false, None, false);
    };
    let f = state.field_hud("check");
    (
        hud.field_art_active(),
        // A confirmed entry's pressed afterimage is not an open menu.
        f.menu.filter(|m| !m.pressed).map(|m| (m.kind, m.focus)),
        f.full_log,
    )
}

/// What the player body presents.
struct Presented {
    appearance: Appearance,
    original: bool,
    gesture: Option<Gesture>,
    locomotion: Locomotion,
    stance: Option<Stance>,
    resting: bool,
    /// The presented armament's bank has draw/stow routines (the
    /// bare-handed bank has none: it goes straight to its stance).
    draws: bool,
}

impl Check {
    pub fn enable_races(&mut self) {
        self.races = Some(Box::new(RaceCheck {
            race: 0,
            stage: 0,
            entry: EntryCheck {
                stage: 0,
                frame: 0,
                started: Instant::now(),
                before: None,
                saved: None,
                disk: Vec::new(),
                pending_frames: 0,
                lookup_frames: 0,
            },
            frame: 0,
            start: Vec3::ZERO,
            walk_target: Vec3::ZERO,
            seen: false,
            drew: false,
            presses: 0,
            target: None,
            saved: None,
            disk: Vec::new(),
            proven: Vec::new(),
            hud_field: false,
            hud_fight: false,
        }));
        self.note("route=races; Tarutaru male/female, Mithra and Galka: ordinary creation (roster draft), entry, walking, V Wave, B Bow, typed /cheer, Tab+C engage, auto-attack swing, C stow, victory, H rest, P+F5 save and fresh-worker Continue".into());
    }
    fn presented_body(app: &App) -> Result<Presented, String> {
        let Some(Mode::Play {
            animation: Some(animation),
            ..
        }) = &app.mode
        else {
            return Err("Race route has no player body".into());
        };
        Ok(Presented {
            appearance: animation.appearance(),
            original: animation.character().is_original(),
            gesture: animation.gesture(),
            locomotion: animation.locomotion(),
            stance: animation.stance(),
            draws: animation.armament().is_some_and(|a| {
                animation.character().stance_ticks(a, true).is_some()
                    && animation.character().stance_ticks(a, false).is_some()
            }),
            resting: animation.act().is_some_and(|(act, _, _)| {
                matches!(
                    act,
                    asset_cache::original_states::Act::RestStart
                        | asset_cache::original_states::Act::RestEnd
                )
            }),
        })
    }
    pub(super) fn advance_races(
        &mut self,
        app: &mut App,
        route: &mut RaceCheck,
    ) -> Result<(), String> {
        let (appearance, name, captures) = RACES[route.race];
        let Some(Mode::Play {
            state,
            save,
            session,
            ..
        }) = &app.mode
        else {
            return Ok(());
        };
        if state.storage_pending() || (session.pending() && route.stage != 1 && route.stage != 16) {
            return Ok(());
        }
        let snapshot = state.snapshot(save.zone);
        let moving = state.moving;
        match route.stage {
            0 => {
                if self.capture.is_some() || !app.focused {
                    return Ok(());
                }
                if app.world_menu_open() {
                    Self::key(app, KeyCode::Escape)?;
                }
                if route.race > 0 {
                    Self::key(app, KeyCode::KeyN)?;
                }
                app.press_key(None, false, Some(name));
                for _ in 0..=Appearance::ALL.len() {
                    let Some(Mode::Play { session, .. }) = &app.mode else {
                        unreachable!()
                    };
                    if session.appearance() == appearance {
                        break;
                    }
                    Self::key(app, KeyCode::ArrowRight)?;
                }
                let Some(Mode::Play { session, .. }) = &app.mode else {
                    unreachable!()
                };
                if session.appearance() != appearance {
                    return Err(format!(
                        "{appearance:?} is not offered by this catalog's creation: {:?}",
                        session.lines()
                    ));
                }
                let mut entry = std::mem::replace(
                    &mut route.entry,
                    EntryCheck {
                        stage: 0,
                        frame: 0,
                        started: Instant::now(),
                        before: None,
                        saved: None,
                        disk: Vec::new(),
                        pending_frames: 0,
                        lookup_frames: 0,
                    },
                );
                self.entry_begin(app, &mut entry, KeyCode::Enter)?;
                route.entry = entry;
                route.stage = 1;
            }
            1 => {
                let label = if route.race == 0 { "entry" } else { "creation" };
                let mut entry = std::mem::replace(&mut route.entry, Self::blank_entry());
                let pending = self.entry_pending(app, &mut entry, label);
                route.entry = entry;
                if pending? {
                    return Ok(());
                }
                let Some(Mode::Play { session, .. }) = &app.mode else {
                    unreachable!()
                };
                if !session.playing
                    || session.name() != Some(name)
                    || session.appearance() != appearance
                    || session.profiles.len() != route.race + 1
                {
                    return Err(format!(
                        "{appearance:?} creation/entry failed: {:?}",
                        session.lines()
                    ));
                }
                self.entry_confirmed(&route.entry, label)?;
                app.focused = true;
                app.sync_host();
                route.frame = self.frames;
                route.stage = 19;
            }
            19 => {
                // The world publishes the selected body on a presented frame.
                let body = Self::presented_body(app)?;
                if body.appearance != appearance || !body.original || body.stance.is_none() {
                    if self.frames > route.frame + 240 {
                        return Err(format!(
                            "{appearance:?} entered without its original-clip body and armory ({:?} original={})",
                            body.appearance, body.original
                        ));
                    }
                    return Ok(());
                }
                // The starter weapon (X) gives the body its draw/stow routine;
                // the bare-handed bank has none.
                Self::key(app, KeyCode::KeyX)?;
                route.presses = 1;
                route.frame = self.frames;
                route.stage = 21;
            }
            21 => {
                let weapon = state.inventory.weapon;
                if weapon.is_none() {
                    // X cycles the owned weapons and bare hands.
                    if self.frames > route.frame + 3 && route.presses < 4 {
                        route.presses += 1;
                        route.frame = self.frames;
                        Self::key(app, KeyCode::KeyX)?;
                        return Ok(());
                    }
                    if self.frames > route.frame + 120 {
                        return Err(format!(
                            "{appearance:?} X did not equip the starter weapon: {:?}",
                            state.interaction_lines()
                        ));
                    }
                    return Ok(());
                }
                route.proven.push(format!("weapon={weapon:?}"));
                route.start = snapshot.position.into();
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                let yaw = state.yaw;
                route.walk_target = route.start + Vec3::new(-yaw.sin(), 0., -yaw.cos()) * 8.;
                route.seen = false;
                route.frame = self.frames;
                self.capture = Some(captures[ENTERED]);
                route.stage = 2;
            }
            2 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                let body = Self::presented_body(app)?;
                if matches!(body.locomotion, Locomotion::Walk | Locomotion::Run) && !route.seen {
                    route.seen = true;
                    self.capture = Some(captures[WALK]);
                }
                let walked = Vec3::from(snapshot.position).distance(route.start);
                let arrived = Self::walk(app, route.walk_target, 0.5)?;
                let stalled = self.frames > route.frame + 600 && walked > 2.;
                if (arrived || stalled) && !moving {
                    app.keys.remove(&KeyCode::KeyW);
                    if !route.seen || walked < 2. {
                        return Err(format!(
                            "{appearance:?} walk not presented (walked {walked:.2})"
                        ));
                    }
                    route.proven.push(format!("walk={walked:.1}"));
                    route.stage = 3;
                }
            }
            3 => {
                if self.capture.is_some() || moving {
                    return Ok(());
                }
                if route.race == 0 && !route.hud_field && owned_hud(app).0 {
                    route.stage = 40;
                    return Ok(());
                }
                app.keys.clear();
                Self::key(app, KeyCode::KeyV)?;
                self.expect_emote(app, Kind::Wave)?;
                route.seen = false;
                route.frame = self.frames;
                route.stage = 4;
            }
            4..=6 => {
                let (kind, capture) = match route.stage {
                    4 => (Kind::Wave, captures[WAVE]),
                    5 => (Kind::Bow, captures[BOW]),
                    _ => (Kind::Cheer, captures[CHEER]),
                };
                let expected = match kind {
                    Kind::Wave => Gesture::Wave,
                    Kind::Bow => Gesture::Bow,
                    other => Gesture::Emote(other),
                };
                let body = Self::presented_body(app)?;
                if !route.seen && body.gesture == Some(expected) && self.frames > route.frame + 30 {
                    route.seen = true;
                    self.capture = Some(capture);
                }
                if state.emote.is_some() || self.capture.is_some() {
                    return Ok(());
                }
                if !route.seen {
                    return Err(format!("{appearance:?} {kind:?} gesture not presented"));
                }
                route.proven.push(format!("{}=presented", kind.label()));
                route.seen = false;
                route.frame = self.frames;
                match route.stage {
                    4 => {
                        Self::key(app, KeyCode::KeyB)?;
                        self.expect_emote(app, Kind::Bow)?;
                        route.stage = 5;
                    }
                    5 => {
                        // Stage S3p: a typed chat emote.
                        Self::key(app, KeyCode::KeyT)?;
                        app.press_key(None, false, Some("/cheer"));
                        Self::key(app, KeyCode::Enter)?;
                        self.expect_emote(app, Kind::Cheer)?;
                        route.stage = 6;
                    }
                    _ => route.stage = 7,
                }
            }
            7 => {
                let area = state
                    .area
                    .as_ref()
                    .ok_or("Race route area lacks a population")?;
                let catalog = world_core::enemies::builtin()?;
                let here = Vec3::from(snapshot.position);
                let mut best: Option<(u8, f32, u32)> = None;
                for actor in area.actors() {
                    if actor.role != world_core::area::Role::Hostile
                        || !state.area_combat.available(actor.id)
                    {
                        continue;
                    }
                    let Ok(definition) = catalog.actor(actor.id) else {
                        continue;
                    };
                    let Some(npc) = state.npcs.iter().find(|n| n.id == actor.id) else {
                        continue;
                    };
                    let key = (definition.level, npc.position.distance(here), actor.id);
                    if best.is_none_or(|b| (key.0, key.1) < (b.0, b.1)) {
                        best = Some(key);
                    }
                }
                let (level, _, id) = best.ok_or("Race route area has no available hostile")?;
                if level > 3 {
                    return Err(format!("Race route weakest hostile is level {level}"));
                }
                route.target = Some(id);
                route.frame = self.frames;
                route.stage = 8;
            }
            8 => {
                let id = route.target.unwrap();
                let position = Self::npc(app, id)?;
                if Self::walk(app, position, 1.6)? && !moving {
                    Self::area_target(app, id)?;
                    Self::key(app, KeyCode::KeyC)?;
                    let Some(Mode::Play { state, .. }) = &app.mode else {
                        unreachable!()
                    };
                    if state.practice.is_none_or(|r| {
                        !r.active() || r.opponent != world_core::practice::Opponent::Area(id)
                    }) {
                        return Err(format!("{appearance:?} C engage failed"));
                    }
                    route.seen = false;
                    route.drew = false;
                    route.stage = 9;
                }
            }
            9 => {
                if snapshot.health.hp == 0 {
                    return Err(format!("{appearance:?} fell before swinging"));
                }
                let body = Self::presented_body(app)?;
                route.drew |= matches!(body.stance, Some(Stance::Drawing(_)));
                if matches!(body.stance, Some(Stance::Engaged))
                    && body.gesture == Some(Gesture::Strike)
                {
                    if body.draws && !route.drew {
                        return Err(format!("{appearance:?} engaged without its draw routine"));
                    }
                    self.capture = Some(captures[SWING]);
                    route.proven.push(if body.draws {
                        "engage=draw+battle".into()
                    } else {
                        format!(
                            "engage=battle(armament {:?} bank has no draw routine)",
                            Self::armament(app)
                        )
                    });
                    route.proven.push("swing=presented".into());
                    route.stage = 10;
                } else if snapshot.practice.is_some_and(|r| !r.active()) {
                    return Err(format!("{appearance:?} fight ended before a swing"));
                }
            }
            10 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                if route.race == 0 && !route.hud_fight && owned_hud(app).0 {
                    // Gate S4f: Enter while engaged opens `attackmo`.
                    Self::key(app, KeyCode::Enter)?;
                    let (_, menu, _) = owned_hud(app);
                    if menu.map(|m| m.0) != Some(ui::field::MenuKind::Attack) {
                        return Err(format!("Engaged Enter opened {menu:?}, not attackmo"));
                    }
                    self.capture = Some("hud-attack-menu.png");
                    route.stage = 44;
                    return Ok(());
                }
                if state.auto_attack.is_some() {
                    Self::key(app, KeyCode::KeyC)?;
                }
                route.seen = false;
                route.stage = 11;
            }
            11 => {
                if snapshot.health.hp == 0 {
                    return Err(format!("{appearance:?} fell while stowing"));
                }
                let body = Self::presented_body(app)?;
                let stowing = if body.draws {
                    matches!(body.stance, Some(Stance::Stowing(_)))
                } else {
                    matches!(body.stance, Some(Stance::Sheathed))
                };
                if !route.seen && stowing {
                    route.seen = true;
                    self.capture = Some(captures[STOW]);
                }
                if route.seen
                    && self.capture.is_none()
                    && matches!(body.stance, Some(Stance::Sheathed))
                {
                    route.proven.push(if body.draws {
                        "stow=routine".into()
                    } else {
                        "stow=sheathed(no stow routine)".into()
                    });
                    if snapshot.practice.is_some_and(|r| r.active()) {
                        let id = route.target.unwrap();
                        Self::area_target(app, id)?;
                        Self::key(app, KeyCode::KeyC)?;
                    }
                    route.stage = 12;
                } else if !route.seen && snapshot.practice.is_some_and(|r| !r.active()) {
                    // The fight can end in the same moment.
                    if !matches!(body.stance, Some(Stance::Stowing(_) | Stance::Sheathed)) {
                        return Ok(());
                    }
                }
            }
            40 => {
                // Gate S4f: the main menu on Numpad -, its own nav, Escape.
                Self::key(app, KeyCode::NumpadSubtract)?;
                let (_, menu, _) = owned_hud(app);
                if menu.map(|m| m.0) != Some(ui::field::MenuKind::Main) {
                    return Err(format!("Numpad - opened {menu:?}, not menuwind"));
                }
                self.capture = Some("hud-main-menu.png");
                route.stage = 41;
            }
            41 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                let before = owned_hud(app).1;
                Self::key(app, KeyCode::ArrowDown)?;
                let after = owned_hud(app).1;
                if before.map(|m| m.1) == after.map(|m| m.1) {
                    return Err(format!("Main menu cursor did not move: {after:?}"));
                }
                // Gate S4g: Right turns to the social page.
                Self::key(app, KeyCode::ArrowRight)?;
                let (_, menu, _) = owned_hud(app);
                if menu.map(|m| m.0) != Some(ui::field::MenuKind::Social) {
                    return Err(format!("Main menu Right opened {menu:?}, not socialme"));
                }
                self.capture = Some("hud-social-menu.png");
                route.stage = 45;
            }
            45 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::ArrowLeft)?;
                let (_, menu, _) = owned_hud(app);
                if menu.map(|m| m.0) != Some(ui::field::MenuKind::Main) {
                    return Err(format!("Social menu Left opened {menu:?}, not menuwind"));
                }
                Self::key(app, KeyCode::Escape)?;
                if owned_hud(app).1.is_some() {
                    return Err("Escape did not close the main menu".into());
                }
                Self::key(app, KeyCode::Enter)?;
                let (_, menu, _) = owned_hud(app);
                if menu.map(|m| m.0) != Some(ui::field::MenuKind::Normal) {
                    return Err(format!("Field Enter opened {menu:?}, not normalmo"));
                }
                self.capture = Some("hud-command-menu.png");
                route.stage = 42;
            }
            42 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::Escape)?;
                Self::key(app, KeyCode::NumpadAdd)?;
                Self::key(app, KeyCode::Enter)?;
                let (_, menu, full) = owned_hud(app);
                if menu.is_some() || !full {
                    return Err(format!(
                        "Log focus + Enter did not open the full log ({menu:?})"
                    ));
                }
                self.capture = Some("hud-full-log.png");
                route.stage = 43;
            }
            43 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::Escape)?;
                if owned_hud(app).2 {
                    return Err("Escape did not close the full log".into());
                }
                route
                    .proven
                    .push("hud=menuwind+socialme+normalmo+fulllog".into());
                route.hud_field = true;
                route.stage = 3;
            }
            44 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::Escape)?;
                if owned_hud(app).1.is_some() {
                    return Err("Escape did not close attackmo".into());
                }
                route.proven.push("hud=attackmo".into());
                route.hud_fight = true;
                route.stage = 10;
            }
            12 => {
                let round = snapshot.practice.ok_or("Race route lost its fight")?;
                match round.outcome {
                    Outcome::Active => {
                        if snapshot.health.hp == 0 {
                            return Err(format!("{appearance:?} was defeated"));
                        }
                        // Gate S4a: real weapons add the draw/stow routines
                        // to the route's timing, so the even-match fight
                        // ends differently; ordinary play drinks a salve.
                        if snapshot.health.hp < 40
                            && state
                                .inventory
                                .count(world_core::inventory::Item::TrainingSalve)
                                > 0
                            && self.frames > route.frame + 90
                        {
                            route.frame = self.frames;
                            Self::key(app, KeyCode::Digit1)?;
                            return Ok(());
                        }
                        if state.auto_attack.is_none() {
                            let id = route.target.unwrap();
                            let position = Self::npc(app, id)?;
                            if Self::walk(app, position, 1.6)? && !moving {
                                Self::area_target(app, id)?;
                                Self::key(app, KeyCode::KeyC)?;
                            }
                        }
                    }
                    Outcome::Won => {
                        app.keys.clear();
                        if state.auto_attack.is_some() {
                            Self::key(app, KeyCode::KeyC)?;
                        }
                        Self::key(app, KeyCode::Backspace)?;
                        route.proven.push("victory=won".into());
                        route.frame = self.frames;
                        route.stage = 13;
                    }
                    other => return Err(format!("{appearance:?} fight ended {other:?}")),
                }
            }
            13 => {
                if moving || self.frames < route.frame + 30 {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyH)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.snapshot(save.zone).health.resting.is_none() {
                    return Err(format!("{appearance:?} H rest refused after victory"));
                }
                route.seen = false;
                route.frame = self.frames;
                route.stage = 14;
            }
            14 => {
                let body = Self::presented_body(app)?;
                if !route.seen && body.resting && self.frames > route.frame + 40 {
                    route.seen = true;
                    self.capture = Some(captures[REST]);
                    route.frame = self.frames;
                }
                if route.seen && self.capture.is_none() && self.frames > route.frame + 60 {
                    if snapshot.health.resting.is_some() {
                        Self::key(app, KeyCode::KeyH)?;
                    }
                    route.proven.push("rest=presented".into());
                    route.frame = self.frames;
                    route.stage = 15;
                } else if !route.seen && self.frames > route.frame + 600 {
                    return Err(format!("{appearance:?} rest routine not presented"));
                }
            }
            15 => {
                if self.frames < route.frame + 60 || snapshot.health.resting.is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                let saved = state.snapshot(save.zone);
                if state.saved_record(save)? != saved {
                    return Err(format!("{appearance:?} save differs from the live state"));
                }
                route.disk = std::fs::read(state.save_path().ok_or("Missing race journal")?)
                    .map_err(|e| e.to_string())?;
                route.saved = Some(saved);
                app.focused = false;
                app.sync_host();
                self.reconnect_entry(app)?;
                app.focused = true;
                app.sync_host();
                let mut entry = std::mem::replace(&mut route.entry, Self::blank_entry());
                let begun = self.entry_begin(app, &mut entry, KeyCode::F9);
                route.entry = entry;
                begun?;
                route.stage = 16;
            }
            16 => {
                let mut entry = std::mem::replace(&mut route.entry, Self::blank_entry());
                let pending = self.entry_pending(app, &mut entry, "continue");
                route.entry = entry;
                if pending? {
                    return Ok(());
                }
                let Some(Mode::Play {
                    state,
                    session,
                    save,
                    ..
                }) = &app.mode
                else {
                    unreachable!()
                };
                if !session.playing
                    || session.name() != Some(name)
                    || session.appearance() != appearance
                    || Some(state.snapshot(save.zone)) != route.saved
                    || std::fs::read(state.save_path().ok_or("Missing race journal")?)
                        .map_err(|e| e.to_string())?
                        != route.disk
                {
                    return Err(format!(
                        "{appearance:?} Continue changed state/journal or identity"
                    ));
                }
                self.entry_confirmed(&route.entry, "continue")?;
                route.proven.push("save+continue=exact".into());
                app.focused = true;
                app.sync_host();
                route.frame = self.frames;
                route.stage = 20;
            }
            20 => {
                let body = Self::presented_body(app)?;
                if body.appearance != appearance || !body.original {
                    if self.frames > route.frame + 240 {
                        return Err(format!("{appearance:?} continued without its body"));
                    }
                    return Ok(());
                }
                self.capture = Some(captures[CONTINUED]);
                route.stage = 17;
            }
            17 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                self.note(format!(
                    "race_verified={appearance:?} name={name} original_clip_body=true {}",
                    route.proven.join(" ")
                ));
                route.proven.clear();
                if route.race + 1 < RACES.len() {
                    app.focused = false;
                    app.sync_host();
                    self.reconnect_entry(app)?;
                    app.focused = true;
                    app.sync_host();
                    route.race += 1;
                    route.stage = 0;
                } else {
                    self.note("races=4 original-avatar bodies created, entered, walked, waved, bowed, cheered (typed), engaged, swung, stowed, won, rested, saved and continued exactly".into());
                    self.phase = Phase::Done;
                    self.done = true;
                    self.report("PASS")?;
                    println!("PASS races: Tarutaru male, Tarutaru female, Mithra and Galka created, entered, walked, emoted, engaged, swung, stowed, rested, saved and continued with their original-clip bodies; captures in {}", self.output.display());
                }
            }
            _ => (),
        }
        Ok(())
    }
    fn armament(app: &App) -> Option<asset_cache::original_armory::Armament> {
        match &app.mode {
            Some(Mode::Play {
                animation: Some(animation),
                ..
            }) => animation.armament(),
            _ => None,
        }
    }
    fn blank_entry() -> EntryCheck {
        EntryCheck {
            stage: 0,
            frame: 0,
            started: Instant::now(),
            before: None,
            saved: None,
            disk: Vec::new(),
            pending_frames: 0,
            lookup_frames: 0,
        }
    }
    fn expect_emote(&mut self, app: &App, kind: Kind) -> Result<(), String> {
        let Some(Mode::Play { state, .. }) = &app.mode else {
            unreachable!()
        };
        match state.emote {
            Some(active) if active.kind == kind => Ok(()),
            other => Err(format!("{kind:?} emote not accepted: {other:?}")),
        }
    }
}
