//! Explicit native event-loop verification using ordinary play input and real host time.
//! Creates a private fresh profile and captures submitted surface textures, never a fixture host.
use crate::{play::KeyAction, save, App, Mode};
use glam::{Vec3, Vec3Swizzles};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use winit::keyboard::KeyCode;
use world_core::{
    inventory::Item,
    journey::{Journey, GUIDE, SCOUT},
    practice::Outcome,
    rival,
};
mod campaign;
mod interior;
mod races;
mod road;

/// Renderer observations can arrive after the short guard window. Prove the
/// first impact from tick-stamped authority events, then reconcile later hits.
#[derive(Clone, Copy)]
struct GuardFrame {
    tick: u64,
    hp: u16,
    brace: world_core::brace::Brace,
    round: Option<world_core::practice::Round>,
}
fn guard_impact(
    before: GuardFrame,
    after: GuardFrame,
    entries: &std::collections::VecDeque<world_core::battle::Entry>,
) -> Result<Option<(u64, usize)>, String> {
    use world_core::{
        battle::{Kind, Source},
        practice::Opponent,
    };
    let round = before.round.ok_or("Guard proof has no starting round")?;
    let elapsed = round.enemy_swing.ok_or("Guard proof has no wind-up")?;
    if round.opponent != Opponent::Rival || !round.active() || elapsed >= 15 {
        return Err("Guard proof has incompatible starting combat".into());
    }
    let impact = before
        .tick
        .checked_add(u64::from(15 - elapsed))
        .ok_or("Guard proof tick overflow")?;
    let ticks = after
        .tick
        .checked_sub(before.tick)
        .ok_or("Guard proof clock moved backward")?;
    let expected = world_core::brace::Brace {
        active: before
            .brace
            .active
            .saturating_sub(ticks.min(u64::from(u16::MAX)) as u16),
        cooldown: before
            .brace
            .cooldown
            .saturating_sub(ticks.min(u64::from(u16::MAX)) as u16),
    };
    if before.brace.active < 15 - elapsed || after.brace != expected {
        return Err("Guard proof timer does not match measured host ticks".into());
    }
    let current = after.round.ok_or("Guard proof lost its round")?;
    if !current.active()
        || current.opponent != round.opponent
        || current.enemy_hp != round.enemy_hp
        || current.player_hp != after.hp
    {
        return Err("Guard proof combat changed outside incoming strikes".into());
    }
    let mut hits = 0;
    let mut damage = 0u16;
    for entry in entries.iter().filter(|e| e.tick > before.tick) {
        if entry.tick > after.tick {
            return Err("Guard proof contains future events".into());
        }
        match entry.kind {
            Kind::Hit {
                opponent: Opponent::Rival,
                outgoing: false,
                amount,
                source: Source::Strike,
                braced,
            } => {
                if hits == 0 && (entry.tick != impact || amount != 7 || !braced) {
                    return Err(format!("Guard first impact mismatch: {entry:?}"));
                }
                damage = damage
                    .checked_add(amount)
                    .ok_or("Guard proof damage overflow")?;
                hits += 1;
            }
            _ => return Err(format!("Unexpected event during guard proof: {entry:?}")),
        }
    }
    if after.hp != before.hp.saturating_sub(damage) {
        return Err("Guard proof HP differs from authority events".into());
    }
    if hits == 0 {
        return if after.tick < impact {
            Ok(None)
        } else {
            Err("Guard proof missing expected impact event".into())
        };
    }
    Ok(Some((impact, hits)))
}

/// A live menu can cross the120-tick passive MP boundary. Compare the complete
/// spell state against the measured host ticks instead of ignoring timer bytes.
fn passive_magic_matches(
    before: world_core::magic::Magic,
    after: world_core::magic::Magic,
    ticks: u64,
    cap: u16,
) -> bool {
    if ticks > 120 || before.casting.is_some() {
        return false;
    }
    let mut expected = before;
    for _ in 0..ticks {
        if expected.tick_for_cap(false, false, cap) {
            return false;
        }
    }
    after == expected
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Entry,
    PickerRetry,
    PickerPointerRetry,
    PickerCancelled,
    PickerAliasError,
    PickerMissingError,
    OtherWorldLoading,
    OtherWorldSaveError,
    BackWorldLoading,
    OtherWorldEntry,
    OtherWorldMap,
    OtherWorldScout,
    OtherWorldFight,
    OtherWorldPreview,
    OtherWorldSavedLoading,
    OtherWorldSavedCheck,
    SecondPickerFrozen,
    BackWorldEntry,
    BackWorldCapture,
    World,
    AutorunTravel,
    AutorunStop,
    AutorunReverse,
    AutorunFrozen,
    MapHidden,
    MapVisible,
    MapFrozen,
    MapZoom,
    MapZoomDone,
    WorldHudPaged,
    WorldHudBack,
    Controls,
    ControlsPaged,
    ControlsEnd,
    Guide,
    GuideTalk,
    Scout,
    ScoutTalk,
    ReturnGuide,
    ReturnTalk,
    Gear,
    HuntAccepted,
    ReportGuide,
    HuntClaimed,
    HuntSettled,
    ApproachRival,
    Fight,
    Battle,
    Return,
    Restore,
    FinishFight,
    Victory,
    Rest,
    RestCapture,
    PausedRestInput,
    WaitRival,
    Lose,
    Downed,
    DownedCapture,
    Recovery,
    RestoreDowned,
    RecoveredFinal,
    RestartMenu,
    Continued,
    RepeatAccept,
    RepeatFight,
    BraceFrozen,
    BraceImpact,
    EncounterHelp,
    EncounterReturned,
    RepeatReport,
    RepeatClaim,
    RepeatObjective,
    LootInventory,
    RosterEntry,
    RosterCreate,
    RosterHints,
    RosterWeapon,
    RosterScout,
    RosterTarget,
    RosterAttackReady,
    RosterTargetCycle,
    RosterEngagedApproach,
    RosterFight,
    RosterAutoStopped,
    RosterAutoCancel,
    RosterFirstRest,
    RosterLevelFrozen,
    RosterLevelFight,
    RosterResourcesResting,
    RosterResourcesSaved,
    RosterTravel,
    RosterContinue,
    RosterOriginal,
    SparkApproach,
    SparkRange,
    SparkCasting,
    SparkPaused,
    SparkImpact,
    SparkSecond,
    SparkVictory,
    SparkSaved,
    ExtraWorldLoading,
    ExtraWorldInspected,
    ExtraWorldReturn,
    CareerApproach,
    CareerSelect,
    CareerMendCasting,
    CareerMendDone,
    CareerContinued,
    CareerRestStart,
    CareerRestPaused,
    CareerResting,
    CareerEmberApproach,
    CareerDamageCast,
    CareerDamageInterrupted,
    CareerEmberRange,
    CareerEmberDrain,
    CareerEmberDrainCancel,
    CareerProtectedApproach,
    CareerManafontPaused,
    CareerManafontContinued,
    CareerEmberCasting,
    CareerMelee,
    CareerMeleeHit,
    CareerFinished,
    CareerBenedictionApproach,
    CareerBenedictionSelect,
    CareerBenedictionReady,
    CareerBenedictionUsed,
    CareerBenedictionContinued,
    RealRest,
    RealInjureApproach,
    RealInjured,
    RealGuide,
    RealSelect,
    RealCureStart,
    RealCureCasting,
    RealCurePaused,
    RealCureContinued,
    RealCureDone,
    RealStoneSelect,
    RealStoneApproach,
    RealStoneReady,
    RealStoneCasting,
    RealStonePaused,
    RealStoneContinued,
    RealStoneDone,
    RealTravelStart,
    RealTravelOut,
    RealTravelReturnStart,
    RealTravelBack,
    EquipmentGuide,
    EquipmentAdopt,
    EquipmentSelection,
    EquipmentSelectionSaved,
    EquipmentSaved,
    EquipmentContinued,
    HuntWeaponClaim,
    HuntWeaponSettled,
    HuntWeaponSaved,
    HuntWeaponContinued,
    HuntWeaponTravelOut,
    HuntWeaponTravelReturn,
    HuntWeaponTravelBack,
    SwordHome,
    SwordGuide,
    SwordApproach,
    SwordTraining,
    SwordReady,
    SwordImpact,
    SwordSaving,
    SwordSaved,
    SwordContinued,
    SwordTravel,
    SwordBack,
    GameMenuFrozen,
    GameMenuSaving,
    GameMenuSaved,
    GameMenuFailure,
    Done,
}
struct Boundary {
    stage: u8,
    baseline: save::Snapshot,
    settled_frames: u64,
    cancelled: bool,
    loading_seen: bool,
    missing_tested: bool,
    destination: usize,
    destination_path: String,
}
struct SelectionCheck {
    stage: u8,
    frame: u64,
    started: Option<Instant>,
    roster: Vec<u8>,
}
struct EntryCheck {
    stage: u8,
    frame: u64,
    started: Instant,
    before: Option<save::Snapshot>,
    saved: Option<save::Snapshot>,
    disk: Vec<u8>,
    pending_frames: u64,
    lookup_frames: u64,
}
struct StaffCheck {
    stage: u8,
    saved: Option<save::Snapshot>,
    origin: usize,
    destination: usize,
}
struct DaggerCheck {
    stage: u8,
    saved: Option<save::Snapshot>,
    origin: usize,
    destination: usize,
}
struct ArrivalProof {
    snapshot: save::Snapshot,
    destination: usize,
    started: Instant,
    frame: u64,
    resident: (usize, usize, u64, usize),
}
#[derive(Default)]
struct AreaRoute {
    level_five: bool,
    camp_families: u8,
    camp_target: Option<u32>,
    camp_started: Option<Instant>,
    menus: bool,
    items: bool,
    shop: bool,
    loot: bool,
    magic_only: bool,
    pursuit_only: bool,
    escape: Option<Vec3>,
    stage: u8,
    index: usize,
    frame: u64,
    saved: Option<save::Snapshot>,
}
pub struct Check {
    /// Stage S3p `--verify-races`.
    races: Option<Box<races::RaceCheck>>,
    road: Option<road::Road>,
    interior: Option<Box<interior::Interior>>,
    area_route: Option<Box<AreaRoute>>,
    pub output: PathBuf,
    pub capture: Option<&'static str>,
    pub done: bool,
    boundary: Option<Box<Boundary>>,
    arrival_proof: Option<Box<ArrivalProof>>,
    selection_check: Option<SelectionCheck>,
    entry_check: Option<Box<EntryCheck>>,
    staff_check: Option<Box<StaffCheck>>,
    dagger_check: Option<Box<DaggerCheck>>,
    hand_check: Option<Box<StaffCheck>>,
    combo_only: bool,
    arrival_capture_requested: bool,
    falling: Option<Box<FallCheck>>,
    pending_save_only: bool,
    phase: Phase,
    started: Instant,
    last_report: Instant,
    pub frames: u64,
    play_frames: u64,
    notes: Vec<String>,
    roster_alternate: bool,
    saved: Option<save::Snapshot>,
    map_saved: Option<save::Snapshot>,
    map_counts: (u64, u64),
    map_frame: u64,
    map_zoom_step: usize,
    timing_recovery_captured: bool,
    autorun_verified: bool,
    autorun_saved: Option<save::Snapshot>,
    baseline_ticks: Option<u64>,
    blend_captured: bool,
    auto_attack_captured: bool,
    creature_motions: [bool; 4],
    victory_hp: u16,
    dead_save: Option<save::Snapshot>,
    final_save: Option<save::Snapshot>,
    controls_page: usize,
    world_hud_page: usize,
    paused_rest: Option<(save::Snapshot, u64)>,
    switch_saved: Option<(save::Snapshot, save::SaveStore)>,
    second_saved: Option<(save::Snapshot, save::SaveStore)>,
    switch_audio: Option<crate::music::Settings>,
    second_picker_frame: u64,
    picker_before: Option<save::Snapshot>,
    picker_original: Option<String>,
    load_frame: u64,
    save_backup: Option<PathBuf>,
    save_bytes: Option<Vec<u8>>,
    cross_restore: bool,
    repeat_baseline: Option<save::Snapshot>,
    repeat_salves: u16,
    brace_saved: Option<save::Snapshot>,
    brace_frame: u64,
    brace_proven: bool,
    encounter_uploads: Option<u64>,
    roster_original: Option<(save::Snapshot, PathBuf, Vec<u8>, Vec<u8>)>,
    roster_second: Option<save::Snapshot>,
    spark_saved: Option<save::Snapshot>,
    spark_frame: u64,
    spark_goal: Option<Vec3>,
    career_verified: bool,
    real_verified: bool,
    sword_verified: bool,
    sword_learning_verified: bool,
    sword_wins: u32,
    /// TP the host returned for a resolved weapon skill's landed hits.
    weapon_skill_tp: u16,
    sword_saved: Option<save::Snapshot>,
    manafont_drains: u8,
    career_saved: Option<save::Snapshot>,
    extra_world: usize,
    extra_baseline: Option<save::Snapshot>,
    menu_saved: Option<save::Snapshot>,
    menu_frame: u64,
    menu_save_started: Option<Instant>,
    menu_backup: Option<PathBuf>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FallRoute {
    SupportedDrop,
    Void,
}
struct FallCheck {
    route: FallRoute,
    recovery_stall: bool,
    stage: u8,
    baseline: save::Snapshot,
    saved: Option<save::Snapshot>,
    frame: u64,
}
impl Check {
    pub fn enable_area(&mut self) {
        self.area_route = Some(Box::new(AreaRoute {
            menus: std::env::var_os("FFXI_VERIFY_GAME_MENUS").is_some_and(|v| v == "1"),
            shop: std::env::var_os("FFXI_VERIFY_SHOP").is_some_and(|v| v == "1"),
            items: std::env::var_os("FFXI_VERIFY_ITEMS").is_some_and(|v| v == "1"),
            level_five: std::env::var_os("FFXI_VERIFY_CAMPAIGN_LEVEL5").is_some_and(|v| v == "1"),
            loot: std::env::var_os("FFXI_VERIFY_AREA_LOOT").is_some_and(|v| v == "1"),
            magic_only: std::env::var_os("FFXI_VERIFY_MAGIC_PANEL_ONLY").is_some_and(|v| v == "1"),
            pursuit_only: std::env::var_os("FFXI_VERIFY_AREA_PURSUIT").is_some_and(|v| v == "1"),
            ..AreaRoute::default()
        }));
        self.note("route=actual-area; ordinary entry/walking/targeting/combat/talk; no fixture poses or healing; authored objective/presentation rules".into());
    }
    fn area_target(app: &mut App, id: u32) -> Result<(), String> {
        for _ in 0..world_core::area::MAX_ACTORS {
            if matches!(&app.mode,Some(Mode::Play {state,..}) if state.selected_target==Some(id)) {
                return Ok(());
            }
            app.press_key(Some(KeyCode::Tab), false, None);
        }
        Err("Native actual-area target cannot be selected through Tab.".into())
    }
    fn area_ui_hit(app: &mut App, hit: ui::game::Hit) -> Result<(), String> {
        let point = match &app.mode {
            Some(Mode::Play { hud, .. }) => hud
                .modal_hit_center(hit)
                .ok_or("Actual-area panel button is not painted/available.")?,
            _ => return Err("Missing actual-area UI mode.".into()),
        };
        app.pointer = Some(point);
        app.press_pointer();
        Ok(())
    }
    fn area_elapsed_clock_check(
        &mut self,
        label: &str,
        mut expected: save::Snapshot,
        actual: save::Snapshot,
    ) -> Result<(), String> {
        // Character/magic does not pause the independent 60Hz host scheduler.
        // Every other persisted field must still equal the exact command result.
        let delta = actual
            .clock
            .ticks()
            .checked_sub(expected.clock.ticks())
            .ok_or("Native menu host clock went backwards")?;
        if delta > 60 {
            return Err(format!(
                "{label}: menu command observation exceeds one second: {delta} ticks"
            ));
        }
        expected.clock = actual.clock;
        if expected != actual {
            return Err(format!("{label}: unexpected non-clock checkpoint: expected={expected:?}; actual={actual:?}"));
        }
        self.note(format!("magic_command={label}: exact non-clock checkpoint; independently scheduled host elapsed_ticks={delta}"));
        Ok(())
    }
    fn advance_area_magic(&mut self, app: &mut App, route: &mut AreaRoute) -> Result<(), String> {
        use world_core::{
            inventory::Item,
            jobs::{Job, SpellId},
        };
        let Some(Mode::Play {
            state,
            session,
            save,
            ..
        }) = &app.mode
        else {
            return Err("Missing native magic mode".into());
        };
        if state.storage_pending() || session.pending() {
            return Ok(());
        }
        let snapshot = state.snapshot(save.zone);
        match route.stage {
            0 => {
                app.press_key(None, false, Some("NativeMagic"));
                // Ordinary character creation selects White Mage, without a fixture job grant.
                app.press_key(Some(KeyCode::ArrowDown), false, None);
                app.press_key(Some(KeyCode::ArrowDown), false, None);
                app.press_key(Some(KeyCode::Enter), false, None);
                route.stage = 1;
            }
            1 if session.playing => {
                if snapshot.career.main() != Some(Job::WhiteMage)
                    || snapshot.career.knows(SpellId::new(1)?)
                    || snapshot.inventory.count(Item::CureScroll) != 1
                {
                    return Err("Native starting White Mage/owned Cure scroll mismatch".into());
                }
                app.press_key(Some(KeyCode::KeyK), false, None);
                route.stage = 2;
            }
            2 => {
                if !matches!(state.game_ui_model("NativeMagic").modal,Some(ui::game::Modal::Career{selected:1,spells,..}) if spells[0].blocker.is_none() && !spells[0].learned && spells[0].scrolls==1)
                {
                    return Err("Native eligible Cure panel not ready".into());
                }
                self.capture = Some("magic-ready.png");
                route.stage = 3;
            }
            3 => {
                let mut expected = snapshot.clone();
                if !expected.inventory.remove(Item::CureScroll, 1)
                    || !{
                        let expected = expected.data_mut();
                        expected.career.learn(
                            SpellId::new(1)?,
                            world_core::job_content::rules_for(expected.career)?,
                        )
                    }?
                {
                    return Err("Native Cure expectation invalid".into());
                }
                Self::area_ui_hit(app, ui::game::Hit::LearnSpell(1))?;
                self.area_elapsed_clock_check(
                    "clicked Learn Cure",
                    expected,
                    Self::entry_snapshot(app)?,
                )?;
                route.stage = 4;
            }
            4 => {
                if !snapshot.career.knows(SpellId::new(1)?)
                    || snapshot.inventory.count(Item::CureScroll) != 0
                    || !matches!(state.game_ui_model("NativeMagic").modal,Some(ui::game::Modal::Career{spells,..}) if spells[0].learned && spells[0].blocker.as_deref()==Some("Already learned"))
                {
                    return Err("Native learned Cure readiness mismatch".into());
                }
                app.press_key(Some(KeyCode::Enter), false, None);
                self.area_elapsed_clock_check(
                    "repeated Enter",
                    snapshot,
                    Self::entry_snapshot(app)?,
                )?;
                self.capture = Some("magic-learned.png");
                route.stage = 5;
            }
            5 => {
                Self::area_ui_hit(app, ui::game::Hit::CareerClose)?;
                app.press_key(Some(KeyCode::Escape), false, None);
                route.saved = Some(Self::entry_snapshot(app)?);
                route.stage = 6;
            }
            6 => {
                self.capture = Some("magic-menu.png");
                route.stage = 7;
            }
            7 => {
                Self::area_ui_hit(app, ui::game::Hit::PauseChoice(1))?;
                route.stage = 8;
            }
            8 => {
                if state.saved_record(save)? != route.saved.clone().unwrap()
                    || snapshot != route.saved.clone().unwrap()
                {
                    return Err("Native learned Cure menu Save changed checkpoint".into());
                }
                self.capture = Some("magic-saved.png");
                route.stage = 9;
            }
            9 => {
                app.focused = false;
                app.sync_host();
                self.reconnect_entry(app)?;
                app.focused = true;
                app.sync_host();
                app.press_key(Some(KeyCode::F9), false, None);
                if !matches!(&app.mode,Some(Mode::Play{session,..}) if session.pending()) {
                    return Err("Native magic Continue not pending".into());
                }
                app.focused = false;
                app.sync_host();
                route.stage = 10;
            }
            10 if session.playing => {
                if snapshot != route.saved.clone().unwrap()
                    || !snapshot.career.knows(SpellId::new(1)?)
                    || snapshot.inventory.count(Item::CureScroll) != 0
                    || snapshot.progression.wins != 0
                {
                    return Err(
                        "Native magic fresh-worker Continue lost exact learned checkpoint".into(),
                    );
                }
                let paused = state.paused;
                app.focused = true;
                app.sync_host();
                if paused {
                    app.press_key(Some(KeyCode::KeyP), false, None);
                }
                app.press_key(Some(KeyCode::KeyK), false, None);
                self.capture = Some("magic-continued.png");
                route.stage = 11;
            }
            11 => {
                self.note("magic_panel=normal White Mage creation; clicked Learn Cure consumes exactly one owned scroll and changes only knowledge/bag apart from independent host clock; repeated Enter changes no non-clock state; clicked async menu Save; exact fresh-worker Continue retains learned Cure/no scroll/zero wins and EXP; no fixture grants or poses".into());
                self.done = true;
            }
            _ => {}
        }
        Ok(())
    }
    fn retain_area_journal(
        &self,
        state: &crate::play::PlayState,
        name: &str,
    ) -> Result<(), String> {
        use std::io::Write;
        let bytes = std::fs::read(
            state
                .save_path()
                .ok_or("Missing actual-area journal path")?,
        )
        .map_err(|e| e.to_string())?;
        if bytes.get(..8) != Some(b"FFXIJRNL") {
            return Err("Actual-area save is not its character journal".into());
        }
        let mut output = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.output.join(name))
            .map_err(|e| e.to_string())?;
        output.write_all(&bytes).map_err(|e| e.to_string())
    }
    fn unchanged_area_journal(
        &self,
        state: &crate::play::PlayState,
        name: &str,
    ) -> Result<(), String> {
        let live = std::fs::read(state.save_path().ok_or("Missing continued journal path")?)
            .map_err(|e| e.to_string())?;
        let retained = std::fs::read(self.output.join(name)).map_err(|e| e.to_string())?;
        if live != retained {
            return Err("Continue rewrote the saved actor journal".into());
        }
        Ok(())
    }
    fn look_at_area_actor(app: &mut App, id: u32) -> Result<(), String> {
        let actor = Self::npc(app, id)?;
        let Some(Mode::Play { state, .. }) = app.mode.as_mut() else {
            return Err("Missing return camera world".into());
        };
        let delta = actor - state.player.position;
        // Same presentation-only camera steering as walk; retain authoritative actor poses.
        state.yaw = (-delta.x).atan2(-delta.z) + 0.25;
        state.pitch = 0.2;
        Ok(())
    }
    fn advance_area_pursuit(&mut self, app: &mut App, route: &mut AreaRoute) -> Result<(), String> {
        use world_core::{
            area_motion::Phase,
            practice::{Opponent, Outcome},
        };
        let Mode::Play {
            state,
            save,
            session,
            ..
        } = app.mode.as_ref().ok_or("Missing pursuit world")?
        else {
            return Err("Missing pursuit play mode".into());
        };
        let snapshot = state.snapshot(save.zone);
        let playing = session.playing;
        let moving = state.moving;
        let visible = state.npc_visible(state.area_objective_def.as_ref().unwrap().targets()[0]);
        let id = state
            .area_objective_def
            .as_ref()
            .ok_or("Missing pursuit plan")?
            .targets()[0];
        let home = state.area.as_ref().unwrap().actor(id).unwrap().home;
        let pose = state.area_motion.pose(id).ok_or("Missing pursuit pose")?;
        match route.stage {
            0 => {
                app.press_key(None, false, Some("NativePursuit"));
                app.press_key(Some(KeyCode::Enter), false, None);
                route.stage = 1;
            }
            1 if playing => {
                self.capture = Some("area-pursuit-start.png");
                route.stage = 2;
            }
            2 => {
                if Self::walk(app, home, 6.)? && !moving {
                    Self::area_target(app, id)?;
                    app.press_key(Some(KeyCode::KeyC), false, None);
                    let before = Self::entry_snapshot(app)?;
                    if before
                        .practice
                        .is_none_or(|r| !r.active() || r.opponent != Opponent::Area(id))
                    {
                        return Err("Pursuit ordinary C engage rejected".into());
                    }
                    let direction = (Vec3::from(before.position) - home)
                        .with_y(0.)
                        .normalize_or_zero();
                    if direction.length_squared() < 0.9 {
                        return Err("Pursuit escape direction unavailable".into());
                    }
                    route.escape = Some(home + direction * 20.);
                    route.stage = 70;
                }
            }
            70 if pose.walked > 1. => {
                if pose.phase != Phase::Engaged
                    || pose.position.distance(home) < 0.8
                    || !state.npc_moving(id)
                {
                    return Err("Pursuit did not publish live moving pose".into());
                }
                app.keys.clear();
                app.press_key(Some(KeyCode::KeyP), false, None);
                let cp = Self::entry_snapshot(app)?;
                route.saved = Some(cp);
                app.press_key(Some(KeyCode::F5), false, None);
                route.stage = 71;
            }
            71 => {
                if state.saved_record(save)? != route.saved.clone().unwrap() {
                    return Err("Pursuit paused Save differs from exact live checkpoint".into());
                }
                let pose = route.saved.as_ref().unwrap().area_motion.pose(id).unwrap();
                self.note(format!("pursuit_saved=id:{id:08x} phase:{:?} position:{:?} walked:{} exact_checkpoint=true",pose.phase,pose.position,pose.walked));
                self.retain_area_journal(state, "pursuing.journal")?;
                self.capture = Some("area-pursuing-saved.png");
                route.stage = 72;
            }
            72 => {
                app.focused = false;
                app.sync_host();
                self.reconnect_entry(app)?;
                app.focused = true;
                app.sync_host();
                app.press_key(Some(KeyCode::F9), false, None);
                app.focused = false;
                app.sync_host();
                route.stage = 73;
            }
            73 if playing => {
                if snapshot != route.saved.clone().unwrap() || Self::npc(app, id)? != pose.position
                {
                    return Err(
                        "Pursuit fresh-worker Continue lost exact moving actor/checkpoint".into(),
                    );
                }
                self.unchanged_area_journal(state, "pursuing.journal")?;
                app.focused = true;
                app.sync_host();
                self.capture = Some("area-pursuit-continued.png");
                route.stage = 74;
            }
            74 => {
                if state.paused {
                    app.press_key(Some(KeyCode::KeyP), false, None);
                }
                route.stage = 75;
            }
            75 => {
                if snapshot
                    .practice
                    .is_some_and(|r| r.outcome == Outcome::Stopped)
                {
                    app.keys.clear();
                    Self::look_at_area_actor(app, id)?;
                    app.press_key(Some(KeyCode::KeyP), false, None);
                    let cp = Self::entry_snapshot(app)?;
                    let p = cp.area_motion.pose(id).unwrap();
                    if p.phase != Phase::Returning
                        || p.position.distance(home) < 1.
                        || !visible
                        || cp.progression.wins != 0
                        || cp.area_combat.remaining(id).is_none_or(|n| n == 0)
                    {
                        return Err("Escape did not enter visible nonteleported home return".into());
                    }
                    route.saved = Some(cp);
                    app.press_key(Some(KeyCode::F5), false, None);
                    route.stage = 76;
                } else {
                    if snapshot.health.hp == 0 {
                        return Err("Pursuit native character died during ordinary escape".into());
                    }
                    Self::walk(app, route.escape.unwrap(), 0.3)?;
                }
            }
            76 => {
                if state.saved_record(save)? != route.saved.clone().unwrap() {
                    return Err("Returning paused Save differs from exact checkpoint".into());
                }
                let p = pose;
                self.note(format!("return_saved=id:{id:08x} phase:{:?} position:{:?} walked:{} remaining:{} exact_checkpoint=true",p.phase,p.position,p.walked,snapshot.area_combat.remaining(id).unwrap()));
                self.retain_area_journal(state, "returning.journal")?;
                self.capture = Some("area-returning-saved.png");
                route.stage = 77;
            }
            77 => {
                app.focused = false;
                app.sync_host();
                self.reconnect_entry(app)?;
                app.focused = true;
                app.sync_host();
                app.press_key(Some(KeyCode::F9), false, None);
                app.focused = false;
                app.sync_host();
                route.stage = 78;
            }
            78 if playing => {
                if snapshot != route.saved.clone().unwrap() {
                    return Err("Returning fresh-worker Continue lost exact checkpoint".into());
                }
                self.unchanged_area_journal(state, "returning.journal")?;
                app.focused = true;
                app.sync_host();
                self.capture = Some("area-return-continued.png");
                route.stage = 79;
            }
            79 => {
                if state.paused {
                    app.press_key(Some(KeyCode::KeyP), false, None);
                }
                route.stage = 80;
            }
            80 if pose.phase == Phase::Ready => {
                let saved = route.saved.clone().unwrap();
                if pose.position.distance(home) > 0.001
                    || !snapshot.area_combat.available(id)
                    || snapshot.health.hp != saved.health.hp
                    || snapshot.inventory != saved.inventory
                    || snapshot.career != saved.career
                    || snapshot.progression != saved.progression
                    || snapshot.progression.wins != 0
                {
                    return Err("Returned enemy reset position incorrectly or granted/reset character state".into());
                }
                app.press_key(Some(KeyCode::KeyP), false, None);
                route.saved = Some(Self::entry_snapshot(app)?);
                app.press_key(Some(KeyCode::F5), false, None);
                route.stage = 81;
            }
            80 if self.frames.is_multiple_of(180) => {
                self.note(format!("return_progress=position:{:?} home:{home:?} phase:{:?} remaining:{} moved:{} tick:{}",pose.position,pose.phase,snapshot.area_combat.remaining(id).unwrap(),pose.moved,snapshot.clock.ticks()));
            }
            81 => {
                if state.saved_record(save)? != route.saved.clone().unwrap() {
                    return Err("Home-ready final Save differs from exact checkpoint".into());
                }
                self.retain_area_journal(state, "home.journal")?;
                self.capture = Some("area-home-saved.png");
                route.stage = 82;
            }
            82 => {
                self.note("area_pursuit=normal Warrior creation/held walking/Tab/C; decoded moving bat at displaced authoritative pose; exact paused moving Save/fresh-worker Continue; ordinary escape/visible solid nonteleported return; exact returning Save/fresh-worker Continue; home recovery retains HP/gear/EXP/wins; no fixture positions, healing, jobs, items or pose grants".into());
                self.done = true;
            }
            _ => {}
        }
        Ok(())
    }
    fn advance_area(&mut self, app: &mut App, route: &mut AreaRoute) -> Result<(), String> {
        use world_core::area_objective::Phase as ObjectivePhase;
        if self.capture.is_some()
            || !app.drawable
            || (!app.focused && route.stage < 15 && !(route.magic_only && route.stage == 10))
        {
            return Ok(());
        }
        let Some(Mode::Play {
            state,
            session,
            save,
            npcs,
            ..
        }) = &app.mode
        else {
            return Err("Actual-area native mode unavailable.".into());
        };
        let def = state
            .area_objective_def
            .as_ref()
            .ok_or("Actual-area objective missing.")?
            .clone();
        let snapshot = state.snapshot(save.zone);
        let pending = state.storage_pending() || session.pending();
        let playing = session.playing;
        let moving = state.moving;
        if state.area.is_none()
            || state.rival.is_some()
            || state
                .npcs
                .iter()
                .any(|n| [GUIDE, SCOUT, rival::ID].contains(&n.id))
            || npcs.len() != state.npcs.len()
            || npcs
                .iter()
                .any(|n| matches!(n.animation, crate::npc_animation::Playback::Hume(_)))
        {
            return Err("Actual-area path published training actors or fallback models.".into());
        }
        if pending {
            return Ok(());
        }
        if route.loot
            && (!state.area_loot.enabled()
                || !state.loot.materials_enabled()
                || state.area_loot_def.is_none())
        {
            return Err("Native loot route needs explicit loaded area loot definition.".into());
        }
        if route.items && (!route.loot || !route.menus) {
            return Err("Item route requires ordinary loot/menu checks.".into());
        }
        if route.shop
            && (!route.loot
                || !route.menus
                || route.items
                || state.area_shop_def.is_none()
                || !state.wallet.enabled())
        {
            return Err(
                "Shop route requires explicit supplies, loot and menus without item-discard route."
                    .into(),
            );
        }
        if route.level_five && route.stage >= 120 {
            return self.advance_campaign(app, route);
        }
        if route.shop && (80..=110).contains(&route.stage) {
            return self.advance_area_shop(app, route);
        }
        if route.items && (60..=79).contains(&route.stage) {
            return self.advance_area_items(app, route);
        }
        if route.pursuit_only {
            return self.advance_area_pursuit(app, route);
        }
        if route.magic_only {
            return self.advance_area_magic(app, route);
        }
        match route.stage {
            0 => {
                app.press_key(None, false, Some("NativeArea"));
                app.press_key(Some(KeyCode::Enter), false, None);
                route.stage = 1;
            }
            1 if playing => {
                if route.loot {
                    Self::area_loot_counts(state, snapshot, &def, 0)?;
                }
                self.capture = Some("area-start.png");
                route.stage = 2;
            }
            2 | 10 => {
                let position = Self::npc(app, def.giver())?;
                // Approach beside the book rather than through the hostile
                // standing on the direct center line in the Pashhow layout.
                // This is ordinary held walking, not a fixture position change.
                let approach = if save.zone == world_host::connections::PASHHOW {
                    position + Vec3::Z * 1.6
                } else {
                    position
                };
                if Self::walk(app, approach, 1.3)? && !moving {
                    Self::area_target(app, def.giver())?;
                    app.press_key(Some(KeyCode::KeyE), false, None);
                    let Some(Mode::Play { state, .. }) = &app.mode else {
                        unreachable!()
                    };
                    let expected = if route.stage == 2 {
                        ObjectivePhase::Active
                    } else {
                        ObjectivePhase::Claimed
                    };
                    if !state.conversation.is_open() || state.area_objective.phase() != expected {
                        return Err("Normal giver interaction failed.".into());
                    }
                    if expected == ObjectivePhase::Claimed {
                        let after = state.snapshot(snapshot.zone);
                        let rules = world_core::job_content::rules_for(after.career)?;
                        let job = after.career.main().ok_or("Missing actual-area job")?;
                        if after.inventory != snapshot.inventory
                            || after.health != snapshot.health
                            || after.career.progress(job, rules)?.total_xp
                                != snapshot.career.progress(job, rules)?.total_xp + def.reward()
                        {
                            return Err(
                                "Normal objective claim duplicated or altered reward/resources."
                                    .into(),
                            );
                        }
                    }
                    self.capture = Some(if route.stage == 2 {
                        "area-accepted.png"
                    } else {
                        "area-claimed.png"
                    });
                    route.frame = self.frames;
                    route.stage += 1;
                }
            }
            3 if self.frames >= route.frame + 3 => {
                Self::area_ui_hit(app, ui::game::Hit::DialogueContinue)?;
                if matches!(&app.mode,Some(Mode::Play {state,..}) if state.conversation.is_open()) {
                    return Err("Actual-area dialogue Continue click did not advance.".into());
                }
                self.note("actual_dialogue_ui=source speaker/message in dedicated owned-texture window; ordinary clicked Continue closed accepted dialogue".into());
                app.press_key(Some(KeyCode::Backspace), false, None);
                route.stage = 4;
            }
            4 => {
                let id = def.targets()[route.index % def.targets().len()];
                if !state.area_combat.available(id) {
                    return Ok(());
                }
                let position = Self::npc(app, id)?;
                if Self::walk(app, position, 1.6)? && !moving {
                    Self::area_target(app, id)?;
                    if route.index == 0 {
                        Self::click_action(app, world_core::authority::Action::Engage)?;
                    } else {
                        app.press_key(Some(KeyCode::KeyC), false, None);
                    }
                    let Some(Mode::Play { state, .. }) = &app.mode else {
                        unreachable!()
                    };
                    if state.practice.is_none_or(|r| {
                        !r.active() || r.opponent != world_core::practice::Opponent::Area(id)
                    }) {
                        return Err("Normal actual-ID engage failed.".into());
                    }
                    route.stage = if route.index == 0 { 5 } else { 8 };
                }
            }
            5 if snapshot
                .practice
                .is_some_and(|r| r.active() && r.enemy_hp < r.max_hp()) =>
            {
                app.press_key(Some(KeyCode::KeyP), false, None);
                route.saved = Some(Self::entry_snapshot(app)?);
                app.press_key(Some(KeyCode::F5), false, None);
                route.stage = 6;
            }
            6 => {
                let saved = state.saved_record(save)?;
                if saved != route.saved.clone().unwrap() {
                    return Err("Mid-fight actual-area disk save changed state.".into());
                }
                if route.loot {
                    self.retain_area_journal(state, "loot-midfight.journal")?;
                }
                self.capture = Some("area-paused-fight.png");
                route.stage = 18;
            }
            18 => {
                app.press_key(Some(KeyCode::F9), false, None);
                route.stage = 7;
            }
            7 => {
                if snapshot != route.saved.clone().unwrap() || state.auto_attack.is_some() {
                    return Err("Actual-area mid-fight load changed state/input.".into());
                }
                let paused = state.paused;
                if paused {
                    app.press_key(Some(KeyCode::KeyP), false, None);
                }
                Self::area_target(app, def.targets()[0])?;
                // C cancels a restored manual swing before it can toggle auto-attack.
                if snapshot.practice.is_some_and(|r| r.player_swing.is_some()) {
                    app.press_key(Some(KeyCode::KeyC), false, None);
                }
                app.press_key(Some(KeyCode::KeyC), false, None);
                if !matches!(&app.mode, Some(Mode::Play {state,..}) if state.auto_attack == Some(world_core::practice::Opponent::Area(def.targets()[0])))
                {
                    return Err("Normal mid-fight C resume did not enable auto-attack.".into());
                }
                self.capture = Some("area-resumed-fight.png");
                route.stage = 8;
            }
            8 if snapshot.practice.is_some_and(|r| !r.active()) => {
                if snapshot.practice.unwrap().outcome != Outcome::Won
                    || snapshot.area_objective.kills() != route.index as u16 + 1
                {
                    return Err("Actual-area normal combat victory/progress mismatch.".into());
                }
                if route.loot {
                    Self::area_loot_counts(state, snapshot.clone(), &def, route.index + 1)?;
                }
                route.index += 1;
                if route.index == usize::from(def.required()) {
                    if snapshot.area_objective.phase() != ObjectivePhase::Ready {
                        return Err("Area objective is not ready after required victories.".into());
                    }
                    self.capture = Some("area-ready.png");
                    route.stage = 10;
                } else {
                    self.capture = Some("area-first-win.png");
                    route.stage = 4;
                }
            }
            11 if self.frames >= route.frame + 3 && def.equipment_reward() => {
                let item = state
                    .area_equipment_offer()
                    .ok_or("Missing equipment reward offer")?;
                Self::area_ui_hit(app, ui::game::Hit::ClaimAreaEquipment(item as u32))?;
                let after = Self::entry_snapshot(app)?;
                let job = after.career.main().ok_or("Missing reward job")?;
                let xp = |cp: save::Snapshot| -> Result<u32, String> {
                    Ok(cp
                        .career
                        .progress(job, world_core::job_content::rules_for(cp.career)?)?
                        .total_xp)
                };
                let mut expected_bag = snapshot.inventory;
                if !expected_bag.add(item, 1)
                    || after.inventory != expected_bag
                    || after.area_objective.equipment_claimed() != Some(item)
                    || xp(after.clone())? != xp(snapshot.clone())?
                    || after.health != snapshot.health
                    || after.progression != snapshot.progression
                    || !after.career.upgrades_enabled()
                {
                    return Err(
                        "Ordinary dialogue equipment claim altered unrelated rewards/resources."
                            .into(),
                    );
                }
                self.note(format!("actual_equipment_reward=clicked Claim equipment for {}; one owned weapon added; EXP/HP/wins and equipped starter unchanged", item.label()));
                self.capture = Some("area-equipment-reward.png");
                route.frame = self.frames;
                route.stage = 20;
            }
            11 | 20 if self.frames >= route.frame + 3 => {
                Self::area_ui_hit(app, ui::game::Hit::DialogueContinue)?;
                app.press_key(Some(KeyCode::KeyI), false, None);
                for _ in 0..16 {
                    app.press_key(Some(KeyCode::ArrowUp), false, None);
                }
                app.press_key(Some(KeyCode::Enter), false, None);
                if Self::entry_snapshot(app)?.inventory.weapon.is_some() {
                    return Err("Normal inventory unequip failed.".into());
                }
                self.capture = Some("area-unarmed.png");
                route.stage = 12;
            }
            12 => {
                Self::area_ui_hit(
                    app,
                    ui::game::Hit::ChooseWeapon(Some(world_core::inventory::Item::decode(
                        if def.equipment_reward() {
                            world_core::equipment_upgrades::for_job(snapshot.career.main().unwrap())
                                .item_id
                        } else {
                            world_core::inventory::Item::OnionSword as u32
                        },
                    )? as u32)),
                )?;
                if Self::entry_snapshot(app)?.inventory.weapon.is_some() {
                    return Err(
                        "Inventory selection unexpectedly equipped or changed authority.".into(),
                    );
                }
                route.stage = 19;
            }
            19 => {
                let item = if def.equipment_reward() {
                    state
                        .area_equipment_offer()
                        .ok_or("Missing claimed equipment identity")?
                } else {
                    world_core::inventory::Item::OnionSword
                };
                Self::area_ui_hit(app, ui::game::Hit::Equip(Some(item as u32)))?;
                if Self::entry_snapshot(app)?.inventory.weapon != Some(item) {
                    return Err("Normal inventory starter-sword equip failed.".into());
                }
                if route.loot {
                    let Some(Mode::Play { state, .. }) = &app.mode else {
                        unreachable!()
                    };
                    let expected: Vec<_> = state
                        .area_loot_def
                        .as_ref()
                        .unwrap()
                        .offers()
                        .iter()
                        .map(|drop| drop.material as u32)
                        .collect::<std::collections::BTreeSet<_>>()
                        .into_iter()
                        .map(|id| world_core::inventory::Item::decode(id).unwrap())
                        .filter(|item| state.inventory.count(*item) > 0)
                        .map(|item| format!("{} x{}", item.label(), state.inventory.count(item)))
                        .collect();
                    if !matches!(state.game_ui_model("NativeArea").modal, Some(ui::game::Modal::Inventory { contents, .. }) if expected.iter().all(|line| contents.contains(line)))
                    {
                        return Err(
                            "Native inventory does not present exact owned material counts.".into(),
                        );
                    }
                    self.note(format!("area_loot_inventory={}; ordinary victories; original-textured inventory; no item grants", expected.join("; ")));
                }
                self.note(format!("actual_equipment=ordinary I/Up/Enter unequip and clicked owned {} selection/Equip; dedicated inventory details/counts", item.label()));
                self.capture = Some("area-inventory.png");
                route.stage = 17;
            }
            17 => {
                Self::area_ui_hit(app, ui::game::Hit::InventoryClose)?;
                app.press_key(Some(KeyCode::KeyP), false, None);
                route.saved = Some(Self::entry_snapshot(app)?);
                app.press_key(Some(KeyCode::F5), false, None);
                route.stage = 13;
            }
            13 => {
                if state.saved_record(save)? != route.saved.clone().unwrap() {
                    return Err("Claimed area save changed state.".into());
                }
                if route.loot {
                    self.retain_area_journal(state, "loot-claimed.journal")?;
                }
                app.focused = false;
                app.sync_host();
                self.reconnect_entry(app)?;
                app.focused = true;
                app.sync_host();
                app.press_key(Some(KeyCode::F9), false, None);
                if !matches!(&app.mode, Some(Mode::Play {session,..}) if session.pending()) {
                    return Err("Focused normal F9 did not submit Continue.".into());
                }
                // Losing focus while the request is pending freezes the restored
                // host for an exact receipt comparison; input was sent focused.
                app.focused = false;
                app.sync_host();
                route.stage = 15;
            }
            15 if playing => {
                if snapshot != route.saved.clone().unwrap()
                    || snapshot.area_objective.phase() != ObjectivePhase::Claimed
                {
                    return Err("Fresh actual-area worker Continue changed claimed state.".into());
                }
                if route.loot {
                    Self::area_loot_counts(state, snapshot.clone(), &def, route.index)?;
                    self.unchanged_area_journal(state, "loot-claimed.journal")?;
                    self.note(format!("area_loot_continue=exact material bag/pool/world binding; unchanged journal during fresh-worker Continue; {}",if state.wallet.enabled(){"Save36/Journal23"}else{"Save35/Journal22"}));
                }
                app.focused = true;
                app.sync_host();
                app.press_key(Some(KeyCode::KeyE), false, None);
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.career != snapshot.career
                    || state.area_objective != snapshot.area_objective
                {
                    return Err("Continued area objective re-awarded EXP.".into());
                }
                if def.equipment_reward() {
                    let item = state
                        .area_equipment_offer()
                        .ok_or("Missing continued reward")?;
                    if snapshot.area_objective.equipment_claimed() != Some(item)
                        || snapshot.inventory.count(item) != 1
                        || snapshot.inventory.weapon != Some(item)
                        || state.snapshot(snapshot.zone) != snapshot
                    {
                        return Err("Continued equipment reward was lost or re-awarded.".into());
                    }
                    app.press_key(Some(KeyCode::KeyY), false, None);
                    if Self::entry_snapshot(app)? != snapshot {
                        return Err("Continued keyboard reward changed saved state.".into());
                    }
                }
                self.capture = Some("area-continued.png");
                route.stage = 16;
            }
            16 if route.shop => {
                let paused = state.paused;
                app.press_key(Some(KeyCode::Escape), false, None);
                if paused {
                    app.press_key(Some(KeyCode::KeyP), false, None);
                }
                app.press_key(Some(KeyCode::KeyE), false, None);
                route.stage = 80;
            }
            16 if route.items => {
                let paused = state.paused;
                app.press_key(Some(KeyCode::Escape), false, None);
                if paused {
                    app.press_key(Some(KeyCode::KeyP), false, None);
                }
                app.press_key(Some(KeyCode::KeyI), false, None);
                route.stage = 60;
            }
            16 if route.menus => {
                let paused = state.paused;
                app.press_key(Some(KeyCode::Escape), false, None);
                if paused {
                    app.press_key(Some(KeyCode::KeyP), false, None);
                }
                app.press_key(Some(KeyCode::KeyK), false, None);
                route.frame = self.frames;
                route.stage = 40;
            }
            40 if self.frames >= route.frame + 3 => {
                let model = state.game_ui_model("NativeArea");
                if !matches!(&model.modal,Some(ui::game::Modal::Career{selected:1,spells,progress,..}) if spells.len()==2 && progress.len()==6 && spells.iter().all(|s|s.blocker.is_some()))
                {
                    return Err(
                        "Native Warrior magic panel failed read-only blocked-scroll readiness."
                            .into(),
                    );
                }
                if matches!(&app.mode,Some(Mode::Play{hud,..}) if hud.modal_hit_center(ui::game::Hit::LearnSpell(1)).is_some())
                {
                    return Err("Blocked native scroll has an actionable Learn control.".into());
                }
                self.capture = Some("area-magic.png");
                route.stage = 50;
            }
            50 => {
                Self::area_ui_hit(app, ui::game::Hit::ChooseSpell(159))?;
                route.stage = 41;
            }
            41 => {
                if !matches!(
                    state.game_ui_model("NativeArea").modal,
                    Some(ui::game::Modal::Career { selected: 159, .. })
                ) {
                    return Err("Native clicked Stone selection failed.".into());
                }
                self.capture = Some("area-magic-stone.png");
                route.stage = 51;
            }
            51 => {
                Self::area_ui_hit(app, ui::game::Hit::CareerClose)?;
                app.press_key(Some(KeyCode::Escape), false, None);
                route.saved = Some(Self::entry_snapshot(app)?);
                route.frame = self.frames;
                route.stage = 42;
            }
            42 if self.frames >= route.frame + 3 => {
                if !state.paused || snapshot != route.saved.clone().unwrap() {
                    return Err(
                        "Native game menu failed to freeze complete host checkpoint.".into(),
                    );
                }
                self.capture = Some("area-game-menu.png");
                route.stage = 52;
            }
            52 => {
                Self::area_ui_hit(app, ui::game::Hit::PauseChoice(1))?;
                route.stage = 43;
            }
            43 => {
                if state.saved_record(save)? != route.saved.clone().unwrap()
                    || snapshot != route.saved.clone().unwrap()
                    || !matches!(state.game_ui_model("NativeArea").modal,Some(ui::game::Modal::Pause{busy:false,message:Some(m),..}) if m=="Journey saved.")
                {
                    return Err("Native clicked menu Save failed exact async persistence.".into());
                }
                self.capture = Some("area-menu-saved.png");
                route.stage = 53;
            }
            53 => {
                Self::area_ui_hit(app, ui::game::Hit::PauseChoice(3))?;
                route.stage = 44;
            }
            44 => {
                if !matches!(
                    state.game_ui_model("NativeArea").modal,
                    Some(ui::game::Modal::Pause {
                        confirm_exit: true,
                        ..
                    })
                ) {
                    return Err("Native exit prompt was not reached.".into());
                }
                self.capture = Some("area-exit-confirm.png");
                route.stage = 54;
            }
            54 => {
                Self::area_ui_hit(app, ui::game::Hit::PauseCancelExit)?;
                route.stage = 45;
            }
            45 => {
                Self::area_ui_hit(app, ui::game::Hit::PauseChoice(0))?;
                if !matches!(&app.mode,Some(Mode::Play{state,..}) if !state.paused && !state.pause_menu_open())
                {
                    return Err("Native clicked menu Resume failed.".into());
                }
                self.capture = Some("area-menu-resumed.png");
                self.note("game_menus=owned-font Character & Magic; exact blocked Warrior scrolls; clicked Stone/Close; paused full-checkpoint freeze; clicked async Save matches disk; Exit without saving prompt/Cancel; clicked Resume".into());
                route.stage = 46;
            }
            16 | 46 => {
                let job = snapshot.career.main().ok_or("Missing actual-area job")?;
                let xp = snapshot
                    .career
                    .progress(job, world_core::job_content::rules_for(snapshot.career)?)?
                    .total_xp;
                self.note(format!("actual_area=normal entry/walking/Tab/action-click/C/E; {} victories; final job EXP={xp}; exact mid-fight save/load and fresh-worker claimed Continue; no duplicate reward; source IDs, decoded creature rig, authored book; retail actor/model mappings unverified",snapshot.progression.wins));
                if route.level_five {
                    if !route.loot
                        || !route.menus
                        || snapshot.inventory.weapon != Some(Item::BronzeSword)
                    {
                        return Err(
                            "Level5 route needs the ordinary shop/loot/menu route first.".into(),
                        );
                    }
                    route.stage = 120;
                } else {
                    self.done = true;
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn advance_area_shop(&mut self, app: &mut App, route: &mut AreaRoute) -> Result<(), String> {
        use ui::game::{Hit, Modal};
        use world_core::inventory::Item;
        let Some(Mode::Play {
            state,
            save,
            session,
            ..
        }) = &app.mode
        else {
            return Err("Missing supplies UI".into());
        };
        if state.storage_pending() || session.pending() {
            return Ok(());
        }
        let snapshot = state.snapshot(save.zone);
        let rabbit = state.loot.rabbit_enabled();
        let sold_item = if rabbit {
            Item::RabbitHide
        } else {
            Item::BatWing
        };
        let sold_count = if rabbit { 2 } else { 1 };
        let price = if rabbit { 40 } else { 10 };
        let bought_item = if rabbit {
            Item::BronzeSword
        } else {
            Item::TrainingSalve
        };
        let bought_count = if rabbit { 1 } else { 2 };
        match route.stage {
            80 if state.conversation.is_open() => {
                Self::area_ui_hit(
                    app,
                    Hit::OpenSupplies(
                        state
                            .area_shop_def
                            .as_ref()
                            .ok_or("Missing explicit supplies actor")?
                            .actor(),
                    ),
                )?;
                route.stage = 81;
            }
            81 => {
                if !matches!(
                    state.game_ui_model("NativeArea").modal,
                    Some(Modal::Shop {
                        gil: 0,
                        sell: false,
                        ..
                    })
                ) {
                    return Err("Initial supplies modal/gil differs".into());
                }
                self.capture = Some("area-shop.png");
                route.saved = Some(snapshot);
                route.stage = 82;
            }
            82 => {
                Self::area_ui_hit(app, Hit::ShopTab(true))?;
                route.stage = 83;
            }
            83 => {
                Self::area_ui_hit(app, Hit::ShopChoose(sold_item as u32))?;
                if rabbit {
                    app.press_key(Some(KeyCode::ArrowRight), false, None);
                }
                app.press_key(Some(KeyCode::Enter), false, None);
                route.stage = 84;
            }
            84 => {
                if !matches!(state.game_ui_model("NativeArea").modal,Some(Modal::Shop{confirmation:Some(c),..}) if !c.yes && c.total==price && c.count==sold_count)
                {
                    return Err("Sale confirmation must default Cancel at the exact quote".into());
                }
                if snapshot != route.saved.clone().unwrap() {
                    return Err("Sale prompt changed frozen world".into());
                }
                self.capture = Some("area-shop-cancel.png");
                route.stage = 85;
            }
            85 => {
                Self::area_ui_hit(app, Hit::ShopCancel)?;
                if Self::entry_snapshot(app)? != route.saved.clone().unwrap() {
                    return Err("Cancelled sale changed checkpoint".into());
                }
                app.press_key(Some(KeyCode::Enter), false, None);
                app.press_key(Some(KeyCode::ArrowRight), false, None);
                route.stage = 86;
            }
            86 => {
                self.capture = Some("area-shop-sell-confirm.png");
                route.stage = 87;
            }
            87 => {
                Self::area_ui_hit(app, Hit::ShopConfirm)?;
                let actual = Self::entry_snapshot(app)?;
                let mut expected = route.saved.clone().unwrap();
                if !expected.inventory.remove(sold_item, sold_count) {
                    return Err("Missing earned materials".into());
                }
                let mut wallet = expected.wallet.encode();
                wallet[16..20].copy_from_slice(&price.to_le_bytes());
                expected.wallet = world_core::currency::Wallet::decode(&wallet)?;
                if actual != expected {
                    return Err("Sale changed fields beyond quoted materials and gil".into());
                }
                route.saved = Some(actual);
                route.stage = 88;
            }
            88 => {
                self.capture = Some("area-shop-sold.png");
                route.stage = 89;
            }
            89 => {
                Self::area_ui_hit(app, Hit::ShopClose)?;
                app.press_key(Some(KeyCode::Escape), false, None);
                route.stage = 90;
            }
            90 => {
                route.saved = Some(snapshot);
                Self::area_ui_hit(app, Hit::PauseChoice(1))?;
                route.stage = 91;
            }
            91 => {
                if state.saved_record(save)? != route.saved.clone().unwrap()
                    || snapshot != route.saved.clone().unwrap()
                    || snapshot.wallet.gil() != price
                {
                    return Err("Sold gil Save differs".into());
                }
                self.retain_area_journal(state, "shop-sold.journal")?;
                Self::area_ui_hit(app, Hit::PauseChoice(0))?;
                app.press_key(Some(KeyCode::KeyE), false, None);
                route.stage = 92;
            }
            92 if state.conversation.is_open() => {
                Self::area_ui_hit(
                    app,
                    Hit::OpenSupplies(
                        state
                            .area_shop_def
                            .as_ref()
                            .ok_or("Missing explicit supplies actor")?
                            .actor(),
                    ),
                )?;
                route.stage = 93;
            }
            93 => {
                Self::area_ui_hit(app, Hit::ShopChoose(bought_item as u32))?;
                if !rabbit {
                    app.press_key(Some(KeyCode::ArrowRight), false, None);
                }
                route.stage = 94;
            }
            94 => {
                if !matches!(
                    state.game_ui_model("NativeArea").modal,
                    Some(Modal::Shop {
                        sell: false,
                        quantity,
                        total,
                        gil,
                        blocker: None,
                        ..
                    }) if quantity == bought_count && total == price && gil == price
                ) {
                    return Err("Purchase quote differs".into());
                }
                route.saved = Some(snapshot);
                self.capture = Some("area-shop-buy.png");
                route.stage = 95;
            }
            95 => {
                Self::area_ui_hit(app, Hit::ShopTrade)?;
                route.stage = 96;
            }
            96 => {
                if !matches!(state.game_ui_model("NativeArea").modal,Some(Modal::Shop{confirmation:Some(c),..}) if !c.yes && c.total==price && c.count==bought_count)
                {
                    return Err("Buy confirmation differs".into());
                }
                self.capture = Some("area-shop-buy-confirm.png");
                route.stage = 97;
            }
            97 => {
                Self::area_ui_hit(app, Hit::ShopConfirm)?;
                let actual = Self::entry_snapshot(app)?;
                let mut expected = route.saved.clone().unwrap();
                if !expected.inventory.add(bought_item, bought_count) {
                    return Err("Purchase expected capacity".into());
                }
                let mut wallet = expected.wallet.encode();
                wallet[16..20].copy_from_slice(&0u32.to_le_bytes());
                expected.wallet = world_core::currency::Wallet::decode(&wallet)?;
                if actual != expected {
                    return Err("Purchase changed fields beyond quoted item and gil".into());
                }
                self.capture = Some("area-shop-bought.png");
                route.saved = Some(actual);
                route.stage = 98;
            }
            98 => {
                Self::area_ui_hit(app, Hit::ShopClose)?;
                app.press_key(Some(KeyCode::Escape), false, None);
                route.stage = 99;
            }
            99 => {
                route.saved = Some(snapshot);
                Self::area_ui_hit(app, Hit::PauseChoice(1))?;
                route.stage = 100;
            }
            100 => {
                if state.saved_record(save)? != route.saved.clone().unwrap()
                    || snapshot != route.saved.clone().unwrap()
                {
                    return Err("Purchased supplies Save differs".into());
                }
                self.retain_area_journal(state, "shop-bought.journal")?;
                app.focused = false;
                app.sync_host();
                self.reconnect_entry(app)?;
                app.focused = true;
                app.sync_host();
                app.press_key(Some(KeyCode::F9), false, None);
                app.focused = false;
                app.sync_host();
                route.stage = 101;
            }
            101 if session.playing => {
                if snapshot != route.saved.clone().unwrap() || state.shop.is_some() {
                    return Err("Fresh Continue changed purchase or retained shop".into());
                }
                self.unchanged_area_journal(state, "shop-bought.journal")?;
                app.focused = true;
                app.sync_host();
                app.press_key(Some(KeyCode::KeyE), false, None);
                route.stage = 102;
            }
            102 if state.conversation.is_open() => {
                Self::area_ui_hit(
                    app,
                    Hit::OpenSupplies(
                        state
                            .area_shop_def
                            .as_ref()
                            .ok_or("Missing explicit supplies actor")?
                            .actor(),
                    ),
                )?;
                route.stage = 103;
            }
            103 => {
                if !matches!(state.game_ui_model("NativeArea").modal,Some(Modal::Shop{gil:0,choices,..}) if choices.iter().any(|o|o.id==bought_item as u32 && o.owned==if rabbit { 1 } else { 5 }))
                {
                    return Err("Continued supplies ownership/gil differs".into());
                }
                self.capture = Some("area-shop-continued.png");
                self.note(format!("shop_trade=ordinary earned {} x{} sold for {} authored gil; Cancel unchanged; bought {} x{}; exact frozen save; fresh-worker Continue leaves disk unchanged; other items, HP/MP, EXP and objective preserved", sold_item.label(), sold_count, price, bought_item.label(), bought_count));
                route.stage = 104;
            }
            104 => {
                Self::area_ui_hit(app, Hit::ShopClose)?;
                if rabbit {
                    app.press_key(Some(KeyCode::KeyI), false, None);
                    route.stage = 105;
                } else {
                    app.press_key(Some(KeyCode::KeyE), false, None);
                    route.shop = false;
                    route.stage = 16;
                }
            }
            105 => {
                Self::area_ui_hit(app, Hit::ChooseWeapon(Some(bought_item as u32)))?;
                route.stage = 106;
            }
            106 => {
                Self::area_ui_hit(app, Hit::Equip(Some(bought_item as u32)))?;
                let actual = Self::entry_snapshot(app)?;
                if actual.inventory.weapon != Some(bought_item)
                    || actual.inventory.count(bought_item) != 1
                    || actual.wallet.gil() != 0
                {
                    return Err("Earned weapon equip failed".into());
                }
                route.stage = 107;
            }
            107 => {
                self.capture = Some("area-shop-equipped.png");
                route.stage = 108;
            }
            108 => {
                Self::area_ui_hit(app, Hit::InventoryClose)?;
                app.press_key(Some(KeyCode::Escape), false, None);
                route.stage = 109;
            }
            109 => {
                route.saved = Some(snapshot);
                Self::area_ui_hit(app, Hit::PauseChoice(1))?;
                route.stage = 110;
            }
            110 => {
                if state.saved_record(save)? != route.saved.clone().unwrap()
                    || snapshot != route.saved.clone().unwrap()
                    || snapshot.inventory.weapon != Some(bought_item)
                {
                    return Err("Equipped upgrade Save differs".into());
                }
                self.retain_area_journal(state, "shop-equipped.journal")?;
                Self::area_ui_hit(app, Hit::PauseChoice(0))?;
                app.press_key(Some(KeyCode::KeyE), false, None);
                route.shop = false;
                route.stage = 16;
            }
            _ => {}
        }
        Ok(())
    }
    fn advance_area_items(&mut self, app: &mut App, route: &mut AreaRoute) -> Result<(), String> {
        use ui::game::{Hit, Modal};
        use world_core::inventory::Item;
        let Some(Mode::Play {
            state,
            save,
            session,
            ..
        }) = &app.mode
        else {
            return Err("Missing item UI state".into());
        };
        if state.storage_pending() || session.pending() {
            return Ok(());
        }
        let snapshot = state.snapshot(save.zone);
        match route.stage {
            60 => {
                Self::area_ui_hit(app, Hit::InventoryItems)?;
                route.stage = 61;
            }
            61 => {
                if !matches!(state.game_ui_model("NativeArea").modal,Some(Modal::Items{choices,..}) if choices.iter().any(|i|i.id==922&&i.count==1)&&choices.iter().any(|i|i.id==891&&i.count==1))
                {
                    return Err("Ordinary item bag missing exact material counts".into());
                }
                self.capture = Some("area-items.png");
                route.stage = 62;
            }
            62 => {
                if snapshot.health.hp >= state.resource_caps().hp {
                    return Err("Ordinary native item use requires combat injuries".into());
                }
                Self::area_ui_hit(app, Hit::UseItem(Item::TrainingSalve as u32))?;
                let actual = Self::entry_snapshot(app)?;
                let mut expected = snapshot.clone();
                if !expected.inventory.remove(Item::TrainingSalve, 1) {
                    return Err("Missing salve".into());
                }
                {
                    let expected = expected.data_mut();
                    expected
                        .health
                        .heal_for_cap(30, world_core::resources::caps(expected.career).hp)
                };
                if expected.health.hp == world_core::resources::caps(expected.career).hp
                    && expected.magic.mana == world_core::resources::caps(expected.career).mp
                {
                    expected.health.resting = None;
                }
                let player_hp = expected.health.hp;
                if let Some(round) = &mut expected.practice {
                    round.player_hp = player_hp;
                    round.notice = "Training salve restores HP (up to 30).";
                }
                expected.clock = actual.clock;
                expected.area_combat = actual.area_combat;
                expected.area_motion = actual.area_motion;
                if expected != actual {
                    return Err("Item Use changed unexpected checkpoint state".into());
                }
                self.note("items_use=clicked ordinary owned Salve; exactly one consumed; HP increases by min(30,missing); other character fields unchanged; independent clock/enemy recovery continues".into());
                route.stage = 63;
            }
            63 => {
                self.capture = Some("area-items-used.png");
                route.stage = 64;
            }
            64 => {
                Self::area_ui_hit(app, Hit::ChooseItem(Item::BatWing as u32))?;
                route.stage = 65;
            }
            65 => {
                if !matches!(
                    state.game_ui_model("NativeArea").modal,
                    Some(Modal::Items {
                        selected: Some(922),
                        quantity: 1,
                        owned: 1,
                        use_blocker: Some(_),
                        discard_blocker: None,
                        ..
                    })
                ) {
                    return Err("Material selection readiness incorrect".into());
                }
                self.capture = Some("area-item-wing.png");
                route.stage = 66;
            }
            66 => {
                route.saved = Some(snapshot);
                Self::area_ui_hit(app, Hit::DiscardItem(922))?;
                route.stage = 67;
            }
            67 => {
                if !matches!(state.game_ui_model("NativeArea").modal,Some(Modal::Items{confirmation:Some(c),..}) if c.item==922&&c.count==1&&c.expected==1&&!c.yes)
                {
                    return Err("Discard prompt did not default Cancel".into());
                }
                self.capture = Some("area-item-cancel.png");
                route.stage = 68;
            }
            68 => {
                Self::area_ui_hit(app, Hit::ItemCancelDiscard)?;
                route.stage = 69;
            }
            69 => {
                let before = route.saved.clone().unwrap();
                if snapshot.inventory != before.inventory
                    || snapshot.health != before.health
                    || snapshot.career != before.career
                    || snapshot.progression != before.progression
                    || snapshot.loot != before.loot
                {
                    return Err("Cancel altered item/resources/rewards".into());
                }
                Self::area_ui_hit(app, Hit::DiscardItem(922))?;
                route.stage = 70;
            }
            70 => {
                self.capture = Some("area-item-confirm.png");
                route.stage = 71;
            }
            71 => {
                let before = snapshot.clone();
                Self::area_ui_hit(app, Hit::ItemConfirmDiscard)?;
                let actual = Self::entry_snapshot(app)?;
                let mut expected = before.clone();
                assert!(expected.inventory.remove(Item::BatWing, 1));
                expected.clock = actual.clock;
                expected.area_combat = actual.area_combat;
                expected.area_motion = actual.area_motion;
                if expected != actual {
                    return Err("Confirmed discard changed more than owned Wing".into());
                }
                self.note("items_discard=clicked Bat Wing x1; default Cancel preserves all items; explicit Confirm removes exactly one; gear/HP/MP/EXP/wins/pool/binding unchanged; no fixtures".into());
                route.stage = 72;
            }
            72 => {
                self.capture = Some("area-item-discarded.png");
                route.stage = 73;
            }
            73 => {
                Self::area_ui_hit(app, Hit::InventoryClose)?;
                app.press_key(Some(KeyCode::Escape), false, None);
                route.stage = 74;
            }
            74 => {
                route.saved = Some(snapshot);
                Self::area_ui_hit(app, Hit::PauseChoice(1))?;
                route.stage = 75;
            }
            75 => {
                if state.saved_record(save)? != route.saved.clone().unwrap()
                    || snapshot != route.saved.clone().unwrap()
                {
                    return Err("Item management Save was not exact".into());
                }
                self.retain_area_journal(state, "items-discarded.journal")?;
                app.focused = false;
                app.sync_host();
                self.reconnect_entry(app)?;
                app.focused = true;
                app.sync_host();
                app.press_key(Some(KeyCode::F9), false, None);
                app.focused = false;
                app.sync_host();
                route.stage = 76;
            }
            76 if session.playing => {
                if snapshot != route.saved.clone().unwrap() {
                    return Err("Item management Continue changed exact checkpoint".into());
                }
                self.unchanged_area_journal(state, "items-discarded.journal")?;
                app.focused = true;
                app.sync_host();
                app.press_key(Some(KeyCode::KeyI), false, None);
                route.stage = 77;
            }
            77 => {
                Self::area_ui_hit(app, Hit::InventoryItems)?;
                route.stage = 78;
            }
            78 => {
                if !matches!(state.game_ui_model("NativeArea").modal,Some(Modal::Items{choices,..}) if !choices.iter().any(|i|i.id==922)&&choices.iter().any(|i|i.id==891&&i.count==1)&&choices.iter().any(|i|i.id==2&&i.count==2))
                {
                    return Err("Continued item bag differs".into());
                }
                self.capture = Some("area-items-continued.png");
                self.note("items_continue=exact frozen Save35/Journal22; fresh-worker Continue leaves disk unchanged; Wing absent, Fang x1, Salve x2; no repeated item/reward grant".into());
                route.stage = 79;
            }
            79 => {
                app.press_key(Some(KeyCode::KeyI), false, None);
                app.press_key(Some(KeyCode::KeyE), false, None);
                route.items = false;
                route.stage = 16;
            }
            _ => {}
        }
        Ok(())
    }
    fn area_loot_counts(
        state: &world_core::authority::State,
        snapshot: save::Snapshot,
        objective: &world_core::area_objective::Definition,
        victories: usize,
    ) -> Result<(), String> {
        let loot = state
            .area_loot_def
            .as_ref()
            .ok_or("Missing native loot definition")?;
        if snapshot.area_loot.identity() != loot.identity() {
            return Err("Native loot identity mismatch.".into());
        }
        for material in [
            world_core::area_loot::Material::RabbitHide,
            world_core::area_loot::Material::BatFang,
            world_core::area_loot::Material::BatWing,
            world_core::area_loot::Material::BombAsh,
            world_core::area_loot::Material::BirdFeather,
        ] {
            let expected: u32 = (0..victories)
                .filter_map(|i| loot.offer(objective.targets()[i % objective.targets().len()]))
                .filter(|d| d.material == material)
                .map(|d| u32::from(d.count))
                .sum();
            let pending: u32 = snapshot
                .loot
                .slots()
                .iter()
                .filter(|s| s.item == Some(material.item()))
                .map(|s| u32::from(s.count))
                .sum();
            if u32::from(snapshot.inventory.count(material.item())) + pending != expected {
                return Err("Native material counts differ from ordinary victory edges.".into());
            }
        }
        Ok(())
    }
    pub fn enable_falling(
        &mut self,
        choices: &[crate::world_menu::Choice],
        route: FallRoute,
    ) -> Result<(), String> {
        use world_host::{
            identity::{Appearance, CharacterEntry},
            Host,
        };
        let first = choices.first().ok_or("Falling check needs a catalog")?;
        let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&first.path))?;
        if bundle.zone != world_host::connections::PASHHOW {
            return Err("Falling check needs supported Pashhow first".into());
        }
        let root = self.output.join("profile");
        let mut entry = CharacterEntry::load(&root);
        let store = save::SaveStore::new(&root, bundle.zone);
        let mut host = Host::new(
            crate::play::PlayState::build_authority(&bundle.terrain)?,
            entry.gate(),
            store.clone(),
        );
        entry.enter_with_starting_job(
            "FallWalker".into(),
            Appearance::Default,
            Some(world_core::jobs::Job::Warrior),
        )?;
        host.begin_shared_character(&entry)?;
        let z = if route == FallRoute::Void { 600. } else { 692. };
        let ground = host
            .state()
            .collision
            .ground(glam::Vec2::new(548., z), -16.)
            .ok_or("Pashhow drop approach missing")?;
        let mut seed = host.checkpoint();
        seed.position = Vec3::new(548., ground.height, z);
        seed.heading = std::f32::consts::PI;
        seed.health.hp = 70;
        seed.inventory.remove(Item::TrainingSalve, 1);
        host.restore(seed.clone())?;
        host.save(
            &store,
            save::Camera {
                yaw: 0.,
                pitch: 0.35,
                distance: 6.,
            },
        )?;
        self.falling = Some(Box::new(FallCheck {
            route,
            recovery_stall: false,
            stage: 0,
            baseline: host.saved_record(&store)?,
            saved: None,
            frame: 0,
        }));
        self.note(format!("fall_seed=trusted supported Pashhow pose at z={z}; runtime Continue, ordinary S movement, gravity, pause, save and fresh-worker Continue"));
        Ok(())
    }
    fn advance_falling(&mut self, app: &mut App, f: &mut FallCheck) -> Result<(), String> {
        use world_core::falling::Motion;
        if self.capture.is_some() || !app.focused || app.world_busy() {
            return Ok(());
        }
        if f.stage == 0 {
            Self::key(app, KeyCode::Escape)?;
            Self::key(app, KeyCode::F9)?;
            let Some(Mode::Play { state, .. }) = &app.mode else {
                unreachable!()
            };
            if state
                .player
                .position
                .distance(Vec3::from(f.baseline.position))
                > 0.01
            {
                return Err("Falling approach Continue changed pose".into());
            }
            self.capture = Some("fall-approach.png");
            f.stage = 1;
            return Ok(());
        }
        if f.route == FallRoute::Void && f.stage >= 5 {
            return self.advance_void(app, f);
        }
        let Some(Mode::Play {
            state,
            save,
            session,
            ..
        }) = &app.mode
        else {
            unreachable!()
        };
        if !session.playing || state.pending_exit().is_some() {
            return Err("Falling route lost entry or minted a boundary permit".into());
        }
        match f.stage {
            1 => {
                Self::key(app, KeyCode::KeyS)?;
                f.stage = 2;
            }
            2 if state.player.motion.airborne() => {
                app.keys.remove(&KeyCode::KeyS);
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                let now = state.snapshot(save.zone);
                if !state.paused || !now.motion.airborne() || state.saved_record(save)? != now {
                    return Err("Airborne pause/save changed or omitted vertical state".into());
                }
                f.saved = Some(now);
                f.frame = self.frames;
                self.capture = Some("fall-paused.png");
                f.stage = 3;
                self.note(format!("fall_airborne=ordinary movement left owned ledge at {:?}; full paused record committed", state.player.position));
            }
            3 => {
                if state.snapshot(save.zone) != f.saved.clone().unwrap() {
                    return Err("Paused fall advanced".into());
                }
                if self.frames < f.frame + 8 {
                    return Ok(());
                }
                for key in [KeyCode::KeyH, KeyCode::Digit1, KeyCode::KeyV] {
                    Self::key(app, key)?;
                }
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.snapshot(save.zone) != f.saved.clone().unwrap() {
                    return Err("Falling action attempt changed frozen gameplay".into());
                }
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.snapshot(save.zone) != f.saved.clone().unwrap() {
                    return Err("Fresh-worker Continue lost falling state".into());
                }
                Self::key(app, KeyCode::KeyP)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                f.saved = Some(state.snapshot(save.zone));
                f.frame = self.frames;
                self.capture = Some("fall-continued.png");
                f.stage = 4;
                self.note("fall_continue=exact velocity/takeoff/timer/pose restored by a fresh worker; eight paused frames preserved state; rest/item/emote attempts did not alter the committed record".into());
            }
            4 => {
                if !state.paused || state.snapshot(save.zone) != f.saved.clone().unwrap() {
                    return Err("Continued pause lost falling state".into());
                }
                if self.frames < f.frame + 8 {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                if f.route == FallRoute::Void {
                    Self::key(app, KeyCode::KeyS)?;
                }
                f.stage = 5;
            }
            5 if state.player.motion == Motion::Recovering => {
                return Err("Supported Pashhow drop used missing-ground recovery".into())
            }
            5 if state.player.motion == Motion::Grounded => {
                if state.player.position.y >= f.baseline.position[1] - 1.
                    || state.health != f.baseline.health
                    || state.inventory != f.baseline.inventory
                    || state.loot != f.baseline.loot
                {
                    return Err("Fall did not land below approach with resources intact".into());
                }
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                f.saved = Some(state.saved_record(save)?);
                self.capture = Some("fall-landed.png");
                f.stage = 6;
                self.note(format!("fall_landed=gravity without movement input reached supported owned floor at {:?}; HP/inventory/loot unchanged", state.player.position));
            }
            6 => {
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.snapshot(save.zone) != f.saved.clone().unwrap() {
                    return Err("Landed Continue changed state".into());
                }
                self.note(
                    "fall_landed_continue=exact grounded record restored by fresh worker".into(),
                );
                self.phase = Phase::Done;
                self.done = true;
                self.report("PASS")?;
            }
            _ => {}
        }
        Ok(())
    }
    fn advance_void(&mut self, app: &mut App, f: &mut FallCheck) -> Result<(), String> {
        use world_core::falling::Motion;
        let Some(Mode::Play {
            state,
            save,
            session,
            ..
        }) = &app.mode
        else {
            unreachable!()
        };
        if !session.playing || state.pending_exit().is_some() {
            return Err("Void route lost entry or minted an exit".into());
        }
        let resources = state.health == f.baseline.health
            && state.inventory == f.baseline.inventory
            && state.loot == f.baseline.loot;
        if !resources {
            return Err("Void recovery changed HP/inventory/loot".into());
        }
        match f.stage {
            5 if state.player.motion == Motion::Grounded => {
                return Err("Void route landed unexpectedly".into())
            }
            5 if state.player.motion == Motion::Recovering => {
                if state
                    .player
                    .position
                    .distance(Vec3::from(f.baseline.position))
                    > 0.01
                {
                    return Err("Void recovery did not return to takeoff footing".into());
                }
                Self::key(app, KeyCode::KeyP)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if !state.paused || state.player.motion != Motion::Recovering {
                    return Err("Recovery was released before pause".into());
                }
                f.saved = Some(state.snapshot(save.zone));
                self.capture = Some("void-recovered-paused.png");
                f.stage = 6;
                self.note(format!("void_recovered=ordinary held movement fell into owned missing ground and recovered to {:?}; HP/items intact", state.player.position));
            }
            6 => {
                Self::key(app, KeyCode::F5)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if !state.paused
                    || state.snapshot(save.zone) != f.saved.clone().unwrap()
                    || state.saved_record(save)? != f.saved.clone().unwrap()
                {
                    return Err("Recovered pause/save lost neutral-input inhibition".into());
                }
                self.capture = Some("void-recovery-saved.png");
                f.stage = 7;
            }
            7 => {
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                Self::key(app, KeyCode::KeyP)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if !state.paused || state.snapshot(save.zone) != f.saved.clone().unwrap() {
                    return Err("Fresh Continue changed recovery record".into());
                }
                f.frame = self.frames;
                self.capture = Some("void-recovered-continued.png");
                f.stage = 8;
                self.note("void_continue=exact supported recovery pose and motion restored by fresh worker".into());
            }
            8 => {
                if !state.paused || state.snapshot(save.zone) != f.saved.clone().unwrap() {
                    return Err("Paused continued recovery changed state".into());
                }
                if self.frames < f.frame + 8 {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                f.stage = 9;
            }
            9 if state.player.motion == Motion::Grounded => {
                // A fresh press after the ordinary neutral frame may walk again.
                Self::key(app, KeyCode::KeyS)?;
                f.stage = 10;
            }
            10 if state.player.motion.airborne() => {
                f.stage = 11;
                self.note("void_repeat=after explicit neutral and a fresh S press, ordinary movement may leave footing again".into());
            }
            11 if state.player.motion == Motion::Grounded => {
                return Err("Repeated void unexpectedly landed".into())
            }
            11 if matches!(state.player.motion, Motion::Falling { origin, .. } if origin.y - state.player.position.y > 56.)
                && !f.recovery_stall =>
            {
                // The independent host crosses recovery and input expiry
                // while the viewer cannot observe the transition.
                f.recovery_stall = true;
                self.note("void_stall=500ms client-frame stall near bounded recovery; held input expires on the independent host".into());
                std::thread::sleep(Duration::from_millis(500));
            }
            11 if state.player.motion == Motion::Recovering => {
                if !f.recovery_stall {
                    return Err("Void route missed recovery-time client stall".into());
                }
                // Leave input untouched: the production viewer must clear it.
                f.frame = self.frames;
                f.stage = 12;
            }
            12 => {
                if state
                    .player
                    .position
                    .distance(Vec3::from(f.baseline.position))
                    > 0.01
                    || state.player.motion.airborne()
                {
                    return Err("Held input restarted falling after void recovery".into());
                }
                if self.frames < f.frame + 8 {
                    return Ok(());
                }
                if !app.keys.is_empty() || app.autorun || state.player.motion != Motion::Grounded {
                    return Err(
                        "Viewer failed to clear held input and acknowledge neutral recovery".into(),
                    );
                }
                self.capture = Some("void-auto-stopped.png");
                f.stage = 13;
                self.note("void_input_stop=production viewer cleared held walking/autorun; eight frames stayed at supported footing with HP/items intact".into());
            }
            13 => {
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                f.saved = Some(state.saved_record(save)?);
                f.stage = 14;
            }
            14 => {
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.snapshot(save.zone) != f.saved.clone().unwrap() {
                    return Err("Final grounded void Continue changed state".into());
                }
                self.phase = Phase::Done;
                self.done = true;
                self.note("void_grounded_continue=exact post-recovery grounded record restored by fresh worker".into());
                self.report("PASS")?;
            }
            _ => {}
        }
        Ok(())
    }
    /// Seed only the initial trusted save placement. All crossings thereafter
    /// use the ordinary Continue/input path and independently scheduled host.
    pub fn enable_boundary(&mut self, choices: &[crate::world_menu::Choice]) -> Result<(), String> {
        use world_host::{
            connections::ROLANBERRY,
            identity::{Appearance, CharacterEntry},
            Host,
        };
        let first = choices.first().ok_or("Connection check needs a catalog")?;
        let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&first.path))?;
        if bundle.zone != ROLANBERRY
            || !choices.iter().any(|c| {
                asset_cache::bundle::ExplorationBundle::zone_hint(Path::new(&c.path)).ok()
                    == Some(world_host::connections::PASHHOW)
            })
        {
            return Err(
                "Connection check needs Rolanberry first and Pashhow in the catalog.".into(),
            );
        }
        let root = self.output.join("profile");
        let mut entry = CharacterEntry::load(&root);
        let store = save::SaveStore::new(&root, bundle.zone);
        let authority = if let Some(paths) = first.area_paths() {
            crate::area_scene::Content::read(
                &paths,
                bundle.creature.as_ref(),
                Some(&bundle.character),
            )?
            .authority(&bundle.terrain, bundle.zone)?
        } else {
            crate::play::PlayState::build_authority(&bundle.terrain)?
        };
        let mut host = Host::new(authority, entry.gate(), store.clone());
        entry.enter_with_starting_job(
            "BoundaryWalker".into(),
            Appearance::Default,
            Some(world_core::jobs::Job::Warrior),
        )?;
        host.begin_shared_character(&entry)?;
        let ground = host
            .state()
            .collision
            .ground(glam::Vec2::new(-90., -911.), 6.)
            .ok_or("Boundary approach ground missing")?;
        let mut seeded = host.checkpoint();
        seeded.position = Vec3::new(-90., ground.height, -911.);
        seeded.health.hp = 70;
        seeded.inventory.remove(Item::TrainingSalve, 1);
        {
            let seeded = seeded.data_mut();
            seeded
                .career
                .award(100, world_core::job_content::rules_for(seeded.career)?)
        }?;
        host.restore(seeded.clone())?;
        host.save(
            &store,
            save::Camera {
                yaw: 0.,
                pitch: 0.35,
                distance: 6.,
            },
        )?;
        let baseline = host.saved_record(&store)?;
        let destination = choices
            .iter()
            .position(|c| {
                asset_cache::bundle::ExplorationBundle::zone_hint(Path::new(&c.path)).ok()
                    == Some(world_host::connections::PASHHOW)
            })
            .unwrap();
        self.boundary = Some(Box::new(Boundary {
            stage: 0,
            baseline,
            settled_frames: 0,
            cancelled: false,
            loading_seen: false,
            missing_tested: false,
            destination,
            destination_path: choices[destination].path.clone(),
        }));
        self.note("boundary_seed=trusted saved placement 1m before road plane; runtime uses Continue and ordinary walking, no diagnostic restore".into());
        Ok(())
    }
    fn advance_boundary(&mut self, app: &mut App, b: &mut Boundary) -> Result<(), String> {
        use world_host::connections::{PASHHOW, ROLANBERRY};
        if b.stage == 2 && !b.cancelled && app.loading.is_some() {
            Self::key(app, KeyCode::Escape)?;
            let Some(Mode::Play { state, save, .. }) = &app.mode else {
                unreachable!()
            };
            if state.pending_exit().is_some()
                || app.world_menu_open()
                || !app.keys.is_empty()
                || state.saved_record(save)? != b.baseline
            {
                return Err(
                    "Cancelled crossing changed the journal or retained a permit/input".into(),
                );
            }
            b.cancelled = true;
            b.stage = 6;
            self.note("boundary_cancel=Escape cancelled actual pending scene job, retained source/journal and cleared permit/input".into());
            return Ok(());
        }
        if b.stage == 2
            && b.missing_tested
            && !b.loading_seen
            && app.loading.is_some()
            && !app.debug_world_travel
        {
            let Some(ui::game::Modal::AreaLoading { failed: false, .. }) = app.travel_modal()
            else {
                return Err("Boundary load did not expose its dedicated loading screen".into());
            };
            self.capture = Some("boundary-loading.png");
            b.loading_seen = true;
            self.note("area_loading=dedicated opaque transition; no destination selection or unrestricted travel".into());
        }
        if self.capture.is_some() || !app.focused || app.world_busy() {
            return Ok(());
        }
        let missing = app
            .worlds
            .as_ref()
            .and_then(|m| m.error.as_deref())
            .is_some_and(|s| s.contains("Linked destination is missing"));
        if app
            .worlds
            .as_ref()
            .is_some_and(|m| m.open && m.error.is_some())
            && !(missing && b.cancelled && !b.missing_tested && b.stage == 2)
            && b.stage != 7
        {
            return Err(format!(
                "Boundary scene failed: {:?}",
                app.worlds.as_ref().unwrap().error
            ));
        }
        if b.stage == 0 {
            if app.debug_world_travel {
                Self::key(app, KeyCode::Escape)?;
            } else {
                Self::key(app, KeyCode::F10)?;
                if app.world_menu_open() || app.choose_world(b.destination).is_ok() {
                    return Err("Normal world exposed unrestricted teleportation".into());
                }
                self.note("normal_travel=F10 and direct unrestricted travel reject; catalog remains closed".into());
            }
            Self::key(app, KeyCode::F9)?;
            let Some(Mode::Play { state, session, .. }) = &app.mode else {
                return Err("No boundary world".into());
            };
            if !session.playing
                || state
                    .player
                    .position
                    .distance(Vec3::from(b.baseline.position))
                    > 0.01
            {
                return Err("Boundary seed Continue did not restore approach".into());
            }
            self.capture = Some("boundary-rolanberry-approach.png");
            b.stage = 1;
            return Ok(());
        }
        let Some(Mode::Play {
            state,
            session,
            save,
            ..
        }) = &app.mode
        else {
            return Err("No boundary world".into());
        };
        if !session.playing {
            return Err(format!(
                "Boundary character did not enter: {:?}",
                session.error
            ));
        }
        let zone = save.zone;
        if b.stage == 6 {
            if zone != ROLANBERRY {
                return Err("Cancelled crossing published its destination".into());
            }
            if Self::walk(app, Vec3::from(b.baseline.position), 0.08)? {
                let Some(Mode::Play { state, .. }) = &mut app.mode else {
                    unreachable!()
                };
                state.yaw = 0.;
                self.note("boundary_retry=ordinary inward walk returned to approach; next outward walk must mint a fresh permit".into());
                b.stage = 1;
            }
        } else if b.stage == 1 {
            if !b.cancelled {
                let Some(Mode::Play { local_map, .. }) = &app.mode else {
                    unreachable!()
                };
                if !app.show_map || local_map.center().is_none() || local_map.uploads == 0 {
                    return Err("Boundary approach did not present its terrain map".into());
                }
                if crate::geography::compass(Vec3::new(0., 0., -1.)) != "south" {
                    return Err("Rolanberry outward road bearing is reversed".into());
                }
                self.note("geography=owned Rolanberry outward road is south (-Z); native approach/arrival captures include the north-up terrain map; terrain/markers/facing share +Z north, +X east".into());
            }
            if b.cancelled && !b.missing_tested {
                app.worlds.as_mut().unwrap().choices[b.destination].path = self
                    .output
                    .join("missing-boundary-destination.bin")
                    .to_string_lossy()
                    .into_owned();
            }
            Self::key(app, KeyCode::KeyW)?;
            b.stage = 2;
        } else if b.stage == 2 && b.cancelled && !b.missing_tested && zone == ROLANBERRY && missing
        {
            if state.pending_exit().is_some()
                || !app.keys.is_empty()
                || app.autorun
                || state.saved_record(save)? != b.baseline
            {
                return Err(
                    "Missing linked world retained input/permit or changed the journal".into(),
                );
            }
            self.capture = Some("boundary-missing-world.png");
            b.stage = 7;
            self.note("boundary_missing=unavailable catalog destination retained source/journal and cleared walking; ordinary inward/outward retry follows".into());
        } else if b.stage == 7 {
            Self::key(app, KeyCode::Escape)?;
            app.worlds.as_mut().unwrap().choices[b.destination].path = b.destination_path.clone();
            b.missing_tested = true;
            b.stage = 6;
        } else if b.stage == 2 && zone == PASHHOW {
            if !b.cancelled || !b.missing_tested {
                return Err("Boundary route missed the pending-load cancellation check".into());
            }
            if !app.debug_world_travel && !b.loading_seen {
                return Err("Actual boundary did not present a loading frame".into());
            }
            Self::boundary_character(state, &b.baseline)?;
            Self::boundary_area(app)?;
            if state
                .player
                .position
                .xz()
                .distance(glam::Vec2::new(548., 688.))
                > 0.01
                || state.pending_exit().is_some()
                || app.autorun
                || !app.keys.is_empty()
                || state.auto_attack.is_some()
                || state.moving
                || state.yaw.abs() > 0.01
            {
                return Err("Pashhow arrival/cleared input differs from linked entrance".into());
            }
            self.capture = Some("boundary-pashhow-arrival.png");
            self.note(format!(
                "boundary_outward=live walking committed Pashhow at {:?}",
                state.player.position
            ));
            b.settled_frames = self.frames;
            b.stage = 3;
        } else if b.stage == 3 && self.frames - b.settled_frames >= 8 {
            if zone != PASHHOW || state.player.position.z != 688. || state.pending_exit().is_some()
            {
                return Err("Boundary arrival bounced or resumed movement".into());
            }
            let stored = state.saved_record(save)?;
            self.reconnect_entry(app)?;
            Self::key(app, KeyCode::F9)?;
            let Some(Mode::Play { state, .. }) = &app.mode else {
                unreachable!()
            };
            if state.snapshot(PASHHOW) != stored {
                return Err("Pashhow fresh worker Continue changed committed state".into());
            }
            Self::key(app, KeyCode::KeyS)?;
            self.note("boundary_continue=Pashhow exact committed snapshot restored by fresh worker; S walks back toward exit".into());
            b.stage = 4;
        } else if b.stage == 4 && zone == ROLANBERRY {
            if !app.debug_world_travel && !b.loading_seen {
                return Err("Actual boundary did not present a loading frame".into());
            }
            Self::boundary_character(state, &b.baseline)?;
            Self::boundary_area(app)?;
            if state
                .player
                .position
                .xz()
                .distance(glam::Vec2::new(-90., -908.))
                > 0.01
                || state.pending_exit().is_some()
                || !app.keys.is_empty()
                || (state.yaw - std::f32::consts::PI).abs() > 0.01
            {
                return Err("Rolanberry return restored old departure instead of entrance".into());
            }
            self.capture = Some("boundary-rolanberry-return.png");
            self.note(format!(
                "boundary_return=live walking committed Rolanberry at {:?}",
                state.player.position
            ));
            b.stage = 5;
        } else if b.stage == 5 {
            let stored = state.saved_record(save)?;
            self.reconnect_entry(app)?;
            Self::key(app, KeyCode::F9)?;
            let Some(Mode::Play { state, session, .. }) = &app.mode else {
                unreachable!()
            };
            if !session.playing || state.snapshot(ROLANBERRY) != stored {
                return Err("Returned fresh worker Continue changed committed state".into());
            }
            self.note("boundary_continue=returned exact committed snapshot restored; progressed career, spent salve and injury preserved both ways".into());
            self.phase = Phase::Done;
            self.done = true;
            self.report("PASS")?;
        }
        Ok(())
    }
    fn boundary_area(app: &App) -> Result<(), String> {
        let Some(paths) = app.current_area_paths() else {
            return Ok(());
        };
        let Some(Mode::Play {
            state, save, npcs, ..
        }) = &app.mode
        else {
            return Err("No area world".into());
        };
        let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&paths.bundle))?;
        let content = crate::area_scene::Content::read(
            &paths,
            bundle.creature.as_ref(),
            Some(&bundle.character),
        )?;
        let expected = content.authority(&bundle.terrain, bundle.zone)?;
        if save.zone != bundle.zone
            || state.area.as_ref().map(|a| a.identity()) != Some(content.area.identity())
            || state.npcs.len() != expected.state().npcs.len()
            || npcs.len() != state.npcs.len()
            || !state
                .npcs
                .iter()
                .all(|npc| content.area.actors().iter().any(|actor| actor.id == npc.id))
        {
            return Err("Boundary destination lost explicit area authority/presentation or introduced training actors".into());
        }
        Ok(())
    }
    fn boundary_character(
        state: &crate::play::PlayState,
        baseline: &save::Snapshot,
    ) -> Result<(), String> {
        let now = state.snapshot(baseline.zone);
        let mut expected_loot = baseline.loot;
        if let Some(def) = state.area_loot_def.as_ref() {
            expected_loot = def.prepare_pool(expected_loot, baseline.progression.wins)?;
        }
        if let Some(def) = state.area_shop_def.as_ref() {
            expected_loot = def.prepare_pool(expected_loot, baseline.progression.wins)?;
        }
        if now.wallet != baseline.wallet
            || now.inventory != baseline.inventory
            || now.career != baseline.career
            || now.progression != baseline.progression
            || now.health != baseline.health
            || now.loot != expected_loot
            || now.tactical != baseline.tactical
            || now.sword_study != baseline.sword_study
            || now.staff_study != baseline.staff_study
            || now.dagger_study != baseline.dagger_study
            || now.poison != baseline.poison
            || now.journey != baseline.journey
        {
            return Err("Boundary crossing changed shared character progression/resources".into());
        }
        Ok(())
    }
    pub fn create(output: &Path) -> Result<Box<Self>, String> {
        // Exclusive directory prevents any existing character/save/capture overwrite.
        std::fs::create_dir(output).map_err(|e| {
            format!(
                "create NEW verification directory {}: {e}",
                output.display()
            )
        })?;
        let selection_check = if std::env::var("FFXI_VERIFY_SELECTION_ONLY").as_deref() == Ok("1") {
            let root = output.join("profile");
            let mut entry = world_host::identity::CharacterEntry::load(&root);
            entry.create("SelectionFirst".into())?;
            entry.create("SelectionSecond".into())?;
            Some(SelectionCheck {
                stage: 0,
                frame: 0,
                started: None,
                roster: std::fs::read(root.join("characters.roster")).map_err(|e| e.to_string())?,
            })
        } else {
            None
        };
        // This controller retains many independent full snapshots. Keep it on
        // the heap as content grows, including error returns and App moves.
        // Optional controllers are separately boxed so constructing this value
        // does not reserve all of their full snapshot storage on the stack.
        let check = Box::new(Self {
            races: None,
            road: None,
            interior: None,
            area_route: None,
            output: output.into(),
            capture: Some("entry.png"),
            done: false,
            boundary: None,
            arrival_proof: None,
            selection_check,
            entry_check: (std::env::var("FFXI_VERIFY_ENTRY_ONLY").as_deref() == Ok("1")).then(
                || {
                    Box::new(EntryCheck {
                        stage: 0,
                        frame: 0,
                        started: Instant::now(),
                        before: None,
                        saved: None,
                        disk: Vec::new(),
                        pending_frames: 0,
                        lookup_frames: 0,
                    })
                },
            ),
            staff_check: (std::env::var("FFXI_VERIFY_STAFF_ONLY").as_deref() == Ok("1")).then_some(
                Box::new(StaffCheck {
                    stage: 0,
                    saved: None,
                    origin: 0,
                    destination: 1,
                }),
            ),
            dagger_check: (std::env::var("FFXI_VERIFY_DAGGER_ONLY").as_deref() == Ok("1"))
                .then_some(Box::new(DaggerCheck {
                    stage: 0,
                    saved: None,
                    origin: 0,
                    destination: 1,
                })),
            hand_check: (std::env::var("FFXI_VERIFY_HAND_TO_HAND_ONLY").as_deref() == Ok("1")
                || std::env::var("FFXI_VERIFY_COMBO_ONLY").as_deref() == Ok("1"))
            .then_some(Box::new(StaffCheck {
                stage: 0,
                saved: None,
                origin: 0,
                destination: 1,
            })),
            combo_only: std::env::var("FFXI_VERIFY_COMBO_ONLY").as_deref() == Ok("1"),
            arrival_capture_requested: false,
            falling: None,
            pending_save_only: std::env::var("FFXI_VERIFY_PENDING_SAVE_ONLY").as_deref() == Ok("1"),
            phase: Phase::Entry,
            started: Instant::now(),
            last_report: Instant::now(),
            frames: 0,
            play_frames: 0,
            notes: Vec::new(),
            roster_alternate: false,
            saved: None,
            map_saved: None,
            map_counts: (0, 0),
            map_frame: 0,
            map_zoom_step: 0,
            timing_recovery_captured: false,
            autorun_verified: false,
            autorun_saved: None,
            baseline_ticks: None,
            blend_captured: false,
            auto_attack_captured: false,
            creature_motions: [false; 4],
            victory_hp: 0,
            dead_save: None,
            final_save: None,
            controls_page: 1,
            world_hud_page: 1,
            paused_rest: None,
            switch_saved: None,
            second_saved: None,
            switch_audio: None,
            second_picker_frame: 0,
            picker_before: None,
            picker_original: None,
            load_frame: 0,
            save_backup: None,
            save_bytes: None,
            cross_restore: false,
            repeat_baseline: None,
            repeat_salves: 0,
            brace_saved: None,
            brace_frame: 0,
            brace_proven: false,
            encounter_uploads: None,
            roster_original: None,
            roster_second: None,
            spark_saved: None,
            spark_frame: 0,
            spark_goal: None,
            career_verified: false,
            real_verified: false,
            sword_verified: false,
            sword_learning_verified: false,
            sword_wins: 0,
            weapon_skill_tp: 0,
            sword_saved: None,
            manafont_drains: 0,
            career_saved: None,
            extra_world: 2,
            extra_baseline: None,
            menu_saved: None,
            menu_frame: 0,
            menu_save_started: None,
            menu_backup: None,
        });
        check.report("RUNNING")?;
        Ok(check)
    }
    pub fn expired(&self) -> bool {
        self.started.elapsed()
            > Duration::from_secs(if self.races.is_some() {
                1500
            } else if self.road.is_some() {
                self.road_timeout_seconds()
            } else if self.area_route.as_ref().is_some_and(|r| r.level_five) {
                1800
            } else if self.interior.as_ref().is_some_and(|i| i.plays_dice()) {
                // re907: Boom or Bust's matches run minutes each.
                3600
            } else if self.interior.as_ref().is_some_and(|i| i.plays_events()) {
                // re813: a walk that plays owned events (an event chain
                // across same-area re-entries) on a software renderer.
                1200
            } else {
                270
            })
    }
    fn report(&self, status: &str) -> Result<(), String> {
        let phase = self.area_route.as_ref().map_or_else(
            || format!("{:?}", self.phase),
            |r| format!("ActualArea({})", r.stage),
        );
        std::fs::write(self.output.join("report.txt"), format!("{status}\nphase={phase}\npresented_frames={}\nplay_frames={}\nwall_seconds={:.2}\n{}\n",
            self.frames, self.play_frames, self.started.elapsed().as_secs_f32(), self.notes.join("\n")))
            .map_err(|e| format!("write native verification report: {e}"))
    }
    pub fn fail(&mut self, reason: &str) {
        self.notes.push(format!("failure={reason}"));
        self.done = true;
        let _ = self.report("FAIL");
        log::error!("native verification failed: {reason}");
    }
    fn note(&mut self, value: String) {
        log::info!("native verification: {value}");
        self.notes.push(value);
    }
    pub fn presented(
        &mut self,
        presented: bool,
        frame: Option<renderer::OffscreenFrame>,
        playing: bool,
        visible_lines: &[String],
        objective: Option<&str>,
    ) -> Result<(), String> {
        if presented {
            self.frames += 1;
            if playing {
                self.play_frames += 1;
            }
        }
        if let Some(frame) = frame {
            let name = self.capture.ok_or("unexpected native capture")?;
            if name.starts_with("area-") || name.starts_with("magic-") {
                let displayed = visible_lines.join(" ");
                if displayed.contains("Walked")
                    || displayed.contains("Trail Token")
                    || displayed.contains("Training")
                {
                    return Err(format!(
                        "{name}: normal area HUD exposes development rows: {displayed:?}"
                    ));
                }
                let panel_title = match name {
                    "area-shop-equipped.png" => Some("Inventory"),
                    "area-shop.png"
                    | "area-shop-cancel.png"
                    | "area-shop-sell-confirm.png"
                    | "area-shop-sold.png"
                    | "area-shop-buy.png"
                    | "area-shop-buy-confirm.png"
                    | "area-shop-bought.png"
                    | "area-shop-continued.png" => Some("Field Supplies"),
                    "area-items.png"
                    | "area-items-used.png"
                    | "area-item-wing.png"
                    | "area-item-cancel.png"
                    | "area-item-confirm.png"
                    | "area-item-discarded.png"
                    | "area-items-continued.png" => Some("Items"),
                    "area-magic.png"
                    | "area-magic-stone.png"
                    | "magic-ready.png"
                    | "magic-learned.png"
                    | "magic-continued.png" => Some("Character & Magic"),
                    "area-game-menu.png"
                    | "area-menu-saved.png"
                    | "magic-menu.png"
                    | "magic-saved.png" => Some("Game Menu"),
                    "area-exit-confirm.png" => Some("Exit without saving?"),
                    _ => None,
                };
                if let Some(title) = panel_title {
                    if !displayed.contains(title) {
                        return Err(format!(
                            "{name}: dedicated panel title missing: {displayed:?}"
                        ));
                    }
                    self.note(format!("game_panel={name}: {title}"));
                } else if !matches!(name, "area-inventory.png" | "area-unarmed.png") {
                    let objective = objective.ok_or("actual-area capture missing objective")?;
                    if !displayed.contains(objective) {
                        return Err(format!(
                            "{name}: first HUD page hides objective {objective:?}: {displayed:?}"
                        ));
                    }
                    self.note(format!("objective_first_page={name}: {objective}"));
                }
            }
            if matches!(
                name,
                "combat.png" | "victory.png" | "repeat-hunt-victory.png" | "repeat-objective.png"
            ) {
                let objective = objective.ok_or("objective capture missing play state")?;
                let displayed = visible_lines.join(" ");
                if !displayed.contains(objective) {
                    return Err(format!(
                        "{name}: first HUD page hides objective {objective:?}: {displayed:?}"
                    ));
                }
                self.note(format!("objective_first_page={name}: {objective}"));
            }
            if name == "autorun.png" && !visible_lines.join(" ").contains("Auto-run ON") {
                return Err("Auto-run capture hid its ON/stop hint".into());
            }
            if matches!(name, "fall-paused.png" | "fall-continued.png")
                && !visible_lines.join(" ").contains("Falling | Land before")
            {
                return Err("Rendered falling HUD hides its action/travel gate".into());
            }
            if matches!(
                name,
                "void-recovered-paused.png"
                    | "void-recovered-continued.png"
                    | "void-auto-stopped.png"
            ) && !visible_lines
                .join(" ")
                .contains("Safe footing restored | Movement stopped")
            {
                return Err("Rendered recovery HUD hides safe-footing/input-stop notice".into());
            }
            if matches!(
                name,
                "fast-blade.png" | "heavy-swing.png" | "heavy-swing-continued.png"
            ) {
                let shown = visible_lines.join(" ");
                if !shown.contains(if name == "fast-blade.png" {
                    "Fast Blade"
                } else {
                    "Heavy Swing"
                }) || !shown.contains(&format!(
                    "TP {}/3000",
                    if name == "fast-blade.png" {
                        self.weapon_skill_tp
                    } else {
                        0
                    }
                )) {
                    return Err("Weapon skill result HUD omitted skill or spent TP".into());
                }
            }
            if matches!(
                name,
                "wasp-sting.png" | "wasp-poison-partial.png" | "wasp-sting-continued.png"
            ) {
                let shown = visible_lines.join(" ");
                if !shown.contains("Wasp Sting")
                    || !shown.contains("TP 0/3000")
                    || !shown.contains("poison")
                {
                    return Err(
                        "Wasp Sting result HUD omitted learned skill, spent TP or active poison"
                            .into(),
                    );
                }
            }
            if name == "auto-attack.png" && !visible_lines.join(" ").contains("TP 100/3000") {
                return Err("Rendered combat HUD hid earned TP".into());
            }
            if name == "character-selecting.png" {
                let displayed = visible_lines.join(" ");
                if !displayed.contains("Selecting character")
                    || !displayed.contains("Controls return after selection is confirmed.")
                {
                    return Err(
                        "Rendered character selection hides pending status/input gate".into(),
                    );
                }
            }
            let entry_status = match name {
                "character-entering.png" | "character-entry-after-creation.png" => {
                    Some("Entering world")
                }
                "character-creating.png" => Some("Creating character"),
                "journey-continuing.png" => Some("Continuing journey"),
                "journey-loading.png" => Some("Loading journey"),
                "saved-world-continue-checking.png" | "saved-world-load-checking.png" => {
                    Some("Checking saved journey")
                }
                _ => None,
            };
            if entry_status.is_some_and(|label| !visible_lines.join(" ").contains(label)) {
                return Err(format!("Rendered {name} hides pending entry/load status"));
            }
            if name == "world-travel-pending.png" {
                let displayed = visible_lines.join(" ");
                if !displayed.contains("Finishing world travel")
                    || !displayed.contains("Controls return after arrival is confirmed.")
                {
                    return Err("Rendered arrival HUD hides pending status/input gate.".into());
                }
            }
            if name == "game-menu-saving.png" {
                let displayed = visible_lines.join(" ");
                if !displayed.contains("Saving journey")
                    || !displayed.contains("Controls return when saving finishes.")
                {
                    return Err("Rendered pending-save HUD hides its status/input gate.".into());
                }
            } else if name.starts_with("game-menu") {
                let displayed = visible_lines.join(" ");
                for expected in ["Resume", "Save & Exit", "Exit without saving"] {
                    if !displayed.contains(expected) {
                        return Err(format!("{name}: rendered menu hides {expected}"));
                    }
                }
                if name == "game-menu-save-error.png" && !displayed.contains("Save failed:") {
                    return Err("Rendered game menu hides save failure".into());
                }
            }
            let visible = frame.non_background_count();
            if visible < 10_000 {
                return Err(format!(
                    "native {name} frame has too little visible content: {visible}"
                ));
            }
            let output_name = self.road_capture_name(name);
            frame
                .write_png(&self.output.join(&output_name))
                .map_err(|e| format!("write native frame: {e}"))?;
            self.note(format!(
                "capture={output_name} size={}x{} visible_pixels={visible} checksum={:016x}",
                frame.width,
                frame.height,
                save::fingerprint(&frame.pixels)
            ));
            self.capture = None;
        }
        Ok(())
    }
    fn require_combat_facing(state: &crate::play::PlayState, id: u32) -> Result<(), String> {
        let npc = state
            .npcs
            .iter()
            .find(|n| n.id == id)
            .ok_or("Facing target missing")?;
        let delta = (npc.position - state.player.position)
            .with_y(0.)
            .normalize_or_zero();
        let heading = state.player.heading;
        if state.moving
            || Vec3::new(heading.sin(), 0., heading.cos()).dot(delta) < 0.99999
            || state
                .actor_model()
                .transform_vector3(Vec3::Z)
                .normalize()
                .dot(delta)
                < 0.99999
        {
            return Err(format!(
                "Stationary combat facing mismatch: moving={} heading={} host_dot={} model_dot={} ticks={}",
                state.moving, heading, Vec3::new(heading.sin(), 0., heading.cos()).dot(delta),
                state.actor_model().transform_vector3(Vec3::Z).normalize().dot(delta),
                state.clock.ticks()
            ));
        }
        Ok(())
    }
    fn camera_drag(app: &mut App) -> Result<(), String> {
        let snapshot = |app: &App| match &app.mode {
            Some(Mode::Play { state, save, .. }) => Ok(state.snapshot(save.zone)),
            _ => Err("mouse camera missing world".to_string()),
        };
        let before = snapshot(app)?;
        let dpi = app
            .window
            .as_ref()
            .ok_or("mouse camera missing window")?
            .scale_factor() as f32;
        let ctx = app.ctx.as_ref().ok_or("mouse camera missing graphics")?;
        let point = (
            ctx.config.width as f32 * 0.5,
            ctx.config.height as f32 * 0.5,
        );
        app.move_pointer((20., 20.));
        app.camera_button(true);
        if app.orbit_drag {
            return Err("HUD began a camera drag".into());
        }
        app.move_pointer(point);
        app.camera_button(true);
        if !app.orbit_drag {
            return Err("clear world point rejected camera drag".into());
        }
        app.move_pointer((point.0 + 40. * dpi, point.1 + 20. * dpi));
        app.camera_button(false);
        let after = snapshot(app)?;
        if (after.yaw - before.yaw + 0.2).abs() > 1e-5
            || (after.pitch - before.pitch - 0.1).abs() > 1e-5
        {
            return Err("camera drag direction/DPI scaling incorrect".into());
        }
        let mut gameplay = after.clone();
        gameplay.yaw = before.yaw;
        gameplay.pitch = before.pitch;
        if gameplay != before {
            return Err("camera drag changed paused gameplay".into());
        }
        app.move_pointer(point);
        if snapshot(app)? != after {
            return Err("released drag still moved camera".into());
        }
        app.camera_button(true);
        Self::key(app, KeyCode::F1)?;
        if app.orbit_drag {
            return Err("help retained a held drag".into());
        }
        app.camera_button(true);
        if app.orbit_drag {
            return Err("help accepted a camera drag".into());
        }
        Self::key(app, KeyCode::F1)?;
        app.camera_button(true);
        app.set_drawable(false);
        if app.orbit_drag {
            return Err("hidden window retained a camera drag".into());
        }
        app.set_drawable(true);
        if let Some(Mode::Play { state, .. }) = &mut app.mode {
            state.yaw = before.yaw;
            state.pitch = before.pitch;
        }
        if snapshot(app)? != before {
            return Err("camera gesture cleanup changed gameplay".into());
        }
        Ok(())
    }
    fn key(app: &mut App, key: KeyCode) -> Result<(), String> {
        if Self::key_completed(app, key)? == KeyAction::Exit {
            return Err("unexpected exit from play input".into());
        }
        Ok(())
    }
    // Existing route assertions compare a confirmed durable record immediately
    // after F5. This explicit verifier barrier waits for that receipt; the
    // GameMenuSaving phase below separately exercises event-loop presentation
    // and input gating while a save remains pending.
    fn key_completed(app: &mut App, key: KeyCode) -> Result<KeyAction, String> {
        let action = app.press_key(Some(key), false, None);
        let deadline = Instant::now() + Duration::from_secs(61);
        loop {
            app.poll_saved_world();
            if !app.poll_storage() && app.saved_world.is_none() {
                break;
            }
            if Instant::now() >= deadline {
                return Err("Verifier did not receive pending storage/entry confirmation.".into());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        if app.take_saved_exit() {
            return Ok(KeyAction::Exit);
        }

        Ok(action)
    }
    fn walk(app: &mut App, target: Vec3, stop: f32) -> Result<bool, String> {
        let Some(Mode::Play { state, .. }) = &mut app.mode else {
            return Err("native world mode unavailable".into());
        };
        let delta = target - state.player.position;
        if delta.length() <= stop {
            app.keys.remove(&KeyCode::KeyW);
            return Ok(true);
        }
        // Camera steering is presentation only; movement still passes through held W and the runtime intent path.
        // re880: held on its bearing until it is off by more than 0.15 rad,
        // as a player holds a direction (re-aiming every frame turned the
        // camera with each host step and swung it about a reached point).
        let bearing = (-delta.x).atan2(-delta.z);
        let off = (bearing - state.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        if off.abs() > 0.15 || !app.keys.contains(&KeyCode::KeyW) {
            state.yaw = bearing;
        }
        Self::key(app, KeyCode::KeyW)?;
        Ok(false)
    }
    fn npc(app: &App, id: u32) -> Result<Vec3, String> {
        let Some(Mode::Play { state, .. }) = &app.mode else {
            return Err("native world unavailable".into());
        };
        state
            .npcs
            .iter()
            .find(|n| n.id == id)
            .map(|n| n.position)
            .ok_or("missing native route NPC".into())
    }
    fn reconnect_entry(&mut self, app: &mut App) -> Result<(), String> {
        let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(
            app.current_bundle_path().ok_or("Missing native bundle")?,
        ))?;
        let Mode::Play { save, .. } = app.mode.as_ref().unwrap() else {
            unreachable!()
        };
        let authority = match app.current_area_paths() {
            Some(paths) => crate::area_scene::Content::read(
                &paths,
                bundle.creature.as_ref(),
                Some(&bundle.character),
            )?
            .authority(&bundle.terrain, bundle.zone)?,
            _ => crate::play::PlayState::build_authority(&bundle.terrain)?,
        };
        let caps = app.avatars.capabilities(bundle.zone, &bundle.character)?;
        let (restarted, mut menu) = crate::play::PlayState::connect_shared_presented(
            authority,
            self.output.join("profile"),
            save.clone(),
            app.connections.clone(),
            Some(caps),
        )?;
        menu.configure_appearances(
            bundle
                .character
                .supports_head(asset_cache::character::HumeHead::Alternate),
        );
        let Mode::Play { state, session, .. } = app.mode.as_mut().unwrap() else {
            unreachable!()
        };
        **state = restarted;
        **session = menu;
        app.keys.clear();
        app.sync_host();
        app.reset_hud_page();
        Ok(())
    }
    fn require_player_appearance(app: &App) -> Result<(), String> {
        let Some(Mode::Play {
            session,
            animation,
            npcs,
            ..
        }) = &app.mode
        else {
            return Ok(());
        };
        if session.playing
            && (animation.as_ref().is_some_and(|a| {
                a.appearance() != session.appearance() || a.head() != session.head()
            }) || npcs.iter().any(|n| n.animation.uses_alternate_hume_head()))
        {
            return Err(
                "Player appearance differs from saved choice or changed NPC appearance".into(),
            );
        }
        Ok(())
    }
    fn restart_current_entry(&mut self, app: &mut App) -> Result<(), String> {
        self.reconnect_entry(app)?;
        Self::key(app, KeyCode::F10)?;
        Self::key(app, KeyCode::ArrowUp)?;
        Self::key(app, KeyCode::Enter)?;
        self.change(Phase::OtherWorldPreview);
        Ok(())
    }
    fn select_catalog_world(app: &mut App, index: usize) -> Result<(), String> {
        Self::key(app, KeyCode::F10)?;
        for _ in 0..8 {
            let selected = app.worlds.as_ref().ok_or("catalog absent")?.selected;
            if selected == index {
                Self::key(app, KeyCode::Enter)?;
                return Ok(());
            }
            Self::key(
                app,
                if selected < index {
                    KeyCode::ArrowDown
                } else {
                    KeyCode::ArrowUp
                },
            )?;
        }
        Err("catalog selection did not converge".into())
    }
    fn same_character(a: save::Snapshot, b: save::Snapshot) -> bool {
        a.inventory == b.inventory
            && a.progression == b.progression
            && a.career == b.career
            && a.role == b.role
            && a.magic == b.magic
            && a.real_magic == b.real_magic
            && a.tactical == b.tactical
            && a.sword_study == b.sword_study
            && a.staff_study == b.staff_study
            && a.dagger_study == b.dagger_study
            && a.hand_study == b.hand_study
            && a.poison == b.poison
            && a.loot == b.loot
            && a.health == b.health
            && a.journey == b.journey
            && a.clock == b.clock
            && a.brace == b.brace
    }
    fn click_action(app: &mut App, action: world_core::authority::Action) -> Result<(), String> {
        let Some(Mode::Play { action_bar, .. }) = &app.mode else {
            return Err("native action bar unavailable".into());
        };
        let point = action_bar
            .input_point(action)
            .ok_or("native action slot is not visible")?;
        app.pointer = Some(point);
        app.press_pointer();
        Ok(())
    }
    fn require_dialogue_stance(app: &App) -> Result<(), String> {
        if matches!(&app.mode, Some(Mode::Play { state, animation: Some(a), .. })
            if state.conversation.is_open() && !state.moving
            && a.pose_state() == asset_cache::character::Locomotion::Idle
            && a.transition_fraction().is_none())
        {
            Ok(())
        } else {
            Err("native dialogue did not show a settled idle stance".into())
        }
    }
    fn locked(app: &App) -> Option<u32> {
        match &app.mode {
            Some(Mode::Play { state, .. }) => state.locked_npc(),
            _ => None,
        }
    }
    fn change(&mut self, phase: Phase) {
        self.phase = phase;
        self.note(format!("stage={phase:?}"));
        let _ = self.report("RUNNING");
    }
    fn entry_journal(&self) -> Result<world_host::journal::Store, String> {
        world_host::journal::Store::new(
            &self.output.join("profile"),
            &world_host::identity::Profile::new("LatencySecond".into())?,
        )
    }
    fn entry_snapshot(app: &App) -> Result<save::Snapshot, String> {
        match &app.mode {
            Some(Mode::Play { state, save, .. }) => Ok(state.snapshot(save.zone)),
            _ => Err("Native entry/load world unavailable".into()),
        }
    }
    fn entry_begin(
        &self,
        app: &mut App,
        proof: &mut EntryCheck,
        key: KeyCode,
    ) -> Result<(), String> {
        proof.before = Some(Self::entry_snapshot(app)?);
        proof.frame = self.frames;
        proof.started = Instant::now();
        proof.pending_frames = 0;
        proof.lookup_frames = 0;
        if app.press_key(Some(key), false, None) != KeyAction::Handled {
            return Err("Entry/load submission unexpectedly exited".into());
        }
        // Keep the independently scheduled host inactive at receipt delivery.
        // The real event loop still presents and polls the pending operation.
        app.focused = false;
        app.sync_host();
        Ok(())
    }
    fn entry_pending(
        &mut self,
        app: &mut App,
        proof: &mut EntryCheck,
        name: &'static str,
    ) -> Result<bool, String> {
        let pending = app.saved_world.is_some()
            || app.entry_pending()
            || matches!(&app.mode, Some(Mode::Play {state, ..}) if state.loading());
        if !pending {
            return Ok(false);
        }
        if Self::entry_snapshot(app)? != proof.before.clone().unwrap()
            || !app.needs_continuous_redraw()
        {
            return Err(format!(
                "Pending {name} changed presented state/camera or lost redraw"
            ));
        }
        let (label, capture) = if app.saved_world.is_some() {
            proof.lookup_frames += 1;
            (
                "Checking saved journey",
                if name == "continue" {
                    "saved-world-continue-checking.png"
                } else {
                    "saved-world-load-checking.png"
                },
            )
        } else {
            proof.pending_frames += 1;
            match name {
                "entry" => ("Entering world", "character-entering.png"),
                "creation" => ("Creating character", "character-creating.png"),
                "continue" => ("Continuing journey", "journey-continuing.png"),
                _ => ("Loading journey", "journey-loading.png"),
            }
        };
        let Some(Mode::Play { state, session, .. }) = &app.mode else {
            unreachable!()
        };
        let actual = if state.loading() {
            state.interaction_lines().join(" ")
        } else {
            session.lines().join(" ")
        };
        // Creation can confirm and submit the distinct world-entry receipt between frames.
        if app.saved_world.is_none()
            && !actual.contains(label)
            && !(name == "creation" && actual.contains("Entering world"))
        {
            return Err(format!("Pending {name} lost status: {actual}"));
        }
        if proof.pending_frames == 1 || (proof.lookup_frames == 1 && app.saved_world.is_some()) {
            self.capture = Some(capture);
        }
        for key in [
            KeyCode::Enter,
            KeyCode::F9,
            KeyCode::F5,
            KeyCode::F10,
            KeyCode::Escape,
            KeyCode::KeyN,
            KeyCode::Backspace,
            KeyCode::ArrowDown,
            KeyCode::KeyW,
        ] {
            if app.press_key(Some(key), false, Some("leak")) != KeyAction::Handled {
                return Err(format!("Pending {name} accepted duplicate/input/exit"));
            }
        }
        app.scroll(1.);
        app.camera_button(true);
        app.press_pointer();
        if app.request_close() != KeyAction::Handled
            || !app.keys.is_empty()
            || app.orbit_drag
            || Self::entry_snapshot(app)? != proof.before.clone().unwrap()
        {
            return Err(format!(
                "Pending {name} lost receipt/input/close/camera gate"
            ));
        }
        Ok(true)
    }
    fn entry_confirmed(&mut self, proof: &EntryCheck, name: &str) -> Result<(), String> {
        let variable = if matches!(name, "entry" | "creation") {
            "FFXI_REQUIRE_PENDING_ENTRY_FRAMES"
        } else {
            "FFXI_REQUIRE_PENDING_LOAD_FRAMES"
        };
        let required = std::env::var(variable)
            .ok()
            .map(|v| v.parse::<u64>())
            .transpose()
            .map_err(|e| e.to_string())?
            .unwrap_or(0);
        let lookup_required = if matches!(name, "continue" | "load") {
            std::env::var("FFXI_REQUIRE_SAVED_LOOKUP_FRAMES")
                .ok()
                .map(|v| v.parse::<u64>())
                .transpose()
                .map_err(|e| e.to_string())?
                .unwrap_or(0)
        } else {
            0
        };
        if proof.pending_frames < required || proof.lookup_frames < lookup_required {
            return Err(format!("Insufficient actual pending {name} presentation: {} receipt frames/{} lookup frames; required {required}/{lookup_required}",proof.pending_frames,proof.lookup_frames));
        }
        self.note(format!("pending_{name}={} presented receipt frames;{} saved-world lookup frames;{:.3} seconds to confirmation; state/camera retained; input/duplicate/close gates verified",proof.pending_frames,proof.lookup_frames,proof.started.elapsed().as_secs_f64()));
        Ok(())
    }
    fn advance_entry(&mut self, app: &mut App, proof: &mut EntryCheck) -> Result<(), String> {
        match proof.stage {
            0 => {
                if self.capture.is_some() || !app.focused {
                    return Ok(());
                }
                if app.world_menu_open() {
                    Self::key(app, KeyCode::Escape)?;
                }
                app.press_key(None, false, Some("LatencyFirst"));
                self.entry_begin(app, proof, KeyCode::Enter)?;
                proof.stage = 1;
            }
            1 => {
                if self.entry_pending(app, proof, "entry")? {
                    return Ok(());
                }
                if !matches!(&app.mode, Some(Mode::Play { session, state, .. }) if session.playing && session.name() == Some("LatencyFirst") && state.career.main() == Some(world_core::jobs::Job::Warrior))
                {
                    return Err("First character entry failed or published the wrong career".into());
                }
                self.entry_confirmed(proof, "entry")?;
                self.reconnect_entry(app)?;
                app.focused = true;
                Self::key(app, KeyCode::KeyN)?;
                app.press_key(None, false, Some("LatencySecond"));
                self.entry_begin(app, proof, KeyCode::Enter)?;
                proof.stage = 2;
            }
            2 => {
                if self.entry_pending(app, proof, "creation")? {
                    return Ok(());
                }
                if !matches!(&app.mode, Some(Mode::Play {session, state, ..}) if session.playing && session.name() == Some("LatencySecond") && session.profiles.len() == 2 && state.career.main() == Some(world_core::jobs::Job::Warrior))
                {
                    return Err(
                        "Second profile creation/entry failed or duplicated the roster".into(),
                    );
                }
                self.entry_confirmed(proof, "creation")?;
                app.focused = true;
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                proof.saved = Some(Self::entry_snapshot(app)?);
                proof.disk =
                    std::fs::read(self.entry_journal()?.path()).map_err(|e| e.to_string())?;
                self.reconnect_entry(app)?;
                self.entry_begin(app, proof, KeyCode::F9)?;
                proof.stage = 3;
            }
            3 => {
                if self.entry_pending(app, proof, "continue")? {
                    return Ok(());
                }
                if Self::entry_snapshot(app)? != proof.saved.clone().unwrap()
                    || !matches!(&app.mode, Some(Mode::Play {session, ..}) if session.playing && session.name() == Some("LatencySecond") && session.profiles.len() == 2)
                    || std::fs::read(self.entry_journal()?.path()).map_err(|e| e.to_string())?
                        != proof.disk
                {
                    return Err(
                        "Continue changed committed state/camera/journal or duplicated creation"
                            .into(),
                    );
                }
                self.entry_confirmed(proof, "continue")?;
                self.capture = Some("journey-continued.png");
                proof.stage = 4;
            }
            4 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                app.focused = true;
                app.sync_host();
                app.press_key(Some(KeyCode::KeyW), false, None);
                proof.frame = self.frames;
                proof.stage = 5;
            }
            5 => {
                if self.frames < proof.frame + 8 {
                    return Ok(());
                }
                app.keys.clear();
                Self::key(app, KeyCode::KeyP)?;
                app.scroll(1.);
                if Self::entry_snapshot(app)? == proof.saved.clone().unwrap() {
                    return Err("Load route failed to create unsaved movement/camera".into());
                }
                self.entry_begin(app, proof, KeyCode::F9)?;
                proof.stage = 6;
            }
            6 => {
                if self.entry_pending(app, proof, "load")? {
                    return Ok(());
                }
                if Self::entry_snapshot(app)? != proof.saved.clone().unwrap()
                    || std::fs::read(self.entry_journal()?.path()).map_err(|e| e.to_string())?
                        != proof.disk
                {
                    return Err(
                        "Load failed to restore exact state/camera without autosaving".into(),
                    );
                }
                self.entry_confirmed(proof, "load")?;
                self.capture = Some("journey-loaded.png");
                proof.stage = 7;
            }
            _ if self.capture.is_none() => {
                self.note("route=entry-only; first entry, separate creation/entry, fresh worker Continue, unsaved movement/camera load; exact journal preserved; broader combat/world/effect route excluded".into());
                self.phase = Phase::Done;
                self.done = true;
                self.report("PASS")?;
            }
            _ => {}
        }
        Ok(())
    }
    fn advance_selection(
        &mut self,
        app: &mut App,
        proof: &mut SelectionCheck,
    ) -> Result<(), String> {
        let Some(Mode::Play { session, .. }) = &app.mode else {
            return Err("No selection world".into());
        };
        if proof.stage == 0 {
            if self.capture.is_some() || !app.focused {
                return Ok(());
            }
            if session.name() != Some("SelectionSecond") || session.playing {
                return Err("Selection seed not loaded".into());
            }
            if app.press_key(Some(KeyCode::ArrowUp), false, None) != KeyAction::Handled
                || !app.selecting()
            {
                return Err("Selection was not submitted asynchronously".into());
            }
            proof.frame = self.frames;
            proof.started = Some(Instant::now());
            proof.stage = 1;
            return Ok(());
        }
        if proof.stage == 1 {
            if app.selecting() {
                if session.name() != Some("SelectionSecond")
                    || session.playing
                    || !app.needs_continuous_redraw()
                    || !session.lines()[0].contains("Selecting character")
                {
                    return Err(
                        "Pending selection changed identity/entry or lost status/redraw".into(),
                    );
                }
                if self.frames == proof.frame + 1 {
                    self.capture = Some("character-selecting.png");
                }
                for key in [
                    KeyCode::ArrowUp,
                    KeyCode::ArrowDown,
                    KeyCode::Enter,
                    KeyCode::F9,
                    KeyCode::Escape,
                    KeyCode::F10,
                    KeyCode::KeyW,
                ] {
                    if app.press_key(Some(key), false, None) != KeyAction::Handled {
                        return Err("Pending selection accepted duplicate/entry/exit".into());
                    }
                }
                if app.request_close() != KeyAction::Handled
                    || !app.selecting()
                    || !app.keys.is_empty()
                {
                    return Err("Pending selection lost receipt or retained held input".into());
                }
                return Ok(());
            }
            let frames = self.frames.saturating_sub(proof.frame + 1);
            let required = std::env::var("FFXI_REQUIRE_PENDING_SELECTION_FRAMES")
                .ok()
                .map(|v| v.parse::<u64>())
                .transpose()
                .map_err(|e| e.to_string())?
                .unwrap_or(0);
            if frames < required || session.name() != Some("SelectionFirst") || session.playing {
                return Err(format!(
                    "Selection receipt/identity wrong: {frames} frames; name={:?}; {:?}",
                    session.name(),
                    session.lines()
                ));
            }
            let root = self.output.join("profile");
            let after = std::fs::read(root.join("characters.roster")).map_err(|e| e.to_string())?;
            if after == proof.roster || session.profiles.len() != 2 {
                return Err("Selection did not durably change the roster".into());
            }
            self.note(format!("pending_selection={frames} presented pending frames;{:.3} seconds to receipt; prior identity/closed world retained; arrows/Enter/F9/Escape/F10/W/close gated; durable selection confirmed",proof.started.unwrap().elapsed().as_secs_f64()));
            self.reconnect_entry(app)?;
            let Some(Mode::Play { session, .. }) = &app.mode else {
                unreachable!()
            };
            if session.name() != Some("SelectionFirst")
                || session.playing
                || std::fs::read(root.join("characters.roster")).map_err(|e| e.to_string())?
                    != after
            {
                return Err("Fresh worker failed to retain exact selected roster".into());
            }
            proof.stage = 2;
            self.capture = Some("character-selected.png");
            self.note("selection_restart=exact committed roster and selected identity retained by fresh worker; world remains closed".into());
            return Ok(());
        }
        if self.capture.is_none() {
            self.note("route=selection-only; broader combat/world/effects route excluded".into());
            self.phase = Phase::Done;
            self.done = true;
            self.report("PASS")?;
        }
        Ok(())
    }
    fn monitor_arrival(&mut self, app: &mut App) -> Result<bool, String> {
        if let Some(pending) = &app.arrival {
            let Some(Mode::Play {
                state,
                save,
                renderer,
                actor,
                ..
            }) = &app.mode
            else {
                unreachable!()
            };
            let upload = renderer.upload_stats();
            let resident = (
                upload.vertex_bytes,
                upload.index_bytes,
                renderer.surface_stats().map_or(0, |s| s.texel_bytes),
                actor.as_ref() as *const renderer::mesh::MeshRenderer as usize,
            );
            if self.arrival_proof.is_none() {
                self.arrival_proof = Some(Box::new(ArrivalProof {
                    snapshot: state.snapshot(save.zone),
                    destination: pending.index,
                    started: Instant::now(),
                    frame: self.frames,
                    resident,
                }));
                if std::env::var_os("FFXI_REQUIRE_PENDING_TRAVEL_FRAMES").is_some()
                    && !self.arrival_capture_requested
                    && self.capture.is_none()
                {
                    self.arrival_capture_requested = true;
                    self.capture = Some("world-travel-pending.png");
                }
            }
            let proof = self.arrival_proof.as_ref().unwrap();
            if state.snapshot(save.zone) != proof.snapshot
                || resident != proof.resident
                || !app.world_menu_open()
                || !app.needs_continuous_redraw()
                || !app.keys.is_empty()
                || app.autorun
                || app.orbit_drag
            {
                return Err("Pending arrival changed source state/resident scene or lost redraw/input gate.".into());
            }
            for key in [
                KeyCode::F5,
                KeyCode::F9,
                KeyCode::F10,
                KeyCode::Enter,
                KeyCode::Escape,
                KeyCode::KeyW,
            ] {
                if app.press_key(Some(key), false, None) != KeyAction::Handled {
                    return Err(
                        "Pending arrival accepted input, cancellation or early exit.".into(),
                    );
                }
            }
            if app.request_close() != KeyAction::Handled || app.arrival.is_none() {
                return Err("Pending arrival close discarded its receipt.".into());
            }
            app.sync_host();
            let Some(Mode::Play { state, save, .. }) = &app.mode else {
                unreachable!()
            };
            if !state.online()
                || state.snapshot(save.zone) != self.arrival_proof.as_ref().unwrap().snapshot
            {
                return Err("Pending arrival input/synchronization changed the source.".into());
            }
            return Ok(true);
        }
        if let Some(proof) = self.arrival_proof.take() {
            let frames = self.frames.saturating_sub(proof.frame);
            let required = std::env::var("FFXI_REQUIRE_PENDING_TRAVEL_FRAMES")
                .ok()
                .map(|s| s.parse::<u64>())
                .transpose()
                .map_err(|e| e.to_string())?
                .unwrap_or(0);
            if frames < required {
                return Err(format!(
                    "Arrival presented {frames} pending frames; required {required}."
                ));
            }
            let menu = app.worlds.as_ref().ok_or("Arrival lost world catalog")?;
            if menu.current != proof.destination || app.world_menu_open() {
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if menu.error.is_none()
                    || !state.online()
                    || state.snapshot(save.zone) != proof.snapshot
                {
                    return Err(format!(
                        "Arrival failed without a confirmed preserved source: {:?}",
                        menu.error
                    ));
                }
                self.note(format!("pending_travel_failure={frames} presented pending frames; confirmed error retained source and retryable connection"));
                return Ok(false);
            }
            self.note(format!("pending_travel={frames} presented pending frames;{:.3} seconds to receipt; source state/mesh/image residency retained; duplicate save/load/travel/cancel/movement and close gated; confirmed destination {}", proof.started.elapsed().as_secs_f64(), menu.current));
        }
        Ok(false)
    }
    fn advance_dagger(&mut self, app: &mut App, proof: &mut DaggerCheck) -> Result<(), String> {
        use world_core::authority::Action;
        match proof.stage {
            0 => {
                if self.capture.is_some() || !app.focused {
                    return Ok(());
                }
                if app.world_menu_open() {
                    Self::key(app, KeyCode::Escape)?;
                }
                app.press_key(None, false, Some("DaggerStudent"));
                for _ in 0..5 {
                    Self::key(app, KeyCode::ArrowDown)?;
                } // Warrior -> Thief
                Self::key(app, KeyCode::Enter)?;
                Self::key(app, KeyCode::KeyX)?;
                let Mode::Play { state, session, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                if !session.playing
                    || state.career.main() != Some(world_core::jobs::Job::Thief)
                    || state.inventory.weapon != Some(Item::OnionDagger)
                    || !state.dagger_study.enabled()
                    || state.dagger_study.proficiency() != 0
                    || state.tactical.amount() != 0
                {
                    return Err(
                        "Fresh Thief did not start with equipped dagger and zero study/TP".into(),
                    );
                }
                self.capture = Some("dagger-start.png");
                proof.stage = 1;
            }
            1 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                let scout = Self::npc(app, SCOUT)?;
                if !Self::walk(app, scout + Vec3::Z * 1.2, 0.4)? {
                    return Ok(());
                }
                app.keys.clear();
                for _ in 0..8 {
                    let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                        unreachable!()
                    };
                    if state.selected_target == Some(SCOUT) {
                        break;
                    }
                    Self::key(app, KeyCode::Tab)?;
                }
                Self::key(app, KeyCode::KeyF)?;
                Self::key(app, KeyCode::KeyC)?;
                proof.stage = 2;
            }
            2 => {
                let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                if state.health.hp == 0 {
                    return Err("Dagger study route died before earning its skill".into());
                }
                let round = state.practice.ok_or("Dagger study has no encounter")?;
                if state.health.hp < 55 && state.inventory.count(Item::TrainingSalve) > 0 {
                    Self::key(app, KeyCode::Digit1)?;
                    return Ok(());
                }
                if !round.active() {
                    if round.outcome != Outcome::Won {
                        return Err("Dagger training failed to win".into());
                    }
                    Self::key(app, KeyCode::KeyF)?;
                    Self::key(app, KeyCode::KeyC)?;
                    return Ok(());
                }
                if state.dagger_study.learned() && state.tactical.amount() >= 1000 {
                    Self::key(app, KeyCode::KeyC)?; // cancel normal strike; preserve earned TP
                    Self::key(app, KeyCode::KeyF)?; // stop without spending TP
                    Self::key(app, KeyCode::KeyF)?; // fresh full-health Scout
                    Self::key(app, KeyCode::Space)?; // one genuine ordinary impact
                    app.keys.remove(&KeyCode::Space); // release; do not repeat ordinary attacks
                    proof.stage = 3;
                }
            }
            3 => {
                let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                if state.health.hp == 0 {
                    return Err("Dagger user died while waiting for recovery".into());
                }
                if state.wasp_sting_blocker().is_some() {
                    return Ok(());
                }
                self.capture = Some("wasp-sting-ready.png");
                proof.stage = 4;
            }
            4 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                let Mode::Play {
                    state, action_bar, ..
                } = app.mode.as_ref().unwrap()
                else {
                    unreachable!()
                };
                if state.wasp_sting_blocker().is_some() {
                    proof.stage = 3;
                    return Ok(());
                }
                if !action_bar.hint_is_visible(Action::WaspSting, "Ready") {
                    return Err("Wasp Sting action/ready reason is not visible".into());
                }
                let before = Self::entry_snapshot(app)?;
                let hp = before.practice.ok_or("No skill target")?.enemy_hp;
                let damage = state.strike_damage();
                if hp <= damage || hp - damage > 6 {
                    return Err(format!(
                        "Poison victory preparation has hp={hp}, strike={damage}"
                    ));
                }
                let hits_before = state
                    .battle
                    .entries()
                    .iter()
                    .filter(|e| {
                        matches!(
                            e.kind,
                            world_core::battle::Kind::Hit {
                                source: world_core::battle::Source::WaspSting,
                                ..
                            }
                        )
                    })
                    .count();
                Self::click_action(app, Action::WaspSting)?;
                Self::key(app, KeyCode::KeyP)?;
                let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                if state.tactical.amount() != 0
                    || state.dagger_study != before.dagger_study
                    || state.practice.ok_or("Skill lost target")?.enemy_hp
                        != hp.saturating_sub(damage)
                    || state
                        .battle
                        .entries()
                        .iter()
                        .filter(|e| {
                            matches!(
                                e.kind,
                                world_core::battle::Kind::Hit {
                                    source: world_core::battle::Source::WaspSting,
                                    ..
                                }
                            )
                        })
                        .count()
                        != hits_before + 1
                    || state
                        .battle
                        .entries()
                        .iter()
                        .filter(|e| e.kind == world_core::battle::Kind::LearnedWaspSting)
                        .count()
                        != 1
                    || !state
                        .chat_lines()
                        .iter()
                        .any(|line| line.starts_with("Wasp Sting hits Scout:"))
                {
                    return Err(
                        "Clicked Wasp Sting did not deliver one impact/spend TP/display feedback"
                            .into(),
                    );
                }
                let effect = state
                    .poison
                    .effect()
                    .ok_or("Wasp Sting did not apply poison")?;
                if effect.target != world_core::practice::Opponent::Scout
                    || effect.remaining != (u32::from(before.tactical.amount()) * 360 / 1000) as u16
                    || effect.elapsed != 0
                {
                    return Err("Wasp Sting poison target/duration/period is wrong".into());
                }
                let spent = Self::entry_snapshot(app)?;
                Self::key(app, KeyCode::Digit5)?;
                if Self::entry_snapshot(app)? != spent {
                    return Err("Paused skill key replayed damage".into());
                }
                self.note(format!("wasp_sting=real Thief dagger melee learned once; clicked visible Ready action spent {}TP for one {}HP impact; paused duplicate preserved complete snapshot", before.tactical.amount(), hp.min(damage)));
                self.capture = Some("wasp-sting.png");
                proof.saved = Some(spent);
                proof.stage = 19;
            }
            19 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::Backspace)?; // ordinary selection clear also releases camera lock
                app.keys.clear();
                proof.stage = 18;
            }
            18 => {
                let scout = Self::npc(app, SCOUT)?;
                let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                if state.paused || state.poison.effect().is_none() {
                    return Err(format!(
                        "Poison retreat cannot continue: paused={}; poison={:?}; position={:?}",
                        state.paused,
                        state.poison.effect(),
                        state.player.position
                    ));
                }
                let mut goal = scout + Vec3::Z * 4.;
                goal.y = state.player.position.y; // horizontal stopping distance on sloped ground
                if !Self::walk(app, goal, 0.25)? {
                    return Ok(());
                }
                app.keys.clear();
                let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                let effect = state
                    .poison
                    .effect()
                    .ok_or("Poison ended before partial-period save")?;
                if state.health.hp == 0 || !state.practice.is_some_and(|r| r.active()) {
                    return Err("Poison retreat lost its living encounter".into());
                }
                if effect.elapsed < 30 {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                proof.saved = Some(Self::entry_snapshot(app)?);
                let effect = proof.saved.as_ref().unwrap().poison.effect().unwrap();
                self.note(format!("wasp_poison_partial=remaining{};elapsed{}; outside-melee retreat saved before expiration",effect.remaining,effect.elapsed));
                self.capture = Some("wasp-poison-partial.png");
                proof.stage = 20;
            }
            20 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                let spent = proof.saved.clone().unwrap();
                Self::key(app, KeyCode::F5)?;
                let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                let path = state
                    .save_path()
                    .ok_or("Partial poison lacks durable journal")?;
                let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
                std::fs::write(self.output.join("wasp-poison-partial.journeys"), bytes)
                    .map_err(|e| e.to_string())?;
                Self::key(app, KeyCode::F9)?;
                if Self::entry_snapshot(app)? != spent {
                    return Err("F5/F9 changed spent skill state/camera".into());
                }
                self.reconnect_entry(app)?;
                // Submit through a focused window before excluding host time at receipt.
                app.focused = true;
                app.press_key(Some(KeyCode::F9), false, None);
                app.focused = false;
                app.sync_host();
                let deadline = Instant::now() + Duration::from_secs(61);
                loop {
                    app.poll_saved_world();
                    if !app.poll_storage() && app.saved_world.is_none() {
                        break;
                    }
                    if Instant::now() >= deadline {
                        return Err("Dagger Continue receipt was not confirmed".into());
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                if Self::entry_snapshot(app)? != spent
                    || !matches!(&app.mode, Some(Mode::Play { session, .. }) if session.playing)
                {
                    return Err("Fresh worker Continue changed Wasp Sting result".into());
                }
                app.focused = true;
                if matches!(&app.mode, Some(Mode::Play { state, .. }) if !state.paused) {
                    Self::key(app, KeyCode::KeyP)?;
                }
                app.sync_host();
                self.note("wasp_sting_restart=partial poison period; paused F5/F9 and inactive-at-receipt fresh-worker Continue preserved exact spent state/camera; resumed focused paused presentation".into());
                self.capture = Some("wasp-sting-continued.png");
                proof.stage = 5;
            }
            5 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                let saved = proof.saved.clone().unwrap();
                if saved.poison.effect().is_none() {
                    return Err("Restart lost partial poison".into());
                }
                Self::key(app, KeyCode::KeyP)?;
                proof.stage = 6;
            }
            6 => {
                let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                if state.health.hp == 0 {
                    return Err("Dagger route died while poison was ticking".into());
                }
                if state.practice.is_some_and(|r| r.active()) {
                    return Ok(());
                }
                let before = proof.saved.clone().unwrap();
                if state.practice.is_none_or(|r| r.outcome != Outcome::Won)
                    || state.poison.effect().is_some()
                    || state.progression.wins != before.progression.wins + 1
                    || state.tactical != before.tactical
                    || state.dagger_study != before.dagger_study
                    || state.auto_attack.is_some()
                    || state
                        .battle
                        .entries()
                        .iter()
                        .filter(|e| matches!(e.kind, world_core::battle::Kind::Won { .. }))
                        .count()
                        != 1
                    || state
                        .battle
                        .entries()
                        .iter()
                        .filter(|e| matches!(e.kind, world_core::battle::Kind::EnemyDrop { .. }))
                        .count()
                        != 0
                    || state.inventory != before.inventory
                {
                    return Err("Poison did not deliver one Scout victory with no invented drop without TP/study or normal attacks".into());
                }
                let hits: Vec<u16> = state
                    .battle
                    .entries()
                    .iter()
                    .filter_map(|e| match e.kind {
                        world_core::battle::Kind::Hit {
                            source: world_core::battle::Source::Poison,
                            amount,
                            ..
                        } => Some(amount),
                        _ => None,
                    })
                    .collect();
                if hits.iter().sum::<u16>() != before.practice.unwrap().enemy_hp {
                    return Err(
                        "Poison did not account for all lethal damage after Continue".into(),
                    );
                }
                self.note(format!("wasp_poison_victory={} saved enemy HP resolved in {} genuine host-period impacts outside melee reach; exactly one EXP/win, no Scout drop; zero TP/study gains and expired effect", before.practice.unwrap().enemy_hp,hits.len()));
                self.capture = Some("wasp-poison-victory.png");
                proof.stage = 7;
            }
            7 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                proof.saved = Some(Self::entry_snapshot(app)?);
                proof.origin = app
                    .worlds
                    .as_ref()
                    .ok_or("Dagger route requires catalog")?
                    .current;
                proof.destination = if proof.origin == 0 { 1 } else { 0 };
                Self::select_catalog_world(app, proof.destination)?;
                proof.stage = 8;
            }
            8 | 10 => {
                if app.world_busy() {
                    return Ok(());
                }
                let expected = if proof.stage == 8 {
                    proof.destination
                } else {
                    proof.origin
                };
                if app
                    .worlds
                    .as_ref()
                    .ok_or("Dagger world catalog lost")?
                    .current
                    != expected
                {
                    return Err("Dagger world travel failed".into());
                }
                let current = Self::entry_snapshot(app)?;
                if !Self::same_character(current.clone(), proof.saved.clone().unwrap())
                    || current.dagger_study != proof.saved.as_ref().unwrap().dagger_study
                {
                    return Err("Dagger world travel replaced learned skill/resources".into());
                }
                self.capture = Some(if proof.stage == 8 {
                    "dagger-traveled.png"
                } else {
                    "dagger-returned.png"
                });
                proof.stage += 1;
            }
            9 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::select_catalog_world(app, proof.origin)?;
                proof.stage = 10;
            }
            11 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                let committed = Self::entry_snapshot(app)?;
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                if Self::entry_snapshot(app)? != committed {
                    return Err("Returned dagger Continue changed committed snapshot".into());
                }
                self.capture = Some("dagger-final-continue.png");
                proof.stage = 12;
            }
            _ if self.capture.is_none() => {
                self.note("route=dagger-only; genuine melee learning/TP, clicked Wasp Sting with TP-dependent poison, partial-period exact paused save/load/fresh Continue and lethal poison and two-way catalog travel; full prior gameplay/effect/error route excluded".into());
                self.phase = Phase::Done;
                self.done = true;
                self.report("PASS")?;
            }
            _ => {}
        }
        Ok(())
    }

    fn advance_hands(&mut self, app: &mut App, proof: &mut StaffCheck) -> Result<(), String> {
        match proof.stage {
            0 => {
                if self.capture.is_some() || !app.focused {
                    return Ok(());
                }
                if app.world_menu_open() {
                    Self::key(app, KeyCode::Escape)?;
                }
                app.press_key(None, false, Some("HandStudent"));
                Self::key(app, KeyCode::ArrowDown)?;
                Self::key(app, KeyCode::Enter)?;
                let before = Self::entry_snapshot(app)?;
                if before.career.main() != Some(world_core::jobs::Job::Monk)
                    || before.career.hand_to_hand_enabled()
                    || before.inventory.count(Item::OnionStaff) != 1
                {
                    return Err("Hand route did not retain existing fresh Monk kit".into());
                }
                self.capture = Some("hand-start.png");
                proof.stage = 1;
            }
            1 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                let guide = Self::npc(app, GUIDE)?;
                if !Self::walk(app, guide + Vec3::Z * 1.2, 0.4)? {
                    return Ok(());
                }
                app.keys.clear();
                if matches!(&app.mode, Some(Mode::Play { state, .. }) if state.moving) {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyK)?;
                for _ in 0..16 {
                    Self::key(app, KeyCode::ArrowDown)?;
                }
                Self::key(app, KeyCode::Enter)?;
                Self::key(app, KeyCode::Enter)?;
                let current = Self::entry_snapshot(app)?;
                if !current.career.hand_to_hand_enabled()
                    || current.inventory.count(Item::Cesti) != 1
                    || current.inventory.count(Item::OnionStaff) != 1
                    || current.inventory.weapon.is_some()
                {
                    let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                        unreachable!()
                    };
                    return Err(format!("Guide hand adoption failed: enabled={} Cesti={} staff={} weapon={:?} moving={} blocker={:?} lines={:?}",
                        current.career.hand_to_hand_enabled(), current.inventory.count(Item::Cesti),
                        current.inventory.count(Item::OnionStaff), current.inventory.weapon,
                        state.moving, state.job_selection_blocker(), state.interaction_lines()));
                }
                if self.combo_only {
                    Self::key(app, KeyCode::ArrowDown)?;
                    Self::key(app, KeyCode::Enter)?;
                    let adopted = Self::entry_snapshot(app)?;
                    Self::key(app, KeyCode::Enter)?;
                    let repeated = Self::entry_snapshot(app)?;
                    if !adopted.hand_study.enabled()
                        || adopted.hand_study.proficiency() != 0
                        || repeated.hand_study != adopted.hand_study
                        || repeated.inventory != adopted.inventory
                    {
                        return Err("Guide did not enable zero hand study once".into());
                    }
                    self.note("combo_adopt=ordinary Guide choice17 enabled zero hand study; repeat retained progress and inventory".into());
                }
                Self::key(app, KeyCode::KeyK)?;
                Self::key(app, KeyCode::KeyI)?;
                Self::key(app, KeyCode::ArrowDown)?; // retained staff
                Self::key(app, KeyCode::ArrowDown)?; // Cesti
                Self::key(app, KeyCode::Enter)?;
                let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                if state.inventory.weapon != Some(Item::Cesti)
                    || state.strike_damage() != 29
                    || world_core::hand_to_hand::hands(state.career, state.inventory) != 2
                    || world_core::weapon_timing::cycle(state.career, state.inventory) != 528
                    || !state
                        .interaction_lines()
                        .iter()
                        .any(|l| l.contains("DMG +1 | Delay +48") && l.contains("8.80s"))
                {
                    return Err(
                        "Ordinary Inventory did not equip additive Cesti with pair timing".into(),
                    );
                }
                self.note("hand_kit=ordinary Monk creation and Guide choice16 granted Cesti once, retained staff; ordinary Inventory chose Cesti; +1/+48 shown; authored29HP per hand/528-tick pair".into());
                self.capture = Some("hand-kit.png");
                proof.stage = 2;
            }
            2 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::PageDown)?;
                self.capture = Some("hand-kit-stats.png");
                proof.stage = 12;
            }
            12 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyI)?;
                proof.stage = 13;
            }
            13 => {
                if matches!(&app.mode, Some(Mode::Play { state, .. }) if state.editing()) {
                    Self::key(app, KeyCode::KeyI)?;
                }
                let scout = Self::npc(app, SCOUT)?;
                if !Self::walk(app, scout + Vec3::Z * 1.2, 0.4)? {
                    return Ok(());
                }
                app.keys.clear();
                for _ in 0..8 {
                    if matches!(&app.mode, Some(Mode::Play { state, .. }) if state.selected_target == Some(SCOUT))
                    {
                        break;
                    }
                    Self::key(app, KeyCode::Tab)?;
                }
                Self::key(app, KeyCode::KeyF)?;
                Self::key(app, KeyCode::Space)?;
                app.keys.remove(&KeyCode::Space);
                proof.stage = 3;
            }
            3 => {
                let current = Self::entry_snapshot(app)?;
                let round = current.practice.ok_or("No paired hand encounter")?;
                let elapsed = round
                    .player_swing
                    .ok_or("Hand pose ended before first-impact inspection")?;
                if elapsed < 15 {
                    return Ok(());
                }
                if elapsed >= 21
                    || round.enemy_hp != 31
                    || current.tactical.amount() != 100
                    || round.hands() != 2
                    || round.cycle_ticks != 528
                {
                    return Err(format!(
                        "Hand route missed separate first impact: elapsed={elapsed} HP={} TP={}",
                        round.enemy_hp,
                        current.tactical.amount()
                    ));
                }
                Self::key(app, KeyCode::KeyP)?;
                let paused = Self::entry_snapshot(app)?;
                if paused.practice.unwrap().enemy_hp != 31 || paused.tactical.amount() != 100 {
                    return Err("Pause did not freeze between hand impacts".into());
                }
                self.note(format!("hand_first=one29HP impact,100TP; paused between hands at elapsed{} with {} recovery ticks", paused.practice.unwrap().player_swing.unwrap(), paused.practice.unwrap().cooldown));
                proof.saved = Some(paused);
                self.capture = Some("hand-first.png");
                proof.stage = 20;
            }
            20 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                let saved = proof.saved.clone().unwrap();
                Self::key(app, KeyCode::F5)?;
                let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                let bytes = std::fs::read(state.save_path().ok_or("No hand journal")?)
                    .map_err(|e| e.to_string())?;
                std::fs::write(self.output.join("hand-between.journeys"), bytes)
                    .map_err(|e| e.to_string())?;
                Self::key(app, KeyCode::F9)?;
                if Self::entry_snapshot(app)? != saved {
                    return Err("Hand F5/F9 changed state/camera".into());
                }
                self.reconnect_entry(app)?;
                app.focused = true;
                app.press_key(Some(KeyCode::F9), false, None);
                app.focused = false;
                app.sync_host();
                let deadline = Instant::now() + Duration::from_secs(61);
                loop {
                    app.poll_saved_world();
                    if !app.poll_storage() && app.saved_world.is_none() {
                        break;
                    }
                    if Instant::now() >= deadline {
                        return Err("Hand Continue receipt not confirmed".into());
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                if Self::entry_snapshot(app)? != saved {
                    return Err("Fresh-worker Continue changed pending second hand".into());
                }
                app.focused = true;
                if matches!(&app.mode, Some(Mode::Play { state, .. }) if !state.paused) {
                    Self::key(app, KeyCode::KeyP)?;
                }
                app.sync_host();
                self.note("hand_restart=paused F5/F9 and fresh-worker inactive-at-receipt Continue retained exact between-hands snapshot/camera, without replay or offline catch-up".into());
                self.capture = Some("hand-continued.png");
                proof.stage = 4;
            }
            4 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                proof.stage = 5;
            }
            5 => {
                let current = Self::entry_snapshot(app)?;
                let round = current.practice.ok_or("Restored hand encounter missing")?;
                if round.enemy_hp == 31 {
                    return Ok(());
                }
                if round.enemy_hp != 2 || current.tactical.amount() != 200 || !round.active() {
                    return Err("Second hand did not deliver29HP/100TP once".into());
                }
                Self::key(app, KeyCode::KeyP)?;
                self.note("hand_second=restored second-hand impact resolved once; Scout2HP,200TP; no extra attack or victory".into());
                self.capture = Some("hand-second.png");
                proof.stage = if self.combo_only { 30 } else { 6 };
            }
            30 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::KeyF)?; // stop sparring with retained TP, no victory
                Self::key(app, KeyCode::KeyF)?; // ordinary fresh Scout sparring
                                                // Ending sparring clears the session target. Select the new opponent
                                                // through the same Tab input used by ordinary play before a skill.
                for _ in 0..8 {
                    if matches!(&app.mode, Some(Mode::Play { state, .. }) if state.selected_target == Some(SCOUT))
                    {
                        break;
                    }
                    Self::key(app, KeyCode::Tab)?;
                }
                let current = Self::entry_snapshot(app)?;
                if current.tactical.amount() == 1000 {
                    if !current.hand_study.learned() || current.progression.wins != 0 {
                        return Err(
                            "Combo setup did not genuinely earn study/TP without rewards".into(),
                        );
                    }
                    self.capture = Some("combo-ready.png");
                    proof.stage = 33;
                } else {
                    Self::key(app, KeyCode::Space)?;
                    app.keys.remove(&KeyCode::Space);
                    proof.stage = 31;
                }
            }
            31 => {
                let current = Self::entry_snapshot(app)?;
                let round = current.practice.ok_or("No Combo study round")?;
                if round.enemy_hp > 2 {
                    return Ok(());
                }
                if round.enemy_hp != 2
                    || !round.active()
                    || current.tactical.amount() > 1000
                    || current.tactical.amount() % 200 != 0
                    || current.hand_study.proficiency() != (current.tactical.amount() / 100).min(5)
                    || current.progression.wins != 0
                {
                    return Err("Combo study did not follow positive hand hits".into());
                }
                Self::key(app, KeyCode::KeyP)?;
                if current.tactical.amount() == 600 {
                    self.capture = Some("combo-learned.png");
                }
                if current.tactical.amount() == 1000 {
                    let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                        unreachable!()
                    };
                    let notices = state
                        .battle
                        .entries()
                        .iter()
                        .filter(|e| e.kind == world_core::battle::Kind::LearnedCombo)
                        .count();
                    if notices != 1 {
                        return Err("Combo learning notice repeated or absent".into());
                    }
                    self.note("combo_learned=five ordinary paired attacks earned1000TP and proficiency5; one actual Learned Combo notice; stopped sparring grants no EXP/wins".into());
                }
                proof.stage = 30;
            }
            33 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                use world_core::authority::Action;
                let Mode::Play {
                    state, action_bar, ..
                } = app.mode.as_ref().unwrap()
                else {
                    unreachable!()
                };
                if state.combo_blocker().is_some()
                    || !action_bar.hint_is_visible(Action::Combo, "Ready")
                {
                    return Err("Combo action/Ready hint not visible or usable".into());
                }
                let before = Self::entry_snapshot(app)?;
                Self::click_action(app, Action::Combo)?;
                Self::key(app, KeyCode::KeyP)?;
                let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                let hits: Vec<_> = state
                    .battle
                    .entries()
                    .iter()
                    .filter_map(|e| match e.kind {
                        world_core::battle::Kind::Hit {
                            source: world_core::battle::Source::Combo,
                            amount,
                            ..
                        } => Some(amount),
                        _ => None,
                    })
                    .collect();
                let after = Self::entry_snapshot(app)?;
                if hits != [29, 29, 2]
                    || after.tactical.amount() != 0
                    || after.progression.wins != 1
                    || after.hand_study != before.hand_study
                    || after.practice.is_none_or(|r| r.outcome != Outcome::Won)
                {
                    return Err(format!(
                        "Clicked Combo did not resolve three once-only hits: {hits:?}; {after:?}"
                    ));
                }
                Self::key(app, KeyCode::Digit5)?;
                if Self::entry_snapshot(app)? != after {
                    return Err("Paused/repeated Combo replayed or spent resources".into());
                }
                self.note("combo_used=visible Ready button clicked;1000TP spent for29/29/2HP impacts, one victory/50EXP; no TP/study gain and repeat rejected".into());
                self.capture = Some("combo-used.png");
                proof.stage = 34;
            }
            34 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                let before = Self::entry_snapshot(app)?;
                Self::key(app, KeyCode::F5)?;
                let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                std::fs::copy(
                    state.save_path().ok_or("No Combo journal")?,
                    self.output.join("combo-won.journeys"),
                )
                .map_err(|e| e.to_string())?;
                Self::key(app, KeyCode::F9)?;
                if Self::entry_snapshot(app)? != before {
                    return Err("Post-Combo F5/F9 changed full snapshot/camera".into());
                }
                self.capture = Some("combo-restored.png");
                proof.stage = 6;
            }
            6 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                if Self::entry_snapshot(app)?
                    .practice
                    .is_some_and(|r| r.active())
                {
                    Self::key(app, KeyCode::KeyF)?;
                }
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                proof.saved = Some(Self::entry_snapshot(app)?);
                proof.origin = app.worlds.as_ref().ok_or("Hand catalog missing")?.current;
                proof.destination = if proof.origin == 0 { 1 } else { 0 };
                Self::select_catalog_world(app, proof.destination)?;
                proof.stage = 7;
            }
            7 | 9 => {
                if app.world_busy() {
                    return Ok(());
                }
                let expected = if proof.stage == 7 {
                    proof.destination
                } else {
                    proof.origin
                };
                if app.worlds.as_ref().ok_or("Hand catalog lost")?.current != expected {
                    return Err("Hand world travel failed".into());
                }
                let current = Self::entry_snapshot(app)?;
                if !Self::same_character(current.clone(), proof.saved.clone().unwrap())
                    || !current.career.hand_to_hand_enabled()
                    || current.inventory.weapon != Some(Item::Cesti)
                    || current.inventory.count(Item::Cesti) != 1
                    || current.tactical.amount() != if self.combo_only { 0 } else { 200 }
                {
                    return Err(format!(
                        "Hand travel changed shared state: saved={:?}; actual={:?}",
                        proof.saved.clone().unwrap(),
                        current
                    ));
                }
                self.capture = Some(if proof.stage == 7 {
                    "hand-other-world.png"
                } else {
                    "hand-returned.png"
                });
                proof.stage += 1;
            }
            8 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::select_catalog_world(app, proof.origin)?;
                proof.stage = 9;
            }
            10 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                let Mode::Play { state, save, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                let committed = state.saved_record(save)?;
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                if Self::entry_snapshot(app)? != committed {
                    return Err("Returned hand Continue changed committed state".into());
                }
                self.note(if self.combo_only {
                    "combo_travel=two-way catalog travel and returned fresh-worker Continue retained learned Combo, once-only victory/50EXP, spent TP, one Cesti and staff"
                } else { "hand_travel=two-way catalog travel and returned fresh-worker Continue retain H2H career, one Cesti, staff,200TP and resources" }.into());
                self.capture = Some("hand-final-continue.png");
                proof.stage = 11;
            }
            _ if self.capture.is_none() => {
                self.note(if self.combo_only {
                    "route=combo-only; ordinary hand study/adoption, genuine learning and1000TP, visible clicked three-impact Combo, exact between-hand/post-victory restart and two-way travel; full prior route excluded"
                } else { "route=hand-to-hand-only; Guide adoption, Inventory +stats, separate ordinary hand impacts, between-hand save/restart and two-way travel; Combo and full prior route excluded" }.into());
                self.phase = Phase::Done;
                self.done = true;
                self.report("PASS")?;
            }
            _ => {}
        }
        Ok(())
    }

    fn advance_staff(&mut self, app: &mut App, proof: &mut StaffCheck) -> Result<(), String> {
        use world_core::authority::Action;
        match proof.stage {
            0 => {
                if self.capture.is_some() || !app.focused {
                    return Ok(());
                }
                if app.world_menu_open() {
                    Self::key(app, KeyCode::Escape)?;
                }
                app.press_key(None, false, Some("StaffStudent"));
                Self::key(app, KeyCode::ArrowDown)?; // ordinary creation: Warrior -> Monk
                Self::key(app, KeyCode::Enter)?;
                Self::key(app, KeyCode::KeyX)?;
                let Mode::Play { state, session, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                if !session.playing
                    || state.career.main() != Some(world_core::jobs::Job::Monk)
                    || state.inventory.weapon != Some(Item::OnionStaff)
                    || !state.staff_study.enabled()
                    || state.staff_study.proficiency() != 0
                    || state.tactical.amount() != 0
                {
                    return Err(
                        "Fresh Monk did not start with equipped staff and zero study/TP".into(),
                    );
                }
                self.capture = Some("staff-start.png");
                proof.stage = 1;
            }
            1 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                let scout = Self::npc(app, SCOUT)?;
                if !Self::walk(app, scout + Vec3::Z * 1.2, 0.4)? {
                    return Ok(());
                }
                app.keys.clear();
                for _ in 0..8 {
                    let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                        unreachable!()
                    };
                    if state.selected_target == Some(SCOUT) {
                        break;
                    }
                    Self::key(app, KeyCode::Tab)?;
                }
                Self::key(app, KeyCode::KeyF)?;
                Self::key(app, KeyCode::KeyC)?;
                proof.stage = 2;
            }
            2 => {
                let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                if state.health.hp == 0 {
                    return Err("Staff study route died before earning its skill".into());
                }
                let round = state.practice.ok_or("Staff study has no encounter")?;
                if state.health.hp < 55 && state.inventory.count(Item::TrainingSalve) > 0 {
                    Self::key(app, KeyCode::Digit1)?;
                    return Ok(());
                }
                if !round.active() {
                    if round.outcome != Outcome::Won {
                        return Err("Staff training failed to win".into());
                    }
                    Self::key(app, KeyCode::KeyF)?;
                    Self::key(app, KeyCode::KeyC)?;
                    return Ok(());
                }
                if state.staff_study.learned() && state.tactical.amount() >= 1000 {
                    Self::key(app, KeyCode::KeyC)?; // cancel normal strike; preserve earned TP
                    proof.stage = 3;
                }
            }
            3 => {
                let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                if state.health.hp == 0 {
                    return Err("Staff user died while waiting for recovery".into());
                }
                if state.heavy_swing_blocker().is_some() {
                    return Ok(());
                }
                self.capture = Some("heavy-swing-ready.png");
                proof.stage = 4;
            }
            4 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                let Mode::Play {
                    state, action_bar, ..
                } = app.mode.as_ref().unwrap()
                else {
                    unreachable!()
                };
                if state.heavy_swing_blocker().is_some() {
                    proof.stage = 3;
                    return Ok(());
                }
                if !action_bar.hint_is_visible(Action::HeavySwing, "Ready") {
                    return Err("Heavy Swing action/ready reason is not visible".into());
                }
                let before = Self::entry_snapshot(app)?;
                let hp = before.practice.ok_or("No skill target")?.enemy_hp;
                let damage = (u32::from(state.strike_damage())
                    * u32::from(before.tactical.amount())
                    / 1000) as u16;
                let hits_before = state
                    .battle
                    .entries()
                    .iter()
                    .filter(|e| {
                        matches!(
                            e.kind,
                            world_core::battle::Kind::Hit {
                                source: world_core::battle::Source::HeavySwing,
                                ..
                            }
                        )
                    })
                    .count();
                Self::click_action(app, Action::HeavySwing)?;
                Self::key(app, KeyCode::KeyP)?;
                let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                if state.tactical.amount() != 0
                    || state.staff_study != before.staff_study
                    || state.practice.ok_or("Skill lost target")?.enemy_hp
                        != hp.saturating_sub(damage)
                    || state
                        .battle
                        .entries()
                        .iter()
                        .filter(|e| {
                            matches!(
                                e.kind,
                                world_core::battle::Kind::Hit {
                                    source: world_core::battle::Source::HeavySwing,
                                    ..
                                }
                            )
                        })
                        .count()
                        != hits_before + 1
                    || state
                        .battle
                        .entries()
                        .iter()
                        .filter(|e| e.kind == world_core::battle::Kind::LearnedHeavySwing)
                        .count()
                        != 1
                    || !state
                        .chat_lines()
                        .iter()
                        .any(|line| line.starts_with("Heavy Swing hits Scout:"))
                {
                    return Err(
                        "Clicked Heavy Swing did not deliver one impact/spend TP/display feedback"
                            .into(),
                    );
                }
                let spent = Self::entry_snapshot(app)?;
                Self::key(app, KeyCode::Digit5)?;
                if Self::entry_snapshot(app)? != spent {
                    return Err("Paused skill key replayed damage".into());
                }
                self.note(format!("heavy_swing=real Monk staff melee learned once; clicked visible Ready action spent {}TP for one {}HP impact; paused duplicate preserved complete snapshot", before.tactical.amount(), hp.min(damage)));
                self.capture = Some("heavy-swing.png");
                proof.saved = Some(spent);
                proof.stage = 20;
            }
            20 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                let spent = proof.saved.clone().unwrap();
                Self::key(app, KeyCode::F5)?;
                Self::key(app, KeyCode::F9)?;
                if Self::entry_snapshot(app)? != spent {
                    return Err("F5/F9 changed spent skill state/camera".into());
                }
                self.reconnect_entry(app)?;
                // Submit through a focused window before excluding host time at receipt.
                app.focused = true;
                app.press_key(Some(KeyCode::F9), false, None);
                app.focused = false;
                app.sync_host();
                let deadline = Instant::now() + Duration::from_secs(61);
                loop {
                    app.poll_saved_world();
                    if !app.poll_storage() && app.saved_world.is_none() {
                        break;
                    }
                    if Instant::now() >= deadline {
                        return Err("Staff Continue receipt was not confirmed".into());
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                if Self::entry_snapshot(app)? != spent
                    || !matches!(&app.mode, Some(Mode::Play { session, .. }) if session.playing)
                {
                    return Err("Fresh worker Continue changed Heavy Swing result".into());
                }
                app.focused = true;
                if matches!(&app.mode, Some(Mode::Play { state, .. }) if !state.paused) {
                    Self::key(app, KeyCode::KeyP)?;
                }
                app.sync_host();
                self.note("heavy_swing_restart=paused F5/F9 and inactive-at-receipt fresh-worker Continue preserved exact spent state/camera; resumed focused paused presentation".into());
                self.capture = Some("heavy-swing-continued.png");
                proof.stage = 5;
            }
            5 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                if state.practice.is_some_and(|r| r.active()) {
                    Self::key(app, KeyCode::KeyC)?;
                    proof.stage = 6;
                } else {
                    proof.stage = 7;
                }
            }
            6 => {
                let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                if state.health.hp == 0 {
                    return Err("Staff route failed to finish combat".into());
                }
                if state.practice.is_some_and(|r| r.active()) {
                    return Ok(());
                }
                if state.practice.is_none_or(|r| r.outcome != Outcome::Won) {
                    return Err("Staff post-skill combat did not win".into());
                }
                proof.stage = 7;
            }
            7 => {
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                proof.saved = Some(Self::entry_snapshot(app)?);
                proof.origin = app
                    .worlds
                    .as_ref()
                    .ok_or("Staff route requires catalog")?
                    .current;
                proof.destination = if proof.origin == 0 { 1 } else { 0 };
                Self::select_catalog_world(app, proof.destination)?;
                proof.stage = 8;
            }
            8 | 10 => {
                if app.world_busy() {
                    return Ok(());
                }
                let expected = if proof.stage == 8 {
                    proof.destination
                } else {
                    proof.origin
                };
                if app
                    .worlds
                    .as_ref()
                    .ok_or("Staff world catalog lost")?
                    .current
                    != expected
                {
                    return Err("Staff world travel failed".into());
                }
                let current = Self::entry_snapshot(app)?;
                if !Self::same_character(current.clone(), proof.saved.clone().unwrap())
                    || current.staff_study != proof.saved.as_ref().unwrap().staff_study
                {
                    return Err("Staff world travel replaced learned skill/resources".into());
                }
                self.capture = Some(if proof.stage == 8 {
                    "staff-traveled.png"
                } else {
                    "staff-returned.png"
                });
                proof.stage += 1;
            }
            9 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::select_catalog_world(app, proof.origin)?;
                proof.stage = 10;
            }
            11 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                let committed = Self::entry_snapshot(app)?;
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                if Self::entry_snapshot(app)? != committed {
                    return Err("Returned staff Continue changed committed snapshot".into());
                }
                self.capture = Some("staff-final-continue.png");
                proof.stage = 12;
            }
            12 | 14 => {
                if self.capture.is_some() {
                    return Ok(());
                }
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::KeyN)?;
                let white = proof.stage == 14;
                app.press_key(
                    None,
                    false,
                    Some(if white { "StaffHealer" } else { "StaffCaster" }),
                );
                for _ in 0..if white { 2 } else { 3 } {
                    Self::key(app, KeyCode::ArrowDown)?;
                }
                Self::key(app, KeyCode::Enter)?;
                Self::key(app, KeyCode::KeyX)?;
                if white {
                    self.capture = Some("staff-white-actionbar.png");
                }
                proof.stage += 1;
            }
            13 | 15 => {
                let Mode::Play {
                    state, action_bar, ..
                } = app.mode.as_ref().unwrap()
                else {
                    unreachable!()
                };
                let white = proof.stage == 15;
                let ability = if white {
                    Action::Benediction
                } else {
                    Action::Manafont
                };
                if state.bar_actions().len() != 8
                    || !state
                        .bar_actions()
                        .iter()
                        .all(|a| action_bar.input_point(*a).is_some())
                    || !action_bar.hint_is_visible(ability, if white { "Full HP" } else { "Ready" })
                    || !action_bar.hint_is_visible(
                        Action::HeavySwing,
                        if white {
                            "Staff or job not eligible"
                        } else {
                            "Staff proficiency 5 required"
                        },
                    )
                {
                    return Err(format!("Caster staff bar failed: job={:?}; actions={}; slots={:?}; ability={:?}/visible={}; skill={:?}/visible={}", state.career.main(), state.bar_actions().len(), state.bar_actions().iter().map(|a| (*a, action_bar.input_point(*a).is_some())).collect::<Vec<_>>(), state.action_blocker(ability), action_bar.hint_is_visible(ability, if white { "Full HP" } else { "Ready" }), state.heavy_swing_blocker(), action_bar.hint_is_visible(Action::HeavySwing, if white { "Staff or job not eligible" } else { "Staff proficiency 5 required" })));
                }
                if !white {
                    self.capture = Some("staff-black-actionbar.png");
                }
                self.note(format!("staff_caster_ui={}: all eight slots physically present; skill blocker and {} readiness rendered", if white { "White Mage with starter rod" } else { "Black Mage with staff" }, if white { "Benediction" } else { "Manafont" }));
                proof.stage += 1;
            }
            _ if self.capture.is_none() => {
                self.note("route=staff-only; genuine melee learning/TP, one-impact clicked Heavy Swing, exact paused save/load/fresh Continue and two-way catalog travel; full prior gameplay/effect/error route excluded".into());
                self.phase = Phase::Done;
                self.done = true;
                self.report("PASS")?;
            }
            _ => {}
        }
        Ok(())
    }
    pub fn advance(&mut self, app: &mut App) -> Result<(), String> {
        if self.expired() {
            return Err("native play verification exceeded its bounded time limit".into());
        }
        if let Some(mut interior) = self.interior.take() {
            let result = self.advance_interior(app, &mut interior);
            self.interior = Some(interior);
            return result;
        }
        if let Some(mut races) = self.races.take() {
            let previous = (races.race, races.stage);
            let result = self.advance_races(app, &mut races);
            if (races.race, races.stage) != previous {
                self.note(format!(
                    "race_stage={}:{} frame={}",
                    races.race, races.stage, self.frames
                ));
            }
            self.races = Some(races);
            return result;
        }
        if let Some(mut road) = self.road.take() {
            let result = self.advance_road(app, &mut road);
            self.road = Some(road);
            return result;
        }
        if let Some(mut route) = self.area_route.take() {
            let previous = route.stage;
            let result = self.advance_area(app, &mut route);
            if route.stage != previous {
                self.note(format!("area_stage={} frame={}", route.stage, self.frames));
            }
            let changed = route.stage != previous;
            self.area_route = Some(route);
            if self.done {
                self.report("PASS")?;
            } else if changed {
                self.report("RUNNING")?;
            }
            return result;
        }
        if let Some(mut hands) = self.hand_check.take() {
            let previous = hands.stage;
            let result = self.advance_hands(app, &mut hands);
            if previous != hands.stage {
                self.note(format!("hand_stage={}: frame={}", hands.stage, self.frames));
            }
            self.hand_check = Some(hands);
            return result;
        }
        if let Some(mut dagger) = self.dagger_check.take() {
            let previous_stage = dagger.stage;
            let result = self.advance_dagger(app, &mut dagger);
            if dagger.stage != previous_stage {
                self.note(format!(
                    "dagger_stage={}: frame={}",
                    dagger.stage, self.frames
                ));
            }
            self.dagger_check = Some(dagger);
            return result;
        }
        if let Some(mut staff) = self.staff_check.take() {
            let result = self.advance_staff(app, &mut staff);
            self.staff_check = Some(staff);
            return result;
        }
        if let Some(mut selection) = self.selection_check.take() {
            let result = self.advance_selection(app, &mut selection);
            self.selection_check = Some(selection);
            return result;
        }
        if let Some(mut entry) = self.entry_check.take() {
            let result = self.advance_entry(app, &mut entry);
            self.entry_check = Some(entry);
            return result;
        }
        if self.monitor_arrival(app)? {
            return Ok(());
        }
        if let Some(mut boundary) = self.boundary.take() {
            let result = self.advance_boundary(app, &mut boundary);
            self.boundary = Some(boundary);
            return result;
        }
        if let Some(mut falling) = self.falling.take() {
            let result = self.advance_falling(app, &mut falling);
            self.falling = Some(falling);
            return result;
        }
        if let Some(Mode::Play { state, npcs, .. }) = &app.mode {
            for npc in npcs {
                if let crate::npc_animation::Playback::Creature { motion, .. } = &npc.animation {
                    if npc.id != rival::ID {
                        return Err("creature assigned to non-Rival".into());
                    }
                    let index = match motion {
                        asset_cache::creature::Motion::Idle => 0,
                        asset_cache::creature::Motion::Move => 1,
                        asset_cache::creature::Motion::Strike => 2,
                        asset_cache::creature::Motion::Downed
                        | asset_cache::creature::Motion::Corpse => 3,
                    };
                    self.creature_motions[index] = true;
                    if state
                        .rival
                        .is_some_and(|r| r.record.phase == rival::Phase::Defeated)
                        && !npc.animation.visible(state, npc.id)
                    {
                        return Err("defeated creature presentation disappeared".into());
                    }
                }
            }
        }
        let Some(Mode::Play {
            state,
            session,
            save,
            ..
        }) = &app.mode
        else {
            return Err("native play failed to load".into());
        };
        if !state.online() {
            return Err("native host connection failed".into());
        }
        if self.last_report.elapsed() >= Duration::from_secs(5) {
            self.last_report = Instant::now();
            self.note(format!(
                "progress={:?} focused={} drawable={} position={:?} ticks{} HP{}",
                self.phase,
                app.focused,
                app.drawable,
                state.player.position,
                state.clock.ticks(),
                state.health.hp
            ));
            self.report("RUNNING")?;
        }
        if !app.focused || !app.drawable {
            return Ok(());
        }
        if self.capture.is_some() {
            return Ok(());
        }
        match self.phase {
            Phase::Entry => {
                if app.world_menu_open() {
                    self.picker_before = Some(state.snapshot(save.zone));
                    self.picker_original =
                        Some(app.worlds.as_ref().unwrap().choices[1].path.clone());
                    app.worlds.as_mut().unwrap().choices[1].path =
                        app.worlds.as_ref().unwrap().choices[0].path.clone();
                    app.press_key(Some(KeyCode::ArrowDown), true, None);
                    if app.worlds.as_ref().unwrap().selected != 0 {
                        return Err("repeated menu input changed world selection".into());
                    }
                    Self::key(app, KeyCode::ArrowDown)?;
                    Self::key(app, KeyCode::Enter)?;
                    if !app.world_busy() {
                        return Err("world load did not queue background work".into());
                    }
                    if app.choose_world(1).is_ok() {
                        return Err("loader allowed concurrent scene jobs".into());
                    }
                    Self::key(app, KeyCode::ArrowUp)?;
                    if app.worlds.as_ref().unwrap().selected != 1 {
                        return Err("busy menu changed load selection".into());
                    }
                    Self::key(app, KeyCode::Escape)?;
                    if app.world_menu_open()
                        || !app.loading.as_ref().is_some_and(|p| p.job.cancelled())
                    {
                        return Err("Escape did not cancel pending load immediately".into());
                    }
                    self.change(Phase::PickerCancelled);
                    return Ok(());
                }
                if !matches!(&app.mode, Some(Mode::Play { animation: Some(animation), .. }) if animation.supports_body_states())
                {
                    return Err(
                        "full native play check needs body-state clips: rebake a version-4 bundle"
                            .into(),
                    );
                }
                if session.playing
                    || save.path.exists()
                    || session.name().is_some()
                    || state.player.distance_walked != 0.
                {
                    return Err("fresh native entry was not isolated".into());
                }
                self.baseline_ticks = Some(state.clock.ticks());
                Self::key(app, KeyCode::F5)?;
                if let Some(Mode::Play { session, .. }) = &mut app.mode {
                    // Keep the established legacy training route as a compatibility
                    // fixture; ordinary creation below must start a named career.
                    session.diagnostic_training_start();
                }
                app.press_key(None, false, Some("NativePilot"));
                Self::key(app, KeyCode::Enter)?;
                let Some(Mode::Play { session, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if !session.playing || session.name() != Some("NativePilot") || save.path.exists() {
                    return Err("native character entry/save gate failed".into());
                }
                self.note("profile=NativePilot legacy training fixture entered through menu; F5 before entry created no world save".into());
                // Report which body the route presents, so a run with
                // --avatars records whether an original-clip body was used.
                if let Some(Mode::Play {
                    animation: Some(animation),
                    ..
                }) = &app.mode
                {
                    self.note(format!(
                        "player_body={:?} {}",
                        animation.appearance(),
                        if animation.presented() {
                            "original-clip presentation from the avatar registry"
                        } else {
                            "world bundle body"
                        }
                    ));
                }
                self.capture = Some("world.png");
                self.change(Phase::World);
            }
            Phase::PickerCancelled => {
                if state.snapshot(save.zone) != self.picker_before.clone().unwrap()
                    || session.playing
                    || app.world_menu_open()
                    || app.worlds.as_ref().unwrap().current != 0
                {
                    return Err("cancelled load replaced current scene".into());
                }
                if app.world_busy() {
                    return Ok(());
                }
                Self::key(app, KeyCode::F10)?;
                Self::key(app, KeyCode::ArrowDown)?;
                Self::key(app, KeyCode::Enter)?;
                self.change(Phase::PickerAliasError);
            }
            Phase::PickerAliasError => {
                if app.world_busy() {
                    return Ok(());
                }
                if state.snapshot(save.zone) != self.picker_before.clone().unwrap()
                    || !app.world_menu_open()
                    || !app
                        .worlds
                        .as_ref()
                        .unwrap()
                        .error
                        .as_ref()
                        .is_some_and(|e| e.contains("same world identity"))
                {
                    return Err("duplicate identity load replaced scene or lost retry state".into());
                }
                app.worlds.as_mut().unwrap().choices[1].path =
                    format!("{}.native-missing", self.picker_original.as_ref().unwrap());
                Self::key(app, KeyCode::Enter)?;
                app.worlds.as_mut().unwrap().choices[1].path = self.picker_original.take().unwrap();
                self.change(Phase::PickerMissingError);
            }
            Phase::PickerMissingError => {
                if app.world_busy() {
                    return Ok(());
                }
                if !app.world_menu_open()
                    || app.worlds.as_ref().unwrap().current != 0
                    || app.worlds.as_ref().unwrap().error.is_none()
                    || state.snapshot(save.zone) != self.picker_before.clone().unwrap()
                    || session.playing
                {
                    return Err(
                        "failed catalog selection replaced scene or lost retry state".into(),
                    );
                }
                self.note("async_loader=one CPU worker; immediate Escape cancellation; cancelled result discarded; duplicate and missing bundle rollback; busy selection gated".into());
                self.capture = Some("world-picker-error.png");
                self.change(Phase::PickerRetry);
            }
            Phase::PickerRetry => {
                Self::area_ui_hit(app, ui::game::Hit::TravelChoose(0))?;
                // The old painted modal still names selection 1. Its Open hit must
                // be rejected until the changed selection has been presented.
                Self::area_ui_hit(app, ui::game::Hit::TravelOpen)?;
                if !app.world_menu_open()
                    || app.world_busy()
                    || app.worlds.as_ref().unwrap().selected != 0
                {
                    return Err(
                        "stale travel Open click dispatched before selection repaint".into(),
                    );
                }
                self.capture = Some("world-picker-selected.png");
                self.change(Phase::PickerPointerRetry);
            }
            Phase::PickerPointerRetry => {
                Self::area_ui_hit(app, ui::game::Hit::TravelOpen)?;
                if app.world_menu_open()
                    || app.world_busy()
                    || Self::entry_snapshot(app)? != self.picker_before.clone().unwrap()
                {
                    return Err("current travel Return click did not preserve loaded world".into());
                }
                self.note("world_picker=owned window/font/hand; bounded/repeat-safe keys; mouse row selection; stale Open rejected before repaint; current Return accepted; missing/alias/cancel preserve current world".into());
                self.change(Phase::Entry);
            }
            Phase::World => {
                if self.pending_save_only {
                    Self::key(app, KeyCode::Escape)?;
                    let Some(Mode::Play { state, save, .. }) = &app.mode else {
                        unreachable!()
                    };
                    self.menu_saved = Some(state.snapshot(save.zone));
                    self.menu_frame = self.frames;
                    self.note("route=pending-save-only; native entry and save/menu acceptance; broader combat/world/effects route excluded".into());
                    self.capture = Some("game-menu.png");
                    self.change(Phase::GameMenuFrozen);
                    return Ok(());
                }
                if !self.autorun_verified {
                    self.autorun_saved = Some(state.snapshot(save.zone));
                    let delta = Self::npc(app, SCOUT)? - state.player.position;
                    if let Some(Mode::Play { state, .. }) = &mut app.mode {
                        state.yaw = (-delta.x).atan2(-delta.z);
                    }
                    app.press_key(Some(KeyCode::Numpad7), true, None);
                    if app.autorun {
                        return Err("Repeated auto-run input activated movement".into());
                    }
                    Self::key(app, KeyCode::Numpad7)?;
                    if !app.autorun {
                        return Err("Auto-run toggle failed".into());
                    }
                    self.change(Phase::AutorunTravel);
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                let (before, zone) = match &app.mode {
                    Some(Mode::Play { state, save, .. }) => (state.snapshot(save.zone), save.zone),
                    _ => return Err("held strike native world missing".into()),
                };
                app.press_key(Some(KeyCode::Space), true, None);
                if app.keys.contains(&KeyCode::Space)
                    || !matches!(&app.mode, Some(Mode::Play {state,..}) if state.snapshot(zone) == before)
                {
                    return Err(
                        "OS repeat re-armed a cleared strike or changed paused gameplay".into(),
                    );
                }
                Self::camera_drag(app)?;
                self.note("mouse_camera=production cursor/button dispatcher; DPI-scaled right drag; paused gameplay exact; released/HUD/help/hidden drag gates preserved".into());
                let Some(Mode::Play {
                    state,
                    local_map,
                    save,
                    ..
                }) = &app.mode
                else {
                    unreachable!()
                };
                if local_map.center().is_none() || local_map.samples == 0 || local_map.uploads == 0
                {
                    return Err("local map did not render from actual terrain".into());
                }
                self.map_saved = Some(state.snapshot(save.zone));
                self.map_counts = (local_map.samples, local_map.uploads);
                app.press_key(Some(KeyCode::F2), true, None);
                if !app.show_map {
                    return Err("repeated F2 toggled local map".into());
                }
                Self::key(app, KeyCode::F2)?;
                self.capture = Some("local-map-hidden.png");
                self.change(Phase::MapHidden);
            }
            Phase::AutorunTravel => {
                let before = self.autorun_saved.clone().unwrap();
                if !app.autorun
                    || [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD]
                        .iter()
                        .any(|k| app.keys.contains(k))
                {
                    return Err("Autorun required held movement or lost latch".into());
                }
                if state.player.distance_walked < before.walked + 0.8 {
                    return Ok(());
                }
                if state
                    .player
                    .position
                    .distance(Vec3::from_array(before.position))
                    > 2.5
                {
                    return Err("Autorun exceeded bounded approach distance".into());
                }
                self.capture = Some("autorun.png");
                self.change(Phase::AutorunStop);
            }
            Phase::AutorunStop => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::Numpad7)?;
                if app.autorun {
                    return Err("Numpad7 failed to stop autorun".into());
                }
                Self::key(app, KeyCode::KeyQ)?;
                Self::key(app, KeyCode::KeyS)?;
                self.menu_frame = self.frames;
                self.change(Phase::AutorunReverse);
            }
            Phase::AutorunReverse => {
                if self.frames < self.menu_frame + 2 {
                    return Ok(());
                }
                if app.autorun {
                    return Err("Manual movement did not cancel autorun".into());
                }
                app.keys.remove(&KeyCode::KeyS);
                Self::key(app, KeyCode::KeyQ)?;
                Self::key(app, KeyCode::KeyP)?;
                if !app.autorun {
                    return Err("Pause dropped the autorun latch".into());
                }
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                self.autorun_saved = Some(state.snapshot(save.zone));
                self.menu_frame = self.frames;
                self.change(Phase::AutorunFrozen);
            }
            Phase::AutorunFrozen => {
                if !app.autorun || state.snapshot(save.zone) != self.autorun_saved.clone().unwrap()
                {
                    return Err(
                        "Paused autorun lost its latch or changed the gameplay/camera snapshot"
                            .into(),
                    );
                }
                app.press_key(Some(KeyCode::Numpad7), true, None);
                if self.frames < self.menu_frame + 8 {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                if !app.autorun {
                    return Err("Resuming dropped the autorun latch".into());
                }
                Self::key(app, KeyCode::F1)?;
                if !app.autorun {
                    return Err("Help dropped the autorun latch".into());
                }
                Self::key(app, KeyCode::F1)?;
                app.press_key(Some(KeyCode::Numpad7), true, None);
                if !app.autorun {
                    return Err("A repeated key toggled autorun".into());
                }
                app.focused = false;
                app.press_key(Some(KeyCode::Numpad7), false, None);
                app.focused = true;
                if app.autorun {
                    return Err("Inactive dispatch retained autorun".into());
                }
                Self::key(app, KeyCode::KeyQ)?;
                app.set_drawable(false);
                app.set_drawable(true);
                if app.autorun {
                    return Err("Hidden window resumed autorun".into());
                }
                Self::key(app, KeyCode::KeyR)?;
                self.note("autorun=ordinary Numpad7 toggled; no held WASD; real collision-controlled travel and rendered ON hint; second toggle stopped; Q alias; manual S cancelled permanently; pause/eight frozen/repeat frames exact with the latch kept; help kept it; focus/hidden gates cleared it without resume; R returned to normal spawn for full existing route".into());
                self.autorun_verified = true;
                self.change(Phase::World);
            }
            Phase::MapHidden => {
                let Some(Mode::Play { local_map, .. }) = &app.mode else {
                    unreachable!()
                };
                if app.show_map
                    || local_map.center().is_some()
                    || state.snapshot(save.zone) != self.map_saved.clone().unwrap()
                {
                    return Err("hidden local map changed gameplay or retained hit bounds".into());
                }
                Self::key(app, KeyCode::F2)?;
                self.capture = Some("local-map.png");
                self.change(Phase::MapVisible);
            }
            Phase::MapVisible => {
                let Some(Mode::Play { local_map, .. }) = &app.mode else {
                    unreachable!()
                };
                let point = local_map
                    .center()
                    .ok_or("restored map missing hit bounds")?;
                // The host may advance one marker after the last rendered frame but before P is acknowledged.
                if local_map.samples != self.map_counts.0
                    || local_map.uploads > self.map_counts.1 + 1
                {
                    return Err("map toggle regenerated terrain or repeated marker uploads".into());
                }
                self.map_counts = (local_map.samples, local_map.uploads);
                app.pointer = Some(point);
                app.press_pointer();
                if Self::locked(app).is_some() {
                    return Err("map click selected an underlying actor".into());
                }
                self.map_frame = self.frames;
                self.change(Phase::MapFrozen);
            }
            Phase::MapFrozen => {
                let Some(Mode::Play { local_map, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.snapshot(save.zone) != self.map_saved.clone().unwrap()
                    || (local_map.samples, local_map.uploads) != self.map_counts
                {
                    return Err(
                        "paused local map advanced gameplay or repeated terrain uploads".into(),
                    );
                }
                if self.frames < self.map_frame + 8 {
                    return Ok(());
                }
                self.note("local_map=real collision terrain; F2 hides/restores without gameplay changes; repeat rejected; map click consumed; eight paused frames reused terrain and texture upload".into());
                app.scroll(1.);
                self.map_frame = self.frames;
                self.change(Phase::MapZoom);
            }
            Phase::MapZoom => {
                // re896: the range steps 32, 64, 96, 128, 192, 256 m and the area.
                const SCALES: [f32; 7] = [32., 32., 64., 96., 128., 96., 64.];
                const AMOUNTS: [f32; 7] = [1., 1., -1., -1., -1., 1., 1.];
                if self.frames < self.map_frame + 2 || self.capture.is_some() {
                    return Ok(());
                }
                let Some(Mode::Play { local_map, .. }) = &app.mode else {
                    unreachable!()
                };
                let expected = SCALES[self.map_zoom_step];
                let changed = if self.map_zoom_step == 0 {
                    true
                } else {
                    expected != SCALES[self.map_zoom_step - 1]
                };
                let delta = u64::from(changed);
                if state.snapshot(save.zone) != self.map_saved.clone().unwrap()
                    || local_map.span() != expected
                    || !local_map.span_is_visible()
                    || (local_map.samples, local_map.uploads)
                        != (self.map_counts.0 + delta, self.map_counts.1 + delta)
                {
                    return Err(format!(
                        "Map zoom step{} failed span/legend/cache/gameplay invariants",
                        self.map_zoom_step
                    ));
                }
                self.map_counts = (local_map.samples, local_map.uploads);
                if self.map_zoom_step == 4 {
                    self.capture = Some("local-map-wide.png");
                }
                self.map_zoom_step += 1;
                self.map_frame = self.frames;
                if self.map_zoom_step < SCALES.len() {
                    app.scroll(AMOUNTS[self.map_zoom_step]);
                } else {
                    // Outside the map the same event dispatcher must still zoom
                    // the camera: the original zooms by narrowing the field of
                    // view (a larger f), not by moving the eye (stage G1).
                    let focal = state.camera_focal();
                    app.move_pointer((10., 10.));
                    app.scroll(1.);
                    if !matches!(&app.mode, Some(Mode::Play { state, local_map, .. })
                        if state.camera_focal() > focal && local_map.span() == 64.)
                    {
                        return Err("Wheel outside map failed ordinary camera zoom".into());
                    }
                    app.scroll(-1.);
                    self.change(Phase::MapZoomDone);
                }
            }
            Phase::MapZoomDone => {
                let Some(Mode::Play { local_map, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.snapshot(save.zone) != self.map_saved.clone().unwrap()
                    || (local_map.samples, local_map.uploads) != self.map_counts
                {
                    return Err(
                        "Map zoom restore/camera round-trip altered paused state or cache".into(),
                    );
                }
                if self.frames < self.map_frame + 8 {
                    return Ok(());
                }
                let point = local_map.center().ok_or("Zoomed map missing bounds")?;
                let screen = app
                    .ctx
                    .as_ref()
                    .map(|c| (c.config.width, c.config.height))
                    .unwrap();
                let dpi = app.window.as_ref().unwrap().scale_factor() as f32;
                if local_map.covers(point, (screen.0 + 1, screen.1), dpi)
                    || local_map.covers(point, screen, dpi * 1.5)
                {
                    return Err("Map wheel retained stale resize/DPI bounds".into());
                }
                app.move_pointer(point);
                app.focused = false;
                app.scroll(1.);
                app.focused = true;
                app.drawable = false;
                app.scroll(1.);
                app.drawable = true;
                app.scroll(f32::NAN);
                Self::key(app, KeyCode::F1)?;
                app.scroll(1.);
                Self::key(app, KeyCode::F1)?;
                if !matches!(&app.mode, Some(Mode::Play { state, local_map, save, .. })
                    if state.snapshot(save.zone) == self.map_saved.clone().unwrap() && local_map.span() == 64.)
                {
                    return Err(
                        "Inactive/hidden/help/nonfinite wheel changed map or gameplay".into(),
                    );
                }
                self.note("map_zoom=production wheel hovered map:32/64/96/128m (re896 steps) with visible span; the 32m limit consumed without camera change; exactly one terrain sample/upload per scale change; restored64m reused cache for eight paused frames; outside wheel retained camera zoom and returned exact paused snapshot; stale resize/DPI bounds rejected and focus/hidden/help/nonfinite gates retained".into());
                let Some(Mode::Play { hud, .. }) = &app.mode else {
                    unreachable!()
                };
                if hud.page_info().0 != 1
                    || hud.page_info().1 < 2
                    || !hud
                        .visible_lines()
                        .last()
                        .is_some_and(|line| line.contains("Shift+PgUp/PgDn"))
                {
                    return Err("World HUD did not expose shifted pagination hint".into());
                }
                Self::key(app, KeyCode::PageDown)?;
                if !matches!(&app.mode, Some(Mode::Play { hud, .. }) if hud.page_info().0 == 1) {
                    return Err("Plain history PgDn changed world HUD page".into());
                }
                app.target_modifiers = winit::keyboard::ModifiersState::SHIFT;
                Self::key(app, KeyCode::PageDown)?;
                app.press_key(Some(KeyCode::PageDown), true, None);
                if !matches!(&app.mode, Some(Mode::Play { hud, .. }) if hud.page_info().0 == 2) {
                    return Err("Shifted world HUD repeat advanced an extra page".into());
                }
                self.change(Phase::WorldHudPaged);
            }
            Phase::WorldHudPaged => {
                let Some(Mode::Play { hud, .. }) = &app.mode else {
                    unreachable!()
                };
                let (page, pages) = hud.page_info();
                if page != self.world_hud_page + 1
                    || state.snapshot(save.zone) != self.map_saved.clone().unwrap()
                    || !hud
                        .visible_lines()
                        .last()
                        .is_some_and(|line| line.contains("Shift+PgUp/PgDn"))
                {
                    return Err(
                        "Shifted world HUD failed page order, hint, or gameplay invariance".into(),
                    );
                }
                self.world_hud_page = page;
                if page < pages {
                    Self::key(app, KeyCode::PageDown)?;
                } else {
                    Self::key(app, KeyCode::PageDown)?;
                    if !matches!(&app.mode, Some(Mode::Play { hud, .. }) if hud.page_info().0 == page)
                    {
                        return Err("World HUD advanced beyond last page".into());
                    }
                    self.capture = Some("world-hud-last.png");
                    self.change(Phase::WorldHudBack);
                }
            }
            Phase::WorldHudBack => {
                let Some(Mode::Play { hud, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.snapshot(save.zone) != self.map_saved.clone().unwrap() {
                    return Err("World HUD browsing changed paused gameplay".into());
                }
                if hud.page_info().0 > 1 {
                    Self::key(app, KeyCode::PageUp)?;
                    return Ok(());
                }
                app.target_modifiers = winit::keyboard::ModifiersState::empty();
                self.note(format!("world_hud=all {} pages visited through held Shift+PgDn and back through Shift+PgUp; displayed shifted footer; plain PgDn retained status/history separation; repeat/end clamped; exact paused gameplay retained", self.world_hud_page));
                app.keys.insert(KeyCode::KeyW);
                Self::key(app, KeyCode::F1)?;
                Self::key(app, KeyCode::F5)?;
                Self::key(app, KeyCode::Space)?;
                self.capture = Some("controls-first.png");
                self.change(Phase::Controls);
            }
            Phase::Controls => {
                let Some(Mode::Play { hud, .. }) = &app.mode else {
                    unreachable!()
                };
                let (page, pages) = hud.page_info();
                if !state.paused
                    || state.hud_context() != crate::play::HudContext::Help
                    || page != 1
                    || pages < 2
                    || save.path.exists()
                    || state.practice.is_some()
                    || !app.keys.is_empty()
                {
                    return Err("native controls panel/page/input gate failed".into());
                }
                app.press_key(Some(KeyCode::PageDown), true, None);
                if !matches!(&app.mode, Some(Mode::Play {hud, ..}) if hud.page_info().0 == 1) {
                    return Err("native repeated PgDn changed page".into());
                }
                Self::key(app, KeyCode::PageDown)?;
                self.change(Phase::ControlsPaged);
            }
            Phase::ControlsPaged => {
                let Some(Mode::Play { hud, .. }) = &app.mode else {
                    unreachable!()
                };
                let (page, pages) = hud.page_info();
                if page != self.controls_page + 1 || !state.paused {
                    return Err(
                        "native controls pagination skipped or failed to render a page".into(),
                    );
                }
                self.controls_page = page;
                if page < pages {
                    Self::key(app, KeyCode::PageDown)?;
                } else {
                    self.capture = Some("controls-last.png");
                    self.change(Phase::ControlsEnd);
                }
            }
            Phase::ControlsEnd => {
                Self::key(app, KeyCode::PageDown)?;
                if !matches!(&app.mode, Some(Mode::Play {hud, ..}) if hud.page_info().0 == self.controls_page)
                {
                    return Err("native controls page moved beyond its end".into());
                }
                Self::key(app, KeyCode::F1)?;
                Self::key(app, KeyCode::KeyP)?;
                if !matches!(&app.mode, Some(Mode::Play {state, hud, ..}) if state.hud_context() == crate::play::HudContext::World && hud.page_info().0 == 1)
                {
                    return Err("native controls close did not restore world/first page".into());
                }
                self.note(format!(
                    "controls=all {} wrapped pages visited; repeat/end/gates/close verified",
                    self.controls_page
                ));
                self.change(Phase::Guide);
            }
            Phase::Guide | Phase::ReturnGuide => {
                let returning = self.phase == Phase::ReturnGuide;
                if Self::walk(app, Self::npc(app, GUIDE)?, 1.9)? {
                    Self::key(app, KeyCode::KeyE)?;
                    self.capture = Some(if returning {
                        "task-complete.png"
                    } else {
                        "guide.png"
                    });
                    self.change(if returning {
                        Phase::ReturnTalk
                    } else {
                        Phase::GuideTalk
                    });
                }
            }
            Phase::GuideTalk | Phase::ScoutTalk | Phase::ReturnTalk => {
                Self::require_dialogue_stance(app)?;
                let expected = match self.phase {
                    Phase::GuideTalk => Journey::VisitScout,
                    Phase::ScoutTalk => Journey::ReturnToGuide,
                    _ => Journey::Complete,
                };
                if !state.conversation.is_open() || state.journey != expected {
                    return Err("native friendly dialogue/task transition failed".into());
                }
                let next = match self.phase {
                    Phase::GuideTalk => Phase::Scout,
                    Phase::ScoutTalk => Phase::ReturnGuide,
                    _ => Phase::Gear,
                };
                Self::key(app, KeyCode::Escape)?;
                self.change(next);
                if next == Phase::Gear {
                    Self::key(app, KeyCode::KeyG)?;
                    Self::key(app, KeyCode::KeyX)?;
                    Self::key(app, KeyCode::KeyI)?;
                    self.capture = Some("gear.png");
                }
            }
            Phase::Scout => {
                if !self.blend_captured && state.moving {
                    if let Some(Mode::Play {
                        animation: Some(animation),
                        ..
                    }) = &app.mode
                    {
                        if let Some(fraction) = animation.transition_fraction() {
                            if fraction < 0.5 {
                                self.note(format!(
                                    "locomotion=live local-pose transition fraction {fraction:.3}"
                                ));
                                self.capture = Some("locomotion-blend.png");
                                self.blend_captured = true;
                            }
                        }
                    }
                }
                if Self::walk(app, Self::npc(app, SCOUT)?, 1.9)? {
                    Self::key(app, KeyCode::KeyE)?;
                    self.change(Phase::ScoutTalk);
                }
            }
            Phase::Gear => {
                if state.journey != Journey::Complete
                    || state.inventory.weapon != Some(Item::TrainingBlade)
                    || state.inventory.count(Item::TrailToken) != 0
                    || state.inventory.count(Item::TrainingSalve) != 5
                {
                    return Err("native task reward/exchange/equipment incorrect".into());
                }
                Self::key(app, KeyCode::KeyI)?;
                Self::key(app, KeyCode::KeyE)?;
                self.capture = Some("hunt-accepted.png");
                self.change(Phase::HuntAccepted);
            }
            Phase::HuntAccepted => {
                Self::require_dialogue_stance(app)?;
                if state.journey != Journey::HuntRival || !state.conversation.is_open() {
                    return Err("native follow-up hunt acceptance failed".into());
                }
                Self::key(app, KeyCode::Escape)?;
                Self::key(app, KeyCode::KeyR)?;
                self.change(Phase::ApproachRival);
            }
            Phase::ApproachRival => {
                if state.combat_target() == Some(rival::ID) {
                    app.keys.remove(&KeyCode::KeyW);
                    Self::key(app, KeyCode::Tab)?;
                    self.change(Phase::Fight);
                } else {
                    let home = state.rival.ok_or("native world has no hostile home")?.home;
                    Self::walk(app, home, 0.8)?;
                }
            }
            Phase::Fight | Phase::FinishFight => {
                let round = state.practice.ok_or("native hostile encounter missing")?;
                if round.opponent.npc_id() != rival::ID || state.health.hp == 0 {
                    return Err("native encounter failed or character downed".into());
                }
                if self.phase == Phase::Fight && state.health.hp < 100 && round.enemy_hp < 80 {
                    Self::key(app, KeyCode::KeyP)?;
                    self.capture = Some("combat.png");
                    self.change(Phase::Battle);
                } else if round.outcome == Outcome::Won {
                    if self.phase != Phase::FinishFight
                        || state.progression.wins
                            != self
                                .saved
                                .clone()
                                .ok_or("native save missing")?
                                .progression
                                .wins
                                + 1
                        || state.rival.unwrap().record.phase != rival::Phase::Defeated
                    {
                        return Err("native win reward or defeated actor state incorrect".into());
                    }
                    Self::key(app, KeyCode::KeyP)?;
                    Self::key(app, KeyCode::F5)?;
                    self.capture = Some("victory.png");
                    self.change(Phase::Victory);
                } else if round.cooldown == 0
                    && state.player.position.distance(Self::npc(app, rival::ID)?) <= 2.5
                {
                    Self::click_action(app, world_core::authority::Action::Strike)?;
                }
            }
            Phase::Battle => {
                if !state.paused {
                    return Err("native pause did not reach host".into());
                }
                let Some(Mode::Play {
                    state, nameplates, ..
                }) = &app.mode
                else {
                    unreachable!()
                };
                let ctx = app.ctx.as_ref().ok_or("native graphics missing")?;
                let screen = (ctx.config.width, ctx.config.height);
                let vp = state.camera(screen.0 as f32 / screen.1 as f32).0;
                let project = |point: Vec3| -> Result<Vec3, String> {
                    let clip = vp * point.extend(1.);
                    if clip.w <= 0. {
                        return Err("locked combat subject behind camera".into());
                    }
                    Ok(clip.truncate() / clip.w)
                };
                let player = project(state.player.position + Vec3::Y * 1.15)?;
                let opponent = project(Self::npc(app, rival::ID)? + Vec3::Y * 1.15)?;
                if (player.x - opponent.x).abs() < 0.08 || opponent.x.abs() > 0.95 {
                    return Err(
                        "locked combat framing hides opponent behind player or outside viewport"
                            .into(),
                    );
                }
                let point = nameplates
                    .input_point(
                        state,
                        crate::nameplates::View {
                            camera: state.camera(screen.0 as f32 / screen.1 as f32),
                            screen,
                            dpi: app.window.as_ref().unwrap().scale_factor() as f32,
                            playing: true,
                        },
                        rival::ID,
                    )
                    .ok_or("native Rival label has no clear clickable coordinate")?;
                let zone = save.zone;
                let before = state.snapshot(zone);
                for &action in state.bar_actions() {
                    Self::click_action(app, action)?;
                }
                Self::key(app, KeyCode::Backspace)?;
                app.pointer = Some((20., 20.));
                app.press_pointer();
                if Self::locked(app).is_some() {
                    return Err("HUD click selected underlying label".into());
                }
                Self::key(app, KeyCode::F1)?;
                app.pointer = Some(point);
                app.press_pointer();
                if Self::locked(app).is_some() {
                    return Err("help allowed pointer target selection".into());
                }
                Self::key(app, KeyCode::F1)?;
                Self::key(app, KeyCode::KeyT)?;
                app.press_pointer();
                if Self::locked(app).is_some() {
                    return Err("chat editor allowed pointer target selection".into());
                }
                Self::key(app, KeyCode::Escape)?;
                app.press_pointer();
                if Self::locked(app) != Some(rival::ID) {
                    return Err("native label click did not select Rival".into());
                }
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                let after = state.snapshot(zone);
                if before != after {
                    return Err(
                        "pointer camera selection changed paused saved gameplay/camera".into(),
                    );
                }
                self.note("pointer=Rival label selected through native dispatcher; HUD/help/chat consumed clicks; paused gameplay unchanged".into());
                Self::key(app, KeyCode::F5)?;
                let Some(Mode::Play { save, state, .. }) = &app.mode else {
                    unreachable!()
                };
                let saved = state.saved_record(save)?;
                if saved.health != state.health
                    || saved.practice != state.practice
                    || saved.rival != state.rival.map(|r| r.record)
                {
                    return Err("native F5 did not persist live battle".into());
                }
                self.saved = Some(saved);
                Self::key(app, KeyCode::KeyR)?;
                self.capture = Some("returned.png");
                self.change(Phase::Return);
            }
            Phase::Return => {
                if state.health.hp != 100
                    || state.player.position != state.spawn
                    || state.practice.is_some()
                {
                    return Err("native return did not clear battle/heal at spawn".into());
                }
                Self::key(app, KeyCode::F9)?;
                self.capture = Some("restored.png");
                self.change(Phase::Restore);
            }
            Phase::Restore => {
                let saved = self.saved.clone().ok_or("native saved battle missing")?;
                if !state.paused
                    || state.player.position.to_array() != saved.position
                    || state.player.heading != saved.heading
                    || state.player.distance_walked != saved.walked
                    || state.journey != saved.journey
                    || state.clock != saved.clock
                    || state.inventory != saved.inventory
                    || state.progression != saved.progression
                    || state.magic != saved.magic
                    || state.role != saved.role
                    || state.health != saved.health
                    || state.practice != saved.practice
                    || state.rival.map(|r| r.record) != saved.rival
                    || state.yaw != saved.yaw
                    || state.pitch != saved.pitch
                    || state.distance != saved.distance
                {
                    return Err("native F9 did not restore complete saved state".into());
                }
                self.note("save_load=complete paused gameplay and camera state matched".into());
                Self::key(app, KeyCode::KeyP)?;
                self.change(Phase::FinishFight);
            }
            Phase::Victory => {
                if state.journey != Journey::ReportRival {
                    return Err("native fresh Rival victory did not advance accepted hunt".into());
                }
                let saved = state.saved_record(save)?;
                if saved.progression != state.progression
                    || saved.health != state.health
                    || saved.practice != state.practice
                    || !self.blend_captured
                    || self.play_frames < 20
                    || state.clock.ticks() <= self.baseline_ticks.unwrap_or(u64::MAX) + 60
                {
                    return Err("native final save/presentation/time checks failed".into());
                }
                self.note(format!(
                    "result=task complete; equipped blade; Rival won; HP{}; XP{}; ticks{}; save{}B",
                    state.health.hp,
                    state.progression.xp(),
                    state.clock.ticks(),
                    std::fs::metadata(state.save_path().ok_or("Missing primary save path")?)
                        .map_err(|e| e.to_string())?
                        .len()
                ));
                self.victory_hp = state.health.hp;
                Self::key(app, KeyCode::KeyP)?;
                Self::click_action(app, world_core::authority::Action::Rest)?;
                self.note("action_bar=clicked strikes through live combat, all paused actions rejected, clicked rest started".into());
                self.change(Phase::Rest);
            }
            Phase::Rest => {
                if state.health.hp >= self.victory_hp + 5
                    && state.health.resting.is_some()
                    && matches!(&app.mode, Some(Mode::Play { animation: Some(a), .. }) if a.pose_state() == asset_cache::character::Locomotion::Rest && a.transition_fraction().is_none())
                {
                    Self::key(app, KeyCode::KeyP)?;
                    self.capture = Some("resting.png");
                    self.change(Phase::RestCapture);
                }
            }
            Phase::RestCapture => {
                if !state.paused || state.health.resting.is_none() {
                    return Err("native resting capture lost its host phase".into());
                }
                self.note(format!(
                    "recovery=rest restored at least 5HP; current{}",
                    state.health.hp
                ));
                self.paused_rest = Some((state.snapshot(save.zone), self.frames));
                Self::key(app, KeyCode::KeyW)?;
                self.change(Phase::PausedRestInput);
            }
            Phase::PausedRestInput => {
                let (before, frame) = self
                    .paused_rest
                    .clone()
                    .ok_or("missing paused-rest snapshot")?;
                if !state.paused || state.snapshot(save.zone) != before || state.moving {
                    return Err("paused held movement interrupted rest or changed gameplay".into());
                }
                if self.frames >= frame + 8 {
                    app.keys.remove(&KeyCode::KeyW);
                    self.note("pause_input=held W across eight production frames preserved complete resting gameplay; released before resume".into());
                    Self::key(app, KeyCode::KeyP)?;
                    Self::key(app, KeyCode::KeyH)?;
                    self.change(Phase::WaitRival);
                }
            }
            Phase::WaitRival => {
                if state.combat_target() == Some(rival::ID) {
                    self.change(Phase::Lose);
                }
            }
            Phase::Lose => {
                if state.health.hp == 0 {
                    if state.practice.is_none_or(|r| r.outcome != Outcome::Lost) {
                        return Err("native downed character has no lost encounter".into());
                    }
                    self.change(Phase::Downed);
                }
            }
            Phase::Downed => {
                Self::key(app, KeyCode::Numpad7)?;
                if app.autorun {
                    return Err("Downed character activated autorun".into());
                }
                if matches!(&app.mode, Some(Mode::Play { animation: Some(a), .. }) if a.downed_settled())
                {
                    Self::key(app, KeyCode::KeyP)?;
                    Self::key(app, KeyCode::F5)?;
                    let Some(Mode::Play { save, state, .. }) = &app.mode else {
                        unreachable!()
                    };
                    let dead = state.saved_record(save)?;
                    if dead.health.hp != 0
                        || dead.progression.wins
                            != self.saved.as_ref().unwrap().progression.wins + 1
                    {
                        return Err("native death save/reward check failed".into());
                    }
                    self.dead_save = Some(dead);
                    self.capture = Some("downed.png");
                    self.change(Phase::DownedCapture);
                }
            }
            Phase::DownedCapture => {
                Self::key(app, KeyCode::KeyR)?;
                self.capture = Some("recovered.png");
                self.change(Phase::Recovery);
            }
            Phase::Recovery => {
                let dead = self.dead_save.clone().ok_or("native dead save missing")?;
                if state.health.hp != 100
                    || state.player.position != state.spawn
                    || state.practice.is_some()
                    || state.inventory != dead.inventory
                    || state.progression != dead.progression
                    || state.magic.mana != dead.magic.mana
                {
                    return Err(
                        "native death recovery changed persistent resources or missed spawn".into(),
                    );
                }
                Self::key(app, KeyCode::F9)?;
                self.capture = Some("downed-restored.png");
                self.change(Phase::RestoreDowned);
            }
            Phase::RestoreDowned => {
                let dead = self.dead_save.clone().ok_or("native dead save missing")?;
                if !state.paused
                    || state.health != dead.health
                    || state.practice != dead.practice
                    || state.player.position.to_array() != dead.position
                    || state.clock != dead.clock
                    || state.inventory != dead.inventory
                    || state.progression != dead.progression
                    || state.rival.map(|r| r.record) != dead.rival
                    || !matches!(&app.mode, Some(Mode::Play { animation: Some(a), .. }) if a.downed_settled())
                {
                    return Err(
                        "native paused dead save did not restore terminal pose/state".into(),
                    );
                }
                self.note("death=real loss; clamped fall; dead save restored terminal pose; resources/progress preserved".into());
                Self::key(app, KeyCode::KeyR)?;
                Self::key(app, KeyCode::F5)?;
                self.capture = Some("recovered-final.png");
                self.change(Phase::RecoveredFinal);
            }
            Phase::ReportGuide => {
                if state.journey != Journey::ReportRival {
                    return Err("hunt report did not survive loss/recovery".into());
                }
                if Self::walk(app, Self::npc(app, GUIDE)?, 1.9)? {
                    Self::key(app, KeyCode::KeyE)?;
                    self.capture = Some("hunt-complete.png");
                    self.change(Phase::HuntClaimed);
                }
            }
            Phase::HuntClaimed => {
                Self::require_dialogue_stance(app)?;
                self.note("dialogue=Guide/Scout/hunt entry showed settled idle; movement stopped without advancing gameplay".into());
                if state.journey != Journey::ForestCleared
                    || state.inventory.count(Item::TrainingSalve) != 7
                {
                    return Err("native hunt reward/state incorrect".into());
                }
                Self::key(app, KeyCode::Escape)?;
                Self::key(app, KeyCode::KeyE)?;
                if !matches!(&app.mode, Some(Mode::Play { state, .. }) if state.inventory.count(Item::TrainingSalve) == 7 && state.journey == Journey::ForestCleared)
                {
                    return Err("native repeated Guide interaction duplicated hunt reward".into());
                }
                Self::key(app, KeyCode::Escape)?;
                self.change(Phase::HuntSettled);
            }
            Phase::HuntSettled => {
                if !state.moving
                    && matches!(&app.mode, Some(Mode::Play { animation: Some(a), .. }) if a.pose_state() == asset_cache::character::Locomotion::Idle && a.transition_fraction().is_none())
                {
                    let before = state.snapshot(save.zone);
                    Self::key(app, KeyCode::KeyK)?;
                    for _ in 0..13 {
                        Self::key(app, KeyCode::ArrowDown)?;
                    }
                    Self::key(app, KeyCode::Enter)?;
                    Self::key(app, KeyCode::Enter)?;
                    let Some(Mode::Play { state, .. }) = &app.mode else {
                        unreachable!()
                    };
                    if !state.loot.enabled()
                        || state.loot.pending() != 0
                        || state.inventory != before.inventory
                        || state.progression != before.progression
                    {
                        return Err(
                            "Native enemy-loot adoption granted old drops or lost progress".into(),
                        );
                    }
                    Self::key(app, KeyCode::Escape)?;
                    self.note("enemy_loot_adoption=ordinary Guide K choice14 enabled new-victory drops; repeated Enter retained items/wins and granted no past drop; subsequent save/Continue/travel retain it".into());
                    Self::key(app, KeyCode::KeyP)?;
                    Self::key(app, KeyCode::F5)?;
                    self.note("hunt=accepted from Guide; fresh Rival victory; report survived defeat/save/recovery; claimed two salves once; idle settled".into());
                    self.change(Phase::RecoveredFinal);
                }
            }
            Phase::RecoveredFinal => {
                let final_save = state.saved_record(save)?;
                if state.health.hp != 100
                    || state.practice.is_some()
                    || final_save.health != state.health
                    || final_save.progression != state.progression
                    || !matches!(&app.mode, Some(Mode::Play { animation: Some(a), .. }) if a.pose_state() == asset_cache::character::Locomotion::Idle)
                {
                    return Err("native final recovered pose/save incorrect".into());
                }
                self.note(format!(
                    "final=recovered HP100; XP{}; wins{}; final save alive",
                    state.progression.xp(),
                    state.progression.wins
                ));
                if state.journey == Journey::ReportRival {
                    Self::key(app, KeyCode::KeyP)?;
                    self.change(Phase::ReportGuide);
                    return Ok(());
                }
                if state.journey != Journey::ForestCleared {
                    return Err("native final hunt was not complete".into());
                }
                self.final_save = Some(final_save);
                let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(
                    app.current_bundle_path()
                        .ok_or("native restart requires a private bundle")?,
                ))?;
                let (restarted, menu) = crate::play::PlayState::connect_shared_presented(
                    crate::play::PlayState::build_authority(&bundle.terrain)?,
                    self.output.join("profile"),
                    save.clone(),
                    app.connections.clone(),
                    Some(app.avatars.capabilities(bundle.zone, &bundle.character)?),
                )?;
                let Some(Mode::Play { state, session, .. }) = &mut app.mode else {
                    unreachable!()
                };
                **state = restarted;
                **session = menu;
                app.keys.clear();
                app.sync_host();
                self.capture = Some("continue-menu.png");
                self.change(Phase::RestartMenu);
            }
            Phase::RestartMenu => {
                if session.playing || session.name() != Some("NativePilot") {
                    return Err("native fresh host did not return to saved-character menu".into());
                }
                app.press_key(Some(KeyCode::F9), true, None);
                if matches!(&app.mode, Some(Mode::Play {session, ..}) if session.playing) {
                    return Err("native repeated F9 entered from menu".into());
                }
                Self::key(app, KeyCode::F9)?;
                Self::key(app, KeyCode::KeyP)?;
                self.capture = Some("continued.png");
                self.change(Phase::Continued);
            }
            Phase::Continued => {
                let saved = self
                    .final_save
                    .clone()
                    .ok_or("native continuation save missing")?;
                if !session.playing
                    || !state.paused
                    || state.player.position.to_array() != saved.position
                    || state.player.heading != saved.heading
                    || state.player.distance_walked != saved.walked
                    || state.journey != saved.journey
                    || state.inventory != saved.inventory
                    || state.progression != saved.progression
                    || state.magic != saved.magic
                    || state.role != saved.role
                    || state.health != saved.health
                    || state.practice != saved.practice
                    || state.rival.map(|r| r.record) != saved.rival
                    || state.yaw != saved.yaw
                    || state.pitch != saved.pitch
                    || state.distance != saved.distance
                    || !(saved.clock.ticks()..=saved.clock.ticks() + 2)
                        .contains(&state.clock.ticks())
                    || state.saved_record(save)? != saved
                    || !app.keys.is_empty()
                {
                    return Err("native fresh-host menu continuation lost saved state/camera or rewrote record".into());
                }
                self.note("continue=fresh real host; ordinary menu F9; complete saved state/camera restored; held input cleared; record preserved".into());
                if let Some(audio) = &app.bgm {
                    if audio.available() && audio.cues_submitted == 0 {
                        return Err("native route emitted no authored audio cues".into());
                    }
                    self.note(format!("audio={} one-shot cues accepted by bounded worker queue; audible output unverified", audio.cues_submitted));
                }
                if app.worlds.is_some() {
                    self.switch_saved = Some((state.snapshot(save.zone), save.clone()));
                    Self::key(app, KeyCode::F6)?;
                    self.switch_audio = app.bgm.as_ref().map(crate::music::Bgm::preferences);
                    Self::key(app, KeyCode::F5)?;
                    let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                        unreachable!()
                    };
                    let path = state
                        .save_path()
                        .ok_or("Missing character journal path")?
                        .to_path_buf();
                    let backup = path.with_extension("native-backup");
                    if backup.exists() {
                        return Err("save-failure backup already exists".into());
                    }
                    self.save_bytes = Some(std::fs::read(&path).map_err(|e| e.to_string())?);
                    std::fs::rename(&path, &backup).map_err(|e| e.to_string())?;
                    if let Err(error) = std::fs::create_dir(&path) {
                        std::fs::rename(&backup, &path).map_err(|e| e.to_string())?;
                        return Err(error.to_string());
                    }
                    self.save_backup = Some(backup);
                    Self::key(app, KeyCode::F10)?;
                    Self::key(app, KeyCode::ArrowDown)?;
                    Self::key(app, KeyCode::Enter)?;
                    self.capture = Some("world-loading.png");
                    self.change(Phase::OtherWorldSaveError);
                } else {
                    self.change(Phase::RepeatAccept);
                }
            }
            Phase::OtherWorldSaveError => {
                if app.world_busy() {
                    if state.snapshot(save.zone) != self.switch_saved.as_ref().unwrap().0
                        || !app.world_menu_open()
                    {
                        return Err("background preparation advanced blocked outgoing world".into());
                    }
                    return Ok(());
                }
                let (before, _) = self.switch_saved.as_ref().unwrap();
                let backup = self.save_backup.take().unwrap();
                let path = state
                    .save_path()
                    .ok_or("Missing primary journal path")?
                    .to_path_buf();
                if state.snapshot(save.zone) != *before
                    || app.worlds.as_ref().unwrap().current != 0
                    || app.worlds.as_ref().unwrap().error.is_none()
                    || !app.world_menu_open()
                    || !path.is_dir()
                    || std::fs::read(&backup).map_err(|e| e.to_string())?
                        != *self.save_bytes.as_ref().unwrap()
                    || app.bgm.as_ref().map(crate::music::Bgm::preferences) != self.switch_audio
                {
                    return Err(
                        "failed journal travel changed source state or committed bytes".into(),
                    );
                }
                std::fs::remove_dir(&path).map_err(|e| e.to_string())?;
                std::fs::rename(&backup, &path).map_err(|e| e.to_string())?;
                self.note("async_save_failure=blocked outgoing file rejected publication; old scene/audio/menu and exact backed-up record retained; original file restored for retry".into());
                Self::key(app, KeyCode::Enter)?;
                self.load_frame = self.frames;
                self.change(Phase::OtherWorldLoading);
            }
            Phase::OtherWorldLoading => {
                if app.world_busy() {
                    if state.snapshot(save.zone) != self.switch_saved.as_ref().unwrap().0
                        || !app.world_menu_open()
                    {
                        return Err("background preparation advanced old world".into());
                    }
                    return Ok(());
                }
                if self.frames <= self.load_frame {
                    return Err("background world load presented no frames".into());
                }
                if app.worlds.as_ref().unwrap().current != 1 {
                    return Err("background world load failed to publish second world".into());
                }
                self.capture = Some("other-world-entry.png");
                self.change(Phase::OtherWorldEntry);
            }
            Phase::OtherWorldEntry => {
                let (first, _) = self.switch_saved.as_ref().unwrap();
                if save.zone == first.zone
                    || !session.playing
                    || !state.paused
                    || session.name() != Some("NativePilot")
                    || save.path.exists()
                    || state.inventory != first.inventory
                    || state.progression != first.progression
                    || state.journey != first.journey
                    || state.health != first.health
                    || state.role != first.role
                    || state.magic != first.magic
                    || state.brace != first.brace
                    || state.practice.is_some()
                {
                    return Err(
                        "travel did not carry the entered character to the second world".into(),
                    );
                }
                if let (Some(expected), Some(audio)) = (self.switch_audio, &app.bgm) {
                    if audio.preferences() != expected {
                        return Err("world switch reset audio preferences".into());
                    }
                }
                Self::key(app, KeyCode::KeyP)?;
                self.capture = Some("other-world-map.png");
                self.change(Phase::OtherWorldMap);
            }
            Phase::OtherWorldMap => {
                let Some(Mode::Play {
                    local_map, session, ..
                }) = &app.mode
                else {
                    unreachable!()
                };
                if !session.playing
                    || local_map.center().is_none()
                    || local_map.samples == 0
                    || local_map.uploads == 0
                {
                    return Err("second world did not create its own local terrain map".into());
                }
                self.change(Phase::OtherWorldScout);
            }
            Phase::OtherWorldScout => {
                if Self::walk(app, Self::npc(app, SCOUT)?, 1.9)? {
                    Self::key(app, KeyCode::KeyF)?;
                    Self::key(app, KeyCode::Space)?;
                    self.change(Phase::OtherWorldFight);
                }
            }
            Phase::OtherWorldFight => {
                let first = self.switch_saved.as_ref().unwrap().0.clone();
                let round = state
                    .practice
                    .ok_or("Second world training encounter missing")?;
                if round.active() {
                    if !app.keys.contains(&KeyCode::Space) {
                        return Err("held strike input disappeared during live encounter".into());
                    }
                    return Ok(());
                }
                if round.outcome != Outcome::Won
                    || state.progression.wins != first.progression.wins + 1
                    || state.health.hp >= 100
                {
                    return Err("second world did not earn a real new training win/injury".into());
                }
                app.keys.remove(&KeyCode::Space);
                self.note("held_strike=one Space down earned fresh second-world Scout win through host cooldowns; injury and XP validated; released before salve/save".into());
                Self::key(app, KeyCode::Digit1)?;
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.inventory.count(Item::TrainingSalve) + 1
                    != first.inventory.count(Item::TrainingSalve)
                {
                    return Err("second world did not spend an actual salve".into());
                }
                self.second_saved = Some((state.snapshot(save.zone), save.clone()));
                self.save_bytes =
                    Some(std::fs::read(state.save_path().unwrap()).map_err(|e| e.to_string())?);
                self.restart_current_entry(app)?;
            }
            Phase::OtherWorldPreview => {
                if app.world_busy() {
                    return Ok(());
                }
                let first = self.switch_saved.as_ref().unwrap().0.clone();
                if save.zone != first.zone || session.playing || app.world_menu_open() {
                    return Err("unentered first-world preview failed before cross-world F9".into());
                }
                if self.cross_restore {
                    Self::key(app, KeyCode::Enter)?;
                    if !matches!(&app.mode, Some(Mode::Play {state, session, ..}) if session.playing && state.progression.wins == 0 && state.inventory.count(Item::TrainingSalve) == 3)
                    {
                        return Err(
                            "explicit fresh preview did not enter a starter character".into()
                        );
                    }
                }
                Self::key(app, KeyCode::F9)?;
                if !app.world_busy() {
                    return Err("F9 did not prepare the saved active world".into());
                }
                self.change(Phase::OtherWorldSavedLoading);
            }
            Phase::OtherWorldSavedLoading => {
                if app.world_busy() {
                    return Ok(());
                }
                if app.worlds.as_ref().unwrap().current != 1 || !session.playing {
                    return Err("cross-world F9 failed to publish the saved active world".into());
                }
                Self::key(app, KeyCode::KeyP)?;
                self.capture = Some(if self.cross_restore {
                    "cross-world-restored.png"
                } else {
                    "cross-world-continued.png"
                });
                self.change(Phase::OtherWorldSavedCheck);
            }
            Phase::OtherWorldSavedCheck => {
                let (saved, _) = self.second_saved.as_ref().unwrap();
                if !state.paused
                    || state.inventory != saved.inventory
                    || state.progression != saved.progression
                    || state.health != saved.health
                    || state.journey != saved.journey
                    || state.practice != saved.practice
                    || state.player.position.to_array() != saved.position
                    || state.yaw != saved.yaw
                    || state.pitch != saved.pitch
                    || state.distance != saved.distance
                    || state.saved_record(save)? != *saved
                    || std::fs::read(state.save_path().unwrap()).map_err(|e| e.to_string())?
                        != *self.save_bytes.as_ref().unwrap()
                {
                    return Err(
                        "cross-world F9 changed journal bytes or lost saved character/camera"
                            .into(),
                    );
                }
                if !self.cross_restore {
                    self.note("cross_world_continue=unentered preview selected another world; ordinary F9 prepared saved active world and restored earned/spent character without writing".into());
                    self.cross_restore = true;
                    self.restart_current_entry(app)?;
                    return Ok(());
                }
                self.note("cross_world_restore=explicit fresh entry in another world retained old journal; live F9 restored prior saved world/character/camera without autosave or rewriting bytes".into());
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F10)?;
                let Mode::Play { state, save, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                self.second_saved = Some((state.snapshot(save.zone), save.clone()));
                self.second_picker_frame = self.frames;
                self.capture = Some("second-world-picker.png");
                self.change(Phase::SecondPickerFrozen);
            }
            Phase::SecondPickerFrozen => {
                let (second, _) = self.second_saved.as_ref().unwrap();
                if !app.world_menu_open()
                    || state.snapshot(save.zone) != *second
                    || state.paused
                    || state.moving
                {
                    return Err("open world picker did not suspend unpaused gameplay".into());
                }
                if self.frames < self.second_picker_frame + 8 {
                    return Ok(());
                }
                Self::key(app, KeyCode::ArrowUp)?;
                Self::key(app, KeyCode::Enter)?;
                self.change(Phase::BackWorldLoading);
            }
            Phase::BackWorldLoading => {
                if app.world_busy() {
                    if state.snapshot(save.zone) != self.second_saved.as_ref().unwrap().0 {
                        return Err("background return load advanced second world".into());
                    }
                    return Ok(());
                }
                if app.worlds.as_ref().unwrap().current != 0 {
                    return Err("background world return failed to publish first world".into());
                }
                self.capture = Some("back-world-entry.png");
                self.change(Phase::BackWorldEntry);
            }
            Phase::BackWorldEntry => {
                let (first, _) = self.switch_saved.as_ref().unwrap();
                let (second, _) = self.second_saved.as_ref().unwrap();
                if save.zone != first.zone
                    || !session.playing
                    || state.inventory != second.inventory
                    || state.career != second.career
                    || state.real_magic != second.real_magic
                    || state.tactical != second.tactical
                    || state.sword_study != second.sword_study
                    || state.staff_study != second.staff_study
                    || state.dagger_study != second.dagger_study
                    || state.poison != second.poison
                    || state.progression != second.progression
                    || state.career != second.career
                    || state.journey != second.journey
                    || state.practice.is_some()
                {
                    return Err(
                        "return travel rolled back spent items/new wins or lost entry".into(),
                    );
                }
                Self::key(app, KeyCode::KeyP)?;
                self.capture = Some("world-returned.png");
                self.change(Phase::BackWorldCapture);
            }
            Phase::BackWorldCapture => {
                let (first, _) = self.switch_saved.as_ref().unwrap();
                let (second, _) = self.second_saved.as_ref().unwrap();
                let committed = state.saved_record(save)?;
                if !session.playing
                    || !state.paused
                    || save.zone != first.zone
                    || committed.inventory != second.inventory
                    || committed.progression != second.progression
                    || state.journey != second.journey
                    || state.inventory != second.inventory
                    || state.career != second.career
                    || state.real_magic != second.real_magic
                    || state.progression != second.progression
                    || state.health != second.health
                    || state.role != second.role
                    || state.player.position.to_array() != first.position
                    || state.yaw != first.yaw
                    || state.pitch != first.pitch
                    || state.distance != first.distance
                    || !app.keys.is_empty()
                {
                    return Err(
                        "world return lost character progress, local camera or input isolation"
                            .into(),
                    );
                }
                self.note("world_switch=one entered host/window; failed atomic journal travel retained source; real second-world win and salve spending carried home; local position/camera restored; audio preferences retained".into());
                self.change(Phase::RepeatAccept);
            }
            Phase::RepeatAccept => {
                let before = state.snapshot(save.zone);
                if !state.paused || state.journey != Journey::ForestCleared {
                    return Err("repeat hunt did not begin at completed paused journey".into());
                }
                Self::key(app, KeyCode::KeyL)?;
                if !matches!(&app.mode, Some(Mode::Play { state, .. }) if state.snapshot(before.zone) == before)
                {
                    return Err("paused hunt request changed gameplay".into());
                }
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::KeyJ)?;
                Self::key(app, KeyCode::KeyL)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.role != world_core::roles::Role::Guard
                    || state.journey != Journey::HuntRival
                    || state.inventory != before.inventory
                    || state.progression != before.progression
                {
                    return Err("explicit repeat hunt failed or rewarded old victory".into());
                }
                Self::key(app, KeyCode::KeyE)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.journey != Journey::HuntRival || state.inventory != before.inventory {
                    return Err("old win or Guide talk satisfied the new hunt".into());
                }
                Self::key(app, KeyCode::Escape)?;
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                let Some(Mode::Play { save, state, .. }) = &app.mode else {
                    unreachable!()
                };
                let accepted = state.saved_record(save)?;
                Self::key(app, KeyCode::KeyR)?;
                Self::key(app, KeyCode::F9)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.snapshot(accepted.zone) != accepted {
                    return Err("repeat hunt acceptance did not survive save/load".into());
                }
                self.repeat_baseline = Some(before);
                self.capture = Some("repeat-hunt-accepted.png");
                Self::key(app, KeyCode::KeyP)?;
                self.change(Phase::RepeatFight);
            }
            Phase::RepeatFight => {
                let baseline = self.repeat_baseline.clone().unwrap();
                if state.journey == Journey::ReportRival {
                    if state.progression.wins != baseline.progression.wins + 1
                        || state.practice.is_none_or(|r| {
                            r.outcome != Outcome::Won
                                || r.opponent != world_core::practice::Opponent::Rival
                        })
                    {
                        return Err("repeat hunt report lacks fresh Rival victory".into());
                    }
                    if !state.loot.enabled()
                        || state.loot.pending() != 0
                        || state
                            .battle
                            .entries()
                            .iter()
                            .filter(|e| {
                                matches!(
                                    e.kind,
                                    world_core::battle::Kind::EnemyDrop {
                                        item: Item::TrainingSalve,
                                        count: 1,
                                        delivery: world_core::loot::Delivery::Inventory
                                    }
                                )
                            })
                            .count()
                            != 1
                    {
                        return Err(
                            "Native new Rival victory did not deliver exactly one enemy drop"
                                .into(),
                        );
                    }
                    self.note("enemy_loot=real repeated-hunt Rival victory delivered one authored Training Salve directly to inventory; one host battle event; Scout sparring grants no enemy drop".into());
                    self.capture = Some("repeat-hunt-victory.png");
                    self.change(Phase::RepeatReport);
                } else if state.health.hp == 0 {
                    return Err("repeat hunt pilot died".into());
                } else if state.combat_target() == Some(rival::ID) {
                    if !Self::walk(app, Self::npc(app, rival::ID)?, 2.0)? {
                        return Ok(());
                    }
                    if !self.brace_proven {
                        let Some(Mode::Play { state, .. }) = &app.mode else {
                            unreachable!()
                        };
                        if state
                            .practice
                            .is_some_and(|r| r.enemy_swing.is_some_and(|n| (5..=10).contains(&n)))
                        {
                            Self::click_action(app, world_core::authority::Action::Brace)?;
                            Self::key(app, KeyCode::KeyP)?;
                            let Some(Mode::Play { state, save, .. }) = &app.mode else {
                                unreachable!()
                            };
                            if state.brace.active == 0
                                || state.role != world_core::roles::Role::Guard
                            {
                                return Err(
                                    "native Guard brace did not begin through action bar".into()
                                );
                            }
                            self.brace_saved = Some(state.snapshot(save.zone));
                            Self::key(app, KeyCode::F5)?;
                            Self::key(app, KeyCode::KeyR)?;
                            Self::key(app, KeyCode::F9)?;
                            Self::key(app, KeyCode::KeyW)?;
                            self.brace_frame = self.frames;
                            self.capture = Some("brace-restored.png");
                            self.change(Phase::BraceFrozen);
                        }
                        return Ok(());
                    }
                    let Some(Mode::Play { state, .. }) = &app.mode else {
                        unreachable!()
                    };
                    if state.health.hp < 45 && state.inventory.count(Item::TrainingSalve) > 0 {
                        Self::key(app, KeyCode::Digit1)?;
                    }
                    if matches!(&app.mode, Some(Mode::Play { state, .. }) if state.brace.active==0 && state.practice.is_some_and(|r| r.active() && r.cooldown == 0))
                    {
                        Self::key(app, KeyCode::Space)?;
                    }
                } else {
                    Self::walk(app, Self::npc(app, rival::ID)?, 2.0)?;
                }
            }
            Phase::BraceFrozen => {
                let saved = self.brace_saved.clone().unwrap();
                if !state.paused || state.snapshot(save.zone) != saved {
                    return Err("brace pause/save/load or held-input changed timed combat".into());
                }
                let Some(Mode::Play { encounter, .. }) = &app.mode else {
                    unreachable!()
                };
                if !encounter.matches(state) || encounter.overlays().len() != 2 {
                    return Err("encounter panel does not match paused host timing/health".into());
                }
                if let Some(uploads) = self.encounter_uploads {
                    if uploads != encounter.uploads {
                        return Err("paused encounter panel uploaded unchanged pixels".into());
                    }
                } else {
                    self.encounter_uploads = Some(encounter.uploads);
                    let point = encounter
                        .input_point()
                        .ok_or("encounter panel missing pointer bounds")?;
                    let ctx = app.ctx.as_ref().unwrap();
                    let size = (ctx.config.width, ctx.config.height);
                    let dpi = app.window.as_ref().unwrap().scale_factor() as f32;
                    if !encounter.covers(point, size, dpi)
                        || encounter.covers(point, (size.0 + 1, size.1), dpi)
                        || encounter.covers(point, size, dpi * 1.1)
                        || encounter.covers((f32::NAN, point.1), size, dpi)
                    {
                        return Err(
                            "encounter pointer accepted stale bounds or invalid coordinates".into(),
                        );
                    }
                    let locked = Self::locked(app);
                    app.pointer = Some(point);
                    app.press_pointer();
                    if Self::locked(app) != locked {
                        return Err("encounter click changed camera target".into());
                    }
                }
                if self.frames < self.brace_frame + 8 {
                    return Ok(());
                }
                app.keys.remove(&KeyCode::KeyW);
                Self::key(app, KeyCode::F1)?;
                self.capture = Some("encounter-help.png");
                self.change(Phase::EncounterHelp);
            }
            Phase::EncounterHelp => {
                let Some(Mode::Play { encounter, .. }) = &app.mode else {
                    unreachable!()
                };
                if !encounter.overlays().is_empty()
                    || encounter.shown.is_some()
                    || state.snapshot(save.zone) != self.brace_saved.clone().unwrap()
                {
                    return Err(
                        "controls failed to hide encounter or changed paused gameplay".into(),
                    );
                }
                Self::key(app, KeyCode::F1)?;
                self.capture = Some("encounter-returned.png");
                self.change(Phase::EncounterReturned);
            }
            Phase::EncounterReturned => {
                let Some(Mode::Play { encounter, .. }) = &app.mode else {
                    unreachable!()
                };
                if !encounter.matches(state)
                    || encounter.uploads != self.encounter_uploads.unwrap()
                    || state.snapshot(save.zone) != self.brace_saved.clone().unwrap()
                {
                    return Err(
                        "encounter did not restore cached paused display after controls".into(),
                    );
                }
                self.note("encounter_panel=host HP/wind-up/recovery/brace; eight paused frames reused pixels; pointer consumed with stale bounds rejected; controls hide/restore preserved complete paused state".into());
                Self::key(app, KeyCode::KeyP)?;
                self.change(Phase::BraceImpact);
            }
            Phase::BraceImpact => {
                let before = self.brace_saved.clone().unwrap();
                let observation = guard_impact(
                    GuardFrame {
                        tick: before.clock.ticks(),
                        hp: before.health.hp,
                        brace: before.brace,
                        round: before.practice,
                    },
                    GuardFrame {
                        tick: state.clock.ticks(),
                        hp: state.health.hp,
                        brace: state.brace,
                        round: state.practice,
                    },
                    state.battle.entries(),
                )?;
                if let Some((impact, hits)) = observation {
                    let observed = state.clock.ticks();
                    let active = state.brace.active;
                    let cooldown = state.brace.cooldown;
                    self.brace_proven = true;
                    self.capture = Some("brace-impact.png");
                    self.note(format!("guard_brace=role changed near Guide; clicked live brace; active save/load exact; eight paused held-W frames preserved timers; resumed Rival strike did seven damage at tick{impact}; observed at tick{observed} with{hits} reconciled incoming hits, active{active}, cooldown{cooldown}; exact timer decay retained"));
                    self.change(Phase::RepeatFight);
                }
            }
            Phase::RepeatReport => {
                if Self::walk(app, Self::npc(app, GUIDE)?, 1.9)? {
                    let Some(Mode::Play { state, .. }) = &app.mode else {
                        unreachable!()
                    };
                    self.repeat_salves = state.inventory.count(Item::TrainingSalve);
                    Self::key(app, KeyCode::KeyE)?;
                    self.capture = Some("repeat-hunt-complete.png");
                    self.change(Phase::RepeatClaim);
                }
            }
            Phase::RepeatClaim => {
                Self::require_dialogue_stance(app)?;
                if state.journey != Journey::ForestCleared
                    || state.inventory.count(Item::TrainingSalve) != self.repeat_salves + 2
                {
                    return Err("repeat hunt reward missing or incorrect".into());
                }
                Self::key(app, KeyCode::Escape)?;
                Self::key(app, KeyCode::KeyE)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.journey != Journey::ForestCleared
                    || state.inventory.count(Item::TrainingSalve) != self.repeat_salves + 2
                {
                    return Err("repeat hunt claim duplicated reward".into());
                }
                Self::key(app, KeyCode::Escape)?;
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.saved_record(save)? != state.snapshot(save.zone) {
                    return Err("completed repeat hunt save mismatch".into());
                }
                self.note("repeat_hunt=explicit L near Guide; paused request rejected; old wins and ordinary talk cannot claim; accepted hunt save/load exact; new live Rival win; two salves claimed once; completed save exact".into());
                self.capture = Some("repeat-objective.png");
                self.change(Phase::RepeatObjective);
            }
            Phase::RepeatObjective => {
                if self.capture.is_none() {
                    let before = state.snapshot(save.zone);
                    Self::key(app, KeyCode::KeyI)?;
                    Self::key(app, KeyCode::KeyU)?;
                    app.press_key(Some(KeyCode::KeyU), true, None);
                    let Some(Mode::Play { state, .. }) = &app.mode else {
                        unreachable!()
                    };
                    if state.snapshot(before.zone) != before
                        || !state.loot.enabled()
                        || !state
                            .interaction_lines()
                            .iter()
                            .any(|s| s.contains("0 pending | U Collect"))
                    {
                        return Err(
                            "Native Inventory loot hints or paused/repeat collection gates failed"
                                .into(),
                        );
                    }
                    self.capture = Some("enemy-loot-inventory.png");
                    self.change(Phase::LootInventory);
                }
            }
            Phase::LootInventory => {
                if self.capture.is_none() {
                    Self::key(app, KeyCode::KeyI)?;
                    let Some(Mode::Play { state, save, .. }) = &app.mode else {
                        unreachable!()
                    };
                    self.note("enemy_loot_inventory=real I panel shows pending count and U collection; empty/paused/repeat request retained exact snapshot; closed before roster restart".into());
                    let original = state.snapshot(save.zone);
                    let path = state
                        .save_path()
                        .ok_or("Original character journal missing")?
                        .to_path_buf();
                    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
                    let profile = std::fs::read(self.output.join("profile/character.profile"))
                        .map_err(|e| e.to_string())?;
                    self.roster_original = Some((original, path, bytes, profile));
                    self.reconnect_entry(app)?;
                    self.capture = Some("roster-original-menu.png");
                    self.change(Phase::RosterEntry);
                }
            }
            Phase::RosterEntry => {
                if session.playing || session.name() != Some("NativePilot") {
                    return Err("Roster entry lost original identity".into());
                }
                let before = state.snapshot(save.zone);
                Self::key(app, KeyCode::KeyN)?;
                let Some(Mode::Play { animation, .. }) = &app.mode else {
                    unreachable!()
                };
                self.roster_alternate = animation
                    .as_ref()
                    .is_some_and(|a| a.supports_head(asset_cache::character::HumeHead::Alternate));
                if self.roster_alternate {
                    app.press_key(Some(KeyCode::ArrowRight), true, None);
                    let Some(Mode::Play { session, .. }) = &app.mode else {
                        unreachable!()
                    };
                    if session.appearance() != world_host::identity::Appearance::Default {
                        return Err("Repeated appearance key changed draft".into());
                    }
                    Self::key(app, KeyCode::ArrowRight)?;
                    app.press_key(Some(KeyCode::ArrowRight), true, None);
                    let Some(Mode::Play { session, state, .. }) = &app.mode else {
                        unreachable!()
                    };
                    if session.appearance() != world_host::identity::Appearance::Alternate
                        || state.snapshot(before.zone) != before
                    {
                        return Err(
                            "Appearance draft changed gameplay or lost selected head".into()
                        );
                    }
                }
                Self::key(app, KeyCode::ArrowUp)?; // Warrior wraps to Thief.
                app.press_key(Some(KeyCode::ArrowDown), true, None);
                if !matches!(&app.mode, Some(Mode::Play { session, .. }) if session.lines().iter().any(|line| line.contains("Starting job: Thief")))
                {
                    return Err("Starting-job draft lost wrap/repeat gating".into());
                }
                Self::key(app, KeyCode::ArrowDown)?; // Back to Warrior.
                app.press_key(None, false, Some("NativeSecond"));
                Self::key(app, KeyCode::F9)?;
                let Some(Mode::Play { session, .. }) = &app.mode else {
                    unreachable!()
                };
                if !session.creating() || session.playing {
                    return Err("New-name editor allowed Continue".into());
                }
                self.capture = Some("roster-create.png");
                self.change(Phase::RosterCreate);
            }
            Phase::RosterCreate => {
                if let Some(Mode::Play {
                    animation, npcs, ..
                }) = &app.mode
                {
                    let expected = if self.roster_alternate {
                        asset_cache::character::HumeHead::Alternate
                    } else {
                        asset_cache::character::HumeHead::Default
                    };
                    if animation.as_ref().is_some_and(|a| a.head() != expected)
                        || npcs.iter().any(|n| n.animation.uses_alternate_hume_head())
                    {
                        return Err("Creation preview did not select player-only appearance".into());
                    }
                }
                Self::key(app, KeyCode::Enter)?;
                let Some(Mode::Play { state, session, .. }) = &app.mode else {
                    unreachable!()
                };
                if !session.playing
                    || session.name() != Some("NativeSecond")
                    || session.profiles.len() != 2
                    || state.progression.wins != 0
                    || state.journey != Journey::Available
                    || state.inventory.count(Item::TrainingSalve) != 3
                    || state.career.main() != Some(world_core::jobs::Job::Warrior)
                    || !state.career.equipment_enabled()
                    || state.inventory.count(Item::OnionSword) != 1
                    || state.inventory.weapon.is_some()
                    || !state.career.real_casts_enabled()
                    || state.inventory.count(Item::HealingPrimer) != 0
                    || state.inventory.count(Item::ElementalPrimer) != 0
                    || state
                        .career
                        .progress(
                            world_core::jobs::Job::Warrior,
                            world_core::job_content::real_spell_rules()?,
                        )?
                        .total_xp
                        != 0
                    || state.inventory.count(Item::CureScroll) != 1
                    || state.inventory.count(Item::StoneScroll) != 1
                    || state.health.hp != 100
                    || (session.appearance() == world_host::identity::Appearance::Alternate)
                        != self.roster_alternate
                {
                    return Err("New character inherited original progress/resources".into());
                }
                if self.roster_alternate {
                    if let Some(menu) = &app.worlds {
                        let index = (menu.current + 1) % menu.choices.len();
                        let path = menu.choices[index].path.clone();
                        Self::key(app, KeyCode::KeyP)?;
                        let Some(Mode::Play { state, save, .. }) = &app.mode else {
                            unreachable!()
                        };
                        let before = state.snapshot(save.zone);
                        let roster_path = app.save_root().join("characters.roster");
                        let roster_bytes =
                            std::fs::read(&roster_path).map_err(|e| e.to_string())?;
                        let mut prepared = App::prepare_play(
                            &path,
                            true,
                            app.save_root(),
                            None,
                            app.connections.clone(),
                            app.avatars.clone(),
                        )?;
                        // Model a prepared destination with no owned appearance capability.
                        // The production publisher must reject before GPU/storage publication.
                        prepared.animation = None;
                        let error = app
                            .publish_world(index, crate::WorldIntent::Travel, prepared)
                            .err()
                            .ok_or("Unsupported appearance world published")?;
                        let Some(Mode::Play {
                            state,
                            session,
                            save,
                            ..
                        }) = &app.mode
                        else {
                            unreachable!()
                        };
                        if !error.contains("appearance")
                            || save.zone != before.zone
                            || state.snapshot(save.zone) != before
                            || session.appearance() != world_host::identity::Appearance::Alternate
                            || std::fs::read(&roster_path).map_err(|e| e.to_string())?
                                != roster_bytes
                        {
                            return Err(
                                "Unsupported appearance travel changed source state or identity"
                                    .into(),
                            );
                        }
                        self.note("appearance_destination=prepared capability-missing fixture rejected by production publisher before GPU/journal commit; exact paused source state and roster retained".into());
                        Self::key(app, KeyCode::KeyP)?;
                    }
                }
                self.menu_frame = self.frames;
                self.change(Phase::RosterHints);
            }
            Phase::RosterHints => {
                if !state.loot.enabled()
                    || state.loot.pending() != 0
                    || !state.career.weapon_timing_enabled()
                    || !state.tactical.enabled()
                    || state.tactical.amount() != 0
                    || !state.sword_study.enabled()
                    || state.sword_study.proficiency() != 0
                {
                    return Err(
                        "Fresh job did not start zero TP and sword study automatically".into(),
                    );
                }
                if self.frames < self.menu_frame + 2 {
                    return Ok(());
                }
                let Some(Mode::Play { action_bar, .. }) = &app.mode else {
                    unreachable!()
                };
                if action_bar
                    .input_point(world_core::authority::Action::Cure)
                    .is_none()
                {
                    return Ok(());
                }
                for action in [
                    world_core::authority::Action::Cure,
                    world_core::authority::Action::Stone,
                ] {
                    if !action_bar.hint_is_visible(action, "Learn the scroll first") {
                        return Err("Fresh job action bar hid the unlearned scroll reason".into());
                    }
                }
                self.note("action_hints=stationary fresh schema12 character; rasterized Cure/Stone buttons show complete unlearned scroll reasons on one page before walking".into());
                Self::key(app, KeyCode::KeyX)?;
                self.menu_frame = self.frames;
                self.change(Phase::RosterWeapon);
            }
            Phase::RosterWeapon => {
                if self.frames < self.menu_frame + 2 {
                    return Ok(());
                }
                let Some(Mode::Play {
                    state, weapon_item, ..
                }) = &app.mode
                else {
                    unreachable!()
                };
                if state.inventory.weapon != Some(Item::OnionSword)
                    || *weapon_item != (Item::OnionSword, None)
                    || state.strike_damage() != 29
                {
                    return Err(
                        "Fresh starter weapon did not equip/present with host damage".into(),
                    );
                }
                self.capture = Some("starter-onion-sword.png");
                self.note("starter_equipment=X equipped owned Onion Sword; schema12 host damage29; renderer selected authored sword placeholder; equipped inventory follows combat/save/travel/Continue".into());
                self.change(Phase::RosterScout);
            }
            Phase::RosterScout => {
                if Self::walk(app, Self::npc(app, SCOUT)?, 3.5)? {
                    if let Some(Mode::Play { state, .. }) = &mut app.mode {
                        state.orbit_horizontal(-0.55);
                    }
                    self.menu_frame = self.frames;
                    self.change(Phase::RosterTarget);
                }
            }
            Phase::RosterTarget => {
                if self.frames < self.menu_frame + 2 {
                    return Ok(());
                }
                let Some(Mode::Play {
                    state,
                    nameplates,
                    hud,
                    encounter,
                    local_map,
                    ..
                }) = &app.mode
                else {
                    unreachable!()
                };
                let ctx = app.ctx.as_ref().unwrap();
                let screen = (ctx.config.width, ctx.config.height);
                let point = nameplates.input_point(
                    state,
                    crate::nameplates::View {
                        camera: state.camera(screen.0 as f32 / screen.1 as f32),
                        screen,
                        dpi: app.window.as_ref().unwrap().scale_factor() as f32,
                        playing: true,
                    },
                    SCOUT,
                );
                let exposed = point.filter(|point| {
                    !hud.covers_point(*point)
                        && !encounter.covers(
                            *point,
                            screen,
                            app.window.as_ref().unwrap().scale_factor() as f32,
                        )
                        && !local_map.covers(
                            *point,
                            screen,
                            app.window.as_ref().unwrap().scale_factor() as f32,
                        )
                });
                let Some(point) = exposed else {
                    // Turn through normal presentation until the visible label clears HUD panels.
                    if let Some(Mode::Play { state, .. }) = &mut app.mode {
                        state.orbit_horizontal(0.12);
                    }
                    self.menu_frame = self.frames;
                    return Ok(());
                };
                self.capture = Some("target-selected.png");
                app.pointer = Some(point);
                app.press_pointer();
                self.menu_frame = self.frames;
                self.change(Phase::RosterAttackReady);
            }
            Phase::RosterAttackReady => {
                if state.selected_target != Some(SCOUT)
                    || state.practice.is_some_and(|r| r.active())
                {
                    return Err("Selecting Scout did not reach host or started combat".into());
                }
                if self.frames < self.menu_frame + 2 {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                let before = state.snapshot(save.zone);
                let count = state
                    .npcs
                    .iter()
                    .filter(|npc| state.target_selection_blocker(Some(npc.id)).is_none())
                    .count();
                if count < 2 {
                    return Err("Target cycle needs multiple clear NPCs".into());
                }
                let mut visited = std::collections::HashSet::new();
                let mut order = Vec::new();
                for _ in 0..count {
                    Self::key(app, KeyCode::Tab)?;
                    let Some(Mode::Play { state, .. }) = &app.mode else {
                        unreachable!()
                    };
                    let target = state.selected_target.ok_or("Cycle lost host target")?;
                    order.push(target);
                    if !visited.insert(target) {
                        return Err("Target cycle repeated before visiting clear NPCs".into());
                    }
                }
                if !matches!(&app.mode, Some(Mode::Play { state, .. }) if state.selected_target == Some(SCOUT))
                {
                    return Err("Forward target cycle did not wrap to Scout".into());
                }
                app.target_modifiers = winit::keyboard::ModifiersState::SHIFT;
                Self::key(app, KeyCode::Tab)?;
                if !matches!(&app.mode, Some(Mode::Play { state, .. }) if state.selected_target == Some(order[count-2]))
                {
                    return Err("Shift+Tab did not select previous target".into());
                }
                Self::key(app, KeyCode::Tab)?;
                if !matches!(&app.mode, Some(Mode::Play { state, .. }) if state.selected_target == Some(order[(count+count-3)%count]))
                {
                    return Err("Held Shift+Tab lost modifier or reverse wrap".into());
                }
                app.target_modifiers = winit::keyboard::ModifiersState::empty();
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                let reverse_target = state.selected_target;
                app.press_key(Some(KeyCode::Tab), true, None);
                if !matches!(&app.mode, Some(Mode::Play { state, .. }) if state.selected_target == reverse_target)
                {
                    return Err("OS repeat cycled target".into());
                }
                Self::key(app, KeyCode::Backspace)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                let mut after = state.snapshot(save.zone);
                after.yaw = before.yaw;
                if after != before
                    || state.selected_target.is_some()
                    || state.locked_npc().is_some()
                {
                    return Err(
                        "Target cycle/clear changed paused gameplay or retained selection".into(),
                    );
                }
                Self::key(app, KeyCode::Tab)?;
                for _ in 0..count {
                    if matches!(&app.mode, Some(Mode::Play { state, .. }) if state.selected_target == Some(SCOUT))
                    {
                        break;
                    }
                    Self::key(app, KeyCode::Tab)?;
                }
                Self::key(app, KeyCode::KeyP)?;
                self.menu_frame = self.frames;
                self.note(format!("target_cycle=Tab visited{count} clear NPCs and wrapped; held Shift dispatched two reverse cycles; repeat ignored; Backspace cleared host target/camera; complete paused gameplay retained; ordinary Tab reacquired Scout"));
                self.capture = Some("target-cycled.png");
                self.change(Phase::RosterTargetCycle);
            }
            Phase::RosterTargetCycle => {
                if self.frames < self.menu_frame + 2 {
                    return Ok(());
                }
                let Some(Mode::Play { action_bar, .. }) = &app.mode else {
                    unreachable!()
                };
                if !action_bar
                    .hint_is_visible(world_core::authority::Action::Engage, "Scout: Ready")
                {
                    return Err("Attack button did not show named target readiness".into());
                }
                Self::click_action(app, world_core::authority::Action::Engage)?;
                app.keys.remove(&KeyCode::KeyC);
                self.change(Phase::RosterEngagedApproach);
            }
            Phase::RosterEngagedApproach => {
                if state.auto_attack != Some(world_core::practice::Opponent::Scout) {
                    return Err("Clicked Attack did not bind host-selected Scout".into());
                }
                if Self::walk(app, Self::npc(app, SCOUT)?, 1.9)? {
                    self.change(Phase::RosterFight);
                }
            }
            Phase::RosterAutoCancel => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::click_action(app, world_core::authority::Action::Disengage)?;
                app.keys.remove(&KeyCode::KeyC);
                if !matches!(&app.mode, Some(Mode::Play {state, ..}) if state.auto_attack.is_none() && state.practice.unwrap().player_swing.is_none())
                {
                    return Err("Clicked Disengage retained pending player strike".into());
                }
                self.change(Phase::RosterAutoStopped);
            }
            Phase::RosterAutoStopped => {
                if state.auto_attack.is_some()
                    || app.keys.contains(&KeyCode::Space)
                    || app.keys.contains(&KeyCode::KeyC)
                {
                    return Err("Stopped auto-attack retained repeat input".into());
                }
                if !self.timing_recovery_captured {
                    if state
                        .practice
                        .is_none_or(|r| r.cycle_ticks != 228 || r.cooldown == 0)
                    {
                        return Err("Disengage erased timed sword recovery".into());
                    }
                    self.capture = Some("weapon-recovery.png");
                    self.timing_recovery_captured = true;
                }
                if state.clock.ticks() < self.baseline_ticks.unwrap() + 90 {
                    return Ok(());
                }
                if state.practice.unwrap().enemy_hp != 31 {
                    return Err("Stopped auto-attack started another strike".into());
                }
                Self::key(app, KeyCode::KeyC)?;
                app.keys.remove(&KeyCode::KeyC);
                // Exercise a frame/capture stall longer than the movement
                // lease. The host must keep this explicit combat binding.
                std::thread::sleep(std::time::Duration::from_millis(350));
                self.note("auto_attack_stall=350ms client frame gap after explicit C resume; host combat must survive movement lease expiry".into());
                self.change(Phase::RosterFight);
            }
            Phase::RosterFight => {
                let round = state
                    .practice
                    .ok_or("New character training round missing")?;
                if round.active() {
                    if state.auto_attack != Some(world_core::practice::Opponent::Scout)
                        || app.keys.contains(&KeyCode::Space)
                        || app.keys.contains(&KeyCode::KeyC)
                        || !state
                            .interaction_lines()
                            .iter()
                            .any(|line| line.contains("C Auto ON"))
                    {
                        return Err(format!(
                            "Live auto-attack invariant failed: tick={} auto={:?} heldSpace={} heldC={} round={:?} hp={} paused={} editing={} lines={:?}",
                            state.clock.ticks(), state.auto_attack, app.keys.contains(&KeyCode::Space), app.keys.contains(&KeyCode::KeyC), round, state.health.hp, state.paused, state.editing(), state.interaction_lines()
                        ));
                    }
                    if !self.auto_attack_captured && round.enemy_hp == 31 && state.moving {
                        self.note(format!("combat_facing_wait=first hit while approach movement still active at tick{}; waiting for stationary host snapshot", state.clock.ticks()));
                    }
                    if !self.auto_attack_captured && round.enemy_hp == 31 && !state.moving {
                        Self::require_combat_facing(state, SCOUT)?;
                        if !state.tactical.enabled() || state.tactical.amount() < 100 {
                            return Err("First resolved melee did not build TP".into());
                        }

                        if !state
                            .chat_lines()
                            .iter()
                            .any(|line| line == "Strike hits Scout: 29 HP.")
                        {
                            return Err("Live battle history omitted actual equipped strike".into());
                        }
                        let zone = save.zone;
                        let before = state.snapshot(zone);
                        let before_auto = state.auto_attack;
                        Self::key(app, KeyCode::F3)?;
                        let Some(Mode::Play { state, .. }) = &app.mode else {
                            unreachable!()
                        };
                        if !state.chat_lines()[0].starts_with("Local chat")
                            || state.snapshot(zone) != before
                            || state.auto_attack != before_auto
                        {
                            return Err("Battle/local view changed host combat".into());
                        }
                        Self::key(app, KeyCode::F3)?;
                        let Some(Mode::Play { state, .. }) = &app.mode else {
                            unreachable!()
                        };
                        if !state
                            .chat_lines()
                            .iter()
                            .any(|line| line == "Strike hits Scout: 29 HP.")
                            || state.snapshot(zone) != before
                            || state.auto_attack != before_auto
                        {
                            return Err(
                                "Returning battle view lost history or changed host combat".into(),
                            );
                        }
                        app.target_modifiers = winit::keyboard::ModifiersState::SHIFT;
                        Self::key(app, KeyCode::PageDown)?;
                        Self::key(app, KeyCode::PageUp)?;
                        app.target_modifiers = winit::keyboard::ModifiersState::empty();
                        let Some(Mode::Play { state, hud, .. }) = &app.mode else {
                            unreachable!()
                        };
                        if hud.page_info().0 != 1
                            || state.snapshot(zone) != before
                            || state.auto_attack != before_auto
                        {
                            return Err(
                                "Live world HUD paging changed combat or cancelled automatic input"
                                    .into(),
                            );
                        }
                        self.auto_attack_captured = true;
                        self.baseline_ticks = Some(state.clock.ticks());
                        self.capture = Some("auto-attack.png");
                        // Capture the on state first; cancellation is exercised on the next frame.
                        self.change(Phase::RosterAutoCancel);
                    }
                    return Ok(());
                }
                let hits: Vec<_> = state
                    .battle
                    .entries()
                    .iter()
                    .filter_map(|e| match e.kind {
                        world_core::battle::Kind::Hit {
                            outgoing: true,
                            source: world_core::battle::Source::Strike,
                            ..
                        } => Some(e.tick),
                        _ => None,
                    })
                    .collect();
                if hits.len() != 3 || hits[2] - hits[1] != 228 || hits[1] - hits[0] < 228 {
                    return Err(format!(
                        "Timed Onion Sword native hit spacing failed: {hits:?}"
                    ));
                }
                self.note(format!("weapon_cadence=actual ordinary equipped sword impacts at host ticks {hits:?}; uninterrupted interval228 ticks/3.80s; Disengage/re-engage retained earlier recovery"));
                if state.auto_attack.is_some() {
                    return Err("Victory retained auto-attack".into());
                }
                if round.outcome != Outcome::Won
                    || state.progression.wins != 1
                    || state
                        .career
                        .progress(
                            world_core::jobs::Job::Warrior,
                            world_core::job_content::real_spell_rules()?,
                        )?
                        .total_xp
                        != 50
                    || state.health.hp >= 100
                {
                    return Err("New character did not earn independent live win".into());
                }
                if state
                    .battle
                    .entries()
                    .iter()
                    .filter(|entry| {
                        matches!(
                            entry.kind,
                            world_core::battle::Kind::Won {
                                xp: 50,
                                job: Some(world_core::jobs::Job::Warrior),
                                chain: 0,
                                ..
                            }
                        )
                    })
                    .count()
                    != 1
                    || !state
                        .chat_lines()
                        .iter()
                        .any(|line| line == "Scout defeated. +50 Warrior EXP.")
                {
                    return Err("Victory feedback was missing, repeated, or not visible".into());
                }
                self.note("battle_log=host actual29HP strike displayed; production F3 toggled Local and Battle without changing snapshot/auto; one50WarriorEXP victory displayed; shifted world HUD paging also preserved live combat/auto; session history bounded and separate from player chat".into());
                app.keys.remove(&KeyCode::Space);
                self.note("auto_attack=clicked visible Scout label selected host target without starting combat; named Attack button engaged from outside melee reach; walked in with C/Space released; host struck, ON status captured; clicked Disengage cancelled pending player strike and held enemy HP31 for90 ticks; C resumed and won exactly once, auto flag cleared; next encounter still uses manual held strikes".into());
                Self::key(app, KeyCode::KeyP)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                let earned = state.snapshot(save.zone);
                if earned.tactical.amount() < 300 {
                    return Err("Three resolved strikes did not retain earned TP".into());
                }
                Self::key(app, KeyCode::F5)?;
                Self::key(app, KeyCode::F9)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.snapshot(save.zone) != earned || state.saved_record(save)? != earned {
                    return Err("Save/load changed earned TP character".into());
                }
                self.note(format!("tactical_persistence=live melee earned{} points; paused F5/F9 exact complete snapshot and durable record; TP visible in rendered combat HUD", earned.tactical.amount()));
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::KeyH)?;
                self.change(Phase::RosterFirstRest);
            }
            Phase::RosterFirstRest => {
                if state.health.resting.is_some() {
                    return Ok(());
                }
                if state.health.hp != 100 {
                    return Err("Between-fight ordinary rest failed to recover HP".into());
                }
                Self::key(app, KeyCode::KeyF)?;
                Self::key(app, KeyCode::Space)?;
                Self::key(app, KeyCode::KeyP)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                let pending = state.snapshot(save.zone);
                if pending
                    .practice
                    .is_none_or(|r| r.cycle_ticks != 228 || r.player_swing.is_none())
                {
                    return Err("Native timed pending strike missing".into());
                }
                Self::key(app, KeyCode::F5)?;
                Self::key(app, KeyCode::F9)?;
                self.paused_rest = Some((pending, self.frames));
                self.change(Phase::RosterLevelFrozen);
            }
            Phase::RosterLevelFrozen => {
                let (pending, frame) = self.paused_rest.clone().unwrap();
                if state.snapshot(save.zone) != pending || state.saved_record(save)? != pending {
                    return Err("Timed paused pending save/load changed full snapshot".into());
                }
                if self.frames < frame + 8 {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::Space)?;
                self.note("weapon_timing_restore=ordinary rest recovered between sword fights without granting items; new228-tick pending strike retained exact complete snapshot/durable save through F5/F9 and eight paused frames; resumed manual held strikes".into());
                self.change(Phase::RosterLevelFight);
            }
            Phase::RosterLevelFight => {
                let round = state.practice.ok_or("Career second combat round missing")?;
                if round.active() {
                    return Ok(());
                }
                if round.outcome != Outcome::Won
                    || state.progression.wins != 2
                    || state
                        .career
                        .progress(
                            world_core::jobs::Job::Warrior,
                            world_core::job_content::real_spell_rules()?,
                        )?
                        .total_xp
                        != 100
                    || state.resource_caps() != (world_core::resources::Caps { hp: 108, mp: 0 })
                    || state.health.hp >= 108
                    || state.magic.mana != 0
                {
                    return Err(
                        "Real second win did not grow the career caps without healing".into(),
                    );
                }
                if !state.sword_study.learned()
                    || state
                        .battle
                        .entries()
                        .iter()
                        .filter(|e| e.kind == world_core::battle::Kind::LearnedFastBlade)
                        .count()
                        != 1
                {
                    return Err("Fresh sword combat did not learn Fast Blade exactly once".into());
                }
                self.sword_learning_verified = true;
                self.note("fresh_combat=zero TP/study active without Guide adoption; genuine sword melee built points and learned Fast Blade once by second Scout victory".into());
                app.keys.remove(&KeyCode::Space);
                Self::key(app, KeyCode::Digit1)?;
                Self::key(app, KeyCode::KeyH)?;
                self.change(Phase::RosterResourcesResting);
            }
            Phase::RosterResourcesResting => {
                if state.health.resting.is_some() {
                    return Ok(());
                }
                if state.health.hp != 108
                    || state.magic.mana != 0
                    || state.resource_caps().hp != 108
                {
                    return Err(
                        "Rest did not recover the raised HP cap without generating melee MP".into(),
                    );
                }
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                Self::key(app, KeyCode::F9)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                self.paused_rest = Some((state.snapshot(save.zone), self.frames));
                self.capture = Some("career-resources.png");
                self.change(Phase::RosterResourcesSaved);
            }
            Phase::RosterResourcesSaved => {
                let (before, frame) = self
                    .paused_rest
                    .clone()
                    .ok_or("Saved career resource proof missing")?;
                if !state.paused
                    || state.snapshot(save.zone) != before
                    || state.saved_record(save)? != before
                {
                    return Err(
                        "Raised resource save/load or paused frames changed the career".into(),
                    );
                }
                if self.frames < frame + 8 {
                    return Ok(());
                }
                self.note("resources=two ordinary Warrior wins raised level2 cap to108HP with0MP; level-up did not refill; salve/rest reached108; paused V16 F5/F9 and eight frames exact; travel/Continue follow".into());
                if app.worlds.is_some() {
                    Self::key(app, KeyCode::F10)?;
                    Self::key(app, KeyCode::ArrowDown)?;
                    Self::key(app, KeyCode::Enter)?;
                }
                self.change(Phase::RosterTravel);
            }
            Phase::RosterTravel => {
                Self::require_player_appearance(app)?;
                if app.world_busy() {
                    return Ok(());
                }
                if app.worlds.as_ref().is_some_and(|menu| menu.current != 1) {
                    return Err("New character world travel failed".into());
                }
                if session.name() != Some("NativeSecond")
                    || (session.appearance() == world_host::identity::Appearance::Alternate)
                        != self.roster_alternate
                    || !session.playing
                    || state.progression.wins != 2
                    || state.inventory.count(Item::TrainingSalve) != 2
                    || state.health.hp != 108
                    || state.magic.mana != 0
                    || state.resource_caps().hp != 108
                    || state.tactical != self.paused_rest.as_ref().unwrap().0.tactical
                {
                    return Err("New character travel lost independent progress".into());
                }
                if !state.paused {
                    Self::key(app, KeyCode::KeyP)?;
                }
                Self::key(app, KeyCode::F5)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                self.roster_second = Some(state.snapshot(save.zone));
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                self.capture = Some("roster-second-continued.png");
                self.change(Phase::RosterContinue);
            }
            Phase::RosterContinue => {
                Self::require_player_appearance(app)?;
                if app.world_busy() {
                    return Ok(());
                }
                let second = self.roster_second.clone().unwrap();
                if !session.playing
                    || (session.appearance() == world_host::identity::Appearance::Alternate)
                        != self.roster_alternate
                    || session.name() != Some("NativeSecond")
                    || save.zone != second.zone
                    || state.saved_record(save)? != second
                    || state.inventory != second.inventory
                    || state.career != second.career
                    || state.real_magic != second.real_magic
                    || state.progression != second.progression
                    || state.player.position.to_array() != second.position
                {
                    return Err("Restart failed to continue selected second character".into());
                }
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::ArrowUp)?;
                let Some(Mode::Play { session, .. }) = &app.mode else {
                    unreachable!()
                };
                if session.name() != Some("NativePilot") || session.playing {
                    return Err(format!(
                        "Roster selection failed: name={:?}, playing={}, error={:?}, lines={:?}",
                        session.name(),
                        session.playing,
                        session.error,
                        session.lines()
                    ));
                }
                Self::key(app, KeyCode::F9)?;
                self.change(Phase::RosterOriginal);
            }
            Phase::RosterOriginal => {
                Self::require_player_appearance(app)?;
                if app.world_busy() {
                    return Ok(());
                }
                let (original, path, bytes, profile) = self.roster_original.as_ref().unwrap();
                if !session.playing
                    || session.appearance() != world_host::identity::Appearance::Default
                    || session.name() != Some("NativePilot")
                    || save.zone != original.zone
                    || state.saved_record(save)? != *original
                    || state.inventory != original.inventory
                    || state.progression != original.progression
                    || state.journey != original.journey
                    || state.role != original.role
                    || state.player.position.to_array() != original.position
                    || std::fs::read(path).map_err(|e| e.to_string())? != *bytes
                    || std::fs::read(self.output.join("profile/character.profile"))
                        .map_err(|e| e.to_string())?
                        != *profile
                {
                    return Err(
                        "Original character restore lost identity/progress or overwrote files"
                            .into(),
                    );
                }
                self.note("roster=created NativeSecond through menu; starting-job wrap/repeat selection; fresh schema12 Warrior career/real scrolls/Onion Sword/resources/story; two independent Scout wins with100 career EXP, level2 HP108/MP0, salve/rest/save/load, and spending; travel and fresh-host Continue; selected NativePilot and restored saved world/progress; original journal/profile bytes preserved".into());
                if self.roster_alternate {
                    self.note("appearance=ordinary Left/Right creation preview; repeat ignored; brown-haired player with default NPCs; saved choice retained across travel/restart; original blond character restored".into());
                }
                self.capture = Some("roster-original-restored.png");
                self.change(Phase::Done);
            }
            Phase::Done => {
                if self.capture.is_none() {
                    Self::key(app, KeyCode::KeyJ)?;
                    self.change(Phase::SparkApproach);
                }
            }
            Phase::SparkApproach => {
                if state.role != world_core::roles::Role::Medic {
                    return Err("Spark route did not select Medic at Guide".into());
                }
                let scout = Self::npc(app, SCOUT)?;
                if Self::walk(app, scout, 1.9)? {
                    Self::key(app, KeyCode::KeyF)?;
                    let guide = Self::npc(app, GUIDE)?;
                    let goal = scout + (guide - scout).with_y(0.).normalize_or_zero() * 6.;
                    let Some(Mode::Play { state, .. }) = &app.mode else {
                        unreachable!()
                    };
                    let ground = state
                        .collision
                        .ground(glam::Vec2::new(goal.x, goal.z), scout.y + 8.)
                        .ok_or("Spark range goal has no support")?;
                    self.spark_goal = Some(goal.with_y(ground.height));
                    self.change(Phase::SparkRange);
                }
            }
            Phase::SparkRange => {
                if Self::walk(app, self.spark_goal.unwrap(), 0.25)? {
                    let Some(Mode::Play { state, .. }) = &app.mode else {
                        unreachable!()
                    };
                    if state.player.position.distance(Self::npc(app, SCOUT)?) <= 2.5
                        || state
                            .action_blocker(world_core::authority::Action::Spark)
                            .is_some()
                    {
                        return Err("Native ranged Spark was not ready beyond melee reach".into());
                    }
                    Self::key(app, KeyCode::Tab)?;
                    Self::click_action(app, world_core::authority::Action::Spark)?;
                    self.change(Phase::SparkCasting);
                }
            }
            Phase::SparkCasting => {
                if state.magic.casting.is_some_and(|n| n >= 12) {
                    Self::key(app, KeyCode::KeyP)?;
                    Self::key(app, KeyCode::F5)?;
                    let Some(Mode::Play { state, save, .. }) = &app.mode else {
                        unreachable!()
                    };
                    let saved = state.snapshot(save.zone);
                    if saved.magic.spell != world_core::magic::Spell::Spark
                        || saved.magic.target != Some(world_core::practice::Opponent::Scout)
                        || saved.magic.mana != 25
                        || state.saved_record(save)? != saved
                    {
                        return Err("Native Spark cast was not saved exactly".into());
                    }
                    self.spark_saved = Some(saved);
                    Self::key(app, KeyCode::F9)?;
                    self.spark_frame = self.frames;
                    self.capture = Some("spark-casting.png");
                    self.change(Phase::SparkPaused);
                } else if state.magic.casting.is_none() {
                    return Err("Native Spark cast never started".into());
                }
            }
            Phase::SparkPaused => {
                if !state.paused || state.snapshot(save.zone) != self.spark_saved.clone().unwrap() {
                    return Err("Paused/restored Spark changed its bound cast".into());
                }
                app.press_key(Some(KeyCode::Digit4), true, None);
                if self.frames >= self.spark_frame + 8 {
                    Self::key(app, KeyCode::KeyP)?;
                    self.change(Phase::SparkImpact);
                }
            }
            Phase::SparkImpact => {
                if state.magic.event == world_core::magic::Event::Struck {
                    let saved = self.spark_saved.clone().unwrap();
                    if state.practice.is_none_or(|r| r.enemy_hp != 25)
                        || state.health != saved.health
                        || state.progression != saved.progression
                        || state.magic.mana != 25
                    {
                        return Err("Native ranged Spark impact damage/resources incorrect".into());
                    }
                    self.capture = Some("spark-impact.png");
                    self.change(Phase::SparkSecond);
                } else if state.magic.casting.is_none() {
                    return Err("Restored native Spark did not hit".into());
                }
            }
            Phase::SparkSecond => {
                let Some(Mode::Play { encounter, .. }) = &app.mode else {
                    unreachable!()
                };
                if !encounter.matches(state) {
                    return Err(
                        "Ranged impact encounter panel disagrees with host readiness".into(),
                    );
                }
                if state.magic.cooldown == 0 {
                    Self::click_action(app, world_core::authority::Action::Spark)?;
                    self.change(Phase::SparkVictory);
                }
            }
            Phase::SparkVictory => {
                if state.practice.is_some_and(|r| r.outcome == Outcome::Won) {
                    let saved = self.spark_saved.clone().unwrap();
                    if state.magic.mana != 10
                        || state.magic.event != world_core::magic::Event::Struck
                        || state.progression.wins != saved.progression.wins + 1
                        || state.health != saved.health
                        || state.inventory != saved.inventory
                    {
                        return Err(
                            "Native spell victory duplicated/lost resources or reward".into()
                        );
                    }
                    Self::key(app, KeyCode::KeyP)?;
                    Self::key(app, KeyCode::F5)?;
                    let Some(Mode::Play { state, save, .. }) = &app.mode else {
                        unreachable!()
                    };
                    if state.saved_record(save)? != state.snapshot(save.zone) {
                        return Err("Spell victory did not save exactly".into());
                    }
                    self.capture = Some("spark-victory.png");
                    self.note("spark=Medic action-bar cast beyond melee reach; 15 MP/60 ticks/shared cooldown; bound mid-cast v14 F5/F9 exact; eight paused repeat-input frames; first hit 35; second live spell won once; health/items retained; 10 MP remains; victory saved".into());
                    self.change(Phase::SparkSaved);
                }
            }
            Phase::SparkSaved => {
                if self.capture.is_some() {
                    return Ok(());
                }
                if app
                    .worlds
                    .as_ref()
                    .is_some_and(|menu| self.extra_world < menu.choices.len())
                {
                    self.extra_baseline = Some(state.snapshot(save.zone));
                    Self::select_catalog_world(app, self.extra_world)?;
                    self.change(Phase::ExtraWorldLoading);
                    return Ok(());
                }
                if !self.career_verified {
                    Self::key(app, KeyCode::KeyP)?;
                    self.change(Phase::CareerApproach);
                    return Ok(());
                }
                if !self.real_verified {
                    Self::key(app, KeyCode::KeyP)?;
                    self.change(Phase::RealRest);
                    return Ok(());
                }
                if !self.sword_verified {
                    self.reconnect_entry(app)?;
                    Self::key(app, KeyCode::ArrowDown)?;
                    if !matches!(&app.mode,Some(Mode::Play {session,..}) if session.name()==Some("NativeSecond"))
                    {
                        return Err("Sword proof selected wrong character".into());
                    }
                    Self::key(app, KeyCode::F9)?;
                    self.change(Phase::SwordHome);
                    return Ok(());
                }
                // First prove a menu entered while manually paused stays paused on Resume.
                Self::key(app, KeyCode::Escape)?;
                Self::key(app, KeyCode::Escape)?;
                if !matches!(&app.mode, Some(Mode::Play {state, ..}) if state.paused && !state.pause_menu_open())
                {
                    return Err("Game menu resumed an already-paused session".into());
                }
                Self::key(app, KeyCode::KeyP)?;
                if app.request_close() != KeyAction::Handled {
                    return Err("Window close bypassed the game menu".into());
                }
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if !state.pause_menu_open() || !state.paused || !app.keys.is_empty() {
                    return Err("Window close failed to pause/clear held input".into());
                }
                self.menu_saved = Some(state.snapshot(save.zone));
                self.menu_frame = self.frames;
                self.capture = Some("game-menu.png");
                self.change(Phase::GameMenuFrozen);
            }
            Phase::ExtraWorldLoading => {
                if app.world_busy() {
                    return Ok(());
                }
                if app.worlds.as_ref().unwrap().current != self.extra_world
                    || !state.paused
                    || !Self::same_character(
                        state.snapshot(save.zone),
                        self.extra_baseline.clone().unwrap(),
                    )
                    || state.practice.is_some()
                {
                    return Err("Additional catalog world did not preserve character/pause".into());
                }
                self.capture = Some(
                    [
                        "catalog-world-3.png",
                        "catalog-world-4.png",
                        "catalog-world-5.png",
                        "catalog-world-6.png",
                        "catalog-world-7.png",
                        "catalog-world-8.png",
                    ][self.extra_world - 2],
                );
                self.change(Phase::ExtraWorldInspected);
            }
            Phase::ExtraWorldInspected => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::F5)?;
                Self::key(app, KeyCode::F9)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.saved_record(save)? != state.snapshot(save.zone)
                    || !Self::same_character(
                        state.snapshot(save.zone),
                        self.extra_baseline.clone().unwrap(),
                    )
                {
                    return Err("Additional catalog world did not save/load exact character".into());
                }
                self.note(format!("catalog_world={} live travel/capture/exact F5/F9; character and pause retained", self.extra_world+1));
                self.extra_world += 1;
                if self.extra_world < app.worlds.as_ref().unwrap().choices.len() {
                    Self::select_catalog_world(app, self.extra_world)?;
                    self.change(Phase::ExtraWorldLoading);
                } else {
                    Self::select_catalog_world(app, 0)?;
                    self.change(Phase::ExtraWorldReturn);
                }
            }
            Phase::ExtraWorldReturn => {
                if app.world_busy() {
                    return Ok(());
                }
                if app.worlds.as_ref().unwrap().current != 0
                    || !state.paused
                    || !Self::same_character(
                        state.snapshot(save.zone),
                        self.extra_baseline.clone().unwrap(),
                    )
                    || state.player.position
                        != Vec3::from(self.extra_baseline.as_ref().unwrap().position)
                {
                    return Err(
                        "Additional catalog route did not restore first-world character/position"
                            .into(),
                    );
                }
                self.change(Phase::SparkSaved);
            }
            Phase::CareerApproach => {
                if Self::walk(app, Self::npc(app, GUIDE)?, 1.9)? {
                    Self::key(app, KeyCode::KeyK)?;
                    self.change(Phase::CareerSelect);
                }
            }
            Phase::CareerSelect => {
                if state.job_selection_blocker().is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::ArrowDown)?;
                Self::key(app, KeyCode::ArrowDown)?;
                Self::key(app, KeyCode::Enter)?;
                for _ in 0..4 {
                    Self::key(app, KeyCode::ArrowDown)?;
                }
                Self::key(app, KeyCode::Enter)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.career.main() != Some(world_core::jobs::Job::WhiteMage)
                    || !state.career.has_combat_rules()
                    || state.career.training_actions_allowed()
                    || state.inventory.weapon.is_some()
                    || state.strike_damage() != 20
                    || !state
                        .career
                        .knows(world_core::job_content::StarterScroll::Healing.spell())
                    || state.inventory.count(Item::HealingPrimer) != 0
                    || state.inventory.count(Item::ElementalPrimer) != 1
                {
                    return Err(
                        "Career panel failed selection, starter kit or owned-primer learning"
                            .into(),
                    );
                }
                self.capture = Some("career-panel.png");
                self.change(Phase::CareerMendCasting);
            }
            Phase::CareerMendCasting => {
                if self.capture.is_some() || state.magic.cooldown > 0 || state.moving {
                    return Ok(());
                }
                Self::key(app, KeyCode::Escape)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.health.hp == 100 {
                    return Err("Native Mend route needs prior living injuries".into());
                }
                Self::key(app, KeyCode::Digit2)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.magic.spell != world_core::magic::Spell::Mend
                    || state.magic.casting.is_none()
                {
                    return Err(format!(
                        "Career key2 did not start learned Mend: {:?}",
                        state
                            .learned_spell_blocker(world_core::job_content::StarterScroll::Healing)
                    ));
                }
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                self.career_saved = Some(state.snapshot(save.zone));
                Self::key(app, KeyCode::F9)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.snapshot(save.zone) != self.career_saved.clone().unwrap() {
                    return Err("Paused Mend V15 restore changed phase or career".into());
                }
                self.capture = Some("career-mend-casting.png");
                self.change(Phase::CareerMendDone);
            }
            Phase::CareerMendDone => {
                if self.capture.is_some() {
                    return Ok(());
                }
                if state.paused {
                    Self::key(app, KeyCode::KeyP)?;
                    return Ok(());
                }
                if state.magic.casting.is_some() {
                    return Ok(());
                }
                let saved = self.career_saved.clone().unwrap();
                if state.health.hp != (saved.health.hp + 35).min(100)
                    || state.magic.event != world_core::magic::Event::Restored
                {
                    return Err("Learned Mend did not restore35 HP".into());
                }
                // Earlier real combat can leave more than one Cure's worth of
                // injuries. Reach the MP-only recovery precondition through
                // normal learned casts rather than assuming a particular HP.
                if state.health.hp < 100 {
                    if state.magic.cooldown > 0 {
                        return Ok(());
                    }
                    Self::key(app, KeyCode::Digit2)?;
                    let Some(Mode::Play { state, save, .. }) = &app.mode else {
                        unreachable!()
                    };
                    if state.magic.casting.is_none() {
                        return Err("Additional normal Cure did not start".into());
                    }
                    self.career_saved = Some(state.snapshot(save.zone));
                    self.note("career_healing=additional normal learned Cure for deeper combat injuries; no fixture healing".into());
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                self.career_saved = Some(state.snapshot(save.zone));
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                Self::key(app, KeyCode::KeyP)?;
                self.change(Phase::CareerContinued);
            }
            Phase::CareerContinued => {
                if app.world_busy() {
                    return Ok(());
                }
                let saved = self.career_saved.clone().unwrap();
                if !session.playing
                    || state.career != saved.career
                    || state.inventory != saved.inventory
                    || state.health != saved.health
                    || state.saved_record(save)? != saved
                {
                    return Err(
                        "Fresh-host Continue lost learned career or consumed primers".into(),
                    );
                }
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::KeyK)?;
                for _ in 0..3 {
                    Self::key(app, KeyCode::ArrowDown)?;
                }
                Self::key(app, KeyCode::Enter)?;
                for _ in 0..4 {
                    Self::key(app, KeyCode::ArrowDown)?;
                }
                Self::key(app, KeyCode::Enter)?;
                Self::key(app, KeyCode::Escape)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.career.main() != Some(world_core::jobs::Job::BlackMage)
                    || !state
                        .career
                        .knows(world_core::job_content::StarterScroll::Elemental.spell())
                    || state.inventory.count(Item::HealingPrimer) != 0
                    || state.inventory.count(Item::ElementalPrimer) != 0
                {
                    return Err(
                        "Switching job regranted primers or failed elemental learning".into(),
                    );
                }
                if state.health.hp != 100 || state.magic.mana >= 40 {
                    return Err("Native MP rest needs full HP and depleted MP".into());
                }
                let role = state.role;
                Self::key(app, KeyCode::KeyJ)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.role != role || state.career.training_actions_allowed() {
                    return Err("Modern career changed its training role through J".into());
                }
                Self::key(app, KeyCode::KeyH)?;
                self.change(Phase::CareerRestStart);
            }
            Phase::CareerRestStart => {
                let Some(Mode::Play { action_bar, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.bar_actions().len() != 7
                    || action_bar
                        .input_point(world_core::authority::Action::Brace)
                        .is_some()
                {
                    return Err("Career action bar lost Manafont or retained Brace".into());
                }
                if state.health.rest_mode != world_core::health::RestMode::HpMp {
                    return Err("Full-HP caster could not start HP/MP rest".into());
                }
                if state.health.resting.is_none_or(|n| n < 30) {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                self.career_saved = Some(state.snapshot(save.zone));
                Self::key(app, KeyCode::F9)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.snapshot(save.zone) != self.career_saved.clone().unwrap() {
                    return Err(
                        "Paused HP/MP rest V16 save/load changed timing or resources".into(),
                    );
                }
                self.capture = Some("career-mp-rest.png");
                self.menu_frame = self.frames;
                self.change(Phase::CareerRestPaused);
            }
            Phase::CareerRestPaused => {
                if state.snapshot(save.zone) != self.career_saved.clone().unwrap() {
                    return Err("Paused HP/MP recovery advanced".into());
                }
                if self.capture.is_some() || self.frames < self.menu_frame + 8 {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                self.change(Phase::CareerResting);
            }
            Phase::CareerResting => {
                if state.health.hp != 100 {
                    return Err("MP-only rest changed full HP".into());
                }
                if state.magic.mana < 40 {
                    if state.health.resting.is_none() {
                        return Err("Rest stopped before mana was full".into());
                    }
                    return Ok(());
                }
                if state.health.resting.is_some() {
                    return Err("Full resources did not finish rest".into());
                }
                self.note("recovery=ordinary H started rest at full HP/depleted MP; paused V16 F5/F9 retained exact timing; eight frozen frames; +5 MP pulses reached40 and stopped automatically before learned Ember combat".into());
                self.note("career_boundary=schema7 excluded training actions; J near Guide retained historical role; Black Mage's six visible slots included Manafont and omitted Brace; learned Mend/Ember remained usable".into());
                self.change(Phase::CareerEmberApproach);
            }
            Phase::CareerEmberApproach => {
                // The preceding ordinary HP/MP rest restores real spent MP.
                if state.magic.mana < 12 {
                    return Ok(());
                }
                let scout = Self::npc(app, SCOUT)?;
                if Self::walk(app, scout, 1.9)? {
                    Self::key(app, KeyCode::KeyF)?;
                    self.change(Phase::CareerDamageCast);
                }
            }
            Phase::CareerDamageCast => {
                if state.moving || state.magic.cooldown > 0 {
                    return Ok(());
                }
                Self::click_action(app, world_core::authority::Action::Ember)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.magic.casting.is_none() {
                    return Err("Close paid Ember did not start".into());
                }
                self.career_saved = Some(state.snapshot(save.zone));
                self.change(Phase::CareerDamageInterrupted);
            }
            Phase::CareerDamageInterrupted => {
                if state.magic.casting.is_some() {
                    return Ok(());
                }
                let before = self.career_saved.clone().unwrap();
                if state.magic.event != world_core::magic::Event::Interrupted
                    || state.health.hp >= before.health.hp
                    || state.magic.mana != before.magic.mana
                    || state.magic.cooldown == 0
                    || state.practice.is_none_or(|r| r.enemy_hp != 60)
                {
                    return Err(
                        "Actual Scout hit did not interrupt paid Ember without refund/impact"
                            .into(),
                    );
                }
                Self::key(app, KeyCode::KeyP)?;
                self.capture = Some("damage-interrupted.png");
                self.manafont_drains = 1;
                self.note("damage_interruption=ordinary close paid Ember interrupted by real Scout HP loss; spent MP/shared cooldown retained; enemy HP unchanged".into());
                self.change(Phase::CareerEmberRange);
            }
            Phase::CareerEmberRange => {
                if self.capture.is_some() {
                    return Ok(());
                }
                if state.paused {
                    Self::key(app, KeyCode::KeyP)?;
                    return Ok(());
                }
                let scout = Self::npc(app, SCOUT)?;
                let guide = Self::npc(app, GUIDE)?;
                let goal = scout + (guide - scout).with_y(0.).normalize_or_zero() * 6.;
                let ground = state
                    .collision
                    .ground(glam::Vec2::new(goal.x, goal.z), scout.y + 8.)
                    .ok_or("Career range goal has no support")?;
                let goal = goal.with_y(ground.height);
                if Self::walk(app, goal, 0.35)? {
                    let Some(Mode::Play { state, .. }) = &app.mode else {
                        unreachable!()
                    };
                    if state.moving || state.magic.cooldown > 0 {
                        return Ok(());
                    }
                    let Some(Mode::Play { action_bar, .. }) = &app.mode else {
                        unreachable!()
                    };
                    if action_bar
                        .input_point(world_core::authority::Action::Manafont)
                        .is_none()
                    {
                        return Ok(());
                    }
                    self.change(Phase::CareerEmberDrain);
                }
            }
            Phase::CareerEmberDrain => {
                if state.magic.cooldown > 0 || state.moving {
                    return Ok(());
                }
                if self.manafont_drains < 3 {
                    Self::click_action(app, world_core::authority::Action::Ember)?;
                    let Some(Mode::Play { state, .. }) = &app.mode else {
                        unreachable!()
                    };
                    if state.magic.casting.is_none() {
                        return Err("MP drain did not start paid Ember".into());
                    }
                    // Ordinary movement interrupts after paying MP, before impact.
                    Self::key(app, KeyCode::KeyW)?;
                    self.change(Phase::CareerEmberDrainCancel);
                    self.manafont_drains += 1;
                    return Ok(());
                }
                if state.magic.mana >= 12 || state.practice.is_none_or(|r| r.enemy_hp != 60) {
                    return Err(
                        "Manafont route needs insufficient real MP and an uninjured target".into(),
                    );
                }
                self.change(Phase::CareerProtectedApproach);
            }
            Phase::CareerProtectedApproach => {
                if !Self::walk(app, Self::npc(app, SCOUT)?, 1.9)? {
                    return Ok(());
                }
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.moving
                    || state
                        .practice
                        .is_none_or(|r| r.enemy_swing.is_none_or(|n| n >= 10))
                {
                    return Ok(());
                }
                let mana = state.magic.mana;
                Self::click_action(app, world_core::authority::Action::Manafont)?;
                Self::click_action(app, world_core::authority::Action::Ember)?;
                Self::key(app, KeyCode::KeyP)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.magic.casting.is_none()
                    || state.magic.mana != mana
                    || state.career.manafont_remaining() == 0
                {
                    return Err("Manafont failed to authorize Ember without MP cost".into());
                }
                self.career_saved = Some(state.snapshot(save.zone));
                Self::key(app, KeyCode::F5)?;
                Self::key(app, KeyCode::F9)?;
                self.capture = Some("manafont-casting.png");
                self.menu_frame = self.frames;
                self.change(Phase::CareerManafontPaused);
            }
            Phase::CareerEmberDrainCancel => {
                if state.magic.casting.is_some() {
                    return Ok(());
                }
                app.keys.remove(&KeyCode::KeyW);
                if state.magic.event != world_core::magic::Event::Interrupted {
                    return Err("Real movement did not interrupt paid Ember".into());
                }
                self.change(Phase::CareerEmberDrain);
            }
            Phase::CareerManafontPaused => {
                if state.snapshot(save.zone) != self.career_saved.clone().unwrap() {
                    return Err("Paused free cast/timers changed".into());
                }
                app.press_key(Some(KeyCode::Digit3), true, None);
                if self.capture.is_some() || self.frames < self.menu_frame + 8 {
                    return Ok(());
                }
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                Self::key(app, KeyCode::KeyP)?;
                self.change(Phase::CareerManafontContinued);
            }
            Phase::CareerManafontContinued => {
                if app.world_busy() {
                    return Ok(());
                }
                if !state.paused
                    || state.snapshot(save.zone) != self.career_saved.clone().unwrap()
                    || state.saved_record(save)? != self.career_saved.clone().unwrap()
                {
                    return Err("Fresh-host Continue lost Manafont free cast".into());
                }
                Self::key(app, KeyCode::KeyP)?;
                self.note("manafont=one real damage-interrupted and two movement-interrupted paid Ember casts depleted MP below spell cost; clicked3 and free learned Ember retained MP; paused V17 F5/F9 and eight frozen/repeat frames; fresh-host Continue retained cast phase, effect/recast and resources".into());
                self.change(Phase::CareerEmberCasting);
            }
            Phase::CareerEmberCasting => {
                if state.magic.casting.is_some() {
                    return Ok(());
                }
                if state.magic.event != world_core::magic::Event::Struck
                    || state.practice.is_none_or(|round| round.enemy_hp != 35)
                {
                    return Err("Learned Ember did not hit25 at range".into());
                }
                let accepted = self.career_saved.clone().unwrap();
                if state.health.hp >= accepted.health.hp
                    || state.health.hp == 0
                    || state.magic.mana != accepted.magic.mana
                {
                    return Err(
                        "Manafont cast lacked real incoming damage protection or spent MP".into(),
                    );
                }
                self.note("manafont_protection=real Scout damage lowered HP while restored free Ember completed hit25; no MP cost; living damage did not interrupt".into());
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                self.capture = Some("career-ember-impact.png");
                self.change(Phase::CareerMelee);
            }
            Phase::CareerMelee => {
                if self.capture.is_some() {
                    return Ok(());
                }
                if state.paused {
                    Self::key(app, KeyCode::KeyP)?;
                    return Ok(());
                }
                if Self::walk(app, Self::npc(app, SCOUT)?, 1.9)? {
                    let Some(Mode::Play { state, .. }) = &app.mode else {
                        unreachable!()
                    };
                    if state.strike_damage() != 20 || state.inventory.weapon.is_some() {
                        return Err(
                            "Black Mage melee inherited training damage or forbidden blade".into(),
                        );
                    }
                    Self::key(app, KeyCode::Space)?;
                    self.change(Phase::CareerMeleeHit);
                }
            }
            Phase::CareerMeleeHit => {
                let round = state.practice.ok_or("Career melee lost encounter")?;
                if round.outcome == Outcome::Won {
                    let rules = world_core::job_content::prototype()?;
                    if state
                        .career
                        .progress(world_core::jobs::Job::BlackMage, rules)?
                        .total_xp
                        != 50
                        || state
                            .career
                            .progress(world_core::jobs::Job::WhiteMage, rules)?
                            .total_xp
                            != 0
                    {
                        return Err("Career melee victory did not award only the active job".into());
                    }
                    Self::key(app, KeyCode::KeyP)?;
                    Self::key(app, KeyCode::F5)?;
                    self.capture = Some("career-melee-victory.png");
                    self.change(Phase::CareerFinished);
                } else if round.enemy_hp == 15
                    && state
                        .action_blocker(world_core::authority::Action::Strike)
                        .is_none()
                {
                    Self::key(app, KeyCode::Space)?;
                } else if !matches!(round.enemy_hp, 35 | 15) {
                    return Err("Career melee used unexpected damage".into());
                }
            }
            Phase::CareerFinished => {
                if self.capture.is_some() {
                    return Ok(());
                }
                self.career_verified = true;
                self.note("careers=ordinary K panel; White Mage selection and owned healing primer consumed; key2 Mend healed35 with paused V15 F5/F9 exact cast; fresh-host menu Continue retained career/knowledge/bag; Black Mage switch did not regrant kit; owned elemental primer consumed; live action-bar Ember hit25 at range; restricted blade automatically unequipped; job melee dealt20 independently of training; new victory awarded50 EXP to Black Mage only; saved career combat state".into());
                Self::key(app, KeyCode::KeyP)?;
                self.change(Phase::CareerBenedictionApproach);
            }
            Phase::CareerBenedictionApproach => {
                if Self::walk(app, Self::npc(app, GUIDE)?, 1.9)? {
                    Self::key(app, KeyCode::KeyK)?;
                    self.change(Phase::CareerBenedictionSelect);
                }
            }
            Phase::CareerBenedictionSelect => {
                if state.job_selection_blocker().is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::ArrowDown)?;
                Self::key(app, KeyCode::ArrowDown)?;
                Self::key(app, KeyCode::Enter)?;
                Self::key(app, KeyCode::Escape)?;
                self.change(Phase::CareerBenedictionReady);
            }
            Phase::CareerBenedictionReady => {
                if state.career.main() != Some(world_core::jobs::Job::WhiteMage)
                    || !state.career.abilities_enabled()
                    || state.health.hp == 100
                {
                    return Err("Benediction route lost White Mage or actual melee injury".into());
                }
                let Some(Mode::Play { action_bar, .. }) = &app.mode else {
                    unreachable!()
                };
                if action_bar
                    .input_point(world_core::authority::Action::Benediction)
                    .is_none()
                {
                    return Ok(());
                }
                // Benediction and Manafont are both two-hour (SP) abilities on
                // one shared recast, so the Manafont accepted earlier in this
                // career keeps Benediction unavailable for the full hour.
                let manafont = state.career.manafont_cooldown();
                if manafont == 0
                    || state.shared_special_recast() != manafont
                    || state.career.benediction_cooldown() != 0
                    || state.benediction_blocker() != Some("Shared one-hour ability is recovering")
                    || state.action_blocker(world_core::authority::Action::Benediction)
                        != state.benediction_blocker()
                {
                    return Err(format!(
                        "Benediction did not report Manafont's shared two-hour recast (manafont {manafont}, shared {}, recast {}, blocker {:?})",
                        state.shared_special_recast(),
                        state.career.benediction_cooldown(),
                        state.benediction_blocker(),
                    ));
                }
                let (hp, mana) = (state.health.hp, state.magic.mana);
                Self::click_action(app, world_core::authority::Action::Benediction)?;
                Self::key(app, KeyCode::KeyP)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                // The click is processed with live frames, so ordinary natural
                // recovery may tick; a rejected Benediction never refills HP,
                // spends MP or starts its own recast.
                if state.health.hp >= state.resource_caps().hp
                    || state.health.hp < hp
                    || state.magic.mana < mana
                    || state.career.benediction_cooldown() != 0
                    || state.career.manafont_cooldown() > manafont
                    || state.benediction_blocker() != Some("Shared one-hour ability is recovering")
                {
                    return Err(format!(
                        "Shared one-hour recast did not reject Benediction (hp {hp} -> {}, mana {mana} -> {}, recast {}, manafont {}, blocker {:?})",
                        state.health.hp,
                        state.magic.mana,
                        state.career.benediction_cooldown(),
                        state.career.manafont_cooldown(),
                        state.benediction_blocker(),
                    ));
                }
                self.career_saved = Some(state.snapshot(save.zone));
                Self::key(app, KeyCode::F5)?;
                Self::key(app, KeyCode::F9)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.snapshot(save.zone) != self.career_saved.clone().unwrap() {
                    return Err(
                        "Paused rejected Benediction save/load changed recast or resources".into(),
                    );
                }
                self.capture = Some("benediction.png");
                self.menu_frame = self.frames;
                self.change(Phase::CareerBenedictionUsed);
            }
            Phase::CareerBenedictionUsed => {
                if state.snapshot(save.zone) != self.career_saved.clone().unwrap() {
                    return Err("Paused shared two-hour recast advanced".into());
                }
                app.press_key(Some(KeyCode::Digit3), true, None);
                if self.capture.is_some() || self.frames < self.menu_frame + 8 {
                    return Ok(());
                }
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                Self::key(app, KeyCode::KeyP)?;
                self.change(Phase::CareerBenedictionContinued);
            }
            Phase::CareerBenedictionContinued => {
                if app.world_busy() {
                    return Ok(());
                }
                if !session.playing
                    || !state.paused
                    || state.snapshot(save.zone) != self.career_saved.clone().unwrap()
                    || state.saved_record(save)? != self.career_saved.clone().unwrap()
                {
                    return Err(
                        "Fresh-host Continue lost the shared two-hour recast or resources".into(),
                    );
                }
                self.note("benediction=ordinary safe White Mage switch after real combat injury; seven-slot bar showed Benediction blocked by Manafont's shared two-hour recast; clicked3 rejected without heal, MP or own recast; exact paused F5/F9; eight frozen/repeat-input frames; fresh-host menu Continue preserved shared recast and resources".into());
                self.change(Phase::SparkSaved);
            }
            Phase::RealRest => {
                // Benediction stays on Manafont's shared recast, so the career
                // injury is recovered by ordinary rest before the fresh Scout
                // injury that the real Cure proof heals.
                if state.magic.mana < 20 || state.health.hp < state.resource_caps().hp {
                    if state.health.resting.is_none() {
                        Self::key(app, KeyCode::KeyH)?;
                    }
                    return Ok(());
                }
                if state.health.resting.is_some() {
                    Self::key(app, KeyCode::KeyH)?;
                }
                self.change(Phase::RealInjureApproach);
            }
            Phase::RealInjureApproach => {
                let scout = Self::npc(app, SCOUT)?;
                if Self::walk(app, scout, 1.9)? {
                    Self::key(app, KeyCode::KeyF)?;
                    self.change(Phase::RealInjured);
                }
            }
            Phase::RealInjured => {
                if state.health.hp == state.resource_caps().hp {
                    return Ok(());
                }
                if state.health.hp == 0 {
                    return Err("Real Cure injury route was downed".into());
                }
                Self::key(app, KeyCode::KeyF)?;
                self.change(Phase::RealGuide);
            }
            Phase::RealGuide => {
                let guide = Self::npc(app, GUIDE)?;
                if Self::walk(app, guide, 1.9)? {
                    self.change(Phase::RealSelect);
                }
            }
            Phase::RealSelect => {
                if state.moving {
                    return Ok(());
                }
                let before = state.snapshot(save.zone);
                Self::key(app, KeyCode::KeyK)?;
                for _ in 0..8 {
                    Self::key(app, KeyCode::ArrowDown)?;
                }
                Self::key(app, KeyCode::Enter)?;
                Self::key(app, KeyCode::Enter)?; // repeat adoption must not grant another kit
                for _ in 0..2 {
                    Self::key(app, KeyCode::ArrowUp)?;
                }
                Self::key(app, KeyCode::Enter)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                if !state.career.real_casts_enabled()
                    || state
                        .inventory
                        .count(world_core::inventory::Item::CureScroll)
                        != 0
                    || state
                        .inventory
                        .count(world_core::inventory::Item::StoneScroll)
                        != 1
                    || state.health != before.health
                    || state.magic.mana != before.magic.mana
                    || !state
                        .career
                        .knows_archived_prototype(world_core::job_content::StarterScroll::Healing)
                {
                    return Err(
                        "Real panel adoption/learning lost progress or granted the wrong kit"
                            .into(),
                    );
                }
                self.capture = Some("real-career-panel.png");
                self.change(Phase::RealCureStart);
            }
            Phase::RealCureStart => {
                if self.capture.is_some() {
                    return Ok(());
                }
                if state.editing() {
                    Self::key(app, KeyCode::KeyK)?;
                    return Ok(()); // Wait for the action bar's newly presented bounds.
                }
                Self::click_action(app, world_core::authority::Action::Cure)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                if state
                    .real_magic
                    .cast()
                    .is_none_or(|c| c.spell != world_core::spellbook::Spell::Cure)
                {
                    return Err("Clicked real Cure did not cast".into());
                }
                self.change(Phase::RealCureCasting);
            }
            Phase::RealCureCasting => {
                let owned_cure = match &app.mode {
                    Some(Mode::Play { effects, .. }) => effects.has_owned_cure(),
                    _ => false,
                };
                if std::env::var("FFXI_REQUIRE_OWNED_CURE").as_deref() == Ok("1") && !owned_cure {
                    return Err("Required cached owned Cure visuals were not installed".into());
                }
                let cast = state
                    .real_magic
                    .cast()
                    .ok_or("Real Cure ended before mid-cast capture")?;
                if cast.elapsed < 15 {
                    return Ok(());
                }
                if crate::effects::real_cue(state.real_magic, true, true)
                    .is_none_or(|cue| cue.kind != crate::effects::Kind::Casting)
                    || crate::effects::casting_pose(state.magic, state.real_magic, None).is_none()
                {
                    return Err("Real Cure lacks host-phase cast cue/gesture".into());
                }
                Self::key(app, KeyCode::KeyP)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                self.career_saved = Some(state.snapshot(save.zone));
                Self::key(app, KeyCode::F5)?;
                Self::key(app, KeyCode::F9)?;
                self.menu_frame = self.frames;
                self.capture = Some("real-cure-casting.png");
                self.note(format!("real_cure_visuals=owned_cached={owned_cure}; host-phase casting, explicit authored asset/attachment/facing policies"));
                self.change(Phase::RealCurePaused);
            }
            Phase::RealCurePaused => {
                if state.snapshot(save.zone) != self.career_saved.clone().unwrap() {
                    return Err("Paused Cure save/load changed phase/resources".into());
                }
                app.press_key(Some(KeyCode::Digit2), true, None);
                app.press_key(Some(KeyCode::Digit4), true, None);
                if self.capture.is_some() || self.frames < self.menu_frame + 8 {
                    return Ok(());
                }
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                Self::key(app, KeyCode::KeyP)?;
                self.change(Phase::RealCureContinued);
            }
            Phase::RealCureContinued => {
                if app.world_busy() {
                    return Ok(());
                }
                if !state.paused
                    || state.snapshot(save.zone) != self.career_saved.clone().unwrap()
                    || state.saved_record(save)? != self.career_saved.clone().unwrap()
                {
                    return Err("Fresh-host Continue lost real Cure".into());
                }
                Self::key(app, KeyCode::KeyP)?;
                self.change(Phase::RealCureDone);
            }
            Phase::RealCureDone => {
                if state.real_magic.cast().is_some() {
                    return Ok(());
                }
                let owned_cure = match &app.mode {
                    Some(Mode::Play { effects, .. }) => effects.has_owned_cure(),
                    _ => false,
                };
                if std::env::var("FFXI_REQUIRE_OWNED_CURE").as_deref() == Ok("1") && !owned_cure {
                    return Err("Required owned Cure visuals lost after fresh-host Continue".into());
                }
                let before = self.career_saved.clone().unwrap();
                if crate::effects::real_cue(state.real_magic, true, true)
                    .is_none_or(|cue| cue.kind != crate::effects::Kind::Healing)
                {
                    return Err("Completed real Cure lacks heal cue".into());
                }
                if state.real_magic.event() != world_core::real_magic::Event::Healed
                    || state.health.hp
                        != (before.health.hp + world_core::spellbook::CURE_STARTER_HP)
                            .min(state.resource_caps().hp)
                    || state.magic.mana != before.magic.mana
                {
                    return Err("Restored real Cure did not heal once at the paid MP".into());
                }
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                self.capture = Some("real-cure-healed.png");
                self.note(format!("real_cure_visuals=owned_cached={owned_cure}; installed after Continue; host-phase healing, no source effect VM"));
                self.note("real_cure=clicked Guide adoption and owned scroll learning; prototype knowledge archived, kit granted once, HP/MP retained; clicked Cure; schema9/save18 paused F5/F9 and eight repeat frames exact; fresh-host Continue retained cast/resources; authored heal30 resolved once with no MP refund".into());
                self.change(Phase::RealStoneSelect);
            }
            Phase::RealStoneSelect => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::KeyK)?;
                for _ in 0..3 {
                    Self::key(app, KeyCode::ArrowDown)?;
                }
                Self::key(app, KeyCode::Enter)?;
                for _ in 0..4 {
                    Self::key(app, KeyCode::ArrowDown)?;
                }
                Self::key(app, KeyCode::Enter)?;
                Self::key(app, KeyCode::KeyK)?;
                self.change(Phase::RealStoneApproach);
            }
            Phase::RealStoneApproach => {
                let scout = Self::npc(app, SCOUT)?;
                if Self::walk(app, scout, 3.5)? {
                    Self::key(app, KeyCode::Backspace)?;
                    Self::key(app, KeyCode::Tab)?;
                    self.menu_frame = self.frames;
                    self.capture = Some("real-stone-target.png");
                    self.change(Phase::RealStoneReady);
                }
            }
            Phase::RealStoneReady => {
                if state.moving || self.frames < self.menu_frame + 2 {
                    return Ok(());
                }
                if state.selected_target != Some(SCOUT)
                    || state.practice.is_some_and(|r| r.active())
                    || state.auto_attack.is_some()
                {
                    return Err("Stone opener must select Scout without melee engagement".into());
                }
                Self::click_action(app, world_core::authority::Action::Stone)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                if state
                    .real_magic
                    .cast()
                    .is_none_or(|c| c.spell != world_core::spellbook::Spell::Stone)
                    || state.auto_attack.is_some()
                    || state.practice.is_none_or(|r| {
                        !r.active()
                            || r.opponent != world_core::practice::Opponent::Scout
                            || r.enemy_hp != 60
                    })
                    || state
                        .real_magic
                        .remaining(world_core::spellbook::Spell::Cure)
                        == 0
                {
                    return Err("Clicked Stone did not cast independently of Cure recast".into());
                }
                self.change(Phase::RealStoneCasting);
            }
            Phase::RealStoneCasting => {
                let owned_stone = match &app.mode {
                    Some(Mode::Play { effects, .. }) => effects.has_owned_stone(),
                    _ => false,
                };
                if std::env::var("FFXI_REQUIRE_OWNED_STONE").as_deref() == Ok("1") && !owned_stone {
                    return Err("required cached owned Stone visuals are missing".into());
                }
                let cast = state
                    .real_magic
                    .cast()
                    .ok_or("Real Stone ended before mid-cast capture")?;
                if cast.elapsed < 8 {
                    return Ok(());
                }
                if crate::effects::real_cue(state.real_magic, true, true)
                    .is_none_or(|cue| cue.kind != crate::effects::Kind::StoneCasting)
                {
                    return Err("Real Stone lacks earth cast cue".into());
                }
                Self::key(app, KeyCode::KeyP)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                self.career_saved = Some(state.snapshot(save.zone));
                Self::key(app, KeyCode::F5)?;
                Self::key(app, KeyCode::F9)?;
                self.menu_frame = self.frames;
                self.capture = Some("real-stone-casting.png");
                self.note(format!("real_stone_visuals=owned_cached={owned_stone}; saved host-phase casting, explicit authored asset/attachment/facing policies"));
                self.change(Phase::RealStonePaused);
            }
            Phase::RealStonePaused => {
                if state.snapshot(save.zone) != self.career_saved.clone().unwrap() {
                    return Err("Paused real Stone cast/recasts changed".into());
                }
                app.press_key(Some(KeyCode::Digit4), true, None);
                if self.capture.is_some() || self.frames < self.menu_frame + 8 {
                    return Ok(());
                }
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                Self::key(app, KeyCode::KeyP)?;
                self.change(Phase::RealStoneContinued);
            }
            Phase::RealStoneContinued => {
                if app.world_busy() {
                    return Ok(());
                }
                if !state.paused
                    || state.snapshot(save.zone) != self.career_saved.clone().unwrap()
                    || state.saved_record(save)? != self.career_saved.clone().unwrap()
                {
                    return Err("Fresh-host Continue lost real Stone cast/target/encounter".into());
                }
                Self::key(app, KeyCode::KeyP)?;
                self.change(Phase::RealStoneDone);
            }
            Phase::RealStoneDone => {
                if state.real_magic.cast().is_some() {
                    return Ok(());
                }
                let before = self.career_saved.clone().unwrap();
                let owned_stone = match &app.mode {
                    Some(Mode::Play { effects, .. }) => effects.has_owned_stone(),
                    _ => false,
                };
                if std::env::var("FFXI_REQUIRE_OWNED_STONE").as_deref() == Ok("1") && !owned_stone {
                    return Err(
                        "required cached owned Stone impact is missing after restore".into(),
                    );
                }
                if crate::effects::real_cue(state.real_magic, true, true)
                    .is_none_or(|cue| cue.kind != crate::effects::Kind::StoneImpact)
                    || state.real_magic.target() != Some(world_core::practice::Opponent::Scout)
                {
                    return Err("Completed real Stone lacks target-bound earth impact cue".into());
                }
                if state.real_magic.event() != world_core::real_magic::Event::Hit
                    || state.practice.is_none_or(|r| r.enemy_hp != 45)
                    || state.magic.mana != before.magic.mana
                {
                    return Err("Restored real Stone did not hit15 once without MP refund".into());
                }
                Self::key(app, KeyCode::KeyF)?;
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                self.capture = Some("real-stone-impact.png");
                self.note(format!("real_stone_visuals=owned_cached={owned_stone}; installed after fresh-host Continue; target-bound 3D impact, no source effect VM"));
                self.note("real_stone=ordinary safe Black Mage switch retained real knowledge/recasts; owned Stone scroll consumed; Tab selected Scout outside melee reach with no active fight; clicked Stone acquired encounter without auto-attack while Cure recast ran; paused F5/F9 and eight repeat frames preserved target/MP/both recasts; fresh-host Continue retained cast/target/encounter; restored authored hit15 once; encounter stopped and real state saved".into());
                self.change(Phase::RealTravelStart);
            }
            Phase::RealTravelStart => {
                if self.capture.is_some() {
                    return Ok(());
                }
                self.career_saved = Some(state.snapshot(save.zone));
                if app
                    .worlds
                    .as_ref()
                    .is_some_and(|menu| menu.choices.len() > 1)
                {
                    Self::select_catalog_world(app, 1)?;
                    self.change(Phase::RealTravelOut);
                } else {
                    self.real_verified = true;
                    self.change(Phase::SparkSaved);
                }
            }
            Phase::RealTravelOut => {
                if app.world_busy() {
                    return Ok(());
                }
                let original = self.career_saved.clone().unwrap();
                if save.zone == original.zone
                    || !state.paused
                    || !Self::same_character(state.snapshot(save.zone), original.clone())
                {
                    return Err("Real spell travel lost career/resources/recasts".into());
                }
                let lines = state.interaction_lines();
                if lines.iter().any(|line| line.contains("Medic Restore"))
                    || !lines.iter().any(|line| line.contains("Black Mage Lv"))
                {
                    return Err("Real career travel HUD fell back to training role/progress".into());
                }
                self.capture = Some("real-spell-world-travel.png");
                self.change(Phase::RealTravelReturnStart);
            }
            Phase::RealTravelReturnStart => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::select_catalog_world(app, 0)?;
                self.change(Phase::RealTravelBack);
            }
            Phase::RealTravelBack => {
                if app.world_busy() || self.capture.is_some() {
                    return Ok(());
                }
                let original = self.career_saved.clone().unwrap();
                if save.zone != original.zone
                    || !state.paused
                    || !Self::same_character(state.snapshot(save.zone), original.clone())
                    || state.player.position != Vec3::from_array(original.position)
                {
                    return Err("Real spell return lost character state or visited pose".into());
                }
                self.real_verified = true;
                self.note("real_spell_travel=paused live schema9 character travelled to another rendered world and returned; learned spells, scroll consumption, MP/HP, ability timers, real cast history and independent recasts retained; visited position restored; destination encounters cleared".into());
                Self::key(app, KeyCode::KeyP)?;
                self.change(Phase::EquipmentGuide);
            }
            Phase::EquipmentGuide => {
                if Self::walk(app, Self::npc(app, GUIDE)?, 1.9)? {
                    self.change(Phase::EquipmentAdopt);
                }
            }
            Phase::EquipmentAdopt => {
                let zone = save.zone;
                if state.job_selection_blocker().is_some() {
                    return Ok(());
                }
                let before = state.snapshot(zone);
                let path = state
                    .save_path()
                    .ok_or("equipment adoption lacks save path")?;
                let disk = std::fs::read(path).map_err(|e| e.to_string())?;
                Self::key(app, KeyCode::KeyK)?;
                for _ in 0..9 {
                    Self::key(app, KeyCode::ArrowDown)?;
                }
                Self::key(app, KeyCode::Enter)?;
                Self::key(app, KeyCode::Enter)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                // This menu runs in live host time. Resource preservation is
                // checked against exactly that elapsed passive interval.
                let ticks = state
                    .clock
                    .ticks()
                    .checked_sub(before.clock.ticks())
                    .ok_or("equipment menu host clock moved backward")?;
                let cap = world_core::resources::caps(before.career).mp;
                let mut expected_real = before.real_magic;
                for _ in 0..ticks.min(121) {
                    expected_real.advance_tick()?;
                }
                if !state.career.equipment_enabled()
                    || state
                        .inventory
                        .count(world_core::inventory::Item::OnionStaff)
                        != 1
                    || state.health != before.health
                    || before.health.resting.is_some()
                    || before.practice.is_some_and(|round| round.active())
                    || before.real_magic.cast().is_some()
                    || !passive_magic_matches(before.magic, state.magic, ticks, cap)
                    || state.real_magic != expected_real
                    || std::fs::read(state.save_path().unwrap()).map_err(|e| e.to_string())? != disk
                {
                    return Err(
                        format!("Guide equipment adoption failed: enabled={} staff={} HP={:?}/{:?} magic={:?}/{:?} real={:?}/{:?} notice={:?}", state.career.equipment_enabled(), state.inventory.count(world_core::inventory::Item::OnionStaff), state.health, before.health, state.magic, before.magic, state.real_magic, before.real_magic, state.interaction_lines()),
                    );
                }
                for _ in 0..3 {
                    Self::key(app, KeyCode::ArrowDown)?;
                }
                Self::key(app, KeyCode::Enter)?;
                Self::key(app, KeyCode::Enter)?;
                if !matches!(&app.mode,Some(Mode::Play {state,..}) if state.career.weapon_timing_enabled() && state.inventory.count(world_core::inventory::Item::OnionStaff)==1 && state.progression==before.progression)
                {
                    return Err("Guide weapon timing adoption failed or regranted items".into());
                }
                self.note("weapon_timing=ordinary Guide careers choice enabled staff timing once, retaining kit/progress; later save/load, fresh-host Continue, earned-gear claim and round-trip travel use schema12/13 with Save24/Journal11".into());
                Self::key(app, KeyCode::KeyK)?;
                Self::key(app, KeyCode::KeyI)?;
                Self::key(app, KeyCode::ArrowDown)?; // staff
                Self::key(app, KeyCode::Enter)?;
                Self::key(app, KeyCode::ArrowDown)?; // retained Training Blade
                Self::key(app, KeyCode::Enter)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.inventory.weapon != Some(Item::OnionStaff)
                    || state.inventory.count(Item::TrainingBlade) != 1
                    || !state
                        .interaction_lines()
                        .iter()
                        .any(|line| line.contains("Not allowed for this job or level"))
                {
                    return Err(
                        "Inventory did not reject Black Mage's retained Training Blade".into(),
                    );
                }
                self.capture = Some("weapon-unavailable.png");
                self.change(Phase::EquipmentSelection);
            }
            Phase::EquipmentSelection => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyK)?;
                for _ in 0..4 {
                    Self::key(app, KeyCode::ArrowDown)?;
                }
                Self::key(app, KeyCode::Enter)?; // Red Mage allows both owned weapons
                Self::key(app, KeyCode::KeyK)?;
                Self::key(app, KeyCode::KeyI)?;
                Self::key(app, KeyCode::ArrowDown)?; // current staff -> Training Blade
                Self::key(app, KeyCode::Enter)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.inventory.weapon != Some(Item::TrainingBlade)
                    || state.career.main() != Some(world_core::jobs::Job::RedMage)
                    || !state
                        .interaction_lines()
                        .iter()
                        .any(|line| line.contains("Weapon 3/3: Training Blade"))
                {
                    return Err(
                        "Inventory could not explicitly select the second eligible weapon".into(),
                    );
                }
                self.capture = Some("weapon-selection.png");
                self.change(Phase::EquipmentSelectionSaved);
            }
            Phase::EquipmentSelectionSaved => {
                let zone = save.zone;
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::ArrowUp)?; // staff
                Self::key(app, KeyCode::Enter)?;
                Self::key(app, KeyCode::ArrowUp)?; // Unarmed
                Self::key(app, KeyCode::Enter)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.inventory.weapon.is_some() {
                    return Err("Inventory could not explicitly unequip".into());
                }
                Self::key(app, KeyCode::ArrowDown)?;
                Self::key(app, KeyCode::KeyP)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                let paused = state.snapshot(zone);
                Self::key(app, KeyCode::Enter)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.snapshot(zone) != paused
                    || !state
                        .interaction_lines()
                        .iter()
                        .any(|line| line.starts_with("Paused | Current:"))
                {
                    return Err("Inventory swapped weapon while paused".into());
                }
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::Enter)?; // staff
                Self::key(app, KeyCode::KeyI)?;
                Self::key(app, KeyCode::KeyP)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                self.career_saved = Some(state.snapshot(zone));
                Self::key(app, KeyCode::F5)?;
                Self::key(app, KeyCode::F9)?;
                self.menu_frame = self.frames;
                self.change(Phase::EquipmentSaved);
            }
            Phase::EquipmentSaved => {
                if state.snapshot(save.zone) != self.career_saved.clone().unwrap()
                    || state.saved_record(save)? != self.career_saved.clone().unwrap()
                    || state.inventory.weapon != Some(world_core::inventory::Item::OnionStaff)
                {
                    return Err("Adopted equipment save/load failed".into());
                }
                if self.frames < self.menu_frame + 2 {
                    return Ok(());
                }
                let Some(Mode::Play { weapon_item, .. }) = &app.mode else {
                    unreachable!()
                };
                if *weapon_item != (world_core::inventory::Item::OnionStaff, None) {
                    return Err("Adopted staff renderer did not follow equipped item".into());
                }
                if self.frames == self.menu_frame + 2 {
                    self.capture = Some("adopted-starter-staff.png");
                    return Ok(());
                }
                if self.capture.is_some() {
                    return Ok(());
                }
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                Self::key(app, KeyCode::KeyP)?;
                self.change(Phase::EquipmentContinued);
            }
            Phase::EquipmentContinued => {
                if app.world_busy() || self.capture.is_some() {
                    return Ok(());
                }
                if !state.paused
                    || state.snapshot(save.zone) != self.career_saved.clone().unwrap()
                    || state.saved_record(save)? != self.career_saved.clone().unwrap()
                {
                    return Err("Fresh-host Continue lost adopted equipment or career state".into());
                }
                self.note("equipment_adoption=ordinary Guide choice enabled older Black Mage gear; repeated Enter granted one Onion Staff, retained resources and did not write disk; Inventory rejected Black Mage's Blade, Red Mage selected both owned weapons and Unarmed; paused swap rejected exactly; paused F5/F9 and fresh-host Continue exact; renderer selected staff".into());
                Self::key(app, KeyCode::KeyP)?;
                self.change(Phase::HuntWeaponClaim);
            }
            Phase::HuntWeaponClaim => {
                if state.job_selection_blocker().is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyK)?;
                Self::key(app, KeyCode::ArrowDown)?; // Monk: new Ash Staff codec/model
                Self::key(app, KeyCode::Enter)?;
                Self::key(app, KeyCode::KeyK)?;
                Self::key(app, KeyCode::KeyI)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                let disk = std::fs::read(state.save_path().unwrap()).map_err(|e| e.to_string())?;
                if !state
                    .interaction_lines()
                    .iter()
                    .any(|line| line.contains("B Claim Ash Staff once"))
                {
                    return Err("Inventory omitted the named hunt reward before claim".into());
                }
                Self::key(app, KeyCode::KeyB)?;
                Self::key(app, KeyCode::KeyB)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                if !state.career.upgrades_enabled()
                    || state.inventory.count(Item::AshStaff) != 1
                    || std::fs::read(state.save_path().unwrap()).map_err(|e| e.to_string())? != disk
                {
                    return Err(
                        "Hunt weapon claim duplicated reward or wrote disk before save".into(),
                    );
                }
                Self::key(app, KeyCode::ArrowDown)?; // current Onion Staff -> Ash Staff
                Self::key(app, KeyCode::Enter)?;
                self.change(Phase::HuntWeaponSettled);
            }
            Phase::HuntWeaponSettled => {
                let zone = save.zone;
                // Do not freeze the transient job/dialogue pose before the reward capture.
                if !matches!(&app.mode, Some(Mode::Play { animation: Some(a), .. })
                    if a.pose_state() == asset_cache::character::Locomotion::Idle
                    && a.transition_fraction().is_none())
                {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.inventory.weapon != Some(Item::AshStaff) || state.strike_damage() != 33 {
                    return Err("Earned Ash Staff could not equip with Monk host damage33".into());
                }
                self.career_saved = Some(state.snapshot(zone));
                Self::key(app, KeyCode::F5)?;
                Self::key(app, KeyCode::F9)?;
                self.menu_frame = self.frames;
                self.change(Phase::HuntWeaponSaved);
            }
            Phase::HuntWeaponSaved => {
                if state.snapshot(save.zone) != self.career_saved.clone().unwrap()
                    || state.saved_record(save)? != self.career_saved.clone().unwrap()
                {
                    return Err("Hunt weapon save/load lost state".into());
                }
                if self.frames < self.menu_frame + 2 {
                    return Ok(());
                }
                let Some(Mode::Play { weapon_item, .. }) = &app.mode else {
                    unreachable!()
                };
                if *weapon_item != (Item::AshStaff, None) {
                    return Err("Earned staff renderer did not select Ash Staff".into());
                }
                if self.frames == self.menu_frame + 2 {
                    self.capture = Some("hunt-weapon-reward.png");
                    return Ok(());
                }
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyI)?;
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                Self::key(app, KeyCode::KeyP)?;
                self.change(Phase::HuntWeaponContinued);
            }
            Phase::HuntWeaponContinued => {
                if app.world_busy() {
                    return Ok(());
                }
                if !state.paused
                    || state.snapshot(save.zone) != self.career_saved.clone().unwrap()
                    || state.saved_record(save)? != self.career_saved.clone().unwrap()
                {
                    return Err("Fresh-host Continue lost earned gear".into());
                }
                Self::select_catalog_world(app, 1)?;
                self.change(Phase::HuntWeaponTravelOut);
            }
            Phase::HuntWeaponTravelOut => {
                if app.world_busy() {
                    return Ok(());
                }
                if !state.paused
                    || !Self::same_character(
                        state.snapshot(save.zone),
                        self.career_saved.clone().unwrap(),
                    )
                {
                    return Err("Earned gear lost during world travel".into());
                }
                self.change(Phase::HuntWeaponTravelReturn);
            }
            Phase::HuntWeaponTravelReturn => {
                Self::select_catalog_world(app, 0)?;
                self.change(Phase::HuntWeaponTravelBack);
            }
            Phase::HuntWeaponTravelBack => {
                if app.world_busy() {
                    return Ok(());
                }
                if save.zone != self.career_saved.as_ref().unwrap().zone
                    || !state.paused
                    || !Self::same_character(
                        state.snapshot(save.zone),
                        self.career_saved.clone().unwrap(),
                    )
                {
                    return Err("Earned gear lost on return travel".into());
                }
                self.note("hunt_weapon=completed live forest hunt; ordinary Inventory named Ash Staff before B claim; repeated B granted one; Monk equipped with damage33 and renderer selected staff; disk unchanged before explicit F5; paused F5/F9 and fresh-host Continue exact; schema13 timed earned gear and claim marker traveled out and back".into());
                self.change(Phase::SparkSaved);
            }
            Phase::SwordHome => {
                if app.world_busy() {
                    return Ok(());
                }
                if !state.paused {
                    Self::key(app, KeyCode::KeyP)?;
                }
                if app.worlds.as_ref().is_some_and(|m| m.current != 0) {
                    Self::select_catalog_world(app, 0)?;
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                self.change(Phase::SwordGuide);
            }
            Phase::SwordGuide => {
                let moving = state.moving;
                let knowledge = state.sword_study;
                let points = state.tactical;
                let inventory = state.inventory;
                if !Self::walk(app, Self::npc(app, GUIDE)?, 1.5)? || moving {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyK)?;
                for _ in 0..11 {
                    Self::key(app, KeyCode::ArrowDown)?;
                }
                Self::key(app, KeyCode::Enter)?;
                Self::key(app, KeyCode::KeyK)?;
                if !matches!(&app.mode,Some(Mode::Play {state,..}) if state.sword_study == knowledge && state.sword_study.learned() && state.tactical == points && state.inventory == inventory)
                {
                    return Err("Guide sword study adoption failed".into());
                }
                self.change(Phase::SwordApproach);
            }
            Phase::SwordApproach => {
                let moving = state.moving;
                let count = state.npcs.len();
                if !Self::walk(app, Self::npc(app, SCOUT)?, 1.9)? || moving {
                    return Ok(());
                }
                for _ in 0..count + 1 {
                    if matches!(&app.mode,Some(Mode::Play {state,..}) if state.selected_target==Some(SCOUT))
                    {
                        break;
                    }
                    Self::key(app, KeyCode::Tab)?;
                }
                Self::key(app, KeyCode::KeyF)?;
                Self::key(app, KeyCode::KeyC)?;
                app.keys.remove(&KeyCode::KeyC);
                self.change(Phase::SwordTraining);
            }
            Phase::SwordTraining => {
                if state.practice.is_some_and(|r| r.active()) {
                    return Ok(());
                }
                if state.practice.is_none_or(|r| r.outcome != Outcome::Won) {
                    return Err("Sword training lost its living encounter".into());
                }
                if !state.sword_study.learned() || state.tactical.amount() < 1000 {
                    Self::key(app, KeyCode::KeyF)?;
                    Self::key(app, KeyCode::KeyC)?;
                    app.keys.remove(&KeyCode::KeyC);
                    return Ok(());
                }
                self.sword_wins = state.progression.wins;
                if state
                    .battle
                    .entries()
                    .iter()
                    .filter(|e| e.kind == world_core::battle::Kind::LearnedFastBlade)
                    .count()
                    != 0
                    || !self.sword_learning_verified
                {
                    return Err("Fast Blade knowledge missing or learning replayed".into());
                }
                Self::key(app, KeyCode::KeyF)?;
                self.menu_frame = self.frames;
                self.change(Phase::SwordReady);
            }
            Phase::SwordReady => {
                if self.frames < self.menu_frame + 2 {
                    return Ok(());
                }
                let Some(Mode::Play {
                    state, action_bar, ..
                }) = &app.mode
                else {
                    unreachable!()
                };
                if state.fast_blade_blocker().is_some()
                    || !action_bar
                        .hint_is_visible(world_core::authority::Action::FastBlade, "Ready")
                {
                    return Err("Fast Blade action button did not become ready".into());
                }
                if self.frames == self.menu_frame + 2 {
                    self.capture = Some("fast-blade-ready.png");
                    return Ok(());
                }
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::click_action(app, world_core::authority::Action::FastBlade)?;
                self.menu_frame = self.frames;
                self.change(Phase::SwordImpact);
            }
            Phase::SwordImpact => {
                if self.frames < self.menu_frame + 2 {
                    return Ok(());
                }
                let hits: Vec<_> = state
                    .battle
                    .entries()
                    .iter()
                    .filter_map(|e| match e.kind {
                        world_core::battle::Kind::Hit {
                            source: world_core::battle::Source::FastBlade,
                            amount,
                            ..
                        } => Some(amount),
                        _ => None,
                    })
                    .collect();
                Self::require_combat_facing(state, SCOUT)?;
                // Fast Blade spends all TP at acceptance, then each landed hit
                // returns the ordinary outgoing melee TP (legacy_weapon_skills;
                // this sword-study career has no combat-skill TP rules).
                let returned = world_core::tactical::OUTGOING_TP
                    * hits.iter().filter(|n| **n > 0).count() as u16;
                if state.tactical.skills.enabled()
                    || state.tactical.amount() != returned
                    || !state.sword_study.learned()
                    || state.progression.wins != self.sword_wins + 1
                    || hits.len() != 2
                    || hits.iter().sum::<u16>() != 60
                    || state.action_pose().is_none()
                {
                    return Err(format!(
                        "Fast Blade did not spend TP, resolve two actual impacts and reward once (tp {} expected {returned}, learned {}, wins {} vs {}, hits {hits:?}, pose {:?}, frames {}, practice {:?})",
                        state.tactical.amount(),
                        state.sword_study.learned(),
                        state.progression.wins,
                        self.sword_wins,
                        state.action_pose(),
                        self.frames - self.menu_frame,
                        state.practice,
                    ));
                }
                let before = state.snapshot(save.zone);
                app.press_key(Some(KeyCode::Digit5), true, None);
                Self::key(app, KeyCode::Digit5)?;
                let Some(Mode::Play { state, .. }) = &app.mode else {
                    unreachable!()
                };
                let after = state.snapshot(before.zone);
                let count = state
                    .battle
                    .entries()
                    .iter()
                    .filter(|e| {
                        matches!(
                            e.kind,
                            world_core::battle::Kind::Hit {
                                source: world_core::battle::Source::FastBlade,
                                ..
                            }
                        )
                    })
                    .count();
                if after.tactical != before.tactical
                    || after.sword_study != before.sword_study
                    || after.progression != before.progression
                    || after.career != before.career
                    || after.inventory != before.inventory
                    || after.health != before.health
                    || after.magic != before.magic
                    || after.real_magic != before.real_magic
                    || after.practice != before.practice
                    || count != 2
                {
                    return Err(format!("Fast Blade repeat replayed terminal skill: before{before:?} after{after:?}"));
                }
                self.note(format!("fast_blade_repeat=live terminal resources, round, knowledge, rewards and two impact entries exact; clock{} to{} while world remains running",before.clock.ticks(),after.clock.ticks()));
                self.weapon_skill_tp = returned;
                self.capture = Some("fast-blade.png");
                self.change(Phase::SwordSaving);
            }
            Phase::SwordSaving => {
                if self.capture.is_some() {
                    return Ok(());
                }
                Self::key(app, KeyCode::KeyP)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                self.sword_saved = Some(state.snapshot(save.zone));
                Self::key(app, KeyCode::F5)?;
                Self::key(app, KeyCode::F9)?;
                self.menu_frame = self.frames;
                self.change(Phase::SwordSaved);
            }
            Phase::SwordSaved => {
                let original = self.sword_saved.clone().unwrap();
                if !state.paused
                    || state.snapshot(save.zone) != original
                    || state.saved_record(save)? != original
                {
                    return Err("Sword skill save/load changed learned state or TP".into());
                }
                if self.frames < self.menu_frame + 8 {
                    return Ok(());
                }
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                Self::key(app, KeyCode::KeyP)?;
                self.change(Phase::SwordContinued);
            }
            Phase::SwordContinued => {
                if app.world_busy() {
                    return Ok(());
                }
                let original = self.sword_saved.clone().unwrap();
                if !state.paused
                    || state.snapshot(save.zone) != original
                    || state.battle.entries().iter().any(|e| {
                        matches!(
                            e.kind,
                            world_core::battle::Kind::Hit {
                                source: world_core::battle::Source::FastBlade,
                                ..
                            }
                        )
                    })
                {
                    return Err("Sword Continue changed state or replayed old impacts".into());
                }
                // A single-world package has no travel catalog; round-trip travel
                // is then covered only where a catalog exists (as RealTravelStart).
                if app
                    .worlds
                    .as_ref()
                    .is_some_and(|menu| menu.choices.len() > 1)
                {
                    Self::select_catalog_world(app, 1)?;
                    self.change(Phase::SwordTravel);
                } else {
                    self.note("fast_blade=fresh zero TP/study; genuine sword melee learned at proficiency5 once; redundant Guide choice retained knowledge; automatic sword melee earned1000+TP; visible5 button clicked; two actual impacts defeated60HP Scout, all TP spent at acceptance with ordinary outgoing TP returned per landed hit and one reward; repeat/terminal replay rejected; paused F5/F9 and eight frames exact; fresh-host Continue retained proficiency/knowledge/TP without replay; single-world package has no travel catalog".into());
                    self.sword_verified = true;
                    self.change(Phase::SparkSaved);
                }
            }
            Phase::SwordTravel => {
                if app.world_busy() {
                    return Ok(());
                }
                if !Self::same_character(
                    state.snapshot(save.zone),
                    self.sword_saved.clone().unwrap(),
                ) {
                    return Err("Sword proficiency/TP lost on travel".into());
                }
                Self::select_catalog_world(app, 0)?;
                self.change(Phase::SwordBack);
            }
            Phase::SwordBack => {
                if app.world_busy() {
                    return Ok(());
                }
                let original = self.sword_saved.clone().unwrap();
                let returned = state.snapshot(save.zone);
                if !state.paused
                    || !Self::same_character(returned.clone(), original.clone())
                    || returned.zone != original.zone
                    || returned.position != original.position
                    || returned.heading != original.heading
                    || returned.walked != original.walked
                    || returned.yaw != original.yaw
                    || returned.pitch != original.pitch
                    || returned.distance != original.distance
                    || returned.practice.is_some()
                {
                    return Err(format!("Sword return lost character/world visit or retained encounter: original{original:?} returned{returned:?}"));
                }
                self.note("fast_blade=fresh zero TP/study; genuine sword melee learned at proficiency5 once; redundant Guide choice retained knowledge; automatic sword melee earned1000+TP; visible5 button clicked; two actual impacts defeated60HP Scout, all TP spent at acceptance with ordinary outgoing TP returned per landed hit and one reward; repeat/terminal replay rejected; paused F5/F9 and eight frames exact; fresh-host Continue and round-trip travel retained proficiency/knowledge/TP without replay".into());
                self.sword_verified = true;
                self.change(Phase::SparkSaved);
            }
            Phase::GameMenuFrozen => {
                if !state.pause_menu_open()
                    || !state.paused
                    || state.snapshot(save.zone) != self.menu_saved.clone().unwrap()
                {
                    return Err("Game menu changed paused gameplay".into());
                }
                for key in [
                    KeyCode::KeyW,
                    KeyCode::Space,
                    KeyCode::Digit4,
                    KeyCode::KeyP,
                    KeyCode::F9,
                    KeyCode::F10,
                    KeyCode::KeyT,
                ] {
                    app.press_key(Some(key), false, Some("leak"));
                }
                app.press_key(Some(KeyCode::Enter), true, None);
                if self.frames >= self.menu_frame + 8 {
                    Self::key(app, KeyCode::Escape)?;
                    if !matches!(&app.mode, Some(Mode::Play {state, ..}) if !state.paused && !state.pause_menu_open())
                    {
                        return Err("Game menu did not restore unpaused play".into());
                    }
                    Self::key(app, KeyCode::Escape)?;
                    Self::key(app, KeyCode::ArrowDown)?;
                    // Submit through the ordinary dispatcher and return to the
                    // event loop before checking its eventual durable receipt.
                    if app.press_key(Some(KeyCode::Enter), false, None) != KeyAction::Handled {
                        return Err("Menu save unexpectedly exited at submission.".into());
                    }
                    self.menu_frame = self.frames;
                    self.menu_save_started = Some(Instant::now());
                    let Some(Mode::Play { state, save, .. }) = &app.mode else {
                        unreachable!()
                    };
                    self.menu_saved = Some(state.snapshot(save.zone));
                    self.change(Phase::GameMenuSaving);
                }
            }
            Phase::GameMenuSaving => {
                if !state.pause_menu_open()
                    || !state.paused
                    || state.snapshot(save.zone) != self.menu_saved.clone().unwrap()
                {
                    return Err("Pending menu save changed frozen gameplay.".into());
                }
                if state.saving() {
                    if self.frames == self.menu_frame + 1 {
                        self.capture = Some("game-menu-saving.png");
                    }
                    if !app.needs_continuous_redraw()
                        || !state
                            .interaction_lines()
                            .iter()
                            .any(|line| line.contains("Saving journey"))
                    {
                        return Err("Pending save lost its redraw or visible status.".into());
                    }
                    for key in [
                        KeyCode::F5,
                        KeyCode::F9,
                        KeyCode::Enter,
                        KeyCode::Escape,
                        KeyCode::KeyW,
                        KeyCode::F10,
                    ] {
                        if app.press_key(Some(key), false, None) != KeyAction::Handled {
                            return Err(
                                "Pending save accepted a duplicate operation or early exit.".into(),
                            );
                        }
                    }
                    if app.request_close() != KeyAction::Handled {
                        return Err("Pending save close request changed gameplay.".into());
                    }
                    let Some(Mode::Play { state, save, .. }) = &app.mode else {
                        unreachable!()
                    };
                    if state.snapshot(save.zone) != self.menu_saved.clone().unwrap() {
                        return Err("Pending save input changed gameplay.".into());
                    }
                    return Ok(());
                }
                let pending_frames = self.frames.saturating_sub(self.menu_frame + 1);
                let required = std::env::var("FFXI_REQUIRE_PENDING_SAVE_FRAMES")
                    .ok()
                    .map(|v| v.parse::<u64>())
                    .transpose()
                    .map_err(|e| e.to_string())?
                    .unwrap_or(0);
                if pending_frames < required {
                    return Err(format!("Pending-save presentation needs{required} frames, observed{pending_frames}."));
                }
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.saved_record(save)? != state.snapshot(save.zone)
                    || !state
                        .interaction_lines()
                        .iter()
                        .any(|line| line == "Journey saved.")
                {
                    return Err("Game menu Save did not commit the live journey".into());
                }
                let save_seconds = self
                    .menu_save_started
                    .take()
                    .ok_or("Pending save start missing")?
                    .elapsed()
                    .as_secs_f64();
                self.note(format!("pending_save=ordinary menu submission;{pending_frames} presented pending frames;{save_seconds:.3} seconds to confirmed receipt; frozen gameplay; duplicate F5/F9/Enter/Escape/world/movement and close gated; confirmed durable receipt"));
                self.capture = Some("game-menu-saved.png");
                self.change(Phase::GameMenuSaved);
            }
            Phase::GameMenuSaved => {
                if self.capture.is_some() {
                    return Ok(());
                }
                // Discard requires a distinct non-repeat confirmation; Escape cancels it.
                Self::key(app, KeyCode::ArrowDown)?;
                Self::key(app, KeyCode::ArrowDown)?;
                Self::key(app, KeyCode::Enter)?;
                app.press_key(Some(KeyCode::Enter), true, None);
                Self::key(app, KeyCode::Escape)?;
                Self::key(app, KeyCode::ArrowUp)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                self.menu_saved = Some(state.snapshot(save.zone));
                let path = state
                    .save_path()
                    .ok_or("game menu journal missing")?
                    .to_owned();
                let backup = self.output.join("game-menu-journal-backup");
                std::fs::rename(&path, &backup).map_err(|e| e.to_string())?;
                std::fs::create_dir(&path).map_err(|e| e.to_string())?;
                self.menu_backup = Some(backup);
                Self::key(app, KeyCode::Enter)?;
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if !state.pause_menu_open()
                    || state.snapshot(save.zone) != self.menu_saved.clone().unwrap()
                    || !state
                        .interaction_lines()
                        .iter()
                        .any(|line| line.contains("Save failed:"))
                {
                    return Err("Failed menu Save & Exit did not retain gameplay/error".into());
                }
                self.capture = Some("game-menu-save-error.png");
                self.change(Phase::GameMenuFailure);
            }
            Phase::GameMenuFailure => {
                if self.capture.is_some() {
                    return Ok(());
                }
                let path = state
                    .save_path()
                    .ok_or("game menu journal missing")?
                    .to_owned();
                std::fs::remove_dir(&path).map_err(|e| e.to_string())?;
                std::fs::rename(self.menu_backup.take().unwrap(), &path)
                    .map_err(|e| e.to_string())?;
                if Self::key_completed(app, KeyCode::Enter)? != KeyAction::Exit {
                    return Err("Retried Save & Exit did not request exit".into());
                }
                let Some(Mode::Play { state, save, .. }) = &app.mode else {
                    unreachable!()
                };
                if state.saved_record(save)? != state.snapshot(save.zone) {
                    return Err("Save & Exit requested exit without exact durable save".into());
                }
                self.note("game_menu=Escape/window close; manual pause retained; automatic pause/resume; eight blocked held/repeat frames; real Save; discard confirmation/cancel; failed Save & Exit kept session/state; restored storage retry committed exact snapshot before requesting exit".into());
                if !self.pending_save_only && self.creature_motions.iter().any(|seen| *seen) {
                    if self.creature_motions != [true; 4] {
                        return Err(format!(
                            "creature motion coverage incomplete: {:?}",
                            self.creature_motions
                        ));
                    }
                    self.note("creature=Rival distinct rig; idle/move/strike/downed observed through native route; defeated body stays presented while authority targeting/collision remains removed".into());
                }
                self.done = true;
                self.report("PASS")?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guard_proof_uses_real_impacts_before_and_after_renderer_delay() {
        use world_core::{
            battle::{Entry, Kind, Source},
            brace::Brace,
            practice::{Opponent, Round},
        };
        let mut round = Round::for_opponent(Opponent::Rival, 86);
        for _ in 0..66 {
            round.tick_events(true, false);
        }
        round.validate().unwrap();
        let mut brace = Brace {
            active: 45,
            cooldown: 180,
        };
        let before = GuardFrame {
            tick: 100,
            hp: 86,
            brace,
            round: Some(round),
        };
        let mut entries = std::collections::VecDeque::new();
        for tick in 101..=220 {
            for strike in round
                .tick_events(true, brace.active > 0)
                .into_iter()
                .flatten()
            {
                entries.push_back(Entry {
                    presentation: None,
                    sequence: entries.len() as u64,
                    tick,
                    kind: Kind::Hit {
                        opponent: round.opponent,
                        outgoing: strike.outgoing,
                        amount: strike.amount,
                        source: Source::Strike,
                        braced: strike.braced,
                    },
                });
            }
            brace.tick();
            let after = GuardFrame {
                tick,
                hp: round.player_hp,
                brace,
                round: Some(round),
            };
            let proof = guard_impact(before, after, &entries).unwrap();
            if tick < 109 {
                assert!(proof.is_none());
            } else {
                assert_eq!(proof.unwrap().0, 109);
            }
        }
        let after = GuardFrame {
            tick: 220,
            hp: round.player_hp,
            brace,
            round: Some(round),
        };
        assert_eq!((after.hp, after.brace.active, entries.len()), (65, 0, 2));
        assert_eq!(
            guard_impact(before, after, &entries).unwrap(),
            Some((109, 2))
        );
        let mut wrong = after;
        wrong.hp += 1;
        assert!(guard_impact(before, wrong, &entries).is_err());
        let mut wrong = after;
        wrong.brace.cooldown += 1;
        assert!(guard_impact(before, wrong, &entries).is_err());
        let mut missing = entries.clone();
        missing.pop_front();
        assert!(guard_impact(before, after, &missing).is_err());
        let mut wrong = entries.clone();
        wrong[0].tick += 1;
        assert!(guard_impact(before, after, &wrong).is_err());
        let mut wrong = entries.clone();
        if let Kind::Hit { braced, .. } = &mut wrong[0].kind {
            *braced = false;
        }
        assert!(guard_impact(before, after, &wrong).is_err());
        let mut wrong = entries.clone();
        if let Kind::Hit { amount, .. } = &mut wrong[0].kind {
            *amount = 14;
        }
        assert!(guard_impact(before, after, &wrong).is_err());
    }
    #[test]
    fn live_menu_resource_check_accepts_only_exact_passive_regeneration() {
        let mut before = world_core::magic::Magic::default();
        before.mana = 10;
        before.cooldown = 2;
        let mut record = before.encode();
        record[6..8].copy_from_slice(&119u16.to_le_bytes());
        let before = world_core::magic::Magic::decode(&record).unwrap();
        record[..2].copy_from_slice(&11u16.to_le_bytes());
        record[4..6].copy_from_slice(&1u16.to_le_bytes());
        record[6..8].copy_from_slice(&0u16.to_le_bytes());
        let after = world_core::magic::Magic::decode(&record).unwrap();
        assert!(passive_magic_matches(before, before, 0, 40));
        assert!(passive_magic_matches(before, after, 1, 40));
        assert!(!passive_magic_matches(before, after, 0, 40));
        let mut changed = after;
        changed.mana = 12;
        assert!(!passive_magic_matches(before, changed, 1, 40));
        record[6..8].copy_from_slice(&1u16.to_le_bytes());
        let changed = world_core::magic::Magic::decode(&record).unwrap();
        assert!(!passive_magic_matches(before, changed, 1, 40));
        let mut changed = after;
        changed.event = world_core::magic::Event::Interrupted;
        assert!(!passive_magic_matches(before, changed, 1, 40));
        assert!(!passive_magic_matches(before, after, 121, 40));
    }
    #[test]
    fn verification_refuses_existing_profile_directory_without_changing_it() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-native-check-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut check = Check::create(&root).unwrap();
        let profile = root.join("profile");
        std::fs::create_dir(&profile).unwrap();
        std::fs::write(profile.join("sentinel"), b"existing character").unwrap();
        let report = std::fs::read(root.join("report.txt")).unwrap();
        assert!(Check::create(&root).is_err());
        assert_eq!(std::fs::read(root.join("report.txt")).unwrap(), report);
        assert_eq!(
            std::fs::read(profile.join("sentinel")).unwrap(),
            b"existing character"
        );
        check.fail("window closed before route completed");
        assert!(check.done);
        let report = std::fs::read_to_string(root.join("report.txt")).unwrap();
        assert!(report.starts_with("FAIL\n"));
        assert!(report.contains("window closed before route completed"));
        std::fs::remove_dir_all(root).unwrap();
    }
}
