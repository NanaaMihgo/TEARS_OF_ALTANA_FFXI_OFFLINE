//! Exploration presentation and host adapter to shared command-driven authority.
//! Presentation loads an owned character when available;
//! the authored avatar remains a fallback for standalone zone diagnostics.
use crate::geography::compass;
mod weather_save;
use weather_save::SaveRequest;
mod abilities;
mod admitted_jobs;
mod bard;
mod beastmaster;
#[cfg(test)]
mod corpse_owned_capture;
mod dragoon;
mod emotes;
#[cfg(test)]
mod fenrir_owned_capture;
#[cfg(test)]
mod fire_restore_acceptance;
mod preferences;
pub use preferences::{ConfigAction, LayoutRequest};
#[cfg(test)]
mod equipment_help_tests;
mod field_hud;
mod holla_retreat;
#[cfg(test)]
pub(crate) use field_hud::append_field_companions as test_field_companions;
mod companion_gear;
mod countdown;
pub mod follow_camera;
mod gear;
#[cfg(test)]
mod hud_owned_capture;
mod items;
mod job_points;
pub mod tick_lerp;
// re876: the Synthesis menu.
mod downed;
mod kazham;
mod maat;
mod martial_jobs;
mod merits;
#[cfg(test)]
pub(crate) mod message_census;
pub mod mog_house;
mod mog_room;
mod notices;
mod party;
mod party_abilities;
mod pet_gauge;
mod pets;
mod puppetmaster;
mod puppetmaster_auxiliary;
mod puppetmaster_gear_effects;
mod puppetmaster_stringing;
pub mod quest_guide;
mod ranger;
mod samurai;
mod shop;
mod skillchains;
pub mod slide;
// re895: the target-lock view and the target cursor's glide.
#[cfg(test)]
mod stone_owned_capture;
mod storage;
mod sub_target;
mod synthesis;
pub mod target_view;
mod trade;
// The treasure pool window.
mod treasure;
// The list windows (Currencies, Key Items, ...), equipment sets and the text
// commands that answer in the log.
mod books;
mod gear_sets;
mod text_commands;
// re878: the Fishing menu, the line and the fight.
mod fishing;
mod follow;
// The macro palette: its keys, the chat line's action commands, its window.
mod macro_play;
mod warp;
pub use field_hud::hotbar::store_path as hotbar_store_path;
pub use field_hud::hotbar::{slot_digit as hotbar_slot_digit, SETS as HOTBAR_SETS};
pub use sub_target::Candidate as SubCandidate;
mod summoner;
pub mod targeting;
mod traits;
/// re823: the Magic menu's Trust list.
mod trust;
pub(crate) use trust::seat_labels;
mod weapon_skills;
use engine::mesh::MeshData;
use glam::{Mat4, Vec2, Vec3};
use std::sync::Arc;
use winit::keyboard::KeyCode;
#[cfg(test)]
use world_core::authority::Checkpoint;
use world_core::authority::{Authority, Command, State};
use world_core::collision::CollisionWorld;
use world_core::interaction::{Conversation, Npc};
#[cfg(test)]
use world_core::journey::{Journey, GUIDE, SCOUT};
use world_host::transport::Client;

/// re728 first person: the original's focal value 280 (about 69 degrees) ...
pub const FIRST_PERSON_FOCAL: f32 = 280.;
/// ... the eye at this fraction of the model height (engine-authored) ...
pub const FIRST_PERSON_EYE: f32 = 0.92;
/// ... turning at the original's 2 degrees per tick per unit of side input ...
pub const FIRST_PERSON_TURN: f32 = 2. * 60. * std::f32::consts::PI / 180.;
/// ... the mouse tilting it within this of level (engine-authored; the
/// camera keys and stick look around instead, see
/// [`follow_camera::head_look`]).
pub const FIRST_PERSON_PITCH: f32 = 1.3;

/// Model height used until the player's own bounds are known: our authored
/// look-at height 1.15 = 0.6 × this (stage G1 keeps that standing view).
pub const DEFAULT_MODEL_HEIGHT: f32 = 1.15 / follow_camera::LOOK_HEIGHT;
/// The client holds a mounted actor's height at 2.5 when it places the
/// free camera's look-at point.
pub const MOUNTED_LOOK_SPAN: f32 = 2.5;

/// How much higher a rider's body of `model_height` (sized by
/// `player_scale`) is than on foot, when its hips ride `hips` above the
/// ground in its riding clip (the body's own units). ENGINE: the standing
/// hips are taken as half the model height.
pub fn ride_lift(hips: Option<f32>, player_scale: f32, model_height: f32) -> f32 {
    hips.filter(|h| h.is_finite() && *h > 0.)
        .map(|hips| hips * player_scale - 0.5 * model_height)
        .filter(|lift| lift.is_finite())
        .map_or(0., |lift| lift.max(0.))
}

/// The free camera's look-at height over a rider: 0.6 of its height in
/// the saddle, that height held at [`MOUNTED_LOOK_SPAN`].
pub fn mounted_look_height(model_height: f32, lift: f32) -> f32 {
    follow_camera::LOOK_HEIGHT * (model_height + lift).min(MOUNTED_LOOK_SPAN)
}

#[derive(Debug, PartialEq, Eq)]
pub enum KeyAction {
    Ignored,
    Handled,
    Exit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudContext {
    World,
    Dialogue,
    Inventory,
    Shop,
    Career,
    Journal,
    Help,
    PauseMenu,
}

struct PauseMenu {
    selected: usize,
    resume: bool,
    confirm_exit: bool,
    confirm_retreat: Option<u64>,
    retreat_yes: bool,
    message: Option<String>,
    error_detail: Option<String>,
}
struct Saving {
    request: SaveRequest,
    weather_omitted: bool,
    exit: bool,
    title: bool,
    menu: bool,
    /// An automatic save: it says nothing when it succeeds.
    auto: bool,
}

/// A world clock that moved this far between two frames (a minute) is another
/// journey's.
const AUTOSAVE_CLOCK_JUMP: u64 = 60 * 60;

pub struct PlayState {
    authority: Client,
    /// The drawn heights of spots bodies stand at.
    ramps: crate::ramps::Ramps,
    debug_tools: bool,
    /// The large map is open (`/map`, Shift+F2; `crate::area_map`).
    pub(crate) area_map_open: bool,
    /// Its Wide Scan list is open (`/widescan`).
    pub(crate) wide_scan_open: bool,
    /// Whom the player picked from it; the maps mark them until they are
    /// gone.
    pub(crate) scanned: Option<u32>,
    /// The area `/debug warp` asked for, until the app takes it.
    debug_warp: Option<String>,
    #[cfg(test)]
    storage: Option<crate::save::SaveStore>,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    /// The field's message line (a result, a refusal, a status). re885:
    /// every write goes through [`Self::set_notice`]; it passes (see
    /// `notices`).
    notice: Option<String>,
    /// re885: bumped by every [`Self::set_notice`], so a repeated line
    /// is seen as new.
    notice_serial: u64,
    /// The notice's words stand in the battle log already.
    notice_logged: bool,
    /// The synthesis last made: its recipe and its crystal.
    last_synthesis: Option<(u32, u16)>,
    /// re885: the shown notice's life (when it goes, the window it
    /// belongs to).
    notice_life: Option<notices::Life>,
    /// re885: passed notices, kept in the log.
    system_log: std::collections::VecDeque<notices::Line>,
    chat: crate::chat::Editor,
    /// The chat line was opened from the battle log, which comes back when
    /// it closes without a word said.
    chat_from_battle: bool,
    /// The host tick the player was last told that a swing waits for them
    /// to face the target.
    facing_told: Option<u64>,
    battle_view: bool,
    battle_scroll: usize,
    active: Option<bool>,
    inventory_open: bool,
    kazham_confirmation: bool,
    /// re751: the selected row of an open warp menu.
    warp_selected: u16,
    /// A Grounds Tome that also serves its area shows that page
    /// (`play/warp.rs`), not its training regimes.
    book_services: bool,
    items: Option<items::Menu>,
    storage_menu: Option<storage::Menu>,
    /// re775: the drawn Mog House room (presentation) and its moogle's
    /// open menu row.
    room: Option<mog_house::Room>,
    room_menu: Option<u16>,
    /// The page of that menu (furniture, flowerpots, delivery box).
    room_page: mog_room::Page,
    /// The routine the room moogle plays next (`asset_cache::mog_moogle`).
    pub moogle_cue: std::cell::Cell<Option<[u8; 4]>>,
    /// The row of the open item list (items, storage, shop) that was selected
    /// last ([`Self::list_row`]).
    list_spot: std::cell::Cell<usize>,
    /// The last word of the account bank shown (`account_bank::View::note`).
    bank_note: u32,
    /// The equipment screen's numbers ([`gear::numbers`]).
    gear_numbers: std::cell::RefCell<Option<(gear::numbers::Key, gear::numbers::Numbers)>>,
    /// re794: the open merit menu (Abilities panel, N).
    merit_menu: Option<merits::MeritMenu>,
    /// re799: the open job point menu (Abilities panel or merit menu, O).
    job_point_menu: Option<job_points::JobPointMenu>,
    /// re876: the Synthesis menu.
    synthesis_menu: Option<synthesis::SynthesisMenu>,
    /// The treasure pool window's selected row.
    treasure_menu: Option<u16>,
    /// A synthesis the host resolved that the show has not taken yet.
    synthesis_shown: Option<crate::synth_show::Request>,
    /// The item last used, until it is shown (`item_show`).
    item_used: Option<crate::item_show::Used>,
    /// That synthesis's log lines and notice, which the show may hold
    /// until its result (`synthesis::ResultLines`).
    synthesis_result: Option<synthesis::ResultLines>,
    /// The serial of the last synthesis taken up (`CraftSession::made`).
    synthesis_seen: Option<u64>,
    /// The trade window (the main menu's Trade).
    trade_menu: Option<trade::TradeMenu>,
    /// re878: the Fishing menu, the line out or the fight, and the
    /// zone's drawn water (triangles; empty when it draws none).
    fishing_menu: Option<fishing::FishingMenu>,
    fishing_view: Option<fishing::FishView>,
    /// re922: the Fishing menu's own status (the last line a menu choice
    /// pushed to the log; the log already holds it, so it is no notice).
    fishing_said: Option<String>,
    fishing_water: Vec<[glam::Vec3; 3]>,
    /// re882: the fishing routine the body shows (cast, bite, fight,
    /// result) and the rod drawn with it.
    fishing_show: Option<fishing::FishShow>,
    shop_menu: shop::Menu,
    equipment_choice: Option<world_core::inventory::Item>,
    gear_slot: world_core::loadout::Slot,
    gear_help_open: bool,
    /// re732: the owned equipment screen's candidate list has the cursor.
    gear_list: bool,
    /// re732: the owned item records (names, icons, sort keys).
    item_art: Option<Arc<ui::items::ItemArt>>,
    /// re732: the owned item list shows the auto-sorted order (session
    /// presentation only; the bag's stored order is unchanged).
    item_sorted: bool,
    /// re732: clock tick of the last item-window focus change.
    item_focus_tick: u64,
    career_choice: Option<usize>,
    magic_target: u8,
    /// The sub-target being chosen (stage S3j), presentation-only state.
    sub_target: Option<sub_target::SubTarget>,
    skills_open: bool,
    skills_page: u8,
    ability_choice: Option<u16>,
    weapon_skill_choice: Option<world_core::weapon_skills::Id>,
    skillchains_open: bool,
    maat_trials_open: bool,
    party_ability_choice: Option<world_core::party_abilities::Ability>,
    party_ability_friend: Option<world_core::party::Member>,
    support_menu: bool,
    journal_page: Option<usize>,
    party_choice: Option<u8>,
    party_medicine: usize,
    /// re875: the Party window's character companion whose own equipment
    /// the equipment screen shows (`companion_gear`), else the player's.
    companion_gear: Option<companion_gear::CompanionGear>,
    /// re875: bumped on every companion equipment change, so the seat's
    /// body is dressed again (`companion_look_key`).
    companion_looks: u32,
    help_open: bool,
    pause_menu: Option<PauseMenu>,
    camera_lock: Option<u32>,
    /// The movement intent last sent to the host (camera-relative).
    sent_input: Vec2,
    /// re719 Settings: the Tab / sub-target selection order.
    pub auto_target: targeting::AutoTarget,
    /// Settings: which of the two orders applies (`Classic` uses
    /// `auto_target`, `Modern` weighs distance against the view).
    pub target_system: targeting::TargetSystem,
    /// Settings: how far Tab and `<st>` reach for a target, in units.
    pub target_range: f32,
    /// Settings: whether Tab / Shift+Tab also lock the camera on the target
    /// they take (on by default).
    pub tab_lock: bool,
    /// The camera of the frame last drawn (view and projection): Tab steps
    /// through what it shows. `None` without a drawn frame.
    pub drawn_view: Option<glam::Mat4>,
    /// Settings > Interface: a monster's level beside its name.
    pub enemy_levels: bool,
    /// The order Tab is stepping through and the tick of its last press:
    /// kept while the presses follow one another, so that the camera
    /// turning onto each target does not reshuffle the rest.
    tab_cycle: Option<(Vec<u32>, u64)>,
    /// Stage G1 presentation camera (look-at lag, focal value, recentre).
    camera_rig: follow_camera::Rig,
    /// re895: the target-lock view drawn from the drawn positions.
    lock_view: target_view::LockView,
    /// re895: seconds of camera frames (the target cursor's glide clock).
    view_clock: f64,
    /// re880: the drawn player between host ticks (fed by the real-time
    /// host path; test stepping draws the host position).
    drawn: tick_lerp::Presenter,
    /// re880: the wall clock the drawn player's tick times are read on.
    #[cfg_attr(test, allow(dead_code))]
    drawn_epoch: std::time::Instant,
    /// The last wall slide asked for ([`slide::Last`]).
    last_slide: slide::Last,
    /// re728 Settings: auto-recentre, smoothing and rest zoom.
    camera_prefs: follow_camera::Prefs,
    /// re728: the original's first-person view (Num5), with its own look
    /// pitch (+ looks down) from the mouse. Presentation only; never saved.
    first_person: Option<f32>,
    /// First person: the original's head-look (x yaw, y pitch; + looks left
    /// and up) the camera keys and stick give, easing back when released.
    first_person_look: Vec2,
    /// Player model height (feet to top) the look-at point is taken from.
    model_height: f32,
    /// The appearance `model_height` was measured from.
    model_height_of: Option<world_core::appearance::Appearance>,
    /// The look (face, hair, size) `model_height` was measured with.
    model_height_look: Option<world_core::appearance::Look>,
    /// Uniform root scale of the player's size over the body as built
    /// (1 at medium). Presentation only: collision and rules are unchanged.
    player_scale: f32,
    /// The rider's hips above the ground in its riding clip (the body's
    /// own units), while the body is drawn on the mount
    /// ([`Self::set_ride_seat`]).
    ride_seat: Option<f32>,
    /// The character name the original battle messages write.
    log_name: Option<String>,
    /// re721: the character's body takes the feminine pronoun (the parry
    /// and shield-block lines' "his/her").
    log_female: bool,
    /// The names of the pets the log has seen (newest last): a pet's hit
    /// keeps its pet's name after the pet is gone (`pet_gauge`).
    pet_names: Vec<(world_core::pets::Recipient, (String, bool))>,
    saving: Option<Saving>,
    weather_checkpoint_enabled: bool,
    saved_exit: bool,
    saved_title: bool,
    preferences: preferences::Preferences,
    loading: Option<world_host::transport::PendingLoad>,
    /// Front end S4f: the owned field HUD's menus, log focus and requests.
    hud_nav: field_hud::HudNav,
    /// re820: the Modern interface's hotbar (viewer-side, per character).
    hotbar: field_hud::hotbar::Hotbar,
    /// Manual saves wait until the character rests (a setting).
    save_resting: bool,
    /// Host ticks between automatic saves (a setting; 0: none).
    autosave_every: u64,
    /// The host tick the last save (of any kind) was asked for.
    autosave_from: Option<u64>,
    /// The world clock when [`PlayState::autosave`] last looked.
    autosave_seen: u64,
    /// The log's colours (a setting; plain until the app sets them).
    log_colours: viewer::log_colours::Colours,
    /// The macro palette (viewer-side, per character), the running macro
    /// and the macro window.
    macros: macro_play::Macros,
    /// The Tutorial window and the quest tracker.
    guide: quest_guide::QuestGuide,
    /// `/follow`, `<lastst>` (viewer-side, never saved).
    targets: follow::Targets,
    /// Equipment sets, and the list windows with what is chosen in them
    /// (viewer-side files, never saved with the world).
    gear_sets: gear_sets::GearSets,
    /// The next frame is kept as a picture (`crate::screenshot`).
    pub screenshot: bool,
    books: books::Books,
    /// Gate E1: the player's event pose while a cutscene plays
    /// (presentation only; the authority's position is unchanged).
    pub event_pose: Option<(Vec3, f32)>,
    /// re750: an event plays, so the town residents do not stream
    /// (`State::town_residents`); see `event_set_aside` for whose bodies
    /// stand aside.
    pub residents_parked: bool,
    /// The town residents the running event names (its cast) whose field
    /// bodies stand aside while it plays, because the event draws its own
    /// actor for each: neither drawn nor named. Every other resident stays
    /// in the field; the event's own presentation mode (op 0x38) decides
    /// whether a staged scene hides it (`set_aside_event_cast`).
    pub event_set_aside: std::collections::HashSet<u32>,
    /// re763: the town residents whose bodies presentation holds (the
    /// nearest within the room the area's actor bound leaves,
    /// `resident_stream`); every other resident is neither drawn nor named.
    pub streamed_residents: std::collections::HashSet<u32>,
    /// re772: the field spawns whose bodies stream by distance
    /// (`resident_stream::Hostiles`), and those that hold a body now; a
    /// streamed field spawn without one is neither drawn nor named.
    pub field_streaming: std::collections::HashSet<u32>,
    pub streamed_field: std::collections::HashSet<u32>,
    /// Settings > Graphics > Draw distance: how far from the player
    /// streamed residents and field spawns are drawn, in units.
    pub draw_range: f32,
    /// How far each streamed actor has faded in, 0 (not drawn) to 1 (drawn
    /// whole); see [`step_presence`]. An actor that does not stream is
    /// always whole.
    pub presence: std::collections::HashMap<u32, f32>,
    /// The appearing fades (`pop0`) of actors back from a defeat
    /// ([`crate::combat_presence::Appearing`]).
    pub appearing: crate::combat_presence::Appearing,
    /// Knockbacks being drawn (scheduler op 0x5E,
    /// [`crate::combat_presence::Knockbacks`]); presentation only.
    pub knockback: crate::combat_presence::Knockbacks,
    /// re757: the town resident whose own owned event plays because the
    /// player talked to it: it stays in the field and is the event's actor
    /// at its field spot. Presentation only.
    pub talking_resident: Option<u32>,
    /// re757: the owned line a talked-to resident says (actor, text), shown
    /// in place of its engine page while that conversation is open.
    /// Presentation only.
    pub resident_line: Option<(u32, String)>,
    /// re711: accepted job-ability uses awaiting their owned presentation
    /// (`world_core::ability_effects`), drained by the effects each frame.
    ability_uses: Vec<AbilityUse>,
    /// re796: the newest battle-feed sequence read for released Geomancy
    /// and Foil casts (their magic effect presents at release).
    expansion_seen: Option<u64>,
    /// Melee results held until their blow lands (`result_hold`);
    /// presentation only.
    result_hold: crate::result_hold::Hold,
}
/// re711: one accepted job-ability use: the owned client ability id, the
/// host tick it was accepted at and its target (`None`: the user).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbilityUse {
    pub client: u16,
    /// re753: the action-effects key presented (the row's variant for the
    /// user's weapons).
    pub key: (u8, u16),
    pub tick: u64,
    pub target: Option<u32>,
}
// Presentation can inspect authority state but cannot mutate it through deref.
/// A Geomancy spell or Foil being cast at tick `now`: its retail id and the
/// ticks left.
fn geomancy_cast(cast: world_core::expansion_runtime::Casting, now: u64) -> Option<(u16, u16)> {
    use world_core::expansion_runtime::Intent;
    let id = match cast.intent {
        Intent::Cast(index) => world_core::geomancy::spell(index)?.id,
        Intent::Foil => world_core::rune_fencer::FOIL_SPELL,
        Intent::Ability(_) | Intent::Rune(_) => return None,
    };
    let left = cast.ready_at.saturating_sub(now);
    Some((id, left.min(u64::from(u16::MAX)) as u16))
}
#[cfg(test)]
#[test]
fn a_geomancy_cast_tells_its_spell_and_time_left() {
    use world_core::expansion_runtime::{Casting, Intent};
    let cast = |intent| Casting {
        intent,
        ready_at: 100,
        target: None,
        mp: 0,
    };
    let id = world_core::geomancy::spell(0).unwrap().id;
    assert_eq!(geomancy_cast(cast(Intent::Cast(0)), 40), Some((id, 60)));
    assert_eq!(geomancy_cast(cast(Intent::Foil), 120), Some((840, 0)));
}

impl std::ops::Deref for PlayState {
    type Target = State;
    fn deref(&self) -> &State {
        self.authority.state().expect("world client snapshot")
    }
}
/// How long after a press of Tab the next one still steps through the same
/// order (ENGINE-AUTHORED: three seconds of host ticks).
const TAB_CYCLE_TICKS: u64 = 180;

impl PlayState {
    /// The battle feed as presented: every host entry up to the first one
    /// still held until its blow lands (`result_hold`). Before the hold has
    /// run (checks and tests that step the host) it is the host feed.
    pub fn shown_battle(&self) -> &std::collections::VecDeque<world_core::battle::Entry> {
        if self.result_hold.primed() {
            self.result_hold.shown()
        } else {
            self.battle.entries()
        }
    }
    /// The host feed's entries the hold has not taken in yet.
    pub fn new_results(&self) -> impl Iterator<Item = &world_core::battle::Entry> {
        let seen = self.result_hold.seen();
        self.battle
            .entries()
            .iter()
            .filter(move |e| seen.is_none_or(|s| e.sequence > s))
    }
    /// Take the host feed's new results into the hold and show those whose
    /// blow has landed (`result_hold`).
    pub fn update_result_hold(&mut self, inputs: crate::result_hold::Inputs<'_>) {
        if let Some(state) = self.authority.state() {
            self.result_hold.update(state.battle.entries(), inputs);
        }
    }
    /// The player's HP as shown: the host's with the held results' damage
    /// added back.
    pub fn shown_player_hp(&self) -> u16 {
        crate::result_hold::shown_hp(
            self.health.hp,
            self.result_hold.held_player_damage(),
            self.resource_caps().hp,
        )
    }
    /// A round's HP as shown (player, monster): the host's with the held
    /// results' damage added back.
    pub fn shown_round_hp(&self, round: &world_core::practice::Round) -> (u16, u16) {
        (
            crate::result_hold::shown_hp(
                round.player_hp,
                self.result_hold.held_player_damage(),
                self.resource_caps().hp,
            ),
            crate::result_hold::shown_hp(
                round.enemy_hp,
                self.result_hold.held_enemy_damage(round.opponent.npc_id()),
                round.max_hp(),
            ),
        )
    }
    /// How much later than the host monster `id`'s defeat is shown, `None`
    /// while it is still held (`result_hold`).
    pub fn shown_death_lag(&self, id: u32) -> Option<u64> {
        self.result_hold.death_lag(id)
    }
    /// re757: the text the open conversation shows: a talked-to resident's
    /// owned line in place of its engine page.
    pub fn resident_text<'a>(&'a self, page: &'a str) -> &'a str {
        match &self.resident_line {
            Some((actor, line)) if self.conversation.npc_id() == Some(*actor) => line,
            _ => page,
        }
    }

    /// re757: whether presentation keeps town resident `id` out of an event
    /// (every resident but the one whose own talk event plays).
    pub fn resident_set_aside(&self, id: u32) -> bool {
        self.town_residents.contains(&id) && self.talking_resident != Some(id)
    }

    #[cfg(test)]
    pub fn new(mesh: &MeshData) -> Result<Self, String> {
        let authority = Self::build_authority(mesh)?;
        Ok(Self::from_client(Client::diagnostic(authority)?, None))
    }
    #[cfg(test)]
    pub fn connect(
        mesh: &MeshData,
        root: std::path::PathBuf,
        store: crate::save::SaveStore,
    ) -> Result<(Self, crate::session::Session), String> {
        #[cfg(test)]
        let client = Client::fixture(Self::build_authority(mesh)?, root, store.clone())?;
        #[cfg(not(test))]
        let client = Client::spawn(Self::build_authority(mesh)?, root, store.clone())?;
        let mut session = crate::session::Session::connected(client.clone());
        session.diagnostic_training_start();
        Ok((Self::from_client(client, Some(store)), session))
    }
    #[cfg(test)]
    pub fn connect_shared(
        mesh: &MeshData,
        root: std::path::PathBuf,
        store: crate::save::SaveStore,
    ) -> Result<(Self, crate::session::Session), String> {
        Self::connect_shared_authority(Self::build_authority(mesh)?, root, store)
    }
    #[cfg(test)]
    pub(crate) fn connect_shared_authority(
        authority: Authority,
        root: std::path::PathBuf,
        store: crate::save::SaveStore,
    ) -> Result<(Self, crate::session::Session), String> {
        Self::connect_shared_configured(
            authority,
            root,
            store,
            Arc::new(world_host::connections::Graph::default()),
        )
    }
    #[cfg(test)]
    pub(crate) fn connect_shared_configured(
        authority: Authority,
        root: std::path::PathBuf,
        store: crate::save::SaveStore,
        connections: Arc<world_host::connections::Graph>,
    ) -> Result<(Self, crate::session::Session), String> {
        Self::connect_shared_presented(authority, root, store, connections, None)
    }
    pub(crate) fn connect_shared_presented(
        authority: Authority,
        root: std::path::PathBuf,
        store: crate::save::SaveStore,
        connections: Arc<world_host::connections::Graph>,
        capabilities: Option<world_core::appearance::PresentationCapabilities>,
    ) -> Result<(Self, crate::session::Session), String> {
        let selection = world_core::WorldSelection::ordinary(store.zone);
        Self::connect_shared_presented_selected(
            authority,
            root,
            store,
            connections,
            capabilities,
            selection,
        )
    }
    pub(crate) fn connect_shared_presented_selected(
        authority: Authority,
        root: std::path::PathBuf,
        store: crate::save::SaveStore,
        connections: Arc<world_host::connections::Graph>,
        capabilities: Option<world_core::appearance::PresentationCapabilities>,
        selection: world_core::WorldSelection,
    ) -> Result<(Self, crate::session::Session), String> {
        selection.validate()?;
        if selection.scene != store.zone {
            return Err("Prepared selection and save terrain differ".into());
        }
        let campaign = match std::env::var("FFXI_CAMPAIGN") {
            Ok(name) => Some(world_core::campaign::Campaign::parse(&name)?),
            Err(std::env::VarError::NotPresent) => None,
            Err(_) => return Err("FFXI_CAMPAIGN must be UTF-8.".into()),
        };
        let race_readiness = if authority.state().attributes_available
            && authority.state().race_attributes_available
        {
            Some(world_core::race_attributes::Readiness::from_source(
                store.zone,
                if authority.state().race_attribute_revision == 2 {
                    world_core::race_attributes::SOURCE_V2
                } else {
                    world_core::race_attributes::SOURCE
                },
            )?)
        } else {
            None
        };
        let client = Client::shared_with_campaign_admitted_selected(
            authority,
            root,
            store.clone(),
            connections,
            !cfg!(test),
            campaign,
            capabilities,
            race_readiness,
            selection,
        )?;
        let session = crate::session::Session::connected(client.clone());
        Ok((Self::from_client(client, Some(store)), session))
    }
    /// Compatibility wrapper for ordinary-world transaction fixtures.
    #[cfg(test)]
    pub fn begin_enter_prepared(
        &mut self,
        prepared: &mut Self,
        store: crate::save::SaveStore,
        restore: bool,
        exit: Option<world_host::connections::Exit>,
    ) -> Result<world_host::transport::PendingTravel, String> {
        let selection = world_core::WorldSelection::ordinary(store.zone);
        self.begin_enter_prepared_selected(prepared, store, restore, exit, selection)
    }
    pub fn begin_enter_prepared_selected(
        &mut self,
        prepared: &mut Self,
        store: crate::save::SaveStore,
        restore: bool,
        exit: Option<world_host::connections::Exit>,
        selection: world_core::WorldSelection,
    ) -> Result<world_host::transport::PendingTravel, String> {
        selection.validate()?;
        if selection.scene != store.zone {
            return Err("Prepared travel selection and terrain differ".into());
        }
        let caps = prepared.authority.presentation_capabilities().cloned();
        let race_readiness = prepared.authority.race_readiness().copied();
        let receipt = caps
            .as_ref()
            .map(|caps| {
                let profile = self
                    .authority
                    .entry()
                    .profile
                    .as_ref()
                    .ok_or("Prepared travel requires an immutable character")?;
                let race = profile.appearance.stat_race();
                if race != world_core::attributes::Race::Hume {
                    race_readiness
                        .ok_or("Prepared appearance requires race policy readiness")?
                        .require(caps.scene(), race)?;
                }
                if race != world_core::attributes::Race::Hume
                    || self.party_battle.race_attributes.enabled()
                {
                    let state = prepared
                        .authority
                        .state()
                        .ok_or("Prepared world has no state")?;
                    if !state.attributes_available
                        || !state.race_attributes_available
                        || state.race_attribute_revision.max(1)
                            < world_core::race_attributes::revision_for(race)
                    {
                        return Err("Prepared world lacks the saved race attribute policy".into());
                    }
                }
                caps.require(profile.identity(), profile.appearance)
            })
            .transpose()?;
        let destination = prepared.authority.take_prepared()?;
        if let (Some(caps), Some(receipt)) = (caps, receipt) {
            let destination = world_host::transport::PreparedWorld::new_selected(
                destination,
                caps,
                receipt,
                race_readiness,
                selection,
            )?;
            if restore {
                return self
                    .authority
                    .begin_restore_world_presented(destination, store);
            }
            let camera = crate::save::Camera {
                yaw: self.yaw,
                pitch: self.pitch,
                distance: self.distance,
            };
            return if self.pending_home().is_some() {
                self.authority
                    .begin_return_home_presented(destination, store, camera)
            } else if self.pending_world_selection().is_some() || self.pending_service().is_some() {
                self.authority
                    .begin_service_travel_presented(destination, store, camera)
            } else if let Some(exit) = exit {
                self.authority
                    .begin_cross_world_presented(exit, destination, store, camera)
            } else {
                self.authority
                    .begin_travel_presented(destination, store, camera)
            };
        }
        if restore {
            self.authority
                .begin_restore_world_selected(destination, store, selection)
        } else {
            let camera = crate::save::Camera {
                yaw: self.yaw,
                pitch: self.pitch,
                distance: self.distance,
            };
            if self.pending_home().is_some() {
                self.authority.begin_return_home(destination, store, camera)
            } else if self.pending_world_selection().is_some() || self.pending_service().is_some() {
                self.authority
                    .begin_service_travel_selected(destination, store, camera, selection)
            } else if let Some(exit) = exit {
                self.authority
                    .begin_cross_world(exit, destination, store, camera)
            } else {
                self.authority.begin_travel(destination, store, camera)
            }
        }
    }
    pub fn poll_enter_prepared(
        &mut self,
        request: &mut world_host::transport::PendingTravel,
        store: crate::save::SaveStore,
    ) -> Option<Result<(Self, crate::session::Session), String>> {
        request.poll(&mut self.authority).map(|result| {
            result.map(|camera| {
                let mut next = Self::from_client(self.authority.clone(), Some(store));
                next.yaw = camera.yaw;
                next.pitch = camera.pitch;
                next.distance = camera.distance;
                let session = crate::session::Session::connected(self.authority.clone());
                (next, session)
            })
        })
    }
    #[cfg(test)]
    pub fn enter_prepared(
        &mut self,
        prepared: &mut Self,
        store: crate::save::SaveStore,
        restore: bool,
        exit: Option<world_host::connections::Exit>,
    ) -> Result<(Self, crate::session::Session), String> {
        let mut request = self.begin_enter_prepared(prepared, store.clone(), restore, exit)?;
        loop {
            if let Some(result) = self.poll_enter_prepared(&mut request, store.clone()) {
                return result;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    pub fn saved_record(
        &self,
        store: &crate::save::SaveStore,
    ) -> Result<crate::save::Snapshot, String> {
        self.authority.clone().saved_record(store)
    }
    pub fn world_selection(&self) -> Option<world_core::WorldSelection> {
        self.authority.snapshot().world_selection
    }
    pub fn pending_world_selection(&self) -> Option<world_core::WorldSelection> {
        self.authority.snapshot().pending_world_selection
    }
    pub fn pending_exit(&self) -> Option<world_host::connections::Exit> {
        self.authority.snapshot().pending_exit
    }
    pub fn pending_home(&self) -> Option<u64> {
        self.authority.snapshot().pending_home
    }
    pub fn pending_service(&self) -> Option<u64> {
        self.authority.snapshot().pending_service
    }
    pub fn cancel_exit(&mut self) {
        if self.pending_exit().is_some()
            || self.pending_world_selection().is_some()
            || self.pending_home().is_some()
            || self.pending_service().is_some()
        {
            if let Err(error) = self.authority.cancel_exit() {
                self.set_notice(Some(format!("Host: {error}")));
            }
        }
    }
    pub fn save_path(&self) -> Option<&std::path::Path> {
        self.authority.snapshot().save_path.as_deref()
    }
    pub fn persistence_error(&mut self, error: String) {
        self.set_notice(Some(format!("Load failed: {error}")));
    }
    pub(crate) fn build_authority(mesh: &MeshData) -> Result<Authority, String> {
        let (collision, center) = Self::world(mesh)?;
        let authority = viewer::scene_authority::configure_result_presentation(Authority::new(
            collision, center,
        )?)?;
        log::info!(
            "exploration authority spawn={:?}, {} collision triangles",
            authority.state().spawn,
            authority.state().collision.triangle_count()
        );
        Ok(authority)
    }
    #[cfg(test)]
    pub(crate) fn snapshot_authority_fixture(
        authority: Authority,
        zone: u64,
    ) -> Result<crate::save::Snapshot, String> {
        Ok(Self::from_client(Client::diagnostic(authority)?, None).snapshot(zone))
    }
    fn world(mesh: &MeshData) -> Result<(CollisionWorld, Vec2), String> {
        viewer::scene_authority::world(mesh)
    }
    fn from_client(authority: Client, _storage: Option<crate::save::SaveStore>) -> Self {
        // This authored town entry has a wall behind the usual initial orbit.
        // Saved/travel camera preferences are applied after this fresh-world default.
        let yaw = authority.state().map_or(0., |state| {
            let campaign = state
                .career
                .campaign()
                .unwrap_or(world_core::campaign::Campaign::SanDoria);
            let start = campaign.start();
            if state
                .area
                .as_ref()
                .is_some_and(|area| area.binding().scene == start.scene)
                && state.player.position.to_array() == start.home
            {
                world_host::home_point::camera_yaw(campaign)
            } else {
                0.
            }
        });
        Self {
            authority,
            area_map_open: false,
            wide_scan_open: false,
            scanned: None,
            ramps: Default::default(),
            debug_tools: {
                // The host's developer-only grants (`/debug` in chat) have
                // a switch of their own: `FFXI_DEBUG_GAMEPLAY` swaps the
                // game's interface for the development one, which a
                // tester of the game does not want.
                if std::env::var_os("FFXI_DEBUG_GRANTS").is_some_and(|v| v == "1") {
                    world_core::debug_grants::enable();
                }
                std::env::var_os("FFXI_DEBUG_GAMEPLAY").is_some_and(|v| v == "1")
            },
            debug_warp: None,
            yaw,
            pitch: 0.35,
            distance: 6.,
            notice: None,
            notice_serial: 0,
            notice_logged: false,
            last_synthesis: None,
            notice_life: None,
            system_log: std::collections::VecDeque::new(),
            chat: crate::chat::Editor::default(),
            chat_from_battle: false,
            facing_told: None,
            battle_view: true,
            battle_scroll: 0,
            active: None,
            inventory_open: false,
            kazham_confirmation: false,
            warp_selected: 0,
            book_services: false,
            items: None,
            storage_menu: None,
            shop_menu: Default::default(),
            equipment_choice: None,
            gear_slot: world_core::loadout::Slot::Main,
            gear_help_open: false,
            gear_list: false,
            item_art: None,
            item_sorted: false,
            item_focus_tick: 0,
            career_choice: None,
            magic_target: 0,
            sub_target: None,
            skills_open: false,
            skills_page: 0,
            ability_choice: None,
            weapon_skill_choice: None,
            skillchains_open: false,
            maat_trials_open: false,
            party_ability_choice: None,
            party_ability_friend: None,
            support_menu: false,
            journal_page: None,
            party_choice: None,
            party_medicine: 0,
            companion_gear: None,
            companion_looks: 0,
            help_open: false,
            pause_menu: None,
            camera_lock: None,
            sent_input: Vec2::ZERO,
            auto_target: targeting::AutoTarget::AnyDirection,
            target_system: targeting::TargetSystem::Modern,
            target_range: viewer::settings::TargetRange::default().units(),
            tab_lock: true,
            drawn_view: None,
            enemy_levels: true,
            tab_cycle: None,
            camera_rig: follow_camera::Rig::default(),
            lock_view: target_view::LockView::default(),
            view_clock: 0.,
            drawn: tick_lerp::Presenter::default(),
            drawn_epoch: std::time::Instant::now(),
            last_slide: Default::default(),
            camera_prefs: follow_camera::Prefs::default(),
            first_person: None,
            first_person_look: Vec2::ZERO,
            model_height: DEFAULT_MODEL_HEIGHT,
            model_height_of: None,
            model_height_look: None,
            player_scale: 1.,
            ride_seat: None,
            log_name: None,
            log_female: false,
            pet_names: Vec::new(),
            saving: None,
            weather_checkpoint_enabled: false,
            saved_exit: false,
            saved_title: false,
            preferences: preferences::Preferences::default(),
            loading: None,
            hud_nav: Default::default(),
            hotbar: Default::default(),
            save_resting: false,
            autosave_every: 0,
            autosave_from: None,
            autosave_seen: 0,
            log_colours: viewer::log_colours::Colours::PLAIN,
            macros: Default::default(),
            guide: Default::default(),
            targets: Default::default(),
            gear_sets: Default::default(),
            screenshot: false,
            books: Default::default(),
            event_pose: None,
            residents_parked: false,
            event_set_aside: Default::default(),
            streamed_residents: Default::default(),
            field_streaming: Default::default(),
            streamed_field: Default::default(),
            draw_range: viewer::settings::DrawDistance::default().units(),
            presence: Default::default(),
            appearing: Default::default(),
            knockback: Default::default(),
            talking_resident: None,
            resident_line: None,
            ability_uses: Vec::new(),
            expansion_seen: None,
            result_hold: Default::default(),
            room: None,
            room_menu: None,
            room_page: Default::default(),
            moogle_cue: Default::default(),
            list_spot: Default::default(),
            gear_numbers: Default::default(),
            bank_note: 0,
            merit_menu: None,
            job_point_menu: None,
            synthesis_menu: None,
            treasure_menu: None,
            synthesis_shown: None,
            item_used: None,
            synthesis_result: None,
            synthesis_seen: None,
            trade_menu: None,
            fishing_menu: None,
            fishing_view: None,
            fishing_said: None,
            fishing_water: Vec::new(),
            fishing_show: None,
            #[cfg(test)]
            storage: _storage,
        }
    }
    /// Whether the player is down (R then returns to the home point).
    pub fn downed(&self) -> bool {
        self.health.hp == 0
    }
    /// What stops auto-attack while it is up: a save or load under way and
    /// Maat's trial choice. Menus, Settings, a shop and the game menu
    /// (which pauses) leave an engaged fight engaged.
    fn leaves_fight(&self) -> bool {
        self.storage_pending() || self.maat_trials_open
    }
    /// Whether an open window holds the player in place: a shop, the game
    /// menu (it pauses the game) and a save or load. No other window, list
    /// or menu stops the run.
    pub fn holds_walk(&self) -> bool {
        self.storage_pending() || self.shop.is_some() || self.pause_menu.is_some()
    }
    pub fn editing(&self) -> bool {
        self.storage_pending() || self.window_open()
    }
    /// Whether a key means its field action. In a window it is the key
    /// itself: with auto-run moved to R, the macro editor would else take
    /// neither Q nor R as a letter.
    pub fn takes_field_keys(&self) -> bool {
        !self.editing() && !self.pause_menu_open() && !self.typing_window_open()
    }
    /// Whether a window, list or entry line of the world screen is open. A
    /// save under way is not one: the interface stays as it is meanwhile.
    pub fn window_open(&self) -> bool {
        self.preferences.open()
            || self.hud_nav.emote_choice.is_some()
            || self.shop.is_some()
            || self.chat.open()
            || self.inventory_open
            || self.career_choice.is_some()
            || self.skills_open
            || self.ability_choice.is_some()
            || self.weapon_skill_choice.is_some()
            || self.skillchains_open
            || self.maat_trials_open
            || self.party_ability_choice.is_some()
            || self.journal_page.is_some()
            || self.party_choice.is_some()
            || self.help_open
            || self.pause_menu.is_some()
    }
    pub fn hud_context(&self) -> HudContext {
        if self.pause_menu.is_some() {
            HudContext::PauseMenu
        } else if self.journal_page.is_some() {
            HudContext::Journal
        } else if self.help_open {
            HudContext::Help
        } else if self.shop.is_some() {
            HudContext::Shop
        } else if self.career_choice.is_some()
            || self.skills_open
            || self.ability_choice.is_some()
            || self.weapon_skill_choice.is_some()
            || self.skillchains_open
            || self.maat_trials_open
            || self.party_ability_choice.is_some()
        {
            HudContext::Career
        } else if self.inventory_open {
            HudContext::Inventory
        } else if self.conversation.is_open() {
            HudContext::Dialogue
        } else {
            HudContext::World
        }
    }
    pub fn chat_open(&self) -> bool {
        self.chat.open()
    }
    /// Session feedback drives the temporary reused strike gesture. Durable loads
    /// clear the feed, so old weapon-skill impacts cannot replay an animation.
    /// Stage S3o: the player's casting state for the presentation: a real
    /// or prototype spell being cast, else the outcome of the last one.
    pub fn cast_phase(&self) -> crate::avatar::CastPhase {
        use crate::avatar::CastPhase;
        if !self.online() {
            return CastPhase::Idle;
        }
        // re824: casting a Trust spell holds the same casting pose.
        if self.real_magic.cast().is_some()
            || self.magic.casting.is_some()
            || self.trust_casting().is_some()
        {
            return CastPhase::Casting;
        }
        let real = match self.real_magic.event() {
            world_core::real_magic::Event::Pending
            | world_core::real_magic::Event::Healed
            | world_core::real_magic::Event::Hit
            | world_core::real_magic::Event::Fizzled => Some(CastPhase::Released),
            world_core::real_magic::Event::Interrupted => Some(CastPhase::Interrupted),
            _ => None,
        };
        let legacy = match self.magic.event {
            world_core::magic::Event::Restored
            | world_core::magic::Event::Struck
            | world_core::magic::Event::Fizzled => Some(CastPhase::Released),
            world_core::magic::Event::Interrupted => Some(CastPhase::Interrupted),
            _ => None,
        };
        real.or(legacy).unwrap_or(CastPhase::Idle)
    }
    /// The song, ninjutsu, Blue Magic or Geomancy under way: its retail id
    /// and the ticks left.
    pub fn other_cast(&self) -> Option<(u16, u16)> {
        if !self.online() {
            return None;
        }
        let song = self
            .bard_runtime
            .pending(world_core::bard_music::Source::Player)
            .map(|p| (p.quote.song.native(), p.remaining));
        let ninjutsu = || {
            let cast = self.ninja_runtime.pending()?;
            Some((cast.quote.native, cast.remaining))
        };
        song.or_else(ninjutsu)
            .or_else(|| self.blue_book.pending())
            .or_else(|| geomancy_cast(self.expansion.casting?, self.clock.ticks()))
    }
    /// Stage S4b: the engine-authored cast family of the spell being cast
    /// (or last cast): by the spell's retail id range
    /// (`asset_cache::original_cast::FAMILY_TABLE`); the prototype's healing
    /// spell casts white, its strike black. `None`: the generic cast.
    pub fn cast_family(&self) -> Option<asset_cache::original_cast::Family> {
        self.cast_kind().and_then(|k| k.motion())
    }
    /// The cast kind of the spell being cast (or last cast): its family, or
    /// for songs and geomancy the family the caster's ranged item selects
    /// (`asset_cache::original_cast::Kind::motion_with`). `None`: the
    /// generic cast.
    pub fn cast_kind(&self) -> Option<asset_cache::original_cast::Kind> {
        use asset_cache::original_cast::{kind, Family, Kind};
        // A Trust call casts with the Trust magic's own routines, which
        // play the summoning clips (ENGINE: a character companion's call
        // takes the same).
        if self.trust_casting().is_some() {
            return Some(kind(asset_cache::original_cast::TRUST_FIRST));
        }
        let spell = self
            .real_magic
            .cast()
            .map(|c| c.spell)
            .or_else(|| self.real_magic.spell());
        if let Some(spell) = spell {
            return Some(kind(spell as u16));
        }
        if self.magic.casting.is_some() || self.magic.event != world_core::magic::Event::Ready {
            return Some(Kind::Family(if self.magic.spell.healing() {
                Family::White
            } else {
                Family::Black
            }));
        }
        None
    }
    /// Stage S3o: hit reactions the battle log reports for the player after
    /// `after` (a sequence number): an incoming hit that took HP (`hurt`)
    /// flinches, front or back by the attacker's side of the player's
    /// facing; a guard or parry plays its own reaction. Returns the
    /// reactions and the newest sequence seen.
    pub fn player_reactions(
        &self,
        after: Option<u64>,
        hurt: bool,
    ) -> (
        Vec<(asset_cache::original_states::Reaction, bool)>,
        Option<u64>,
    ) {
        use asset_cache::original_states::Reaction;
        use world_core::battle::Kind;
        let entries = self.shown_battle();
        let newest = entries.back().map(|e| e.sequence).or(after);
        let Some(after) = after else {
            // First observation: history never replays.
            return (Vec::new(), newest);
        };
        let facing = Vec2::new(self.player.heading.sin(), self.player.heading.cos());
        let front = |o: world_core::practice::Opponent| {
            self.npcs
                .iter()
                .find(|n| n.id == o.npc_id())
                .is_none_or(|n| {
                    let d = n.position - self.player.position;
                    facing.dot(Vec2::new(d.x, d.z)) >= 0.
                })
        };
        let mut out = Vec::new();
        for entry in entries.iter().filter(|e| e.sequence > after) {
            match entry.kind {
                Kind::Hit {
                    opponent,
                    outgoing: false,
                    amount,
                    ..
                } if amount > 0 && hurt => out.push((Reaction::Damage, front(opponent))),
                Kind::Defended {
                    opponent,
                    recipient: 0,
                    skill,
                } => match skill {
                    world_core::melee_skills::Skill::Guard => {
                        out.push((Reaction::Guard, front(opponent)))
                    }
                    world_core::melee_skills::Skill::Parry => {
                        out.push((Reaction::Parry, front(opponent)))
                    }
                    _ => (),
                },
                _ => (),
            }
        }
        (out, newest)
    }
    /// Whether companion `member`'s body is drawn engaged: it stands in the
    /// party, is alive, and the player is engaged (the companions fight the
    /// player's target, `world_core::party_battle`). Presentation only
    /// (ENGINE-AUTHORED: the host keeps no engagement flag per companion;
    /// in the original a server sets each actor's battle state).
    pub fn companion_engaged(&self, member: world_core::party::Member) -> bool {
        crate::combat_presence::companion_engaged(
            self.online() && self.auto_attack.is_some(),
            self.party_battle.used() && self.career.party().is_active(member),
            self.party_battle.actor(member).hp,
        )
    }
    /// The player's swing round in progress: the ticks since it began and
    /// its hands (2 for a hand-to-hand pair, landing at 15 and 21).
    pub fn strike_round(&self) -> Option<(u16, u16)> {
        if !self.online() {
            return None;
        }
        self.practice
            .and_then(|r| r.player_swing.map(|elapsed| (elapsed, r.hands())))
    }
    /// The swing pose of the player's attack round, as the body plays it.
    pub fn action_pose(&self) -> Option<u16> {
        if !self.online() {
            return None;
        }
        self.medicine
            .busy(0)
            .then(|| {
                ((world_core::medicine::ACTIVATION - self.medicine.remaining(0)) * 30
                    / world_core::medicine::ACTIVATION)
                    .min(29)
            })
            .or_else(|| {
                self.item_use.busy().then(|| {
                    ((world_core::item_use::WARP_TICKS - self.item_use.remaining()) * 30
                        / world_core::item_use::WARP_TICKS)
                        .min(29)
                })
            })
            .or_else(|| self.practice.and_then(|r| r.player_swing))
            .or_else(|| crate::effects::casting_pose(self.magic, self.real_magic))
            .or_else(|| {
                self.battle.entries().iter().rev().find_map(|entry| {
                    if matches!(
                        entry.kind,
                        world_core::battle::Kind::Hit {
                            source: world_core::battle::Source::FastBlade
                                | world_core::battle::Source::HeavySwing
                                | world_core::battle::Source::WaspSting
                                | world_core::battle::Source::Combo
                                | world_core::battle::Source::WeaponSkill(_),
                            ..
                        }
                    ) {
                        let elapsed = self.clock.ticks().checked_sub(entry.tick)?;
                        (elapsed < 30).then_some(elapsed as u16)
                    } else {
                        None
                    }
                })
            })
    }
    /// re693 Settings: the log the chat panel starts on in a newly loaded
    /// world (the battle log unless the player chose local chat).
    pub fn set_battle_log_start(&mut self, view: viewer::settings::BattleLogView) {
        self.battle_view = view == viewer::settings::BattleLogView::Battle;
    }
    pub fn chat_lines(&self) -> Vec<String> {
        if self.battle_view && !self.chat.open() {
            let mut lines = vec!["Battle | F3 Local chat | PgUp/PgDn History | T Type".into()];
            lines.extend(self.battle_rows(3));
            if self.shown_battle().is_empty() && self.system_lines().is_empty() {
                lines.push("No battle events in this session.".into());
            }
            lines
        } else {
            let mut lines = self.chat.lines(&self.authority.snapshot().chat);
            if !self.chat.open() {
                lines[0] = "Local chat | F3 Battle | PgUp/PgDn History | T Type".into();
            }
            lines
        }
    }
    /// re922: the owned battle-message table when the log shows the
    /// original wording.
    fn battle_table(&self) -> Option<&'static asset_cache::ui_combat::BattleMessages> {
        self.log_name
            .as_ref()
            .filter(|_| {
                self.preferences.settings().gameplay.battle_log_wording
                    == viewer::settings::BattleLogWording::Original
            })
            .and_then(|_| crate::battle_log::table())
    }
    /// A notice in the original wording ([`crate::battle_log::system_notice`])
    /// when the log shows the original wording, else as it is.
    pub(super) fn original_notice(&self, text: String) -> String {
        let Some(table) = self.battle_table() else {
            return text;
        };
        let hostile = |id: u32| {
            self.area.as_ref().is_some_and(|a| {
                a.actor(id)
                    .is_some_and(|a| a.role == world_core::area::Role::Hostile)
            })
        };
        let opponent = |o: world_core::practice::Opponent| {
            (self.opponent_name(o).into_owned(), hostile(o.npc_id()))
        };
        let names = crate::battle_log::Names {
            player: self.log_name.as_deref().unwrap_or_default(),
            player_female: self.log_female,
            opponent: &opponent,
            pet: &crate::battle_log::generic_pet,
        };
        let target = self
            .selected_target
            .and_then(|id| self.npcs.iter().find(|n| n.id == id))
            .map(|n| (n.name.as_str(), hostile(n.id)));
        crate::battle_log::system_notice(table, &text, &names, target).unwrap_or(text)
    }
    /// The original system line of a discard (system 180) when the log
    /// shows the original wording.
    pub(super) fn original_discard(&self, item: &str, count: u32) -> Option<String> {
        let table = self.battle_table()?;
        let opponent = |o: world_core::practice::Opponent| (o.label().into_owned(), false);
        let names = crate::battle_log::Names {
            player: self.log_name.as_deref().unwrap_or_default(),
            player_female: self.log_female,
            opponent: &opponent,
            pet: &crate::battle_log::generic_pet,
        };
        crate::battle_log::discard_line(table, item, count, &names)
    }
    /// re922: battle entries as the log shows them (the opponents by name,
    /// the owned wording when chosen); the fishing window shows its lines
    /// this way too.
    pub(super) fn render_battle(&self, segment: &[&world_core::battle::Entry]) -> Vec<String> {
        // The original wording needs the character's own name; without it
        // (or without the owned table) the authored lines stay.
        // re693 Settings: "Engine text" keeps the authored lines.
        let table = self.battle_table();
        let opponent = |o: world_core::practice::Opponent| {
            let hostile = self.area.as_ref().is_some_and(|a| {
                a.actor(o.npc_id())
                    .is_some_and(|a| a.role == world_core::area::Role::Hostile)
            });
            (self.opponent_name(o).into_owned(), hostile)
        };
        let pet = |r: world_core::pets::Recipient| self.pet_name(r);
        let names = crate::battle_log::Names {
            player: self.log_name.as_deref().unwrap_or_default(),
            player_female: self.log_female,
            opponent: &opponent,
            pet: &pet,
        };
        let fallback = |entry: &world_core::battle::Entry| {
            use world_core::battle::Kind;
            use world_core::pets::Target;
            // A pet's hit names the pet and its target.
            if let Some(line) = crate::battle_log::pet_hit_text(&entry.kind, &names) {
                return line;
            }
            let opponent = match entry.kind {
                Kind::Started(o)
                | Kind::Lost(o)
                | Kind::Stopped(o)
                | Kind::Poisoned { opponent: o, .. }
                | Kind::Hit { opponent: o, .. }
                | Kind::MonsterSkill { opponent: o, .. }
                | Kind::MonsterSpell { opponent: o, .. }
                | Kind::AddedEffect { opponent: o, .. }
                | Kind::Counter { opponent: o, .. }
                | Kind::Defended { opponent: o, .. }
                | Kind::Won { opponent: o, .. } => Some(o),
                Kind::BloodPact {
                    target: Target::Enemy(id),
                    ..
                }
                | Kind::BeastmasterMove {
                    target: Target::Enemy(id),
                    ..
                }
                | Kind::BardSongResolved {
                    target: Target::Enemy(id),
                    ..
                }
                | Kind::BardSongDamage {
                    target: Target::Enemy(id),
                    ..
                } => Some(world_core::practice::Opponent::Area(id)),
                _ => None,
            };
            // re846: a title by its owned name.
            if let Kind::TitleEarned(id) = entry.kind {
                return format!(
                    "You have earned the title: {}.",
                    crate::title_names::name(id)
                );
            }
            // re847: a title chosen at a title changer, by its owned name.
            if let Kind::TitleChanged(id) = entry.kind {
                return format!("Your title is now {}.", crate::title_names::name(id));
            }
            let line = entry.kind.line();
            let line = opponent.map_or(line.clone(), |o| {
                line.replace(o.label().as_ref(), &self.opponent_name(o))
            });
            // Every other line that names an enemy by its id.
            crate::battle_log::name_enemies(&line, |id| {
                self.npcs
                    .iter()
                    .find(|n| n.id == id)
                    .map(|n| n.name.clone())
            })
        };
        crate::battle_log::render_coloured(table, segment, &names, &fallback, self.log_colours)
    }
    /// The newest `rows` rendered battle-log rows at the current scroll.
    pub(super) fn battle_rows(&self, rows: usize) -> Vec<String> {
        // Melee results wait for their blow (`shown_battle`); a synthesis's
        // result lines wait for its show (`hold_synthesis_result`).
        let entries: Vec<&world_core::battle::Entry> = self
            .shown_battle()
            .iter()
            .filter(|e| !self.synthesis_line_held(e.sequence))
            .filter(|e| !self.log_kind_muted(&e.kind))
            .collect();
        let end = entries
            .len()
            .saturating_sub(self.battle_scroll.min(entries.len().saturating_sub(1)));
        let table = self.battle_table();
        // A few more events than shown, so folded and two-line originals
        // still fill the rows.
        let window: Vec<_> = entries
            .iter()
            .copied()
            .take(end)
            .skip(end.saturating_sub(if table.is_some() { rows * 2 } else { rows }))
            .collect();
        // re885: passed notices sit after the entry that was newest when
        // they showed; a scrolled log shows those among its entries.
        let from_start = window.len() == end;
        let latest = end == entries.len();
        let first = window.first().map(|e| e.sequence);
        let last = window.last().map(|e| e.sequence);
        let mut system = self
            .system_lines()
            .iter()
            .filter(|l| !self.log_muted(l.tone()))
            .filter(|l| match (l.after, first, last) {
                (_, None, _) | (_, _, None) => true,
                (None, Some(_), Some(_)) => from_start,
                (Some(a), Some(f), Some(t)) => {
                    if a < f {
                        from_start
                    } else if a >= t {
                        latest
                    } else {
                        true
                    }
                }
            })
            .peekable();
        let before = |l: &&notices::Line| l.after.is_none_or(|a| first.is_some_and(|f| a < f));
        let mut rendered = Vec::new();
        while let Some(line) = system.next_if(before) {
            rendered.push(self.log_colours.paint(Some(line.tone()), line.text.clone()));
        }
        let mut segment: Vec<&world_core::battle::Entry> = Vec::new();
        for (i, entry) in window.iter().enumerate() {
            segment.push(entry);
            // A line may follow an entry that is filtered out of the log.
            let until = window
                .get(i + 1)
                .map_or(entry.sequence, |next| next.sequence - 1);
            let due = |l: &notices::Line| l.after.is_some_and(|a| a <= until);
            if system.peek().is_some_and(|l| due(l)) {
                rendered.extend(self.render_battle(&segment));
                segment.clear();
                while let Some(line) = system.next_if(|l| due(l)) {
                    rendered.push(self.log_colours.paint(Some(line.tone()), line.text.clone()));
                }
            }
        }
        rendered.extend(self.render_battle(&segment));
        rendered.extend(system.map(|l| self.log_colours.paint(Some(l.tone()), l.text.clone())));
        rendered
            .iter()
            .skip(rendered.len().saturating_sub(rows))
            .cloned()
            .collect()
    }
    pub fn chat_key(
        &mut self,
        key: Option<KeyCode>,
        repeat: bool,
        text: Option<&str>,
    ) -> Option<KeyAction> {
        // The macro window takes every key, typed text included.
        if self.macro_window_open() && !self.storage_pending() && self.pause_menu.is_none() {
            return Some(self.macro_window_key(key, repeat, text));
        }
        // So do the list windows, which take a name or a note.
        if self.books_open() && !self.storage_pending() && self.pause_menu.is_none() {
            return Some(self.books_key(key, repeat, text));
        }
        if self.storage_pending()
            || self.preferences.open()
            || self.pause_menu.is_some()
            || self.help_open
            || self.inventory_open
            || self.shop.is_some()
            || self.career_choice.is_some()
            || (!self.chat.open() && (self.conversation.is_open() || !self.online()))
        {
            return None;
        }
        if !self.chat.open() {
            if key == Some(KeyCode::F3) {
                if !repeat {
                    self.battle_view = !self.battle_view;
                    self.battle_scroll = 0;
                }
                return Some(KeyAction::Handled);
            }
            if self.battle_view && matches!(key, Some(KeyCode::PageUp | KeyCode::PageDown)) {
                if !repeat {
                    self.battle_scroll = if key == Some(KeyCode::PageUp) {
                        (self.battle_scroll + 1).min(self.shown_battle().len().saturating_sub(1))
                    } else {
                        self.battle_scroll.saturating_sub(1)
                    };
                }
                return Some(KeyAction::Handled);
            }
            if key == Some(KeyCode::KeyT) && !repeat {
                self.chat_from_battle = self.battle_view;
                self.battle_view = false;
            }
        }
        let typing = self.chat.open();
        let said = self.authority.snapshot().chat.messages.back().cloned();
        if key == Some(KeyCode::Enter) && typing {
            let mut chat = std::mem::take(&mut self.chat);
            chat.say_as(|text| self.fill_words(text));
            self.chat = chat;
        }
        let result = self.chat.key(&mut self.authority, key, repeat, text);
        if typing
            && !self.chat.open()
            && std::mem::take(&mut self.chat_from_battle)
            && self.authority.snapshot().chat.messages.back() == said.as_ref()
        {
            self.battle_view = true;
        }
        // re878: `/fish` casts.
        if self.chat.take_fish() {
            self.fish_cast();
        }
        // `/debug warp AREA`: the app travels (`take_debug_warp`).
        if let Some(area) = self.chat.take_warp() {
            self.debug_warp = Some(area);
        }
        // `/ma`, `/ja`, `/item`, `/echo`, ... typed on the chat line.
        if let Some(act) = self.chat.take_action() {
            self.run_macro_act(act);
        }
        result
    }
    pub fn active(&mut self, active: bool) {
        if self.storage_pending() {
            return;
        }
        if self.active == Some(active) {
            return;
        }
        self.active = Some(active);
        if let Err(error) = self.authority.active(active) {
            self.set_notice(Some(format!("Host: {error}")));
        }
    }
    pub fn online(&self) -> bool {
        self.authority.online()
    }
    pub fn entered(
        &mut self,
        delivered: &Client,
        camera: Option<crate::save::Camera>,
    ) -> Result<(), String> {
        self.authority.adopt_snapshot(delivered)?;
        if let Some(camera) = camera {
            self.yaw = camera.yaw;
            self.pitch = camera.pitch;
            self.distance = camera.distance;
        }
        self.camera_lock = None;
        Ok(())
    }
    pub fn continued(&mut self, camera: crate::save::Camera) {
        if let Err(error) = self.authority.refresh() {
            self.set_notice(Some(format!("Host: {error}")));
            return;
        }
        self.yaw = camera.yaw;
        self.pitch = camera.pitch;
        self.distance = camera.distance;
        self.camera_lock = None;
        self.set_notice(Some("Continued saved journey.".into()));
    }
    /// re839: a verification walk's `emote,<name>` (the emote menu's
    /// ordinary command).
    pub fn verification_emote(&mut self, kind: world_core::emote::Kind) -> bool {
        self.command(Command::Emote(kind))
    }
    fn command(&mut self, command: Command) -> bool {
        let ability = world_core::ability_effects::presented(&command);
        let used = crate::item_show::Used::of(&command);
        let choosing = matches!(command, Command::SelectTarget(_));
        let seen = self.battle.entries().back().map(|e| e.sequence);
        let accepted = self.authority.command(command).unwrap_or_else(|error| {
            self.set_notice(Some(format!("Host: {error}")));
            log::warn!("host command rejected: {error}");
            false
        });
        if accepted {
            if choosing {
                self.targets.friend = None;
            }
            if let Some(row) = ability {
                let failed = self.ability_failed(seen);
                self.note_ability(row, failed);
            }
            self.item_used = used.or(self.item_used);
        }
        accepted
    }
    /// The item used since the last call, for its show.
    pub fn take_item_used(&mut self) -> Option<crate::item_show::Used> {
        self.item_used.take()
    }
    /// re765: whether the use the host just accepted failed, from the feed
    /// entries it pushed after `seen`: a Steal that took nothing, a Mug
    /// that dealt nothing (their rows present their failure banks).
    fn ability_failed(&self, seen: Option<u64>) -> bool {
        use world_core::battle::Kind;
        self.battle
            .entries()
            .iter()
            .rev()
            .take_while(|e| seen.is_none_or(|s| e.sequence > s))
            .any(|e| match e.kind {
                Kind::Steal { result, .. } => matches!(
                    result,
                    world_core::steal::Attempt::Failed | world_core::steal::Attempt::NoItem
                ),
                Kind::Mug { damage, .. } => damage == 0,
                _ => false,
            })
    }
    /// re711: an accepted job ability presents its owned effect: the host
    /// accepted the use at this tick, on the user or on its engaged opponent
    /// (the host's round, else the selected target). re765: a failed use
    /// presents the row's failure bank.
    fn note_ability(&mut self, row: &world_core::ability_effects::Row, failed: bool) {
        let target = match row.target {
            world_core::ability_effects::Target::User => None,
            world_core::ability_effects::Target::Enemy => {
                let Some(id) = self
                    .practice
                    .map(|r| r.opponent.npc_id())
                    .or(self.selected_target)
                else {
                    return;
                };
                Some(id)
            }
        };
        let tick = self.clock.ticks();
        // re753: the server picks a row's weapon variant from the user's
        // main and ranged weapons (LandSandBoat's scripts).
        let weapons = world_core::ability_effects::Weapons::of(self.inventory);
        log::info!(
            "job ability {} presents client {} bank {} at tick {tick} target {target:?}",
            row.name,
            row.client,
            row.bank_for_outcome(weapons, failed)
        );
        if self.ability_uses.len() < 64 {
            self.ability_uses.push(AbilityUse {
                client: row.client,
                key: row.key_for_outcome(weapons, failed),
                tick,
                target,
            });
        }
    }
    /// re711: the accepted job-ability uses since the last call.
    pub fn take_ability_uses(&mut self) -> Vec<AbilityUse> {
        self.note_expansion_casts();
        std::mem::take(&mut self.ability_uses)
    }
    /// re796: a released Indi-/Geo- spell or Foil presents its owned magic
    /// effect (category 4, keyed by the client spell id; the baked entry
    /// binds the spell's own animation file 2800 + n). A hostile luopan's
    /// effect plays on the engaged target.
    fn note_expansion_casts(&mut self) {
        use world_core::battle::Kind;
        use world_core::expansion_runtime::Event;
        let newest = self.battle.entries().back().map(|e| e.sequence);
        let Some(seen) = self.expansion_seen.replace(newest.unwrap_or(0)) else {
            return;
        };
        let target = self.practice.map(|r| r.opponent.npc_id());
        let uses: Vec<AbilityUse> = self
            .battle
            .entries()
            .iter()
            .filter(|e| e.sequence > seen)
            .filter_map(|e| {
                let (spell, hostile) = match e.kind {
                    Kind::Expansion(Event::Indi { spell, .. }) => {
                        (world_core::geomancy::spell(spell)?.id, false)
                    }
                    Kind::Expansion(Event::Luopan { spell, .. }) => {
                        let s = world_core::geomancy::spell(spell)?;
                        (s.id, s.effect.hostile())
                    }
                    Kind::Expansion(Event::Foil) => (world_core::rune_fencer::FOIL_SPELL, false),
                    _ => return None,
                };
                Some(AbilityUse {
                    client: spell,
                    key: (4, spell),
                    tick: e.tick,
                    target: if hostile { target } else { None },
                })
            })
            .collect();
        for u in uses {
            if self.ability_uses.len() < 64 {
                self.ability_uses.push(u);
            }
        }
    }
    pub(super) fn stop_auto_attack(&mut self) {
        if self.auto_attack.is_some() {
            self.command(Command::SetAutoAttack(false));
        }
    }
    /// Held input repeats an ordinary intent; the host owns all timing and reach.
    pub fn repeat_strike(&mut self, held: bool) -> bool {
        held && self.online()
            && !self.editing()
            && self
                .action_blocker(world_core::authority::Action::Strike)
                .is_none()
            && self.command(Command::Attack)
    }
    /// re728 wall sliding: the movement intent turned along whatever blocks
    /// it. The host keeps its own movement rules; this only chooses the
    /// direction asked for. When a short probe of the host's own player
    /// rules (a copy of the player, no other bodies) shows the intent
    /// mostly blocked, the intent is turned by up to 75° toward the side
    /// that makes the most progress along the wanted direction, so the
    /// player slides along a wall or round a door jamb instead of stopping.
    /// The intent's length (walk or run) is kept.
    pub fn slide_intent(&self, input: Vec2) -> Vec2 {
        if !input.is_finite()
            || input.length_squared() < 1e-6
            || !self.yaw.is_finite()
            || self.player.motion != world_core::falling::Motion::Grounded
        {
            return input;
        }
        self.last_slide.intent(
            &self.collision,
            self.player,
            input,
            self.yaw,
            // The host's own step: its rules at the stride the statuses
            // give (Flee, a mount).
            {
                let (rules, stride) = self.player_step();
                world_core::collision::Rules {
                    speed: rules.speed * stride,
                    ..rules
                }
            },
        )
    }
    pub fn update(&mut self, input: Vec2, dt: f32) {
        self.poll_storage();
        self.remember_pet_names();
        // Only a room step that walks sets it again.
        if let Some(room) = self.room.as_mut() {
            room.moving = false;
        }
        if self.storage_pending()
            || self.pending_presentation_restore().is_some()
            || self.saved_exit
            || self.saved_title
        {
            return;
        }
        // Menus, lists and windows leave an engaged fight engaged, as the
        // original client does (the game menu pauses it; it goes on when
        // the menu closes).
        if self.leaves_fight() {
            self.stop_auto_attack();
        }
        let input = if self.holds_walk() { Vec2::ZERO } else { input };
        // re878: no walking while the line is out.
        let input = if self.fishing_active() {
            Vec2::ZERO
        } else {
            input
        };
        if !self.online() {
            self.camera_lock = None;
            return;
        }
        self.refresh_camera_lock();
        self.sync_facing_lock();
        self.tell_facing();
        // re775: inside the Mog House the walk is the room's own.
        let input = if self.in_mog_house() {
            self.room_step(input, dt);
            Vec2::ZERO
        } else {
            input
        };
        let before = self.player.position;
        self.sent_input = input;
        #[cfg(test)]
        let result = self.authority.step(input, self.yaw, dt);
        #[cfg(not(test))]
        let result = {
            let _ = dt;
            let result = self.authority.frame(input, self.yaw);
            // re880: the host ticks on its own 60 Hz clock; draw the player
            // between its ticks rather than at whichever tick this frame saw.
            let now = self.drawn_epoch.elapsed().as_secs_f64();
            self.observe_drawn(now);
            result
        };
        if let Err(error) = result {
            self.set_notice(Some(format!("Host: {error}")));
            log::warn!("host tick rejected: {error}");
        }
        if self.player.motion == world_core::falling::Motion::Recovering {
            self.set_notice(Some(
                "Returned to safe footing after missing ground. Movement stopped.".into(),
            ));
        }
        self.watch_mog_house_entrance(before);
        // What settling the account bank moved, or why it refused.
        let news = self.bank.note.clone();
        if let Some((n, text)) = news.filter(|(n, _)| *n != self.bank_note) {
            self.bank_note = n;
            self.set_notice(Some(text));
        }
        // re878: the line and the fight.
        self.fishing_tick(dt);
        // The running macro's next line.
        self.macro_tick();
        let moogle_menu =
            self.room_menu.is_some() || self.storage_menu.is_some_and(|m| m.is_moogles());
        if !self.in_mog_house() && (self.room.is_some() || moogle_menu && !self.with_moogle()) {
            self.clear_room();
        }
        self.refresh_camera_lock();
        self.sync_facing_lock();
    }
    /// Tell the host whether the camera lock holds the selected target, so
    /// that movement keeps facing it (a back step rather than a turn). The
    /// host takes the lock in every state, so a failure is only a lost
    /// connection; the next frame tries again.
    /// The way the player steps against the target it keeps facing
    /// (`State::movement_facing`), by the host's own quarters
    /// (`world_core::collision::step_side`): the body plays its back or
    /// side step rather than turning. `None` when it is not moving, keeps
    /// no facing, or steps forward.
    pub fn step_side(&self) -> Option<world_core::collision::StepSide> {
        use world_core::collision::StepSide;
        let face = self.movement_facing()?;
        if !self.moving || self.sent_input == Vec2::ZERO {
            return None;
        }
        let forward = Vec3::new(-self.yaw.sin(), 0., -self.yaw.cos());
        let right = Vec3::new(self.yaw.cos(), 0., -self.yaw.sin());
        let step = right * self.sent_input.x + forward * self.sent_input.y;
        let facing = (face - self.player.position).with_y(0.);
        world_core::collision::step_side(step, facing).filter(|s| *s != StepSide::Forward)
    }
    /// Whether the player steps away from the target it keeps facing (the
    /// rider's back step reads it too).
    pub fn back_stepping(&self) -> bool {
        self.step_side() == Some(world_core::collision::StepSide::Back)
    }
    /// Say why auto-attack waits: the target is in reach and the weapon is
    /// ready, but the player looks away. Told again only after a weapon's
    /// delay, as LandSandBoat does.
    fn tell_facing(&mut self) {
        let waits = self.online()
            && self.auto_attack.is_some()
            && self.action_blocker(world_core::authority::Action::Strike)
                == Some(world_core::authority::NOT_FACING);
        let now = self.clock.ticks();
        if !waits
            || self
                .facing_told
                .is_some_and(|t| now >= t && now - t < u64::from(self.attack_cycle()))
        {
            return;
        }
        self.facing_told = Some(now);
        self.set_notice(Some(world_core::authority::NOT_FACING.into()));
    }
    fn sync_facing_lock(&mut self) {
        let locked = self.camera_lock.is_some();
        if self.online() && Some(locked) != self.facing_lock {
            self.command(Command::LockFacing(locked));
        }
    }
    pub fn close_dialogue(&mut self) {
        self.command(Command::CloseDialogue);
    }
    /// Gate N1: report the outcome of the owned mission event the host is
    /// waiting on (zone work 0x1001; `played` false when it could not play).
    /// The presented event ended: the authority runs it itself and places
    /// the player at its kept end pose (SPEC-event-host-state §2.4-2.6), or
    /// keeps the pre-event pose. Returns the authority's fresh report.
    pub fn end_event(
        &mut self,
        zone: u32,
        event: u16,
    ) -> Option<world_core::event_placement::Report> {
        let before = self.event_placement.map(|r| r.serial);
        let zone = u16::try_from(zone).ok()?;
        self.command(Command::EndEvent { zone, event });
        self.event_placement.filter(|r| Some(r.serial) != before)
    }
    /// re828: an offer event's answer (zone work 0x1001 at its end), or
    /// `played` false when it could not play.
    /// re861: `frames`, how long it played (60 Hz event clock ticks).
    pub fn event_answer(&mut self, zone: u32, event: u16, played: bool, option: i32, frames: u32) {
        if let Ok(zone) = u16::try_from(zone) {
            self.command(Command::EventAnswer {
                zone,
                event,
                played,
                option,
                frames,
            });
        }
    }
    /// re828: whether `zone`/`event` is an offer waiting for its answer.
    pub fn awaits_answer(&self, zone: u32, event: u16) -> bool {
        self.event_answer
            .as_ref()
            .is_some_and(|p| u32::from(p.zone) == zone && p.event == event)
    }
    pub fn mission_event_result(&mut self, receipt: Option<u64>, played: bool, work: i32) {
        if let Some(receipt) = receipt {
            self.command(Command::MissionSceneResult { receipt, played });
        } else {
            self.command(Command::MissionEventResult { played, work });
        }
    }
    /// Gate N1: mission cues (`battle::Kind::MissionCue`) logged at or after
    /// sequence `from`, resolved to their owned events, and the sequence to
    /// read from next. The first observation (`None`) returns none: history
    /// never replays.
    pub fn mission_cues(
        &self,
        from: Option<u64>,
    ) -> (Vec<world_core::nation_events::Cue>, Option<u64>) {
        let entries = self.battle.entries();
        let next = Some(entries.back().map_or(from.unwrap_or(0), |e| e.sequence + 1));
        let Some(from) = from else {
            return (Vec::new(), next);
        };
        let cues = entries
            .iter()
            .filter(|e| e.sequence >= from)
            .filter_map(|e| match e.kind {
                world_core::battle::Kind::MissionCue {
                    nation,
                    rank,
                    step,
                    npc,
                    advances,
                } => world_core::nation_events::cue(nation, rank, step, npc, advances),
                _ => None,
            })
            .collect();
        (cues, next)
    }
    pub fn pause_menu_open(&self) -> bool {
        self.pause_menu.is_some()
    }
    pub fn open_pause_menu(&mut self) {
        if self.pause_menu.is_some() {
            return;
        }
        let resume = !self.paused && self.command(Command::TogglePause);
        self.pause_menu = Some(PauseMenu {
            selected: 0,
            resume,
            confirm_exit: false,
            confirm_retreat: None,
            retreat_yes: false,
            message: None,
            error_detail: None,
        });
    }
    fn close_pause_menu(&mut self) {
        if let Some(menu) = self.pause_menu.take() {
            if menu.resume && self.paused {
                self.command(Command::TogglePause);
            }
        }
    }
    fn pause_menu_key(
        &mut self,
        key: KeyCode,
        repeat: bool,
        store: Option<&crate::save::SaveStore>,
    ) -> KeyAction {
        if self.storage_pending() {
            return KeyAction::Handled;
        }
        if repeat {
            return KeyAction::Handled;
        }
        if self
            .pause_menu
            .as_ref()
            .is_some_and(|m| m.confirm_retreat.is_some())
        {
            return self.holla_retreat_key(key);
        }
        let retreat = self.holla_retreat_offer();
        let menu = self.pause_menu.as_mut().expect("open pause menu");
        if menu.confirm_exit {
            match key {
                KeyCode::Enter => return KeyAction::Exit,
                KeyCode::Escape => menu.confirm_exit = false,
                _ => {}
            }
            return KeyAction::Handled;
        }
        match key {
            KeyCode::ArrowUp => menu.selected = menu.selected.saturating_sub(1),
            KeyCode::ArrowDown => {
                menu.selected = (menu.selected + 1).min(pause_title_row(retreat.is_some()))
            }
            KeyCode::Escape => self.close_pause_menu(),
            KeyCode::Enter if menu.selected == 0 => self.close_pause_menu(),
            // re843: Return to Title asks with its own confirmation (and
            // saves first); cancelling it comes back here.
            KeyCode::Enter if menu.selected == pause_title_row(retreat.is_some()) => {
                self.open_return_title_from_pause();
            }
            KeyCode::Enter if menu.selected == ui::game::pause_tutorial_row(retreat.is_some()) => {
                self.close_pause_menu();
                self.open_tutorial();
            }
            // The whole Settings window, over this menu; Esc comes back.
            KeyCode::Enter if menu.selected == ui::game::pause_settings_row(retreat.is_some()) => {
                self.open_settings_from_pause();
            }
            KeyCode::Enter if menu.selected == 3 => menu.confirm_exit = true,
            KeyCode::Enter if menu.selected == 4 => {
                // Withdraw from Holla (without the offer, 4 is Tutorial).
                if let Some(offer) = retreat.filter(|o| o.blocker.is_none()) {
                    menu.confirm_retreat = Some(offer.epoch);
                    menu.retreat_yes = false;
                }
            }
            KeyCode::F5 | KeyCode::Enter => {
                let exit = key == KeyCode::Enter && menu.selected == 2;
                if let Some(reason) = self.manual_save_blocker().filter(|_| !exit) {
                    let menu = self.pause_menu.as_mut().unwrap();
                    menu.error_detail = None;
                    menu.message = Some(reason.into());
                    return KeyAction::Handled;
                }
                let result = store
                    .ok_or_else(|| "No save storage available.".to_owned())
                    .and_then(|store| self.begin_save(store, exit, true));
                let online = self.online();
                let menu = self.pause_menu.as_mut().unwrap();
                menu.error_detail = None;
                menu.message = Some(match result {
                    Ok(()) => "Saving journey… please wait.".into(),
                    Err(error) => {
                        log::error!("Game menu save failed: {error}");
                        menu.error_detail = Some(error);
                        if online {
                            "Save failed: session remains open. Retry or Esc Resume.".into()
                        } else {
                            "Save unavailable: connection stopped. Reopen the saved journey.".into()
                        }
                    }
                });
            }
            _ => {}
        }
        KeyAction::Handled
    }
    pub fn key(&mut self, key: KeyCode, repeat: bool) -> KeyAction {
        if !repeat && !self.chat.open() {
            if let Some(action) = self.downed_key(key) {
                return action;
            }
        }
        if !self.development_controls()
            && ((matches!(key, KeyCode::KeyJ | KeyCode::KeyF)
                || (key == KeyCode::KeyL && self.repeat_davoi_blocker().is_some()))
                || (key == KeyCode::KeyG
                    && self.conversation.npc_id() != Some(world_core::nation_mission::ENDRACION)
                    && !self.drill_dialogue()
                    && !self.journey_dialogue()
                    && self.dialogue_quest().is_none()
                    && !self.elder_memories_dialogue()
                    && self.kazham_dialogue().is_none())
                || (key == KeyCode::KeyB && self.inventory_open)
                || (key == KeyCode::KeyR && self.health.hp > 0))
        {
            return KeyAction::Handled;
        }
        if self.storage_pending() {
            return KeyAction::Handled;
        }
        if repeat {
            return KeyAction::Ignored;
        }
        if self.preferences.open() {
            return self.preferences_key(key, None);
        }
        // re878: the line out or the fight, then the Fishing menu.
        if self.fishing_view.is_some() {
            return self.fishing_key(key);
        }
        if self.fishing_menu.is_some() {
            return self.fishing_menu_key(key);
        }
        // re820: the Modern hotbar's digits (assign, or run a slot).
        if let Some(action) = self.hotbar_key(key) {
            return action;
        }
        if self.pause_menu.is_none() {
            if let Some(action) = self.hud_key(key) {
                return action;
            }
        }
        if self.pause_menu.is_some() {
            return self.pause_menu_key(key, repeat, None);
        }
        if self.kazham.busy() || self.kazham_dialogue().is_some() {
            return self.kazham_key(key);
        }
        if self.quest_guide_open() {
            return self.quest_guide_key(key);
        }
        if self.room_menu.is_some() {
            return self.room_key(key);
        }
        if self.merit_menu.is_some() {
            return self.merit_key(key);
        }
        if self.job_point_menu.is_some() {
            return self.job_point_key(key);
        }
        if self.synthesis_menu.is_some() {
            return self.synthesis_key(key);
        }
        if self.treasure_menu.is_some() {
            return self.treasure_key(key);
        }
        if self.trade_menu.is_some() {
            return self.trade_key(key);
        }
        if self.site_rows().is_some() {
            return self.warp_key(key);
        }
        if self.party_choice.is_some() {
            return self.party_key(key);
        }
        if self.journal_page.is_some() {
            return self.journal_key(key);
        }
        if self.inventory_open && self.storage_menu.is_some() {
            return self.storage_key(key);
        }
        if self.party_ability_choice.is_some() {
            return self.party_abilities_key(key);
        }
        if self.skillchains_open {
            return self.skillchains_key(key);
        }
        if self.maat_trials_open {
            return self.maat_trials_key(key);
        }
        if self.weapon_skill_choice.is_some() {
            return self.weapon_skills_key(key);
        }
        if self.ability_choice.is_some() {
            return self.abilities_key(key);
        }
        if self.skills_open {
            if matches!(key, KeyCode::KeyW | KeyCode::F12) {
                self.open_weapon_skills();
            } else if matches!(key, KeyCode::PageUp | KeyCode::ArrowLeft) {
                // The magic page is the last one the keys reach.
                self.skills_page = if self.skills_page == 6 {
                    4
                } else {
                    self.skills_page.saturating_sub(1)
                };
            } else if matches!(key, KeyCode::PageDown | KeyCode::ArrowRight) {
                self.skills_page = if self.skills_page >= 4 {
                    6
                } else {
                    self.skills_page + 1
                };
            } else if matches!(key, KeyCode::F8 | KeyCode::Escape | KeyCode::KeyK) {
                self.skills_open = false;
                if key == KeyCode::KeyK {
                    self.career_choice = Some(0);
                }
            }
            return KeyAction::Handled;
        }
        if self.career_choice.is_some() {
            return self.career_key(key);
        }
        if self.shop.is_some() {
            return self.shop_key(key);
        }
        if key == KeyCode::KeyV
            && self.gameplay_presentation()
            && self
                .conversation
                .npc_id()
                .is_some_and(|a| self.shop_def(a).is_some())
            && self.conversation.is_open()
        {
            self.open_supplies();
            return KeyAction::Handled;
        }
        if self.inventory_open && self.items.is_some() {
            return self.items_key(key);
        }
        if self.inventory_open
            && (self.inventory.loadout.enabled() || self.companion_gear.is_some())
        {
            return self.gear_key(key);
        }
        if self.help_open && !matches!(key, KeyCode::F1 | KeyCode::Escape | KeyCode::KeyP) {
            return KeyAction::Handled;
        }
        if self.inventory_open
            && !matches!(
                key,
                KeyCode::KeyI
                    | KeyCode::F1
                    | KeyCode::Escape
                    | KeyCode::Digit1
                    | KeyCode::Digit2
                    | KeyCode::KeyG
                    | KeyCode::KeyP
                    | KeyCode::KeyX
                    | KeyCode::KeyJ
                    | KeyCode::KeyK
                    | KeyCode::KeyH
                    | KeyCode::KeyB
                    | KeyCode::KeyU
                    | KeyCode::KeyO
                    | KeyCode::KeyZ
                    | KeyCode::ArrowUp
                    | KeyCode::ArrowDown
                    | KeyCode::PageUp
                    | KeyCode::PageDown
                    | KeyCode::Enter
            )
        {
            return KeyAction::Handled;
        }
        match key {
            KeyCode::Semicolon => self.open_party_abilities(),
            KeyCode::F12 => self.open_weapon_skills(),
            KeyCode::F4 if self.gameplay_presentation() => {
                self.open_journal(field_hud::JournalAt::Missions);
            }
            KeyCode::F1 => {
                self.help_open = !self.help_open;
                self.inventory_open = false;
            }
            KeyCode::Escape if self.help_open => self.help_open = false,
            KeyCode::Tab => {
                return self.cycle_target(false, false);
            }
            KeyCode::Backspace => self.clear_target(),
            // The lock-on key (Settings > Controls), as `/lockon`.
            KeyCode::NumpadMultiply => self.run_macro_act(crate::macros::Act::LockOn),
            KeyCode::Home => self.recentre_camera(),
            KeyCode::F8 => {
                self.inventory_open = false;
                self.career_choice = None;
                self.skills_open = true;
                self.skills_page = 0;
            }
            KeyCode::KeyK => {
                self.inventory_open = false;
                self.career_choice = Some(0);
                self.support_menu = false;
                self.notice = None;
            }
            KeyCode::KeyI => {
                self.items = None;
                self.storage_menu = None;
                self.inventory_open = !self.inventory_open;
                self.gear_help_open = false;
                self.gear_list = false;
                if self.inventory_open {
                    self.equipment_choice = self.inventory.weapon;
                    self.gear_slot = world_core::loadout::Slot::Main;
                    self.notice = None;
                }
            }
            KeyCode::KeyZ
                if self.inventory_open
                    && self.gameplay_presentation()
                    && self.career.campaign().is_some() =>
            {
                self.open_storage();
            }
            KeyCode::KeyO if self.inventory_open && self.gameplay_presentation() => {
                self.open_items()
            }
            KeyCode::ArrowUp | KeyCode::ArrowDown | KeyCode::PageUp | KeyCode::PageDown
                if self.inventory_open =>
            {
                let choices = self.equipment_choices();
                let current = choices
                    .iter()
                    .position(|item| *item == self.equipment_choice)
                    .unwrap_or(0);
                let step = if matches!(key, KeyCode::PageUp | KeyCode::PageDown) {
                    9
                } else {
                    1
                };
                let next = if matches!(key, KeyCode::ArrowUp | KeyCode::PageUp) {
                    current.saturating_sub(step)
                } else {
                    (current + step).min(choices.len() - 1)
                };
                self.equipment_choice = choices[next];
                self.notice = None;
            }
            KeyCode::KeyU if self.inventory_open => {
                let before = self.loot.pending() + self.kazham.pending_count();
                let changed = self.command(Command::CollectLoot);
                self.set_notice(Some(if changed {
                    format!(
                        "Collected {} pending drop(s); {} still pending. F5 saves.",
                        before - (self.loot.pending() + self.kazham.pending_count()),
                        self.loot.pending() + self.kazham.pending_count()
                    )
                } else {
                    self.loot_collection_blocker()
                        .unwrap_or("Stop moving first")
                        .into()
                }));
            }
            KeyCode::KeyB if self.inventory_open => {
                let changed = self.command(Command::ClaimHuntWeapon);
                self.set_notice(Some(if changed {
                    format!(
                        "Hunt reward: {}. Choose it with Up/Down and Enter; F5 saves.",
                        world_core::equipment_upgrades::for_job(self.career.main().unwrap()).name
                    )
                } else {
                    self.hunt_weapon_blocker()
                        .unwrap_or("Stop moving first")
                        .into()
                }));
            }
            KeyCode::Enter if self.inventory_open => {
                let target = self.equipment_choice;
                let changed = self.command(Command::EquipWeapon(target));
                self.set_notice(Some(if changed {
                    format!(
                        "Equipped {}.",
                        target.map_or("Unarmed", |item| item.label())
                    )
                } else if let Some(reason) = self.equipment_blocker(target) {
                    reason.into()
                } else if self.inventory.weapon == target {
                    target.map_or_else(|| "Already unarmed.".into(), |_| "Already equipped.".into())
                } else {
                    "Weapon change rejected; try again.".into()
                }));
            }
            KeyCode::Escape if self.inventory_open => self.inventory_open = false,
            // Treasures of Aht Urhgan 28I: The Empress Crowned's ring, chosen
            // with 1, 2 or 3 while the Imperial Whitegate's dialogue is open.
            KeyCode::Digit1 | KeyCode::Digit2 | KeyCode::Digit3 if self.aht_ring_dialogue() => {
                let ring = world_core::toau_missions::RINGS[match key {
                    KeyCode::Digit1 => 0,
                    KeyCode::Digit2 => 1,
                    _ => 2,
                }];
                let changed = self.command(Command::ChooseAhtUrhganRing(ring));
                self.set_notice(Some(if changed {
                    format!(
                        "Obtained {} and the {}.",
                        ring.label(),
                        world_core::toau_missions::STANDARD.label()
                    )
                } else {
                    self.aht_ring_blocker(ring)
                        .unwrap_or("Ring choice unavailable; stop moving first")
                        .into()
                }));
            }
            KeyCode::KeyY if self.conversation.is_open() => {
                if let Some(item) = self.area_equipment_offer() {
                    let changed = self.command(Command::ClaimAreaEquipment(item));
                    self.set_notice(Some(if changed {
                        format!("{} added to inventory. Press I to equip.", item.label())
                    } else {
                        self.area_equipment_blocker(item)
                            .unwrap_or("Equipment claim unavailable")
                            .into()
                    }));
                }
            }
            KeyCode::KeyH => {
                let changed = self.command(Command::Rest);
                self.set_notice(Some(
                    if changed {
                        "Rest toggled: HP and MP every 2s, +5 then one more each pulse; movement cancels."
                    } else {
                        "Rest needs missing HP/MP and no combat, dialogue, cast, emote or pause."
                    }
                    .into(),
                ));
            }
            KeyCode::Digit5 => {
                let action = self.primary_weapon_skill();
                let changed = self.command(action.command());
                // A used weapon skill has its battle lines; only a refusal
                // is said.
                self.set_notice((!changed).then(|| {
                    self.action_blocker(action)
                        .unwrap_or("Stop moving first")
                        .into()
                }));
            }
            KeyCode::Digit3 => {
                if self.career.manafont_enabled()
                    && self.career.main() == Some(world_core::jobs::Job::BlackMage)
                {
                    let used = self.command(Command::Manafont);
                    self.set_notice(Some(if used { "Manafont active: free learned casts and damage-interruption protection for 60s. One-hour active-time recast." }
                        else { self.manafont_blocker().unwrap_or("Stop moving first") }.into()));
                    return KeyAction::Handled;
                }
                if self.career.abilities_enabled() {
                    let used = self.command(Command::Benediction);
                    self.set_notice(Some(
                        if used {
                            "Benediction restored your HP. One-hour active-time recast."
                        } else {
                            self.benediction_blocker().unwrap_or("Stop moving first")
                        }
                        .into(),
                    ));
                    return KeyAction::Handled;
                }
                let started = self.command(Command::Brace);
                self.set_notice(Some(if started {
                    "Brace active for 0.75s: enemy strikes deal half damage. Movement cancels."
                        .into()
                } else {
                    self.action_blocker(world_core::authority::Action::Brace)
                        .unwrap_or("Brace unavailable")
                        .into()
                }));
            }
            KeyCode::KeyU if self.repeat_crystal_blocker().is_none() => {
                let changed = self.command(Command::RepeatCrystalSpring);
                self.set_notice(Some(
                    if changed {
                        "Crystal Spring repeat accepted. Trade one bass to Endracion with G."
                    } else {
                        "Stop moving before accepting the repeat assignment"
                    }
                    .into(),
                ));
            }
            KeyCode::KeyY if self.repeat_infiltrate_blocker().is_none() => {
                let changed = self.command(Command::RepeatInfiltrateDavoi);
                self.set_notice(Some(
                    if changed {
                        "Infiltrate Davoi repeat accepted. F4 lists the three-code assignment."
                    } else {
                        "Stop moving before accepting the repeat assignment"
                    }
                    .into(),
                ));
            }
            KeyCode::KeyL if self.repeat_davoi_blocker().is_none() => {
                let changed = self.command(Command::RepeatDavoiReport);
                self.set_notice(Some(if changed {
                    "Repeat Davoi Report accepted. E talks to Endracion; F4 shows the assignment."
                } else {
                    "Stop moving before accepting the repeat report"
                }.into()));
            }
            KeyCode::KeyL => {
                let changed = self.command(Command::RepeatHunt);
                self.set_notice(Some(if changed {
                    "Another forest hunt accepted. Defeat Rival again, then report for two salves."
                        .into()
                } else {
                    self.repeat_hunt_blocker()
                        .unwrap_or("Hunt unavailable")
                        .into()
                }));
            }
            KeyCode::KeyN if self.gameplay_presentation() && self.career.campaign().is_some() => {
                self.open_party_window(3);
                self.journal_page = None;
                self.career_choice = None;
                self.inventory_open = false;
                self.help_open = false;
            }
            KeyCode::KeyJ => {
                let changed = self.command(Command::ChangeRole);
                self.set_notice(Some(if changed {
                    format!(
                        "Role changed to {}. Mana and progress retained.",
                        self.role.label()
                    )
                } else {
                    if !self.career.training_actions_allowed() {
                        "This career uses job rules. Medic/Guard are training-only roles."
                    } else {
                        "Role change needs nearby Guide and no practice, cast, emote, dialogue or pause."
                    }.into()
                }));
            }
            KeyCode::KeyX => {
                let changed = self.command(Command::ToggleWeapon);
                self.set_notice(Some(
                    if changed {
                        "Weapon changed."
                    } else if self.career.equipment_enabled() {
                        "Need an owned weapon allowed for this job, unpaused play and no dialogue, cast or active swing."
                    } else if !world_core::job_content::blade_allowed(self.career) {
                        "This job cannot equip the training blade; the item stays in your bag."
                    } else {
                        "Need an owned blade, unpaused play and no dialogue, cast or active swing."
                    }
                    .into(),
                ));
            }
            KeyCode::Digit2 | KeyCode::Digit4 if self.career.main().is_some() => {
                let action = match (key == KeyCode::Digit2, self.career.real_spells_enabled()) {
                    (true, true) => world_core::authority::Action::Cure,
                    (false, true) => world_core::authority::Action::Stone,
                    (true, false) => world_core::authority::Action::Mend,
                    (false, false) => world_core::authority::Action::Ember,
                };
                let changed = self.command(action.command());
                self.set_notice(Some(if changed {
                    "Casting learned spell. Movement interrupts; MP is spent.".into()
                } else {
                    self.action_blocker(action)
                        .unwrap_or("Learned cast unavailable")
                        .into()
                }));
            }
            KeyCode::Digit4 => {
                let started = self.command(Command::CastSpark);
                self.set_notice(Some(if started { "Casting Spark. Movement interrupts; mana is spent." }
                    else { "Spark needs Medic, an active target within 10m/LOS, 15 MP, ready cooldown and no swing/dialogue/pause." }.into()));
            }
            KeyCode::Digit2 => {
                let started = self.command(Command::CastRestore);
                self.set_notice(Some(if started { "Casting Restore. Movement interrupts; mana is spent." }
                    else { "Restore needs Medic role, living injuries, 10 MP, ready cooldown and no swing/dialogue/pause." }.into()));
            }
            KeyCode::Digit1 => {
                let used = self.command(Command::UseSalve);
                self.set_notice(Some(
                    if used {
                        if self.development_controls() {
                            "Training salve used."
                        } else {
                            "Salve used."
                        }
                    } else {
                        "Salve not used: need living injuries, an item and unpaused play."
                    }
                    .into(),
                ));
            }
            // re824: a Trust cipher traded to the Trust giver in dialogue.
            KeyCode::KeyG if self.cipher_trade().is_some() => {
                let cipher = self.cipher_trade().map(|(c, _)| c.item.label());
                let changed = self.command(Command::Trust(
                    world_core::authority::TrustIntent::TradeCipher,
                ));
                self.set_notice(Some(if changed {
                    format!("{} traded.", cipher.unwrap_or("Cipher"))
                } else {
                    "Stop moving before trading".into()
                }));
            }
            KeyCode::KeyG if self.elder_memories_dialogue() => {
                let changed = self.command(Command::HandInElderMemories);
                self.set_notice(Some(
                    if changed {
                        "Elder Memories delivery recorded. Speak again for your next instruction."
                    } else {
                        self.elder_memories_trade_blocker()
                            .unwrap_or("Stop moving first")
                    }
                    .into(),
                ));
            }
            KeyCode::KeyG if self.dialogue_quest().is_some() => {
                let quest = self.dialogue_quest();
                let limit_break = quest == Some(world_core::limit_break::QUEST_ID);
                let mountains = quest == Some(world_core::limit_break::mountains::QUEST_ID);
                let crests = quest == Some(world_core::limit_break::crests::QUEST_ID);
                let clouds = quest == Some(world_core::limit_break::clouds::QUEST_ID);
                let stars = quest == Some(world_core::limit_break::stars::QUEST_ID);
                let stars_report =
                    stars && self.stars.phase() == world_core::limit_break::stars::Phase::Won;
                let maat = self.conversation.npc_id() == Some(world_core::limit_break::MAAT);
                let changed = self.command(Command::HandInQuest);
                self.set_notice(Some(
                    if changed && stars {if stars_report {"Shattering Stars victory reported. The earned level limit is75; gain EXP normally."} else {"Invitation recorded. Keep your testimony until Burning Circle admission."}}
                    else if changed && clouds {
                        if maat {
                            "Riding on the Clouds complete. Level limit raised to70."
                        } else {
                            "Traded one Kindred's Seal for a strange stone. F4 shows progress."
                        }
                    } else if changed && limit_break {
                        "In Defiant Challenge complete. Level limit raised to 55."
                    } else if changed && crests {
                        "Whence Blows the Wind complete. Level limit raised to 65."
                    } else if changed && mountains {
                        "Atop the Highest Mountains complete. Level limit raised to 60."
                    } else if changed
                        && quest.is_some_and(|id| world_core::limit_break::beyond::quest(id).is_some())
                    {
                        // re791: the Nomad Moogle's step; the log narrates it.
                        "Nomad Moogle: done, kupo! The battle log and F4 show what changed."
                    } else if changed {
                        "Quest delivery complete. Items traded and gil recorded."
                    } else {
                        self.quest_hand_in_blocker().unwrap_or("Stop moving first")
                    }
                    .into(),
                ));
            }
            KeyCode::KeyG if self.journey_dialogue() => {
                let changed = self.command(Command::TradeJourneyAbroad);
                self.set_notice(Some(
                    if changed {
                        "Journey Abroad delivery recorded."
                    } else {
                        self.journey_trade_blocker()
                            .unwrap_or("Stop moving before trading")
                    }
                    .into(),
                ));
            }
            KeyCode::KeyG if self.drill_dialogue() => {
                let changed = self.command(Command::HandInRescueDrill);
                self.set_notice(Some(
                    if changed {
                        "Sword delivered. Return to Vicorpasse for the certificate."
                    } else {
                        self.drill_trade_blocker()
                            .unwrap_or("Stop moving before trading")
                    }
                    .into(),
                ));
            }
            KeyCode::KeyG
                if self.conversation.npc_id() == Some(world_core::nation_mission::ENDRACION) =>
            {
                let changed = self.command(Command::HandInNationMission);
                self.set_notice(Some(
                    if changed {
                        "Mission progress recorded. F4 shows the next step."
                    } else {
                        self.nation_mission_hand_in_blocker()
                            .unwrap_or("Stop moving first")
                    }
                    .into(),
                ));
            }
            KeyCode::KeyG => {
                let exchanged = self.command(Command::Exchange);
                self.set_notice(Some(if exchanged {"Exchanged token for two salves and a training blade."} else {"Exchange needs a token, room for salves/blade and a nearby Guide outside dialogue/pause."}.into()));
            }
            KeyCode::KeyF => {
                self.command(Command::Practice);
            }
            KeyCode::Space => {
                self.command(Command::Attack);
            }
            KeyCode::F11 => {
                self.fire_ranged_request();
            }
            KeyCode::KeyC => {
                let stop = self.auto_attack.is_some()
                    || self
                        .practice
                        .is_some_and(|round| round.player_swing.is_some());
                let action = if stop {
                    world_core::authority::Action::Disengage
                } else {
                    world_core::authority::Action::Engage
                };
                let changed = self.command(action.command());
                self.set_notice(Some(
                    if changed {
                        if stop {
                            "Disengaged. Pending strike cancelled; hostile enemies still attack."
                        } else {
                            "Attack engaged. Move into melee reach; C disengages."
                        }
                    } else {
                        self.action_blocker(action)
                            .unwrap_or("Combat action unavailable")
                    }
                    .into(),
                ));
            }
            KeyCode::KeyV if self.battlefield_dialogue() => {
                let changed = self.command(Command::EnterBattlefield);
                self.set_notice(Some(if changed {"Battle entered. Select a target and use Attack or magic; the fifteen-minute limit has begun."}else{self.battlefield_entry_blocker().unwrap_or("Stop moving first")}.into()));
            }
            KeyCode::KeyV => {
                self.command(Command::Emote(world_core::emote::Kind::Wave));
            }
            KeyCode::KeyB if self.maat_transport_dialogue() => {
                let changed = self.command(Command::MaatTransport);
                self.set_notice(Some(
                    if changed {
                        "Maat is preparing transport. Your testimony and resources are retained."
                    } else {
                        self.maat_transport_blocker().unwrap_or("Stop moving first")
                    }
                    .into(),
                ));
            }
            KeyCode::KeyB if self.stars_circle_dialogue() => {
                let inside = self.stars.inside();
                let changed = self.command(Command::UseStarsCircle);
                self.set_notice(Some(if changed {if inside {"Solo battlefield left. Costs remain spent; acquire a new testimony for another attempt."}else{"Shattering Stars entered. Ten minutes include preparation. Support jobs and companions are suspended."}}else{self.stars_circle_blocker().unwrap_or("The room arrival or return is obstructed; nothing was spent.")}.into()));
            }
            KeyCode::KeyB => {
                self.command(Command::Emote(world_core::emote::Kind::Bow));
            }
            KeyCode::KeyR => self.respawn(),
            KeyCode::KeyP => self.toggle_pause(),
            KeyCode::KeyE | KeyCode::Enter if self.room_talk() => {}
            // Enter on a targeted enemy (or in a fight) opens the battle
            // menu before it talks to whoever stands nearby.
            KeyCode::Enter | KeyCode::NumpadEnter
                if self.enemy_in_hand() && self.open_command_menu() => {}
            KeyCode::KeyE | KeyCode::Enter if self.interact() => {}
            KeyCode::Enter | KeyCode::NumpadEnter if self.open_command_menu() => {}
            KeyCode::Escape if self.conversation.is_open() => self.close_dialogue(),
            KeyCode::Escape if self.projectile.aiming() => {
                let cancelled = self.command(Command::CancelRanged);
                self.set_notice(Some(
                    if cancelled {
                        "Shot cancelled; ammunition remains spent."
                    } else {
                        "Shot cannot be cancelled now."
                    }
                    .into(),
                ));
            }
            KeyCode::Escape if self.item_use.busy() || self.medicine.busy(0) => {
                self.command(Command::CancelItemUse);
            }
            // A target neither fought nor locked on is let go first; the
            // next press opens the game menu.
            KeyCode::Escape if self.idle_target() => self.clear_target(),
            KeyCode::Escape => self.open_pause_menu(),
            _ => return KeyAction::Ignored,
        }
        KeyAction::Handled
    }

    fn fire_ranged_request(&mut self) -> bool {
        if let Some(reason) = self.fire_ranged_blocker() {
            self.set_notice(Some(reason.into()));
            return false;
        }
        let changed = self.command(Command::FireRanged);
        self.set_notice(Some(
            if changed {
                "Ranged action started; move/Escape cancels during aim."
            } else {
                "Ranged action unavailable."
            }
            .into(),
        ));
        changed
    }

    /// The area `/debug warp` asked for since the last call.
    pub fn take_debug_warp(&mut self) -> Option<String> {
        self.debug_warp.take()
    }
    fn development_controls(&self) -> bool {
        self.area.is_none() || self.debug_tools
    }
    /// A hostile actor's HP as shown now, and its maximum.
    fn enemy_hp(&self, id: u32) -> (u16, u16) {
        let maximum = if self.career.encounters_enabled() {
            world_core::enemies::builtin()
                .ok()
                .and_then(|c| c.actor(id).ok())
                .map_or(world_core::area_combat::HP, |d| d.hp)
        } else {
            world_core::area_combat::HP
        };
        match self.round_for_actor(id) {
            Some(r) if r.active() => (self.shown_round_hp(&r).1, r.max_hp()),
            // Out of its fight it keeps the HP it had and regains it slowly.
            round => self
                .monster_regen
                .resting_hp(id)
                .or_else(|| round.map(|r| (self.shown_round_hp(&r).1, r.max_hp())))
                .unwrap_or((maximum, maximum)),
        }
    }
    /// The gauge of the enemy being fought, kept by the party list whatever
    /// is targeted or locked on (`ui::enemy`). Classic leaves it out while
    /// that enemy is the target: its target window stands there and shows it.
    pub fn enemy_gauge(&self) -> Option<ui::enemy::EnemyGauge> {
        let id = self.battle_target()?;
        if !self.modern_ui() && self.selected_target == Some(id) {
            return None;
        }
        let npc = self
            .npcs
            .iter()
            .find(|n| n.id == id && self.npc_visible(id))?;
        let (hp, max) = self.enemy_hp(id);
        Some(ui::enemy::EnemyGauge {
            name: self.shown_name(npc),
            hp: (hp.into(), max.into()),
        })
    }
    pub fn game_ui_model(&self, name: &str) -> ui::game::Model {
        let progress = self.career.main().and_then(|job| {
            self.career
                .progress(job, world_core::job_content::rules_for(self.career).ok()?)
                .ok()
        });
        let caps = self.resource_caps();
        // Modern's bar at the top belongs to the enemy being fought; another
        // actor selected meanwhile is named under it.
        let seen = |id: u32| {
            self.npcs
                .iter()
                .find(|n| n.id == id && self.npc_visible(id))
        };
        let fought = self
            .battle_target()
            .filter(|_| self.modern_ui())
            .filter(|id| seen(*id).is_some());
        let selected = self.selected_target.filter(|id| Some(*id) != fought);
        let friend = self.friendly_target_view().filter(|_| fought.is_none());
        let target = fought.or(selected).and_then(seen).map(|npc| {
            let hostile = self.area.as_ref().is_some_and(|a| {
                a.actor(npc.id)
                    .is_some_and(|a| a.role == world_core::area::Role::Hostile)
            });
            let hp = if hostile {
                Some(self.enemy_hp(npc.id))
            } else {
                None
            };
            let other = selected.filter(|_| fought.is_some()).and_then(seen);
            let note = match other {
                Some(other) if self.hostile(other.id) => {
                    let (hp, max) = self.enemy_hp(other.id);
                    format!(
                        "Target: {}  {}%",
                        self.shown_name(other),
                        (u32::from(hp) * 100).div_ceil(u32::from(max.max(1)))
                    )
                }
                Some(other) => format!("Target: {}", self.shown_name(other)),
                None => {
                    let mut told = self
                        .enemy_examined(npc.id)
                        .filter(|_| hostile)
                        .map_or_else(String::new, |e| e.label());
                    if let Some(first) = told.get_mut(..1) {
                        first.make_ascii_uppercase();
                    }
                    told
                }
            };
            ui::game::Target {
                name: self.shown_name(npc),
                distance: format!("{:.1}'", npc.position.distance(self.player.position)),
                hostile,
                notorious: self.notorious(npc.id),
                note,
                hp,
                detail: format!(
                    "{} | {:.1}m | {}",
                    if hostile {
                        self.enemy_difficulty(npc.id).unwrap_or("Enemy")
                    } else {
                        "Character"
                    },
                    npc.position.distance(self.player.position),
                    if hostile { "C Attack" } else { "E Talk" }
                ),
            }
        });
        let target = target.or(friend);
        let mut chat = self.chat_lines();
        if let Some(title) = chat.first_mut() {
            *title = if self.battle_view {
                "Battle log | F3 Chat | T Type"
            } else {
                "Local chat | F3 Battle | T Type"
            }
            .into();
        }
        let support_label = self
            .career
            .support_level_for_selected(
                world_core::job_content::rules_for(self.career).expect("validated support HUD"),
            )
            .ok()
            .flatten()
            .map_or(String::new(), |(job, level)| {
                format!(" / {} Lv {}", job.label(), level)
            });
        ui::game::Model {
            gil: self.wallet.enabled().then_some(self.wallet.gil()),
            modal: self.game_modal(),
            name: name.into(),
            job: self.career.main().map_or("Traveler".into(), |job| {
                format!(
                    "{}  Lv {}{}",
                    job.label(),
                    progress.as_ref().map_or(1, |p| p.level),
                    support_label
                )
            }),
            hp: (self.shown_player_hp(), caps.hp),
            mp: (self.magic.mana, caps.mp),
            tp: self.tactical.amount(),
            exp: progress.and_then(|p| p.next_level_xp.map(|next| (p.level_xp, next))),
            status: if self.projectile.busy() && !self.paused {
                format!(
                    "Ranged {} | {:.1}s",
                    self.projectile.phase().label(),
                    f32::from(self.projectile.remaining()) / 60.
                )
            } else if self.medicine.busy(0) && !self.paused {
                format!(
                    "{} {:.1}/1s",
                    self.medicine.current_item(0).label(),
                    f32::from(world_core::medicine::ACTIVATION - self.medicine.remaining(0)) / 60.
                )
            } else if self.item_use.busy() && !self.paused {
                format!(
                    "Instant Warp {:.1}/10s",
                    f32::from(world_core::item_use::WARP_TICKS - self.item_use.remaining()) / 60.
                )
            } else {
                (if self.player_asleep() {
                    "Asleep — damage or Cure wakes you"
                } else if self.health.hp == 0 && self.career.campaign().is_some() {
                    "Downed | R Home point"
                } else if self.health.hp == 0 {
                    "Downed | R Return"
                } else if self.paused {
                    "Paused | P Resume"
                } else if self.party_battle.traits_extra.petrified(0) {
                    "Petrified — cannot act"
                } else if self.party_battle.traits_extra.slowed(0) {
                    "Gravity — movement and attack slowed"
                } else if self.party_battle.traits.virus(0) > 0 {
                    "Virus — healing halved"
                } else if self.thf.hidden() {
                    "Hidden — acting breaks it"
                } else if let Some(status) = self.afflictions.label(0) {
                    status
                } else if self.pet_effects.slow_remaining(0) > 0 {
                    "Slow — melee recovery increased"
                } else if self.health.resting.is_some() {
                    "Resting"
                } else if self.auto_attack.is_some() {
                    "Auto-attack   C Stop"
                } else {
                    "F1 Controls   F4 Quests   I Inventory"
                })
                .into()
            },
            message: self.field_notice(),
            target,
            objective: self.objective_line(),
            objective_detail: if self.stars.inside() {
                if self.stars.in_trial() {
                    let seconds = (world_core::limit_break::stars::DEADLINE - self.stars.elapsed())
                        .div_ceil(60);
                    format!(
                        "{:02}:{:02} | Solo | No party/subjob",
                        seconds / 60,
                        seconds % 60
                    )
                } else {
                    "Solo trial ended | Leave at the battlefield return; R Home if defeated".into()
                }
            } else if let Some(ticks) = self.battle_group.remaining_ticks() {
                let seconds = ticks.div_ceil(60);
                if self.battle_group.phased() {
                    format!(
                        "Shadow Lord form {} | {} | {}:{:02}",
                        if self.battle_group.second_phase_active(self.practice) {
                            2
                        } else {
                            1
                        },
                        self.battle_group.barrier(self.practice).label(),
                        seconds / 60,
                        seconds % 60
                    )
                } else {
                    format!(
                        "{} foes alive | Battle {:02}:{:02}",
                        self.battle_group.living(self.practice),
                        seconds / 60,
                        seconds % 60
                    )
                }
            } else {
                self.area_objective_def
                    .as_ref()
                    .map_or("Explore the area".into(), |d| {
                        format!("{} enemies | {} job EXP", d.required(), d.reward())
                    })
            },
            chat,
        }
    }
    pub fn gameplay_presentation(&self) -> bool {
        !self.development_controls()
    }
    /// The game menu (or its retreat confirmation), when it is open.
    fn pause_modal(&self) -> Option<ui::game::Modal> {
        let menu = self.pause_menu.as_ref()?;
        if let Some(epoch) = menu.confirm_retreat {
            return Some(ui::game::Modal::HollaRetreat {
                offer: ui::game::HollaRetreatChoice {
                    epoch,
                    blocker: self
                        .holla_retreat_offer()
                        .filter(|o| o.epoch == epoch)
                        .map_or_else(
                            || Some("Holla attempt changed; cancel this confirmation".into()),
                            |o| o.blocker,
                        ),
                },
                busy: self.storage_pending() || self.pending_service().is_some(),
                yes: menu.retreat_yes,
            });
        }
        Some(ui::game::Modal::Pause {
            selected: menu.selected as u8,
            confirm_exit: menu.confirm_exit,
            busy: self.storage_pending(),
            online: self.online(),
            message: menu.message.clone(),
            error_detail: menu.error_detail.clone(),
            retreat: self.holla_retreat_offer(),
        })
    }
    fn game_modal(&self) -> Option<ui::game::Modal> {
        // The game menu takes every key while it is open, so it is drawn
        // above any other window: a hidden menu would act on keys meant
        // for the window on screen.
        if self.gameplay_presentation() && self.preferences_modal().is_none() {
            if let Some(modal) = self.pause_modal() {
                return Some(modal);
            }
        }
        if let Some(modal) = self.downed_modal() {
            return Some(modal);
        }
        if let Some(modal) = self.macro_modal() {
            return Some(modal);
        }
        if let Some(modal) = self.books_modal() {
            return Some(modal);
        }
        if let Some(modal) = self.quest_guide_modal() {
            return Some(modal);
        }
        if let Some(selected) = self.hud_nav.emote_choice {
            return Some(ui::game::Modal::Emotes {
                selected,
                rows: self.emote_rows(),
            });
        }
        if self.pause_menu.is_none() && self.gameplay_presentation() {
            if let Some(modal) = self.kazham_modal() {
                return Some(modal);
            }
            if let Some(modal) = self.room_modal() {
                return Some(modal);
            }
            if let Some(modal) = self.warp_modal() {
                return Some(modal);
            }
        }
        if let Some(modal) = self.merit_modal() {
            return Some(modal);
        }
        if let Some(modal) = self.job_point_modal() {
            return Some(modal);
        }
        if let Some(modal) = self.fishing_modal() {
            return Some(modal);
        }
        if let Some(modal) = self.synthesis_modal() {
            return Some(modal);
        }
        if let Some(modal) = self.treasure_modal() {
            return Some(modal);
        }
        if let Some(modal) = self.trade_modal() {
            return Some(modal);
        }
        if self.party_ability_choice.is_some() {
            return Some(self.party_abilities_modal());
        }
        if self.skillchains_open {
            return Some(self.skillchains_modal());
        }
        if self.maat_trials_open {
            return Some(self.maat_trials_modal());
        }
        if self.weapon_skill_choice.is_some() {
            return Some(self.weapon_skills_modal());
        }
        if self.ability_choice.is_some() {
            return Some(self.abilities_modal());
        }
        if self.skills_open {
            use world_core::melee_skills::{self, Skill};
            if self.skills_page == 5 {
                // re876: the crafting skills and guild ranks.
                return Some(ui::game::Modal::Skills {
                    page: 5,
                    family_blocker: None,
                    blade_blocker: None,
                    defense_blocker: None,
                    ranged_blocker: None,
                    fire_blocker: None,
                    attributes: self.craft_details(),
                    combat: String::new(),
                    attribute_blocker: None,
                    physical_blocker: None,
                    trait_blocker: None,
                    traits_enabled: false,
                    rows: self.craft_skill_rows(),
                    summary: "Synthesis: the main menu's Synthesis (recipes, rank tests, the \
                              crafting satchel). A rank caps its craft at (rank + 1) x 10; \
                              Expert reaches 110.0."
                        .into(),
                });
            }
            if self.skills_page == 6 {
                use world_core::magic_skills::{self, Skill};
                return Some(ui::game::Modal::Skills {
                    page: 6,
                    family_blocker: None,
                    blade_blocker: None,
                    defense_blocker: None,
                    ranged_blocker: None,
                    fire_blocker: None,
                    attributes: Vec::new(),
                    combat: String::new(),
                    attribute_blocker: None,
                    physical_blocker: None,
                    trait_blocker: None,
                    traits_enabled: false,
                    rows: Skill::ALL
                        .into_iter()
                        .map(|skill| {
                            let raw = self.magic_skills.raw(self.career, skill);
                            format!(
                                "{}  {}.{} / {}  (effective {})",
                                skill.label(),
                                raw / 10,
                                raw % 10,
                                magic_skills::active_cap(self.career, skill),
                                self.magic_skills.effective(self.career, skill)
                            )
                        })
                        .collect(),
                    summary: "Finishing a spell can raise its skill, up to the cap of your \
                              job and level. Below the cap, enemies resist it more often."
                        .into(),
                });
            }
            if self.skills_page == 4 {
                return Some(ui::game::Modal::Skills {
                    page: 4,
                    family_blocker: None,
                    blade_blocker: None,
                    defense_blocker: None,
                    ranged_blocker: None,
                    fire_blocker: None,
                    attributes: self.trait_details(),
                    combat: String::new(),
                    attribute_blocker: None,
                    physical_blocker: None,
                    trait_blocker: if self.trait_pack_enabled() {
                        None
                    } else {
                        self.trait_pack_blocker().map(str::to_owned)
                    },
                    traits_enabled: self.trait_pack_enabled(),
                    rows: self.trait_rows(),
                    summary: self.trait_summary(),
                });
            }
            let base_rows = match self.skills_page {
                0 => Skill::ALL.as_slice(),
                1 => Skill::EXTENDED.as_slice(),
                2 => &[Skill::Evasion, Skill::Guard, Skill::Shield, Skill::Parry],
                _ => Skill::RANGED.as_slice(),
            };
            let rows = base_rows
                .iter()
                .copied()
                .chain(
                    (self.skills_page == 1)
                        .then_some(world_core::blade_skills::FAMILIES)
                        .into_iter()
                        .flatten(),
                )
                .map(|skill| {
                    if !self.tactical.skills.enabled() {
                        let old = match skill {
                            Skill::Sword => Some(self.sword_study.proficiency()),
                            Skill::Staff => Some(self.staff_study.proficiency()),
                            Skill::Dagger => Some(self.dagger_study.proficiency()),
                            Skill::HandToHand => Some(self.hand_study.proficiency()),
                            _ => None,
                        };
                        return format!(
                            "{}  {}",
                            skill.label(),
                            old.map_or_else(
                                || "not tracked by legacy rules".into(),
                                |v| format!("legacy study {v}/5")
                            )
                        );
                    }
                    if self.skills_page == 1 && !self.tactical.skills.extension_enabled() {
                        return format!("{}  adopt melee families", skill.label());
                    }
                    if world_core::blade_skills::index(skill).is_some()
                        && !self.tactical.skills.blades_enabled()
                    {
                        return format!("{}  adopt blade skills", skill.label());
                    }
                    if Skill::DEFENSIVE.contains(&skill) && !self.tactical.skills.defense_enabled()
                    {
                        return format!("{}  adopt defenses", skill.label());
                    }
                    if self.skills_page == 3 && !self.tactical.skills.ranged_enabled() {
                        return format!("{}  adopt ranged skills", skill.label());
                    }
                    let raw = self.tactical.skills.raw(skill);
                    let cap = melee_skills::active_cap(self.career, skill);
                    let effective = self.tactical.skills.effective(self.career, skill);
                    format!(
                        "{}  {}.{} / {}  (effective {})",
                        skill.label(),
                        raw / 10,
                        raw % 10,
                        cap,
                        effective
                    )
                })
                .collect();
            let summary = if self.tactical.skills.enabled() {
                format!(
                    "Equipped: {} | Accuracy {} | Evasion {} | TP/hit {}. Skill rises through eligible combat. Full stats/traits remain approximate.",
                    melee_skills::weapon(self.inventory).label(),
                    self.afflictions.accuracy(
                        0,
                        self.tactical.abilities.accuracy(
                            0,
                            self.tactical.skills.accuracy(self.career, self.inventory)
                        )
                    ),
                    self.tactical
                        .abilities
                        .evasion(0, self.tactical.skills.evasion(self.career)),
                    melee_skills::tp_for_delay(melee_skills::player_delay(
                        self.career,
                        self.inventory
                    ))
                )
            } else {
                "Legacy five-hit study and fixed TP rules. Upgrade this campaign to enable numeric combat skills.".into()
            };
            let summary = if self.skills_page == 3 {
                "F11 fires once. 1 ammo is spent on start; moving/Escape cancels without refund. Returning throws use no ammo. Timing, distance and damage include authored approximations. Ranged Blind/Paralyze is provisional.".into()
            } else if self.skills_page == 2 {
                "Parry cancels eligible hits. Guard and shields reduce damage. Skills rise on successful defenses. Facing and equipment matter. Proc rates and some formulas are authored approximations.".into()
            } else if self.skills_page == 1 {
                if self.weapon_skills.enabled() {
                    "Melee skills grow through eligible hits. W opens earned weapon skills. Equipped family, job, effective skill and TP govern use. Damage coefficients include authored approximations; skillchains remain pending.".into()
                } else {
                    "Melee skills grow through eligible hits. Two-handed weapons use distinct stats and cadence. Weapon skills need separate adoption; press W for requirements. Earned job levels and owned equipment are required.".into()
                }
            } else if self.party_battle.physical.enabled() {
                "STR: ATK/fSTR; DEX: ACC/crit; VIT: DEF/fSTR/Chakra; AGI: EVA/crit; MND: Stoneskin. INT/CHR combat pending. Base stats above50, NPC profiles and damage distribution approximate.".into()
            } else if self.party_battle.attributes.enabled() {
                format!(
                    "MND/Stoneskin and VIT/Chakra active; other attribute combat effects pending. {summary}"
                )
            } else {
                summary
            };
            let summary = if let Some(race) = self.party_battle.race_attributes.race() {
                let label = match race {
                    world_core::attributes::Race::Hume => "Hume",
                    world_core::attributes::Race::Elvaan => "Elvaan",
                    world_core::attributes::Race::Tarutaru => "Tarutaru",
                    world_core::attributes::Race::Mithra => "Mithra",
                    world_core::attributes::Race::Galka => "Galka",
                };
                format!("{summary} Race attributes: {label} (approx); its HP and MP, too.")
            } else {
                summary
            };
            let attributes = if self.party_battle.attributes.enabled() {
                let v = self.player_attributes();
                world_core::attributes::Attribute::ALL
                    .into_iter()
                    .map(|a| format!("{} {} (approx)", a.label(), v.get(a)))
                    .collect()
            } else {
                vec![
                    "Attributes not adopted".into(),
                    self.attribute_adoption_blocker()
                        .unwrap_or("Ready at home")
                        .into(),
                ]
            };
            return Some(ui::game::Modal::Skills {
                page: self.skills_page,
                family_blocker: self.combat_family_adoption_blocker().map(str::to_owned),
                blade_blocker: self.blade_adoption_blocker().map(str::to_owned),
                defense_blocker: self.defense_adoption_blocker().map(str::to_owned),
                ranged_blocker: self.ranged_adoption_blocker().map(str::to_owned),
                fire_blocker: self.fire_ranged_blocker().map(str::to_owned),
                rows,
                summary,
                combat: if self.skills_page == 3 {
                    let shot = self.projectile.pending().map(|p| p.shot).or_else(|| {
                        world_core::ranged_gear::shot(
                            self.inventory.equipped(world_core::loadout::Slot::Range),
                            self.inventory.equipped(world_core::loadout::Slot::Ammo),
                            self.career,
                        )
                        .ok()
                    });
                    shot.map_or_else(
                        || "Ranged | Equip compatible Range/Ammo".into(),
                        |shot| {
                            let f = world_core::ranged_combat::player(self, shot);
                            let cost = shot.consume.map_or_else(
                                || "Reusable".into(),
                                |i| format!("Ammo {}", self.inventory.count(i)),
                            );
                            format!(
                                "RATK {} | RACC {} | {cost} | TP {}",
                                f.attack,
                                f.accuracy,
                                world_core::melee_skills::tp_for_delay(shot.delay())
                            )
                        },
                    )
                } else if self.party_battle.physical.enabled() {
                    let f = world_core::physical::player(self);
                    let mut line = format!(
                        "ATK {} | DEF {} | ACC {} | EVA {}",
                        f.attack, f.defense, f.accuracy, f.evasion
                    );
                    // The nation rank and its bar (`world_core::rank_points`).
                    if let Some(rank) = self.rank_line().filter(|_| self.skills_page == 0) {
                        line.push_str(" | ");
                        // Three figures: the board shows two a line.
                        line.push_str(&rank.replace(" points [", " points | ["));
                    }
                    line
                } else {
                    format!(
                        "Legacy melee | {}",
                        self.physical_adoption_blocker()
                            .unwrap_or("Ready to adopt at home")
                    )
                },
                attributes,
                attribute_blocker: self.attribute_adoption_blocker().map(str::to_owned),
                physical_blocker: self.physical_adoption_blocker().map(str::to_owned),
                trait_blocker: None,
                traits_enabled: self.trait_pack_enabled(),
            });
        }
        if !self.gameplay_presentation() {
            return None;
        }
        if let Some(panel) = self.preferences_modal() {
            return Some(panel);
        }
        if let Some(modal) = self.pause_modal() {
            return Some(modal);
        }
        if self.storage_pending() || self.help_open || self.chat.open() {
            return None;
        }
        if let Some(selected) = self.party_choice {
            return Some(self.party_modal(selected));
        }
        if let Some(page) = self.journal_page {
            let entries = self.journal_pages();
            let page = page.min(entries.len() - 1);
            return Some(ui::game::Modal::Journal {
                kind: if entries[page].1 == quest_guide::EMINENCE_PAGE {
                    ui::game::JournalKind::Eminence
                } else {
                    self.journal_kind(entries[page].0)
                },
                page,
                pages: entries.len(),
                title: entries[page].1.clone(),
                body: entries[page].2.clone(),
            });
        }
        if self.shop.is_some() {
            return Some(self.shop_modal());
        }
        if let Some(selected) = self.career_choice {
            let job_index = (self.career.campaign().is_some()
                && (Self::JOB_BASE..Self::MAGIC_BASE).contains(&selected))
            .then_some(selected.saturating_sub(2) as u8);
            let selected = if job_index.is_some() {
                0
            } else {
                self.selected_dark_magic(selected).map_or_else(
                    || self.selected_magic(selected) as u16,
                    |spell| 1000 + spell as u16,
                )
            };
            let jobs = self.career.campaign().map(|_| ui::game::JobService {
                support_mode: self.support_menu,
                support_status: if self.career.support().ready() {
                    "Support level uses earned EXP, up to your main level. No support EXP."
                        .into()
                } else if self.career.support().pending_zone() {
                    "Leave Selbina before choosing support.".into()
                } else {
                    "At main level 18, complete Elder Memories (Isacio, Selbina) or The Old Lady (Vera, Mhaura).".into()
                },
                clear_support_blocker: self.support_selection_blocker(None).map(str::to_owned),
                selected: job_index,
                blocker: if !self.online() {
                    Some("Connection unavailable".into())
                } else if self.support_menu {
                    job_index
                        .and_then(|i| {
                            self.support_selection_blocker(Some(
                                world_core::jobs::Job::ROSTER[usize::from(i)],
                            ))
                        })
                        .map(str::to_owned)
                } else if job_index.is_some_and(|i| {
                    self.career.main() == Some(world_core::jobs::Job::ROSTER[usize::from(i)])
                }) {
                    Some("Already selected; progress retained".into())
                } else if let Some(i) = job_index {
                    self.job_choice_blocker(world_core::jobs::Job::ROSTER[usize::from(i)])
                        .map(str::to_owned)
                } else {
                    self.job_selection_blocker().map(str::to_owned)
                },
                locked: (0..world_core::jobs::Job::ROSTER.len())
                    .filter(|row| self.job_row_locked(*row))
                    .map(|row| row as u8)
                    .collect(),
            });
            let mut spells = self
                .real_magic
                .spells()
                .iter()
                .copied()
                .map(|spell| {
                    let def = self.real_magic.definition(spell);
                    let learned = self.real_magic.knows(self.career, spell);
                    let eligible = world_core::jobs::Job::ROSTER
                        .into_iter()
                        .filter_map(|job| {
                            def.required_level(job)
                                .map(|level| format!("{} {}", job.label(), level))
                        })
                        .collect::<Vec<_>>()
                        .join(" / ");
                    ui::game::SpellChoice {
                        cancel_blocker: if spell != world_core::spellbook::Spell::Stoneskin
                            || !self.online()
                            || self.party_battle.absorption.at(0).capacity == 0
                        {
                            Some("No active shield".into())
                        } else {
                            None
                        },
                        id: spell as u16,
                        cast_blocker: if self.online() {
                            self.real_spell_blocker_for(
                                spell,
                                if spell.friendly() {
                                    self.magic_friend()
                                } else {
                                    None
                                },
                            )
                            .map(str::to_owned)
                        } else {
                            Some("Connection unavailable".into())
                        },
                        label: def.label.into(),
                        learned,
                        scrolls: self.inventory.count(def.scroll.item()),
                        blocker: if !self.online() {
                            Some("Connection unavailable".into())
                        } else {
                            self.real_scroll_learning_blocker(def.scroll)
                                .map(str::to_owned)
                        },
                        details: vec![
                            format!(
                                "MP {} | Cast {:.1}s | Recast {:.1}s",
                                def.mp,
                                f32::from(def.casting_ticks) / 60.,
                                f32::from(def.recast_ticks) / 60.
                            ),
                            if world_core::complete_magic::contains(spell) {
                                world_core::complete_magic::describe(spell)
                            } else if spell.elemental_area() {
                                format!(
                                    "Area 10m | Cast range 20m | Base damage {}",
                                    self.spell_power_shown(spell)
                                )
                            } else if spell == world_core::spellbook::Spell::Stoneskin {
                                format!(
                                    "Absorb {} | Skill {}/{} | MND~{}",
                                    world_core::stoneskin::potency(
                                        self.party_battle.enhancing.player_skill(self.career),
                                        if self.party_battle.attributes.enabled() {
                                            self.player_attributes()
                                                .get(world_core::attributes::Attribute::Mind)
                                        } else {
                                            world_core::stoneskin::player_mind(self.career)
                                        }
                                    ),
                                    self.party_battle.enhancing.player_skill(self.career),
                                    world_core::stoneskin::active_cap(self.career),
                                    if self.party_battle.attributes.enabled() {
                                        self.player_attributes()
                                            .get(world_core::attributes::Attribute::Mind)
                                    } else {
                                        world_core::stoneskin::player_mind(self.career)
                                    }
                                )
                            } else if spell.control() {
                                world_core::control_magic::describe(spell)
                            } else if spell.support() {
                                world_core::support_magic::describe(spell)
                            } else if self.real_magic.expanded() {
                                format!(
                                    "{} | {} (approx)",
                                    if self.real_magic.party_enabled()
                                        && def.effect == world_core::spellbook::Effect::RestoreHp
                                    {
                                        "Restores target HP"
                                    } else {
                                        world_core::campaign_magic::effect_label(def.effect)
                                    },
                                    self.spell_power_shown(spell)
                                )
                            } else {
                                world_core::campaign_magic::effect_label(def.effect).into()
                            },
                            if world_core::complete_magic::contains(spell) && !spell.support() {
                                if let Some(i) = world_core::spell_travel::anchor(spell) {
                                    format!(
                                        "{eligible} | Anchor {}",
                                        if self.real_magic.travel_anchor_registered(i) {
                                            "registered"
                                        } else {
                                            "not visited"
                                        }
                                    )
                                } else {
                                    let actor = if spell.friendly() {
                                        self.magic_friend().map_or(0, |m| m as u32)
                                    } else {
                                        self.practice.map_or(0, |r| r.opponent.npc_id())
                                    };
                                    let effect = self
                                        .real_magic
                                        .complete_effects()
                                        .at(actor, world_core::complete_magic::slot(spell));
                                    format!(
                                        "{eligible} | {}",
                                        effect.map_or_else(
                                            || "No active effect".into(),
                                            |e| format!("{}s remaining", e.remaining.div_ceil(60))
                                        )
                                    )
                                }
                            } else if spell == world_core::spellbook::Spell::Stoneskin {
                                let shield = self.party_battle.absorption.at(0);
                                format!(
                                    "{eligible} | Shield {} / {}s | self only",
                                    shield.capacity,
                                    shield.remaining.div_ceil(60)
                                )
                            } else if spell.control() {
                                let id = self.practice.map_or(0, |r| r.opponent.npc_id());
                                let buff = self.battle_group.controls.buff_for(id, spell);
                                format!(
                                    "{eligible} | {}",
                                    buff.spell.map_or_else(
                                        || "No active effect".into(),
                                        |s| format!(
                                            "{} {}s",
                                            s.definition().label,
                                            buff.remaining.div_ceil(60)
                                        )
                                    )
                                )
                            } else if spell.support() {
                                let buff = self
                                    .real_magic
                                    .effects
                                    .buff_for(self.magic_friend().map_or(0, |m| m as u8), spell);
                                format!(
                                    "{eligible} | {}",
                                    buff.spell.map_or_else(
                                        || "No active effect".into(),
                                        |s| format!(
                                            "{} {}s",
                                            s.definition().label,
                                            buff.remaining.div_ceil(60)
                                        )
                                    )
                                )
                            } else {
                                eligible
                            },
                        ],
                    }
                })
                .collect::<Vec<_>>();
            if self.career.campaign().is_some() {
                spells.extend(world_core::dark_magic::Spell::EVERY.into_iter().map(|spell| {
                    let d = spell.definition();
                    ui::game::SpellChoice {
                        id: 1000 + spell as u16,
                        label: d.label.into(),
                        learned: self.dark_magic.learned(spell),
                        scrolls: self.inventory.count(spell.scroll_item()),
                        blocker: if self.online() { self.dark_magic_learn_blocker(spell).map(str::to_owned) }
                            else { Some("Connection unavailable".into()) },
                        cast_blocker: if self.online() { self.dark_magic_cast_blocker(spell).map(str::to_owned) }
                            else { Some("Connection unavailable".into()) },
                        cancel_blocker: Some("Move to interrupt; payment retained".into()),
                        details: vec![
                            format!("Dark Knight {} | MP {} | Cast {:.1}s | Recast {:.1}s", d.level, d.mp,
                                f32::from(d.cast_ticks) / 60., f32::from(d.recast_ticks) / 60.),
                            format!("Cooldown {:.1}s | Endracion {} gil | B buy | Enter learn | C cast",
                                self.effective_master_recast(
                                    world_core::bard_tempo::Channel::Dark(spell),
                                    u32::from(self.dark_magic.recast(spell)),
                                ) as f32 / 60., d.price),
                            if spell.hostile() { "Original enemy, 20m and sight | paid on start | authored offline effects".into() }
                                else { "Self | finite HP-drain spikes | paid on start | authored offline effects".into() },
                        ],
                    }
                }));
            }
            let progress = world_core::jobs::Job::ROSTER
                .into_iter()
                .filter_map(|job| {
                    // A gated job is still listed, marked unavailable, so the
                    // roster is honest about all twenty instead of hiding jobs.
                    if !world_core::job_access::enabled(job) {
                        return Some(format!(
                            "{}{} | unavailable",
                            if self.career.main() == Some(job) {
                                "* "
                            } else {
                                ""
                            },
                            job.label()
                        ));
                    }
                    // A job whose quest is still to do.
                    if self.job_quest_blocker(job).is_some() {
                        return Some(format!("{} | locked: do its quest", job.label()));
                    }
                    // re795: a locked expansion job says how it is unlocked.
                    if !self.career.job_unlocked(job) {
                        return Some(format!(
                            "{} | locked: choose it at the home job station (any job at level {})",
                            job.label(),
                            world_core::expansion_jobs::UNLOCK_LEVEL
                        ));
                    }
                    let p = self
                        .career
                        .progress(job, world_core::job_content::rules_for(self.career).ok()?)
                        .ok()?;
                    if self.support_menu {
                        return Some(format!(
                            "{}{} Lv {} (earned {})",
                            if self.career.support().selected() == Some(job) {
                                "* "
                            } else {
                                ""
                            },
                            job.label(),
                            self.career
                                .support_level_for(
                                    job,
                                    world_core::job_content::rules_for(self.career).ok()?
                                )
                                .ok()?,
                            p.level
                        ));
                    }
                    Some(format!(
                        "{}{} Lv {} | EXP {}",
                        if self.career.main() == Some(job) {
                            "* "
                        } else {
                            ""
                        },
                        job.label(),
                        p.level,
                        p.total_xp
                    ))
                })
                .collect();
            return Some(ui::game::Modal::Career {
                title: self.current_title(),
                targets: if world_core::spellbook::Spell::decode(selected)
                    .is_ok_and(|s| s.friendly())
                {
                    self.magic_targets()
                } else {
                    vec![]
                },
                selected_target: self.magic_friend().map_or(0, |m| m as u8),
                selected,
                spells,
                progress,
                jobs,
            });
        }
        if self.inventory_open {
            if self.storage_menu.is_some() {
                return Some(self.storage_modal());
            }
            if self.items.is_some() {
                return Some(self.items_modal());
            }
            if self.inventory.loadout.enabled() || self.companion_gear.is_some() {
                return Some(self.gear_modal());
            }
            use world_core::inventory::Item;
            let selected = self.equipment_choice;
            let equipped = self.inventory.weapon == selected;
            let status = self.equipment_blocker(selected).unwrap_or(if equipped {
                "Equipped"
            } else {
                "Ready to equip"
            });
            let details = selected
                .and_then(world_core::equipment::definition)
                .map_or_else(
                    || vec!["Unarmed melee".into(), self.current_strike_detail()],
                    |weapon| {
                        vec![
                            format!("DMG {} | Delay {}", weapon.damage, weapon.client_delay),
                            format!("Required level {}", weapon.level),
                            self.current_strike_detail(),
                        ]
                    },
                );
            return Some(ui::game::Modal::Inventory {
                storage_available: self.career.campaign().is_some(),
                choices: self
                    .equipment_choices()
                    .into_iter()
                    .map(|item| ui::game::WeaponChoice {
                        id: item.map(|i| i as u32),
                        label: item.map_or("Unarmed", Item::label).into(),
                        equipped: self.inventory.weapon == item,
                    })
                    .collect(),
                selected: selected.map(|i| i as u32),
                selected_name: selected.map_or("Unarmed", Item::label).into(),
                status: status.into(),
                details,
                contents: self
                    .inventory
                    .stacks
                    .iter()
                    .filter_map(|s| {
                        s.item.map(|item| {
                            format!(
                                "{} x{}",
                                if item == Item::TrainingSalve {
                                    "Salve"
                                } else {
                                    item.label()
                                },
                                s.count
                            )
                        })
                    })
                    .collect(),
                equip_enabled: !equipped
                    && self.online()
                    && self.equipment_blocker(selected).is_none(),
                collect_enabled: self.online() && self.loot_collection_blocker().is_none(),
                pending: self.loot.pending() + self.kazham.pending_count(),
                pending_details: (self.loot.pending() + self.kazham.pending_count() > 0).then(
                    || {
                        let items: Vec<_> = [
                            Item::TrainingSalve,
                            Item::BatFang,
                            Item::BatWing,
                            Item::RabbitHide,
                            Item::BirdFeather,
                            Item::Sleepshroom,
                            Item::GhelsbaChestKey,
                            Item::PalboroughChestKey,
                            Item::GiddeusChestKey,
                        ]
                        .into_iter()
                        .filter_map(|item| {
                            let count: u16 = self
                                .loot
                                .slots()
                                .iter()
                                .filter(|s| s.item == Some(item))
                                .map(|s| s.count)
                                .sum::<u16>()
                                + u16::from(self.kazham.pending(item));
                            (count > 0).then(|| format!("{} x{count}", item.label()))
                        })
                        .collect();
                        format!(
                            "Pending: {} | {}",
                            items.join(", "),
                            self.loot_collection_blocker().unwrap_or("U or Collect")
                        )
                    },
                ),
            });
        }
        self.conversation
            .page(&self.npcs)
            .map(|(speaker, body)| (speaker, self.resident_text(body)))
            .and_then(|(speaker, body)| {
                Some(ui::game::Modal::Dialogue {
                    actor: self.conversation.npc_id()?,
                    transport: self.maat_transport_dialogue().then(|| ui::game::EquipmentReward {
                        item: 1,
                        label: self.stars.job().map_or("First trial transport".into(), |job| format!("{} | testimony paid at circle", world_core::limit_break::stars::Progress::arena_name(job))),
                        blocker: self.maat_transport_blocker().map(str::to_owned),
                    }),
                    trial:self.stars_circle_dialogue().then(||ui::game::EquipmentReward{item:world_core::limit_break::stars::QUEST_ID,
                        label:if self.stars.inside(){if self.stars.in_trial(){"Withdraw solo attempt | testimony stays spent"}else{"Leave solo trial | retain resources and cooldowns"}}else{"Enter solo trial | consumes one matching testimony"}.into(),
                        blocker:self.stars_circle_blocker().map(str::to_owned)}),
                    battlefield: (self.battlefield_dialogue() && !self.battle_group.active()).then(
                        || ui::game::EquipmentReward {
                            item: self.battlefield_formation_id(),
                            label: match self.battlefield_formation_id() {
                                1 => "Save the Children | 15 minute limit",
                                4 => "The Rank 5 Mission | 15 minute limit",
                                5 => "The Shadow Lord | 30 minute limit",
                                6 => "Dreamrose: Sabotender Enamorado | 15 minute offline attempt",
                                7 => "Heavy Stone Door: three corrupted guardians | 15 minute offline attempt",
                                _ => "Journey Abroad | 15 minute limit",
                            }.into(),
                            blocker: self.battlefield_entry_blocker().map(str::to_owned),
                        },
                    ),
                    trade: if self.aht_ring_dialogue() {
                        Some(ui::game::EquipmentReward {
                            item: 0,
                            label: "Choose with 1, 2 or 3: Balrahn's Ring | Ulthalam's Ring | Jalzahn's Ring (with the Imperial Standard)".into(),
                            blocker: Some(
                                self.aht_ring_blocker(world_core::toau_missions::RINGS[0])
                                    .unwrap_or("Press 1, 2 or 3 to choose a ring")
                                    .to_owned(),
                            ),
                        })
                    } else if self.dialogue_quest()==Some(world_core::limit_break::stars::QUEST_ID) {
                        Some(ui::game::EquipmentReward {item:world_core::limit_break::stars::QUEST_ID,
                            label:if self.stars.phase()==world_core::limit_break::stars::Phase::Won {"Report Shattering Stars victory | earned limit75".into()}
                                else {"Request current main-job trial invitation | retain testimony".into()},
                            blocker:self.quest_hand_in_blocker().map(str::to_owned)})
                    } else if self.dialogue_quest() == Some(world_core::limit_break::QUEST_ID) {
                        Some(ui::game::EquipmentReward {
                            item: world_core::limit_break::QUEST_ID,
                            label: "Papyrus + Mold + Coal | unlock level 55".into(),
                            blocker: self.quest_hand_in_blocker().map(str::to_owned),
                        })
                    } else if self.dialogue_quest()
                        == Some(world_core::limit_break::mountains::QUEST_ID)
                    {
                        Some(ui::game::EquipmentReward {
                            item: world_core::limit_break::mountains::QUEST_ID,
                            label: "Report three frigicites | unlock level 60".into(),
                            blocker: self.quest_hand_in_blocker().map(str::to_owned),
                        })
                    } else if self.dialogue_quest()
                        == Some(world_core::limit_break::crests::QUEST_ID)
                    {
                        Some(ui::game::EquipmentReward {
                            item: world_core::limit_break::crests::QUEST_ID,
                            label: "Report three beastmen crests | unlock level 65".into(),
                            blocker: self.quest_hand_in_blocker().map(str::to_owned),
                        })
                    } else if self.dialogue_quest()
                        == Some(world_core::limit_break::clouds::QUEST_ID)
                    {
                        Some(ui::game::EquipmentReward {
                            item: world_core::limit_break::clouds::QUEST_ID,
                            label: if self.conversation.npc_id()
                                == Some(world_core::limit_break::MAAT)
                            {
                                "Report four stones | unlock level70".into()
                            } else {
                                "Trade one Kindred's Seal".into()
                            },
                            blocker: self.quest_hand_in_blocker().map(str::to_owned),
                        })
                    } else if let Some(q) = self
                        .dialogue_quest()
                        .and_then(world_core::limit_break::beyond::quest)
                    {
                        // re791: the Nomad Moogle's limit break past 75.
                        Some(ui::game::EquipmentReward {
                            item: q.id,
                            label: format!("{} | unlock level {}", q.name, q.to),
                            blocker: self.quest_hand_in_blocker().map(str::to_owned),
                        })
                    } else if let Some(id) = self.dialogue_quest() {
                        self.quests
                            .definition(id)
                            .ok()
                            .map(|def| ui::game::EquipmentReward {
                                item: def.item as u32,
                                label: format!(
                                    "{} x{} for {} gil",
                                    def.item.label(),
                                    def.quantity,
                                    def.gil
                                ),
                                blocker: self.quest_hand_in_blocker().map(str::to_owned),
                            })
                    } else if self.elder_memories_dialogue() {
                        self.career
                            .support()
                            .requested()
                            .map(|item| ui::game::EquipmentReward {
                                item: item as u32,
                                label: format!("{} x1 | Elder Memories", item.label()),
                                blocker: self.elder_memories_trade_blocker().map(str::to_owned),
                            })
                    } else if self.journey_dialogue() {
                        Some(ui::game::EquipmentReward {
                            item: 0,
                            label: "Journey Abroad | Trade items / report".into(),
                            blocker: self.journey_trade_blocker().map(str::to_owned),
                        })
                    } else if self.drill_dialogue()
                        && self.nation_mission.active()
                            == Some(world_core::nation_mission::Id::RescueDrill)
                    {
                        Some(ui::game::EquipmentReward {
                            item: world_core::inventory::Item::BronzeSword as u32,
                            label: "Bronze Sword x1 | The Rescue Drill".into(),
                            blocker: self.drill_trade_blocker().map(str::to_owned),
                        })
                    } else if self.conversation.npc_id()
                        == Some(world_core::nation_mission::ENDRACION)
                    {
                        self.nation_mission.active().map(|mission| {
                            let item = mission.turn_in_item();
                            ui::game::EquipmentReward {
                                item: item.map_or(0, |i| i as u32),
                                label: item.map_or(
                                    if mission == world_core::nation_mission::Id::SaveTheChildren {
                                        "Rescue report | Rank 2, 1,000 gil".into()
                                    } else {
                                        format!("{} | Mission report", mission.label())
                                    },
                                    |i| format!("{} x1 | Mission report", i.label()),
                                ),
                                blocker: self.nation_mission_hand_in_blocker().map(str::to_owned),
                            }
                        })
                    } else {
                        None
                    },
                    supplies: self
                        .conversation
                        .npc_id()
                        .and_then(|a| self.shop_def(a))
                        .map(|d| ui::game::EquipmentReward {
                            item: d.actor(),
                            label: if self.shop_title(d.actor()) == "Field Supplies" {
                                "Field Supplies".into()
                            } else {
                                format!("Shop: {}", world_core::town_vendors::vendor_for(d.actor()).map_or_else(|| self.resident_shop_label(d.actor()).unwrap_or(""), |v| v.stock.label()))
                            },
                            blocker: self.shop_open_blocker(d.actor()).map(str::to_owned),
                        }),
                    speaker: speaker.into(),
                    body: body.into(),
                    reward: self
                        .area_objective_def
                        .as_ref()
                        .filter(|def| {
                            def.giver() == self.conversation.npc_id().unwrap_or(0)
                                && self.area_objective.phase()
                                    == world_core::area_objective::Phase::Claimed
                                && self.area_objective.equipment_claimed().is_none()
                        })
                        .and_then(|_| self.area_equipment_offer())
                        .map(|item| ui::game::EquipmentReward {
                            item: item as u32,
                            label: item.label().into(),
                            blocker: self.area_equipment_blocker(item).map(str::to_owned),
                        }),
                })
            })
    }
    #[cfg(test)]
    pub fn modal_input(&mut self, shown: &ui::game::Modal, hit: ui::game::Hit) -> bool {
        self.modal_input_with_storage(shown, hit, None)
    }
    pub fn modal_input_with_storage(
        &mut self,
        shown: &ui::game::Modal,
        hit: ui::game::Hit,
        store: Option<&crate::save::SaveStore>,
    ) -> bool {
        // The exact painted panel binds selection, readiness and storage state.
        if self.storage_pending() || self.game_modal().as_ref() != Some(shown) {
            return false;
        }
        use ui::game::{Hit, Modal};
        if let Modal::HollaRetreat { offer, busy, .. } = shown {
            return match hit {
                Hit::HollaRetreatCancel if !busy => {
                    self.holla_retreat_key(KeyCode::Escape);
                    true
                }
                Hit::HollaRetreatConfirm if !busy && offer.blocker.is_none() => {
                    self.pause_menu.as_mut().unwrap().retreat_yes = true;
                    self.holla_retreat_key(KeyCode::Enter);
                    true
                }
                _ => false,
            };
        }
        if self.preferences.open() {
            return self.preferences_hit(hit, store);
        }
        if self.hud_nav.list.is_some() {
            if let Hit::ChooseFieldAction(id) = hit {
                if self
                    .field_action_list()
                    .is_some_and(|l| l.rows.iter().any(|r| r.id == id))
                {
                    self.hud_nav.list_selected = Some(id);
                    return true;
                }
                return false;
            }
            if matches!(
                hit,
                Hit::ChooseSpell(_) | Hit::ChooseAbility(_) | Hit::ChooseWeaponSkill(_)
            ) {
                self.hud_nav.list_selected = None;
            }
            let key = match hit {
                Hit::FieldMenuConfirm(id) => {
                    if !self
                        .field_action_list()
                        .is_some_and(|l| l.rows.get(l.selected).is_some_and(|row| row.id == id))
                    {
                        return false;
                    }
                    Some(KeyCode::Enter)
                }
                Hit::FieldMenuBack => Some(KeyCode::Escape),
                Hit::FieldMenuPage(true) => Some(KeyCode::PageDown),
                Hit::FieldMenuPage(false) => Some(KeyCode::PageUp),
                _ => None,
            };
            if let Some(key) = key {
                self.field_list_key(key);
                return true;
            }
        }
        if matches!(shown, Modal::Emotes { .. }) {
            return self.emote_hit(shown, hit);
        }
        if matches!(shown, Modal::PartyAbilities { .. }) {
            return self.party_abilities_hit(shown, hit);
        }
        if matches!(shown, Modal::WeaponSkills { .. }) {
            return self.weapon_skills_hit(shown, hit);
        }
        if matches!(shown, Modal::Skillchains { .. }) {
            return self.skillchains_hit(shown, hit);
        }
        if matches!(shown, Modal::MaatTrials { .. }) {
            return self.maat_trials_hit(shown, hit);
        }
        if self.downed_modal().as_ref() == Some(shown) {
            return self.downed_hit(hit);
        }
        if matches!(shown, Modal::Passage { .. }) {
            return self.kazham_hit(shown, hit);
        }
        if matches!(shown, Modal::Warp { .. }) && self.macro_window_open() {
            return self.macro_hit(hit);
        }
        if matches!(shown, Modal::Warp { .. } | Modal::Journal { .. }) && self.books_open() {
            return self.books_hit(hit);
        }
        if self.quest_guide_open() {
            return self.quest_guide_hit(shown, hit);
        }
        if matches!(shown, Modal::Warp { .. }) && self.room_menu.is_some() {
            return self.room_hit(shown, hit);
        }
        if matches!(shown, Modal::Warp { .. }) && self.merit_menu.is_some() {
            return self.merit_hit(shown, hit);
        }
        if matches!(shown, Modal::Warp { .. }) && self.job_point_menu.is_some() {
            return self.job_point_hit(shown, hit);
        }
        if matches!(shown, Modal::Fishing { .. }) {
            return self.fishing_hit(hit);
        }
        if matches!(shown, Modal::Warp { .. }) && self.fishing_menu.is_some() {
            return self.fishing_menu_hit(shown, hit);
        }
        if matches!(shown, Modal::Synthesis { .. }) && self.synthesis_menu.is_some() {
            return self.synthesis_hit(shown, hit);
        }
        if matches!(shown, Modal::Warp { .. }) && self.treasure_menu.is_some() {
            return self.treasure_hit(hit);
        }
        if matches!(shown, Modal::Warp { .. }) && self.trade_menu.is_some() {
            return self.trade_hit(shown, hit);
        }
        if matches!(shown, Modal::Warp { .. }) {
            return self.warp_hit(shown, hit);
        }
        if matches!(shown, Modal::Abilities { .. }) {
            return self.abilities_hit(shown, hit);
        }
        if let Modal::Party { selected, .. } = shown {
            return self.party_hit(*selected, hit);
        }
        if let Modal::Journal { page, pages, .. } = shown {
            // A pointer action must still match the current painted journal page.
            let Some(current) = self.journal_page else {
                return false;
            };
            if current != *page || self.journal_pages().len() != *pages {
                return false;
            }
            let key = match hit {
                Hit::JournalClose => KeyCode::Escape,
                Hit::JournalPage(true) if page + 1 < *pages => KeyCode::ArrowRight,
                Hit::JournalPage(false) if *page > 0 => KeyCode::ArrowLeft,
                Hit::JournalTrack => KeyCode::Enter,
                _ => return false,
            };
            return self.key(key, false) == KeyAction::Handled;
        }
        if matches!(shown, Modal::Storage { .. }) {
            return self.storage_hit(shown, hit);
        }
        if matches!(shown, Modal::Shop { .. }) {
            return self.shop_hit(shown, hit);
        }
        if let (
            Modal::Dialogue {
                supplies: Some(s), ..
            },
            Hit::OpenSupplies(actor),
        ) = (shown, hit)
        {
            if s.item == actor && s.blocker.is_none() {
                self.open_supplies();
                return true;
            }
            return false;
        }
        if matches!(shown, Modal::Items { .. }) {
            return self.items_hit(shown, hit);
        }
        if matches!(shown, Modal::Equipment { .. } | Modal::EquipmentHelp { .. }) {
            return self.gear_hit(shown, hit);
        }
        if let Modal::Pause {
            confirm_exit,
            online,
            retreat,
            ..
        } = shown
        {
            let key = match hit {
                Hit::PauseChoice(choice)
                    if !confirm_exit
                        && usize::from(choice) <= pause_title_row(retreat.is_some())
                        && ui::game::pause_row_ready(
                            usize::from(choice),
                            false,
                            *online,
                            retreat,
                        ) =>
                {
                    self.pause_menu.as_mut().unwrap().selected = usize::from(choice);
                    KeyCode::Enter
                }
                Hit::PauseConfirmExit if *confirm_exit => KeyCode::Enter,
                Hit::PauseCancelExit if *confirm_exit => KeyCode::Escape,
                _ => return false,
            };
            // Pointer requests use the same async save, retry and exit path as keys.
            if self.pause_menu_key(key, false, store) == KeyAction::Exit {
                self.saved_exit = true;
            }
            return true;
        }
        if !self.online() {
            return false;
        }
        if let Modal::Career {
            jobs: Some(jobs), ..
        } = shown
        {
            if jobs.support_mode != self.support_menu {
                return false;
            }
            match hit {
                Hit::SupportMode(mode) if mode != self.support_menu => {
                    self.support_menu = mode;
                    self.career_choice = Some(2);
                    return true;
                }
                Hit::ClearSupport if self.support_menu && jobs.clear_support_blocker.is_none() => {
                    return self.command(Command::SelectSupportJob(None));
                }
                _ => {}
            }
        }
        let key = match (shown, hit) {
            (
                Modal::Career {
                    jobs: Some(_),
                    progress,
                    ..
                },
                Hit::ChooseJob(index),
            ) if usize::from(index) < progress.len()
                && usize::from(index) < world_core::jobs::Job::ROSTER.len()
                && !self.job_row_locked(index.into())
                && self.career.campaign().is_some() =>
            {
                self.career_choice = Some(usize::from(index) + 2);
                self.notice = None;
                return true;
            }
            (
                Modal::Career {
                    jobs: Some(jobs), ..
                },
                Hit::ChangeJob(index),
            ) if jobs.selected == Some(index)
                && usize::from(index) < world_core::jobs::Job::ROSTER.len()
                && jobs.blocker.is_none()
                && self.career_choice == Some(usize::from(index) + 2)
                && self.career.campaign().is_some() =>
            {
                KeyCode::Enter
            }
            (Modal::Career { spells, .. }, Hit::ChooseSpell(id)) => {
                let Some(index) = self
                    .real_magic
                    .spells()
                    .iter()
                    .position(|s| *s as u16 == id)
                    .or_else(|| {
                        id.checked_sub(1000)
                            .and_then(|n| u8::try_from(n).ok())
                            .and_then(|n| world_core::dark_magic::Spell::decode(n).ok())
                            .map(|spell| self.real_magic.spells().len() + spell as usize - 1)
                    })
                else {
                    return false;
                };
                if !spells.iter().any(|s| s.id == id) {
                    return false;
                }
                self.career_choice = Some(Self::choose_magic_index(index));
                self.notice = None;
                return true;
            }
            (
                Modal::Career {
                    selected, spells, ..
                },
                Hit::LearnSpell(id),
            ) if *selected == id && spells.iter().any(|s| s.id == id && s.blocker.is_none()) => {
                KeyCode::Enter
            }
            (
                Modal::Career {
                    selected, spells, ..
                },
                Hit::CastSpell(id),
            ) if *selected == id
                && spells
                    .iter()
                    .any(|s| s.id == id && s.cast_blocker.is_none()) =>
            {
                self.cast_selected_magic();
                return true;
            }
            (
                Modal::Career {
                    selected, spells, ..
                },
                Hit::CancelStoneskin,
            ) if *selected == 54
                && spells
                    .iter()
                    .any(|s| s.id == 54 && s.cancel_blocker.is_none()) =>
            {
                self.command(world_core::authority::Command::CancelStoneskin);
                return true;
            }
            (Modal::Career { targets, .. }, Hit::MagicTarget(forward)) if !targets.is_empty() => {
                self.cycle_magic_target(forward);
                return true;
            }
            (Modal::Career { .. }, Hit::PartyAbilitiesOpen) => {
                self.open_party_abilities();
                return true;
            }
            (Modal::Career { .. }, Hit::CareerAbilities) => {
                self.open_abilities();
                return true;
            }
            (Modal::Career { .. }, Hit::CareerSkills) => {
                self.skills_open = true;
                self.skills_page = 0;
                self.career_choice = None;
                return true;
            }
            (Modal::Career { .. } | Modal::Skills { .. }, Hit::WeaponSkillsOpen) => {
                self.open_weapon_skills();
                return true;
            }
            (
                Modal::Skills {
                    attribute_blocker, ..
                },
                Hit::AdoptAttributes,
            ) if attribute_blocker.is_none() => {
                return self.command(Command::AdoptAttributes);
            }
            (
                Modal::Skills {
                    physical_blocker, ..
                },
                Hit::AdoptPhysical,
            ) if physical_blocker.is_none() => {
                return self.command(Command::AdoptPhysical);
            }
            (Modal::Skills { page: 5, .. }, Hit::SynthesisOpen) => {
                // re876: the crafting page opens the Synthesis menu.
                self.skills_open = false;
                self.open_synthesis();
                return true;
            }
            (Modal::Skills { page, .. }, Hit::SkillsPage(next)) if next <= 6 && next != *page => {
                self.skills_page = next;
                return true;
            }
            (
                Modal::Skills {
                    page: 4,
                    trait_blocker: None,
                    traits_enabled: false,
                    ..
                },
                Hit::AdoptJobTraits,
            ) => {
                return self.command(if self.trait_pack_extra() {
                    Command::AdoptJobTraitsExtra
                } else {
                    Command::AdoptJobTraits
                });
            }
            (
                Modal::Skills {
                    page: 1,
                    family_blocker: None,
                    ..
                },
                Hit::AdoptCombatFamilies,
            ) => {
                return self.command(Command::AdoptCombatFamilies);
            }
            (
                Modal::Skills {
                    page: 1,
                    blade_blocker: None,
                    ..
                },
                Hit::AdoptBladeSkills,
            ) => {
                return self.command(Command::AdoptBladeSkills);
            }
            (
                Modal::Skills {
                    page: 2,
                    defense_blocker: None,
                    ..
                },
                Hit::AdoptDefenses,
            ) => {
                return self.command(Command::AdoptDefenses);
            }
            (
                Modal::Skills {
                    page: 3,
                    ranged_blocker: None,
                    ..
                },
                Hit::AdoptRanged,
            ) => {
                return self.command(Command::AdoptRanged);
            }
            (
                Modal::Skills {
                    page: 3,
                    fire_blocker: None,
                    ..
                },
                Hit::FireRanged,
            ) => {
                return self.fire_ranged_request();
            }
            (Modal::Skills { .. }, Hit::SkillsClose) => KeyCode::F8,
            (Modal::Career { .. }, Hit::CareerClose) => KeyCode::Escape,
            (Modal::Inventory { .. }, Hit::InventoryItems) => KeyCode::KeyO,
            (
                Modal::Inventory {
                    storage_available: true,
                    ..
                },
                Hit::InventoryStorage,
            ) => KeyCode::KeyZ,
            (Modal::Inventory { .. }, Hit::ChooseWeapon(id)) => {
                let item = match id {
                    Some(id) => match world_core::inventory::Item::decode(id) {
                        Ok(i) => Some(i),
                        Err(_) => return false,
                    },
                    None => None,
                };
                if !self.equipment_choices().contains(&item) {
                    return false;
                }
                self.equipment_choice = item;
                self.notice = None;
                return true;
            }
            (
                Modal::Inventory {
                    equip_enabled: true,
                    selected,
                    ..
                },
                Hit::Equip(id),
            ) if *selected == id => KeyCode::Enter,
            (
                Modal::Inventory {
                    collect_enabled: true,
                    ..
                },
                Hit::Collect,
            ) => KeyCode::KeyU,
            (Modal::Inventory { .. }, Hit::InventoryClose) => KeyCode::Escape,
            (
                Modal::Dialogue {
                    reward: Some(reward),
                    ..
                },
                Hit::ClaimAreaEquipment(id),
            ) if reward.item == id && reward.blocker.is_none() => KeyCode::KeyY,
            (
                Modal::Dialogue {
                    trade: Some(offer), ..
                },
                Hit::DialogueTrade,
            ) if offer.blocker.is_none() => KeyCode::KeyG,
            (
                Modal::Dialogue {
                    battlefield: Some(offer),
                    ..
                },
                Hit::BattlefieldEnter,
            ) if offer.blocker.is_none() => KeyCode::KeyV,
            (
                Modal::Dialogue {
                    trial: Some(offer), ..
                },
                Hit::StarsCircle,
            ) if offer.blocker.is_none() => KeyCode::KeyB,
            (
                Modal::Dialogue {
                    transport: Some(offer),
                    ..
                },
                Hit::MaatTransport,
            ) if offer.blocker.is_none() => KeyCode::KeyB,
            (Modal::Dialogue { .. }, Hit::DialogueContinue) => KeyCode::Enter,
            (Modal::Dialogue { .. }, Hit::DialogueClose) => KeyCode::Escape,
            _ => return false,
        };
        self.key(key, false) == KeyAction::Handled
    }
    fn magic_friend(&self) -> Option<world_core::party::Member> {
        world_core::party::Member::decode(self.magic_target)
            .ok()
            .filter(|m| self.party_battle.used() && self.career.party().is_active(*m))
    }
    fn magic_targets(&self) -> Vec<ui::game::MagicTargetChoice> {
        if !self.real_magic.party_enabled() {
            return vec![];
        }
        std::iter::once(None)
            .chain(
                self.career
                    .party()
                    .members()
                    .filter(|_| self.party_battle.used())
                    .map(Some),
            )
            .map(|m| {
                let (hp, cap) = m.map_or((self.health.hp, self.resource_caps().hp), |m| {
                    (
                        self.party_battle.actor(m).hp,
                        self.party_battle.member_caps(m).hp,
                    )
                });
                ui::game::MagicTargetChoice {
                    id: m.map_or(0, |m| m as u8),
                    label: format!(
                        "{} {hp}/{cap}HP{}",
                        m.map_or("Self", world_core::party_battle::label),
                        if m.is_some_and(|m| self.party_battle.weakness_ticks(m) > 0) {
                            " Weak"
                        } else {
                            ""
                        }
                    ),
                }
            })
            .collect()
    }
    fn cycle_magic_target(&mut self, forward: bool) {
        let list = self.magic_targets();
        if list.is_empty() {
            return;
        }
        let at = list
            .iter()
            .position(|m| m.id == self.magic_target)
            .unwrap_or(0);
        self.magic_target = list[if forward {
            (at + 1) % list.len()
        } else {
            (at + list.len() - 1) % list.len()
        }]
        .id;
        self.notice = None;
    }
    /// The selected row of an item list: `wanted`, or, once that is gone (the
    /// last one stored, sold, used or dropped), the row that took its place.
    fn list_row<T: Copy + PartialEq>(&self, rows: &[T], wanted: Option<T>) -> Option<T> {
        let Some(wanted) = wanted else {
            self.list_spot.set(0);
            return rows.first().copied();
        };
        if let Some(at) = rows.iter().position(|r| *r == wanted) {
            self.list_spot.set(at);
            return Some(wanted);
        }
        let last = rows.len().checked_sub(1)?;
        Some(rows[self.list_spot.get().min(last)])
    }
    /// Whether row `row` of the job list is a job the character does not have
    /// yet: grey, and not chosen.
    fn job_row_locked(&self, row: usize) -> bool {
        world_core::jobs::Job::ROSTER
            .get(row)
            .is_some_and(|job| self.job_locked(*job))
    }
    /// The same for a row of the whole panel ([`Self::JOB_BASE`]).
    fn choice_locked(&self, index: usize) -> bool {
        self.career.campaign().is_some()
            && (Self::JOB_BASE..Self::MAGIC_BASE).contains(&index)
            && self.job_row_locked(index - Self::JOB_BASE)
    }
    /// `index`, or the first row after it that is no such job.
    fn past_locked(&self, mut index: usize) -> usize {
        while self.choice_locked(index) {
            index += 1;
        }
        // No spell row after the jobs: back up to one that can be chosen.
        if index >= Self::MAGIC_BASE + self.magic_row_count() {
            index = Self::MAGIC_BASE - 1;
            while self.choice_locked(index) {
                index -= 1;
            }
        }
        index
    }
    /// Menu entries 0 and 1 sit above the job rows; the job rows occupy
    /// `JOB_BASE..MAGIC_BASE` and the spell rows start at `MAGIC_BASE`. Deriving the
    /// base from the roster keeps the two bands apart as the roster grows.
    const JOB_BASE: usize = 2;
    const MAGIC_BASE: usize = Self::JOB_BASE + world_core::jobs::Job::ROSTER.len();
    fn selected_dark_magic(&self, index: usize) -> Option<world_core::dark_magic::Spell> {
        self.career.campaign()?;
        let offset = index
            .checked_sub(Self::MAGIC_BASE)?
            .checked_sub(self.real_magic.spells().len())?;
        world_core::dark_magic::Spell::EVERY.get(offset).copied()
    }
    fn magic_row_count(&self) -> usize {
        self.real_magic.spells().len()
            + if self.career.campaign().is_some() {
                world_core::dark_magic::Spell::EVERY.len()
            } else {
                0
            }
    }
    fn selected_magic(&self, index: usize) -> world_core::spellbook::Spell {
        let spells = self.real_magic.spells();
        spells[if index < Self::JOB_BASE {
            index
        } else {
            index.saturating_sub(Self::MAGIC_BASE)
        }
        .min(spells.len() - 1)]
    }
    fn choose_magic_index(index: usize) -> usize {
        if index < Self::JOB_BASE {
            index
        } else {
            index + Self::MAGIC_BASE
        }
    }
    fn cast_selected_magic(&mut self) -> bool {
        let index = self.career_choice.unwrap_or(0);
        if (Self::JOB_BASE..Self::MAGIC_BASE).contains(&index) {
            return false;
        }
        if let Some(spell) = self.selected_dark_magic(index) {
            let accepted = self.command(Command::CastDark(spell));
            self.set_notice(Some(if accepted {
                format!("Casting {}", spell.label())
            } else {
                self.dark_magic_cast_blocker(spell)
                    .unwrap_or("Cast rejected; stop moving and try again")
                    .into()
            }));
            if accepted {
                self.career_choice = None;
            }
            return accepted;
        }
        let spell = self.selected_magic(index);
        let friend = self.magic_friend();
        let accepted = self.command(if self.real_magic.party_enabled() && spell.friendly() {
            Command::CastFriendly {
                spell,
                member: friend,
            }
        } else {
            Command::CastReal(spell)
        });
        self.set_notice(Some(if accepted {
            format!("Casting {}", self.real_magic.definition(spell).label)
        } else {
            self.real_spell_blocker_for(spell, friend)
                .unwrap_or("Cast rejected; stop moving and try again")
                .into()
        }));
        if accepted {
            self.career_choice = None;
        }
        accepted
    }
    fn career_key(&mut self, key: KeyCode) -> KeyAction {
        let selected = self.career_choice.unwrap();
        if !self.development_controls() {
            match key {
                KeyCode::Semicolon => self.open_party_abilities(),
                KeyCode::KeyA => self.open_abilities(),
                KeyCode::KeyW | KeyCode::F12 => self.open_weapon_skills(),
                KeyCode::F8 => {
                    self.career_choice = None;
                    self.skills_open = true;
                    self.skills_page = 0;
                }
                KeyCode::ArrowLeft => self.cycle_magic_target(false),
                KeyCode::ArrowRight => self.cycle_magic_target(true),
                KeyCode::Tab if self.career.campaign().is_some() => {
                    self.support_menu = !self.support_menu;
                    self.career_choice = Some(2);
                }
                KeyCode::Backspace if self.support_menu => {
                    self.command(Command::SelectSupportJob(None));
                }
                KeyCode::Escape | KeyCode::KeyK => self.career_choice = None,
                KeyCode::ArrowUp => {
                    let mut to = selected.saturating_sub(1);
                    // The jobs not had yet are passed over.
                    while to > Self::JOB_BASE && self.choice_locked(to) {
                        to -= 1;
                    }
                    if self.choice_locked(to) {
                        to = Self::JOB_BASE - 1;
                    }
                    self.career_choice = Some(to);
                }
                KeyCode::ArrowDown => {
                    let to = (selected + 1).min(if self.career.campaign().is_some() {
                        (Self::MAGIC_BASE + self.magic_row_count()).saturating_sub(1)
                    } else {
                        1
                    });
                    self.career_choice = Some(self.past_locked(to));
                }
                KeyCode::Enter
                    if (Self::JOB_BASE..Self::MAGIC_BASE).contains(&selected)
                        && self.career.campaign().is_some() =>
                {
                    let job = world_core::jobs::Job::ROSTER[selected - 2];
                    // re795: choosing a locked Geomancer or Rune Fencer here
                    // is the job station's authored unlock.
                    let was_locked = !self.career.job_unlocked(job);
                    let changed = if self.support_menu {
                        self.command(Command::SelectSupportJob(Some(job)))
                    } else {
                        self.command(Command::SelectJob(job))
                    };
                    self.set_notice(Some(if changed {
                        format!(
                            "{}Selected {} {}. Earned EXP and resources retained.",
                            if was_locked {
                                format!("{} unlocked. ", job.label())
                            } else {
                                String::new()
                            },
                            if self.support_menu { "support" } else { "main" },
                            job.label()
                        )
                    } else {
                        if self.support_menu {
                            self.support_selection_blocker(Some(job))
                        } else {
                            self.job_choice_blocker(job)
                        }
                        .unwrap_or("Job selection unavailable")
                        .into()
                    }));
                }
                KeyCode::KeyC => {
                    self.cast_selected_magic();
                }
                KeyCode::PageUp => {
                    self.career_choice = Some(self.past_locked(selected.saturating_sub(5)))
                }
                KeyCode::PageDown => {
                    let last = if self.career.campaign().is_some() {
                        (Self::MAGIC_BASE + self.magic_row_count()).saturating_sub(1)
                    } else {
                        self.real_magic.spells().len().saturating_sub(1)
                    };
                    self.career_choice = Some(self.past_locked((selected + 5).min(last)));
                }
                KeyCode::Enter => {
                    if let Some(spell) = self.selected_dark_magic(selected) {
                        let accepted = self.command(Command::LearnDarkScroll(spell));
                        self.set_notice(Some(if accepted {
                            format!("Learned {}. One scroll consumed.", spell.label())
                        } else {
                            self.dark_magic_learn_blocker(spell)
                                .unwrap_or("Learning rejected; stop moving and try again")
                                .into()
                        }));
                        return KeyAction::Handled;
                    }
                    let spell = self.selected_magic(selected);
                    let scroll = spell.definition().scroll;
                    let used = self.command(Command::LearnRealScroll(scroll));
                    self.set_notice(Some(if used {
                        format!("Learned {}. One scroll consumed.", spell.definition().label)
                    } else {
                        self.real_scroll_learning_blocker(scroll)
                            .unwrap_or("Learning rejected; stop moving and try again")
                            .into()
                    }));
                }
                KeyCode::KeyB if self.selected_dark_magic(selected).is_some() => {
                    let spell = self.selected_dark_magic(selected).unwrap();
                    let accepted = self.command(Command::BuyDarkScroll(spell));
                    self.set_notice(Some(if accepted {
                        format!(
                            "Purchased {} scroll for {} gil.",
                            spell.label(),
                            spell.definition().price
                        )
                    } else {
                        self.dark_magic_buy_blocker(spell)
                            .unwrap_or("Purchase rejected; stop moving and try again")
                            .into()
                    }));
                }
                _ => {}
            }
            return KeyAction::Handled;
        }
        match key {
            KeyCode::Escape | KeyCode::KeyK => self.career_choice = None,
            KeyCode::ArrowUp => self.career_choice = Some(selected.saturating_sub(1)),
            KeyCode::ArrowDown => self.career_choice = Some((selected + 1).min(17)),
            KeyCode::KeyP => self.toggle_pause(),
            KeyCode::Enter if selected < 6 => {
                let job = world_core::jobs::Job::ALL[selected];
                let changed = self.command(Command::SelectJob(job));
                self.set_notice(Some(if changed {
                    format!("Selected {}. Each job retains its own EXP.", job.label())
                } else if self.career.main() == Some(job)
                    && self.career.damage_interruptions_enabled()
                {
                    "Already selected; progress and items retained.".into()
                } else {
                    self.job_selection_blocker()
                        .unwrap_or("Cannot grant starter primers; check inventory space/counts")
                        .into()
                }));
            }
            KeyCode::Enter if selected == 17 => {
                let changed = self.command(Command::EnableHandStudy);
                self.set_notice(Some(
                    if changed {
                        "Hand study enabled. Hand melee learns Combo at proficiency 5."
                    } else if self.hand_study.enabled() {
                        "Hand study already enabled."
                    } else {
                        self.job_selection_blocker()
                            .unwrap_or("Select Monk and enable hand-to-hand/TP first")
                    }
                    .into(),
                ));
            }
            KeyCode::Enter if selected == 16 => {
                let changed = self.command(Command::EnableHandToHand);
                self.set_notice(Some(
                    if changed {
                        "Hand-to-hand enabled. Cesti added; equip it in Inventory."
                    } else if self.career.hand_to_hand_enabled() {
                        "Hand-to-hand already enabled; kit retained."
                    } else if self.career.main() != Some(world_core::jobs::Job::Monk) {
                        "Select Monk before enabling hand-to-hand."
                    } else if !self.career.weapon_timing_enabled() {
                        "Enable weapon timing first."
                    } else {
                        self.job_selection_blocker()
                            .unwrap_or("Stop moving near Guide; check inventory space")
                    }
                    .into(),
                ));
            }
            KeyCode::Enter if selected == 15 => {
                let changed = self.command(Command::EnableDaggerStudy);
                self.set_notice(Some(if changed {
                    "Dagger study enabled. Dagger melee builds proficiency; learn Wasp Sting at 5."
                } else if self.dagger_study.enabled() { "Dagger study already enabled." }
                else { self.job_selection_blocker().unwrap_or("Enable TP first; stop moving near Guide") }.into()));
            }
            KeyCode::Enter if selected == 14 => {
                let changed = self.command(Command::EnableStaffStudy);
                self.set_notice(Some(if changed {
                    "Staff study enabled. Staff melee builds proficiency; learn Heavy Swing at 5."
                } else if self.staff_study.enabled() { "Staff study already enabled." }
                else { self.job_selection_blocker().unwrap_or("Enable TP first; stop moving near Guide") }.into()));
            }
            KeyCode::Enter if selected == 13 => {
                let changed = self.command(Command::EnableEnemyLoot);
                self.set_notice(Some(if changed {
                    "Enemy loot enabled for new victories. Bag overflow waits in Inventory; U collects.".into()
                } else if self.loot.enabled() {
                    "Enemy loot already enabled; past victories grant nothing.".into()
                } else {
                    self.job_selection_blocker()
                        .unwrap_or("Stop moving first")
                        .into()
                }));
            }
            KeyCode::Enter if selected == 12 => {
                let changed = self.command(Command::EnableWeaponTiming);
                self.set_notice(Some(if changed {
                    "Weapon timing enabled. Equipped weapon delay now controls melee recovery."
                        .into()
                } else if self.career.weapon_timing_enabled() {
                    "Weapon timing already enabled.".into()
                } else {
                    self.job_selection_blocker()
                        .unwrap_or("Enable starter weapons first; stop moving near Guide")
                        .into()
                }));
            }
            KeyCode::Enter if selected == 11 => {
                let changed = self.command(Command::EnableSwordStudy);
                self.set_notice(Some(if changed {
                    "Sword study enabled. Sword melee builds proficiency; learn Fast Blade at 5."
                        .into()
                } else if self.sword_study.enabled() {
                    "Sword study already enabled.".into()
                } else {
                    self.job_selection_blocker()
                        .unwrap_or("Enable TP first; stop moving near Guide")
                        .into()
                }));
            }
            KeyCode::Enter if selected == 10 => {
                let changed = self.command(Command::EnableTactical);
                self.set_notice(Some(if changed {
                    "TP enabled. Melee damage builds points; equipment and job changes clear them."
                        .into()
                } else if self.tactical.enabled() {
                    "TP already enabled.".into()
                } else {
                    self.job_selection_blocker()
                        .unwrap_or("Enable starter weapons first; stop moving near Guide")
                        .into()
                }));
            }
            KeyCode::Enter if selected == 9 => {
                let changed = self.command(Command::AdoptStarterEquipment);
                self.set_notice(Some(if changed {
                    "Starter weapons enabled. One weapon granted; X equips it. Progress retained."
                        .into()
                } else if self.career.equipment_enabled() {
                    "Starter weapons already enabled; kit retained.".into()
                } else if !self.career.real_casts_enabled() {
                    "Select a job and enable Cure and Stone first.".into()
                } else {
                    self.job_selection_blocker()
                        .unwrap_or("Starter weapon grant could not complete")
                        .into()
                }));
            }
            KeyCode::Enter if selected == 8 => {
                let changed = self.command(Command::AdoptRealSpells);
                self.set_notice(Some(if changed {
                    "Cure and Stone enabled. Progress retained; learn your scrolls below.".into()
                } else if self.career.real_casts_enabled() {
                    "Cure and Stone already enabled.".into()
                } else {
                    self.job_selection_blocker()
                        .unwrap_or("Select a job first; adoption needs room for scrolls")
                        .into()
                }));
            }
            KeyCode::Enter if self.career.real_spells_enabled() => {
                let scroll = [
                    world_core::spellbook::Scroll::Cure,
                    world_core::spellbook::Scroll::Stone,
                ][selected - 6];
                let changed = self.command(Command::LearnRealScroll(scroll));
                self.set_notice(Some(if changed {
                    format!(
                        "Learned {}. One scroll consumed.",
                        scroll.spell().definition().label
                    )
                } else if self
                    .career
                    .knows(world_core::jobs::SpellId::new(scroll.spell() as u16).unwrap())
                {
                    "Already learned; scroll retained.".into()
                } else {
                    self.scroll_learning_blocker()
                        .unwrap_or("Need an owned scroll and eligible current job/level")
                        .into()
                }));
            }
            KeyCode::Enter => {
                let scroll = world_core::job_content::StarterScroll::ALL[selected - 6];
                let changed = self.command(Command::LearnScroll(scroll));
                self.set_notice(Some(if changed {
                    format!(
                        "Learned {}. One primer consumed.",
                        world_core::magic::Spell::from_scroll(scroll).label()
                    )
                } else if self.career.knows(scroll.spell()) {
                    "Already learned; primer retained.".into()
                } else {
                    self.scroll_learning_blocker()
                        .unwrap_or("Need an owned primer and eligible current job/level")
                        .into()
                }));
            }
            _ => {}
        }
        KeyAction::Handled
    }
    fn career_lines(&self, selected: usize) -> Vec<String> {
        if !self.development_controls() {
            if self.career.campaign().is_some()
                && (Self::JOB_BASE..Self::MAGIC_BASE).contains(&selected)
            {
                let job = world_core::jobs::Job::ROSTER[selected - 2];
                let mut lines = vec![
                    self.progress_line(),
                    "Jobs | Offline home service".into(),
                    format!("Selected {} | Enter Change", job.label()),
                    (if self.support_menu {
                        self.support_selection_blocker(Some(job))
                    } else {
                        self.job_choice_blocker(job)
                    })
                    .unwrap_or("Ready at San d'Oria home")
                    .into(),
                    if self.party_battle.used() {
                        format!(
                            "Party: {} companions | {} | N party panel",
                            self.career.party().members().count(),
                            self.party_battle.order().label()
                        )
                    } else if self
                        .career
                        .party()
                        .is_active(world_core::party::Member::SanDoriaHealer)
                    {
                        format!(
                            "Party: healer active | MP {}/24 | Cure recast {:.1}s | N dismiss",
                            self.career.healer_companion_mp(),
                            f32::from(self.career.healer_companion_cure_recast()) / 60.
                        )
                    } else if self
                        .career
                        .party()
                        .is_recruited(world_core::party::Member::SanDoriaHealer)
                    {
                        format!(
                            "Party: healer reserve | MP {}/24 | N summon",
                            self.career.healer_companion_mp()
                        )
                    } else {
                        "Party: no companion recruited | Earn one from Field Practice".into()
                    },
                    "Each job keeps its EXP. Incompatible weapons are unequipped.".into(),
                    "HP/MP do not refill. K/Esc Close.".into(),
                ];
                if let Some(notice) = &self.notice {
                    lines.push(notice.clone());
                }
                return lines;
            }
            let spell = self.selected_magic(selected);
            let mut lines = vec![
                self.progress_line(),
                format!(
                    "Scrolls | Up/Down choose | Enter Learn {}",
                    spell.definition().label
                ),
            ];
            for spell in world_core::spellbook::Spell::ALL {
                lines.push(format!(
                    "{} | {} | Scroll x{}",
                    spell.definition().label,
                    if self
                        .career
                        .knows(world_core::jobs::SpellId::new(spell as u16).unwrap())
                    {
                        "Learned"
                    } else {
                        "Not learned"
                    },
                    self.inventory.count(spell.definition().scroll.item())
                ));
            }
            lines.push("K/Esc Close | Learning consumes one scroll".into());
            if let Some(notice) = &self.notice {
                lines.push(notice.clone());
            }
            return lines;
        }
        let choice = if selected < 6 {
            format!("Select {}", world_core::jobs::Job::ALL[selected].label())
        } else if selected == 17 {
            "Enable hand study (learn Combo)".into()
        } else if selected == 16 {
            "Enable hand-to-hand (Cesti kit once)".into()
        } else if selected == 15 {
            "Enable dagger study (keep progress)".into()
        } else if selected == 14 {
            "Enable staff study (keep progress)".into()
        } else if selected == 13 {
            "Enable enemy loot (new victories only)".into()
        } else if selected == 12 {
            "Enable weapon timing (keep progress)".into()
        } else if selected == 11 {
            "Enable sword study (keep progress)".into()
        } else if selected == 10 {
            "Enable TP (keep progress)".into()
        } else if selected == 9 {
            "Enable starter weapons (keep progress)".into()
        } else if selected == 8 {
            "Enable Cure and Stone (keep progress)".into()
        } else if self.career.real_spells_enabled() {
            format!(
                "Learn {}",
                [
                    world_core::spellbook::Spell::Cure,
                    world_core::spellbook::Spell::Stone
                ][selected - 6]
                    .definition()
                    .label
            )
        } else {
            format!(
                "Learn {}",
                world_core::magic::Spell::from_scroll(
                    world_core::job_content::StarterScroll::ALL[selected - 6]
                )
                .label()
            )
        };
        let mut lines = vec![
            "Careers and spells (time runs) | K/Esc Close | Up/Down | Enter".into(),
            format!("> {}/18: {choice}", selected + 1),
            self.career_line(),
            self.notice.clone().unwrap_or_else(|| {
                "Stop moving; select jobs near Guide or learn an owned scroll/primer.".into()
            }),
            format!(
                "HP {}/{} | MP {}/{} | Job change: {}",
                self.health.hp,
                self.resource_caps().hp,
                self.magic.mana,
                self.resource_caps().mp,
                self.job_selection_blocker().unwrap_or("Ready")
            ),
        ];
        lines.push(if self.career.real_spells_enabled() {
            "Switches retain EXP, learned spells and recast timers.".into()
        } else {
            "First selection grants one primer each. Switches retain EXP/knowledge.".into()
        });
        if self.career.main().is_some() && !self.career.damage_interruptions_enabled() {
            lines.push(
                "Legacy career: select a job near Guide to enable current resource/ability rules without losing progress.".into(),
            );
        }
        lines.push(format!(
            "Healing Primer x{} | Elemental Primer x{}",
            self.inventory
                .count(world_core::inventory::Item::HealingPrimer),
            self.inventory
                .count(world_core::inventory::Item::ElementalPrimer)
        ));
        if self.career.real_spells_enabled() {
            lines.push(format!(
                "Cure scroll x{} | Stone scroll x{}",
                self.inventory
                    .count(world_core::inventory::Item::CureScroll),
                self.inventory
                    .count(world_core::inventory::Item::StoneScroll)
            ));
            lines.push("Cure: WHM 1 / RDM 3 | Stone: BLM 1 / RDM 4; learn before casting".into());
            lines.push(
                "Starter balance: Cure heals 30 HP; Stone deals 15. Separate recasts.".into(),
            );
            lines.push(
                "Close this panel: 2 Self Cure | Select enemy, 4 Stone | F5 Save | F9 Load".into(),
            );
        } else {
            lines.push("Mend: WHM 1 / RDM 3 | Ember: BLM 1 / RDM 2; learn before casting".into());
            lines.push("Choice 9 enables Cure/Stone and grants one scroll each.".into());
            lines.push("Close this panel: 2 Mend | 4 Ember | F5 Save | F9 Load".into());
        }
        lines.push(if self.career.equipment_enabled() {
            "Starter weapons enabled | X Equip/Unequip | I Inventory".into()
        } else {
            "Choice 10 enables starter weapons near Guide, after Cure/Stone. One weapon granted once.".into()
        });
        lines.push(
            "Job melee scales with job level. Training Blade: Warrior/Red Mage/Thief.".into(),
        );
        lines.push("3 Benediction (WHM) / Manafont (BLM): one-hour active-time recast.".into());
        if self.career.damage_interruptions_enabled() {
            lines.push(
                "Damage interrupts casts; active Manafont protects living casts. Move to dodge."
                    .into(),
            );
        }
        if let Ok(rules) = world_core::job_content::rules_for(self.career) {
            for job in world_core::jobs::Job::ALL {
                if let Ok(progress) = self.career.progress(job, rules) {
                    lines.push(format!(
                        "{} Lv {} | total EXP {}",
                        job.label(),
                        progress.level,
                        progress.total_xp
                    ));
                }
            }
        }
        lines
    }
    fn career_line(&self) -> String {
        self.career
            .main()
            .and_then(|job| {
                let progress = self
                    .career
                    .progress(job, world_core::job_content::rules_for(self.career).ok()?)
                    .ok()?;
                Some(format!(
                    "{} Lv {} | EXP {}/{} | {} | K Careers",
                    job.label(),
                    progress.level,
                    progress.level_xp,
                    progress
                        .next_level_xp
                        .map_or("CAP".into(), |n| n.to_string()),
                    if !self.career.training_actions_allowed() {
                        "Job melee"
                    } else if self.career.has_combat_rules() {
                        "Legacy job rules"
                    } else {
                        "Legacy melee"
                    }
                ))
            })
            .unwrap_or_else(|| "Training character | K Select a prototype career".into())
    }

    pub fn interact(&mut self) -> bool {
        let spoken = self.conversation.npc_id();
        if spoken.is_none() {
            self.book_services = false;
        }
        let done = self.command(Command::Interact);
        // A Nomad Moogle has said its piece: its services.
        if done && spoken.is_some() && !self.conversation.is_open() {
            self.open_nomad_moogle(spoken);
        }
        done
    }

    /// Journal text for an engine-authored nation rank chain (Gate C1).
    fn own_rank_line(&self, nation: world_core::other_nations::Nation) -> String {
        use world_core::other_nations as on;
        let zone = |scene: u64| {
            world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.scene == scene)
                .and_then(|l| world_core::campaign::town_name(l.area))
                .unwrap_or("another zone")
        };
        let progress = self.other_nations.progress(nation);
        let mut body = format!("Rank {} of {}", progress.rank(), on::MAX_RANK);
        if let Some(rank) = self.rank_line() {
            body.push('\n');
            body.push_str(&rank);
        }
        // Gate N1: a rank driven by the owned events shows its next step.
        if let Some(line) = world_core::nation_events::line(nation, progress.rank() + 1)
            .filter(|_| self.other_nations.nation() == Some(nation))
        {
            if let Some(i) =
                world_core::nation_events::next_step(line, progress.active(), progress.stage())
            {
                let step = line.step(i).expect("next_step names a step");
                body.push_str(&format!(
                    "\n\n{}: Mission {} {}\n{}",
                    if progress.active() { "Active" } else { "Next" },
                    step.mission,
                    step.title,
                    step.journal
                ));
            }
            body.push_str(
                "\n\nRank 1 plays the client's own mission events; the steps, NPC places and stand-in areas are engine-authored.",
            );
            return body;
        }
        if progress.active() {
            if let Some(row) = on::mission(nation, progress.rank() + 1) {
                body.push_str(&format!(
                    "\n\nActive: rank {} ({})\n{}\nObjective: {}. Report to the consul in {}.",
                    row.rank,
                    row.label(),
                    row.objective,
                    if progress.stage() == 0 {
                        format!("travel to {}", zone(row.target))
                    } else {
                        "met".into()
                    },
                    zone(row.scene)
                ));
            }
        } else if let Some(row) = self.other_nations.available(nation) {
            body.push_str(&format!(
                "\n\nNext: rank {}. Speak with the consul in {}.",
                row.rank,
                zone(row.scene)
            ));
        }
        if progress.titled() {
            body.push_str(&format!(
                "\n\nCitation recorded: the {} chain is complete.",
                nation.label()
            ));
        }
        body.push_str("\n\nThese ranks are engine-authored offline content, not retail missions.");
        body
    }
    /// The journal's pages: what the tracker can follow from each, its
    /// title and its text.
    fn journal_pages(&self) -> Vec<(Option<world_core::quest_guide::Topic>, String, String)> {
        use world_core::nation_mission::Id;
        use world_core::quest_guide::Topic;
        let mut body = self
            .nation_mission
            .pages(self.inventory)
            .join("\n\n")
            .replace("Speak with me", "Speak with Endracion");
        if self.nation_mission.delkfutt_access() {
            body.push_str("\n\nKey item: Delkfutt key");
        }
        if self.nation_mission.magicite_used() {
            if self.nation_mission.active() != Some(world_core::nation_mission::Id::Magicite) {
                let mut keys = self.nation_mission.magicite_keys();
                keys.extend(self.nation_mission.shadow_keys());
                if !keys.is_empty() {
                    body.push_str(&format!("\n\nAccess key items: {}", keys.join(", ")));
                }
            }
            for task in self.nation_mission.access_quest_objectives() {
                body.push_str("\n\n");
                body.push_str(task);
            }
        }
        if let Some(rank) = self.rank_line() {
            body.push_str("\n\n");
            body.push_str(&rank);
        }
        body.push_str("\n\nRecorded missions:");
        for mission in [
            Id::SmashTheOrcishScouts,
            Id::BatHunt,
            Id::SaveTheChildren,
            Id::RescueDrill,
            Id::DavoiReport,
            Id::JourneyAbroad,
            Id::InfiltrateDavoi,
            Id::CrystalSpring,
            Id::AppointmentToJeuno,
            Id::Magicite,
        ] {
            if self.nation_mission.completed(mission) {
                if mission == Id::DavoiReport {
                    body.push_str(&format!(
                        "\n{} — Completed {} times",
                        mission.label(),
                        self.nation_mission.davoi_completions()
                    ));
                } else if mission == Id::CrystalSpring {
                    body.push_str(&format!(
                        "\n{} — Completed {} times",
                        mission.label(),
                        self.nation_mission.crystal_completions()
                    ));
                } else if mission == Id::InfiltrateDavoi {
                    body.push_str(&format!(
                        "\n{} — Completed {} times",
                        mission.label(),
                        self.nation_mission.infiltrate_completions()
                    ));
                } else {
                    body.push_str(&format!("\n{} — Completed", mission.label()));
                }
            } else if self.nation_mission.active() == Some(mission) {
                body.push_str(&format!("\n{} — Active", mission.label()));
            }
        }
        if self.royal_mission.enabled() {
            body.push_str(&format!(
                "\n\nRoyal missions | Rank {}\n{}",
                self.nation_rank(),
                self.royal_mission.objective()
            ));
            for mission in [
                world_core::nation_mission::royal::Mission::LeautesLastWishes,
                world_core::nation_mission::royal::Mission::RanperresFinalRest,
            ] {
                if self.royal_mission.completed(mission) {
                    body.push_str(&format!("\n{} — Completed", mission.label()));
                } else if self.royal_mission.active() == Some(mission) {
                    body.push_str(&format!("\n{} — Active", mission.label()));
                }
            }
            let keys = self.royal_mission.keys();
            if !keys.is_empty() {
                body.push_str(&format!("\nMission key items: {}", keys.join(", ")));
            }
        }
        if self.rank_seven.enabled() {
            body.push_str(&format!(
                "\n\nRank 7 missions | Rank {}\n{}",
                self.nation_rank(),
                self.rank_seven.objective()
            ));
            for mission in [
                world_core::nation_mission::rank_seven::Mission::PrestigeOfThePapsque,
                world_core::nation_mission::rank_seven::Mission::TheSecretWeapon,
            ] {
                if self.rank_seven.completed(mission) {
                    body.push_str(&format!("\n{} — Completed", mission.label()));
                } else if self.rank_seven.active() == Some(mission) {
                    body.push_str(&format!("\n{} — Active", mission.label()));
                }
            }
            if self.rank_seven.has_tablet() {
                body.push_str("\nMission key item: Ancient San d'Orian tablet");
            }
        }
        if self.finale.enabled() {
            body.push_str(&format!(
                "\n\nRoyal succession | Rank {}\n{}",
                self.nation_rank(),
                self.finale.objective()
            ));
            for mission in world_core::nation_mission::finale::Mission::ALL {
                if self.finale.completed(mission) {
                    body.push_str(&format!("\n{} — Completed", mission.label()));
                } else if self.finale.active() == Some(mission) {
                    body.push_str(&format!("\n{} — Active", mission.label()));
                }
            }
            if self.finale.ceremony_done() {
                body.push_str("\nClaidie's coming-of-age ceremony — witnessed");
            }
        }
        let mut pages = vec![match self
            .career
            .campaign()
            .and_then(world_core::campaign::Campaign::own_rank_chain)
        {
            // Gate C1: a Bastok/Windurst campaign's own nation mission line.
            Some(nation) => (
                Some(Topic::Nation),
                format!("{} nation missions", nation.label()),
                self.own_rank_line(nation),
            ),
            None => (
                Some(Topic::Nation),
                "San d'Oria nation missions".into(),
                body,
            ),
        }];
        let mut lines = self.eminence_lines().to_vec();
        lines.push(
            "Objectives and their rewards, Trust and the timed objective among them. Enter (or Open) shows the lists.".into(),
        );
        pages.push((None, quest_guide::EMINENCE_PAGE.into(), lines.join("\n\n")));
        if self.kazham.enabled() {
            let keys = world_core::kazham::KEYS.map(|k| {
                format!(
                    "{}: carried {} / stored {} / pending {}",
                    k.label(),
                    self.inventory.count(k),
                    self.home_storage().count(k),
                    u8::from(self.kazham.pending(k))
                )
            });
            let state = if self.kazham.has_pass() {
                "Completed: permanent pass earned"
            } else if self.kazham.accepted() {
                "Active: trade three keys or explicitly buy the pass"
            } else {
                "Available: speak with Guddal in Port Jeuno"
            };
            pages.push((None, "Airship pass for Kazham".into(),format!("{state}\n\n{}\n\nEach voyage costs 200 gil and follows a saved departure wait and two-hour Vana'diel flight. The rank 5 city airship pass is separate.\n\nSelected key sources: Orcish Fighter in Fort Ghelsba, Copper Quadav in Palborough Mines, Yagudo Votary in Giddeus. 25% offline drop approximation.",keys.join("\n"))));
        }
        if self.limit_break.used() {
            pages.push((
                None,
                "Limit-break quests".into(),
                self.limit_break
                    .pages_at(self.career, self.inventory, self.clock)
                    .join("\n\n"),
            ));
        }
        if self.stars.enabled() && self.limit_break.clouds.completed() {
            pages.push((
                None,
                "Shattering Stars".into(),
                self.stars.pages(self.career, self.inventory).join("\n\n"),
            ));
        }
        // re791: the Nomad Moogle's limit breaks past 75 (Ru'Lude Gardens).
        if world_core::job_content::rules_for(self.career).is_ok_and(|r| r.level_cap() >= 75)
            && world_core::campaign::nation_play(self.career.campaign())
        {
            pages.push((
                None,
                "Beyond level 75".into(),
                world_core::limit_break::beyond::pages_merits(
                    self.career,
                    self.inventory,
                    self.key_items,
                    self.merits.retail,
                )
                .join("\n\n"),
            ));
        }
        for reference in self.quests.recorded() {
            if let Ok(def) = self.quests.definition(reference.id) {
                let location = match def.area {
                    230 => "Southern San d'Oria",
                    231 => "Northern San d'Oria",
                    _ => "Quest location",
                };
                let status = if self.quests.accepted(reference.id) {
                    "Active"
                } else {
                    "Completed"
                };
                let mut body = format!(
                    "{} | {} | Completed {} times\n\n{}",
                    status,
                    location,
                    self.quests.completions(reference.id),
                    def.request
                );
                if self.quests.accepted(reference.id) {
                    body.push_str(&format!("\n\nBag: {} / {} {}. Reward: {} gil. Return to the giver, E talks and G trades.", self.inventory.count(def.item), def.quantity, def.item.label(), def.gil));
                } else {
                    body.push_str(&format!("\n\n{}", def.completion));
                    if def.repeatable {
                        body.push_str(" Speak again to accept another delivery.");
                    }
                }
                pages.push((Some(Topic::City(reference.id)), def.title.clone(), body));
            }
        }
        // A Crystalline Prophecy, once begun (`world_core::acp`).
        if !self.acp.is_default() {
            let (title, body) = self.acp.page();
            pages.push((Some(Topic::Acp), title, body));
        }
        // Fame and the carried LandSandBoat quests (`world_core::quest_log`).
        pages.extend(
            world_core::quest_log::pages(&self.quest_log, |item| {
                world_core::quest_guide::held(self, item)
            })
            .into_iter()
            .map(|p| {
                (
                    p.key.map(|(log, id)| Topic::Quest(log, id)),
                    p.title,
                    p.body,
                )
            }),
        );
        // A Moogle Kupo d'Etat (`world_core::amk`).
        if let Some((title, body)) = world_core::amk::journal(self.amk, &self.quest_log) {
            pages.push((Some(Topic::Amk), title, body));
        }
        // A Shantotto Ascension (`world_core::asa`).
        if let Some((title, body)) = world_core::asa::journal(self.asa, &self.quest_log) {
            pages.push((Some(Topic::Asa), title, body));
        }
        // Rhapsodies of Vana'diel (`world_core::rov`).
        if let Some((title, body)) = world_core::rov::journal(self.rov) {
            pages.push((Some(Topic::Rov), title, body));
        }
        if self.career.support().used() {
            let level = self
                .career
                .main()
                .and_then(|j| {
                    self.career
                        .progress(j, world_core::job_content::rules_for(self.career).ok()?)
                        .ok()
                })
                .map_or(1, |p| p.level);
            pages.push((
                None,
                "Elder Memories".into(),
                self.career
                    .support()
                    .pages(level, self.inventory)
                    .join("\n\n"),
            ));
        }
        if pages.len() == 2 {
            pages.push((None, "Quest log".into(), "No city quests recorded. Speak with Parvipon by the Southern San d'Oria starting gate for The Merchant's Bidding, or Secodiand in Northern San d'Oria for Fear of the Dark.".into()));
        }
        // re846: the Titles page (earned and implied titles, the current
        // one first).
        if let Some((title, body)) = self.titles_page() {
            pages.push((None, title, body));
        }
        // How party members are called, until the first permit.
        if let Some(hint) = world_core::quest_guide::open(self)
            .into_iter()
            .find(|h| h.topic == Topic::Trust)
        {
            let body = format!(
                "{}\n\n{}\n\nThe Tutorial (Esc, or /tutorial) tells more about party members.",
                if hint.active { "Active" } else { "Available" },
                hint.text
            );
            pages.push((Some(Topic::Trust), hint.title, body));
        }
        pages.extend(self.key_item_pages());
        pages
    }

    /// Every key item held, by the name the game shows for it.
    fn key_items_held(&self) -> Vec<String> {
        let mission = self.nation_mission;
        let mut held: Vec<String> = self.key_items.held().map(|k| k.label().into()).collect();
        let mut also: Vec<&str> = Vec::new();
        also.extend(mission.delkfutt_access().then_some("Delkfutt key"));
        also.extend(mission.magicite_keys());
        also.extend(mission.shadow_keys());
        also.extend(self.royal_mission.keys());
        also.extend(
            self.rank_seven
                .has_tablet()
                .then_some("Ancient San d'Orian tablet"),
        );
        also.extend(self.kazham.has_pass().then_some("Airship pass for Kazham"));
        for label in also {
            if !held.iter().any(|h| h.eq_ignore_ascii_case(label)) {
                held.push(label.into());
            }
        }
        held
    }
    /// The journal's Key Items pages, its last: at least one.
    fn key_item_pages(&self) -> Vec<(Option<world_core::quest_guide::Topic>, String, String)> {
        /// The lines a page has room for.
        const PAGE: usize = 16;
        let held = self.key_items_held();
        if held.is_empty() {
            return vec![(None, "Key Items".into(), "No key items held.".into())];
        }
        held.chunks(PAGE)
            .map(|part| {
                let title = format!("Key Items ({} held)", held.len());
                (None, title, part.join("\n"))
            })
            .collect()
    }
    /// Opens the journal: its missions or its quests (Records of Eminence
    /// first).
    fn open_journal(&mut self, at: field_hud::JournalAt) {
        use field_hud::JournalAt;
        if !self.gameplay_presentation() {
            return;
        }
        self.inventory_open = false;
        self.journal_page = Some(match at {
            JournalAt::Missions => 0,
            JournalAt::Quests => 1,
        });
    }

    /// re846: the titles the character holds (`world_core::titles::shown`).
    pub(crate) fn shown_titles(&self) -> world_core::titles::Titles {
        world_core::titles::shown(&self.titles, &world_core::authority::titles_done(self))
    }

    /// re846: the current title's name, if any.
    pub(crate) fn current_title(&self) -> Option<String> {
        self.shown_titles().current().map(crate::title_names::name)
    }

    /// re846: the journal's Titles page: the current title, then every
    /// title held in id order with the content that earned it.
    fn titles_page(&self) -> Option<(String, String)> {
        let shown = self.shown_titles();
        if shown.is_empty() {
            return None;
        }
        let mut body = format!(
            "Current title: {}\n\nTitles earned ({}):",
            shown
                .current()
                .map_or_else(|| "None".into(), crate::title_names::name),
            shown.len()
        );
        for id in shown.earned() {
            let from = world_core::titles::awards()
                .iter()
                .find(|a| a.title == id)
                .map_or(String::new(), |a| format!(" ({})", a.content));
            body.push_str(&format!("\n{}{from}", crate::title_names::name(id)));
        }
        Some(("Titles".into(), body))
    }
    fn journal_key(&mut self, key: KeyCode) -> KeyAction {
        let Some(page) = self.journal_page else {
            return KeyAction::Ignored;
        };
        if matches!(key, KeyCode::Enter | KeyCode::NumpadEnter) {
            let page = self.journal_pages().into_iter().nth(page);
            if page.is_some_and(|p| p.1 == quest_guide::EMINENCE_PAGE) {
                self.journal_page = None;
                self.open_objectives();
                return KeyAction::Handled;
            }
            self.track_journal_page();
            return KeyAction::Handled;
        }
        self.journal_page = match key {
            KeyCode::F4 | KeyCode::Escape => None,
            KeyCode::ArrowRight | KeyCode::PageDown => {
                Some((page + 1).min(self.journal_pages().len() - 1))
            }
            KeyCode::ArrowLeft | KeyCode::PageUp => Some(page.saturating_sub(1)),
            _ => Some(page),
        };
        KeyAction::Handled
    }

    pub fn objective_line(&self) -> String {
        if self.stars.inside() {
            return "Shattering Stars".into();
        }
        if let Some(mission) = self.finale.active() {
            return format!("{}: {}", mission.label(), self.finale.objective());
        }
        if self.finale.ceremony_after().is_some() {
            return self.finale.objective().into();
        }
        if let Some(mission) = self.rank_seven.active() {
            return format!("{}: {}", mission.label(), self.rank_seven.objective());
        }
        if let Some(mission) = self.royal_mission.active() {
            return format!("{}: {}", mission.label(), self.royal_mission.objective());
        }
        if self.nation_mission.active() == Some(world_core::nation_mission::Id::SaveTheChildren) {
            return format!("Mission 1-3: {}", self.nation_mission.rescue_objective());
        }
        if self.nation_mission.active() == Some(world_core::nation_mission::Id::BatHunt) {
            return match self.nation_mission.hand_in_blocker(self.inventory) {
                Some(reason) => format!(
                    "Mission 1-2 Bat Hunt: {reason}. East Ronfaure leads to King Ranperre's Tomb; bats yield scales 18:00–06:00."
                ),
                None => {
                    "Mission 1-2: return to Endracion; E talks, G trades Orcish Mail Scales.".into()
                }
            };
        }
        if self.nation_mission.active()
            == Some(world_core::nation_mission::Id::SmashTheOrcishScouts)
        {
            return if self.inventory.count(world_core::inventory::Item::OrcishAxe) > 0 {
                "Mission 1-1: return to Endracion in Southern San d'Oria; E talks, G trades Orcish Axe.".into()
            } else {
                "Mission 1-1: obtain Orcish Axe from Orcish Fodder south of West Ronfaure's Field Manual.".into()
            };
        }
        if let Some(reference) = self.quests.recorded().find(|r| self.quests.accepted(r.id)) {
            if let Ok(def) = self.quests.definition(reference.id) {
                return format!(
                    "{}: {} / {} {} | {} gil | F4 Quest journal",
                    def.title,
                    self.inventory.count(def.item),
                    def.quantity,
                    def.item.label(),
                    def.gil
                );
            }
        }
        if self
            .nation_mission
            .completed(world_core::nation_mission::Id::SmashTheOrcishScouts)
            && self
                .area
                .as_ref()
                .is_some_and(|area| area.binding().area_ordinal == 230)
        {
            return format!(
                "San d'Oria Rank {} | Speak to Endracion for the next mission",
                self.nation_rank()
            );
        }
        if let Some(definition) = self.area_objective_def.as_ref() {
            use world_core::area_objective::Phase;
            let progress = self.area_objective;
            let giver = self
                .npcs
                .iter()
                .find(|n| n.id == definition.giver())
                .expect("checked objective giver");
            let distance = giver.position.distance(self.player.position);
            return match progress.phase() {
                Phase::Available => format!(
                    "Field Practice | E at {} | {:.0}m {}",
                    giver.name,
                    distance,
                    compass(giver.position - self.player.position)
                ),
                Phase::Active => format!(
                    "Field Practice: {}/{} | {}",
                    progress.kills(),
                    definition.required(),
                    progress.job().unwrap().label()
                ),
                Phase::Ready => format!(
                    "Field Practice: report to {} | {:.0}m {}",
                    giver.name,
                    distance,
                    compass(giver.position - self.player.position)
                ),
                Phase::Claimed => "Field Practice complete | Reward claimed".into(),
            };
        }
        if self.area.is_some() {
            return "Explore this area".into();
        }
        let repeat = self.journey == world_core::journey::Journey::ForestCleared;
        let target = if repeat {
            Some(world_core::journey::GUIDE)
        } else {
            self.journey.target()
        };
        let Some(npc) = target.and_then(|id| self.npcs.iter().find(|npc| npc.id == id)) else {
            return "Task: No reachable objective in this world".into();
        };
        let action = if repeat {
            "Hunt complete | L near"
        } else if self.journey == world_core::journey::Journey::HuntRival {
            "Task: Defeat"
        } else if self.journey == world_core::journey::Journey::ReportRival {
            "Task: Report victory to"
        } else {
            "Task: Talk to"
        };
        format!(
            "{action} {} | {:.0}m {}{}",
            npc.name,
            npc.position.distance(self.player.position),
            compass(npc.position - self.player.position),
            if repeat { " | Repeat hunt" } else { "" }
        )
    }
    pub fn opponent_name(
        &self,
        opponent: world_core::practice::Opponent,
    ) -> std::borrow::Cow<'_, str> {
        if let world_core::practice::Opponent::Area(id) = opponent {
            if let Some(npc) = self.npcs.iter().find(|n| n.id == id) {
                return std::borrow::Cow::Borrowed(&npc.name);
            }
        }
        opponent.label()
    }
    pub fn interaction_lines(&self) -> Vec<String> {
        if self.loading() {
            return vec![
                "Loading journey… please wait.".into(),
                "Controls return after loading is confirmed.".into(),
            ];
        }
        if self.saving() {
            return vec![
                "Saving journey… please wait.".into(),
                "Controls return when saving finishes.".into(),
            ];
        }
        if let Some(menu) = &self.pause_menu {
            let mut lines = if let Some(epoch) = menu.confirm_retreat {
                let offer = self.holla_retreat_offer().filter(|o| o.epoch == epoch);
                vec![
                    "Withdraw from Holla?".into(),
                    "End this attempt and return beside the Memory Flux.".into(),
                    "No victory, healing or refunds. You may enter again normally.".into(),
                    format!(
                        "{} Cancel | {} Withdraw",
                        if menu.retreat_yes { " " } else { ">" },
                        if menu.retreat_yes { ">" } else { " " }
                    ),
                    offer.and_then(|o| o.blocker).unwrap_or_else(|| {
                        if self.pending_service().is_some() {
                            "Withdrawing… please wait.".into()
                        } else if self.holla_retreat_offer().is_none_or(|o| o.epoch != epoch) {
                            "Holla attempt changed; cancel this confirmation".into()
                        } else {
                            "Left/Right Select | Enter Choose | Esc Cancel".into()
                        }
                    }),
                ]
            } else if menu.confirm_exit {
                vec![
                    "Exit without saving?".into(),
                    "Unsaved progress will be discarded.".into(),
                    "Enter Exit | Esc Cancel".into(),
                ]
            } else {
                let mut lines = vec![
                    "Paused | Game Menu".into(),
                    "Up/Down Select | Enter Choose | Esc Resume | F5 Save".into(),
                ];
                lines.extend(
                    ["Resume", "Save", "Save & Exit", "Exit without saving"]
                        .into_iter()
                        .chain(
                            self.holla_retreat_offer()
                                .iter()
                                .map(|_| "Withdraw from Holla"),
                        )
                        .enumerate()
                        .map(|(i, label)| {
                            format!("{} {label}", if i == menu.selected { ">" } else { " " })
                        }),
                );
                if menu.selected == 4 {
                    if let Some(reason) = self.holla_retreat_offer().and_then(|o| o.blocker) {
                        lines.push(reason);
                    }
                }
                lines
            };
            if let Some(message) = &menu.message {
                lines.push(message.clone());
            }
            if let Some(detail) = &menu.error_detail {
                lines.push(format!("Details: {detail}"));
            }
            return lines;
        }
        if let Some(selected) = self.career_choice {
            return self.career_lines(selected);
        }
        if self.help_open {
            if !self.development_controls() {
                return [
                    "Controls | F1/Esc Close | PgUp/PgDn More",
                    "WASD Move | / Walk/Run | Q/Num7 Auto-run | Arrows/right-drag Camera | Wheel Zoom",
                    "Tab/Shift+Tab Select target | Backspace Clear | Click nameplate to select",
                    "C Attack/Disengage | Space Strike | E/Enter Talk/Continue",
                    "I Inventory | O Items | Z Home storage | Enter Equip | X Quick equip",
                    "K Character & Magic | A Abilities | ; Party abilities | F8 Skills | F12 Weapon skills",
                    "F4 Missions & Quests | Left/Right Pages | Esc Close",
                    "N Party | How to get party members: Esc Tutorial, or type /tutorial",
                    "Quest tracker: F4 turn to a quest, Enter Track | /tracker List | Ctrl+L Move",
                    "2 Self Cure | 4 Stone at selected enemy | Shift+2/4 Choose target | 3 Job ability",
                    "Shift+C (magic list) / Shift+Enter (party, ability lists) Choose target",
                    "Hotbar: open a spell, ability or item list, highlight an entry, press 1-0 (or click a slot) | Sets Shift+Up/Down, Modern Ctrl+1-4",
                    "H Rest | Movement cancels | R or the Return button after defeat",
                    "F2 Map | [ ] Exits | Wheel over map Zoom",
                    "F3 Battle/Chat | T Type | V Wave | B Bow",
                    "Map: Blue You | Gold Task | Green NPC | Red Foe | Purple Exit",
                    "P Pause | F5 Save | F9 Load | Esc Game menu",
                    "M Large map | Shift+M Mute | F6/F7 Volume | Time stops during dialogue/pause",
                ]
                .into_iter()
                .map(String::from)
                .collect();
            }
            return [
                "Controls | F1/Esc Close | PgUp/PgDn More",
                "Time continues unless paused or in dialogue. P Pause/Resume",
                "WASD Move | / or Num/ Walk/Run | Q/Num7 Auto-run (manual movement stops) | Arrows/Right-drag Camera | Wheel Zoom | Tab Cycle target | Shift+Tab Previous | Backspace Clear",
                "F2 Map: terrain/objectives | [ ] Exits | Wheel over map zooms 32–256m",
                "Map: Blue You | Gold Task | Green NPC | Red Foe | Purple Exit",
                "Click a visible nameplate or Tab to select target/camera lock; C Attack within 30m",
                "E/Enter Talk/Continue | Esc Close dialogue",
                "Training only: 4 Spark: Medic ranged spell (15 MP, 1s cast, 10m); shares Restore cooldown",
                "C Attack/Disengage | Space Strike (hold to repeat) | F Spar/Stop near Scout",
                "Click action bar to use abilities or cast spells | Readiness shown",
                "F11: one ranged shot | I: Range/Ammo equipment | F8: ranged skills",
                "Ammo spent at shot start; move/Escape cancels aim without refund",
                "5 Weapon skill: Fast Blade / Heavy Swing / Wasp Sting; learn through melee; costs all 1000+ TP",
                "Encounter bars: orange wind-up; gray recovery. Move to dodge.",
                "Rival engages within 5m. Flee beyond its home to escape.",
                "1 Salve: heal 30 HP | 2 Self Cure | Select enemy, 4 Stone opens combat",
                "Training only: 3 Guard Brace halves incoming damage for 0.75s; 3s cooldown",
                "H Rest: HP/MP every 2s, +5 then one more each pulse | Movement cancels",
                "I Inventory: Up/Down weapon, Enter Equip | G Trade near Guide | X Quick equip",
                "Training only: J Medic/Guard near Guide | K Careers and spells",
                "Careers: Up/Down and Enter; enable Cure/Stone or starter weapons near Guide",
                "3: White Mage Benediction heals self; Black Mage Manafont gives free casts and damage-interruption protection",
                "L Take another forest hunt near Guide after completing one",
                if self.career.campaign().is_some() { "R Return to San d'Oria | Progress/items retained" } else { "R Return to spawn and recover | Progress/items retained" },
                "F5 Save journey | F9 Load journey",
                "F3 Battle/Local chat | T Type | Enter Send | Esc Cancel",
                "PgUp/PgDn History | Shift+PgUp/PgDn World HUD pages",
                "V Wave | B Bow | Movement cancels",
                "M Large map | Shift+M Mute | F6/F7 Volume",
                "Esc Game Menu: Resume, Save, Save & Exit; pauses until closed",
            ]
            .into_iter()
            .map(String::from)
            .collect();
        }
        if self.inventory_open {
            use world_core::inventory::Item;
            let choices = self.equipment_choices();
            let selected = self.equipment_choice;
            let selection = choices.iter().position(|item| *item == selected);
            let status =
                self.equipment_blocker(selected)
                    .unwrap_or(if self.inventory.weapon == selected {
                        "Equipped"
                    } else {
                        "Enter to equip"
                    });
            let mut lines = vec![
                format!("Inventory | {}", self.health_line()),
                if self.loot.enabled() {
                    format!(
                        "Enemy loot: {} pending | U Collect | {}",
                        self.loot.pending(),
                        self.loot_collection_blocker().unwrap_or("Ready")
                    )
                } else {
                    "Enemy loot disabled | K near Guide enables new-victory drops".into()
                },
                format!(
                    "Pending: {}",
                    if self.loot.pending() == 0 {
                        "None".into()
                    } else {
                        self.loot
                            .slots()
                            .iter()
                            .filter_map(|s| {
                                s.item.map(|item| format!("{} x{}", item.label(), s.count))
                            })
                            .collect::<Vec<_>>()
                            .join("; ")
                    }
                ),
                format!(
                    "Weapon {}/{}: {} | Up/Down Choose | Enter Equip",
                    selection.map_or(0, |index| index + 1),
                    choices.len(),
                    selected.map_or("Unarmed", |item| item.label())
                ),
                format!(
                    "{status} | Current: {} | {}",
                    self.inventory.weapon.map_or("Unarmed", |item| item.label()),
                    self.strike_summary(true)
                ),
                selected
                    .and_then(world_core::equipment::definition)
                    .map_or_else(
                        || "Unarmed / Training Blade use authored melee balance".into(),
                        |weapon| {
                            (if world_core::midgame::is_hand_to_hand(weapon.item) {
                                format!(
                                    "DMG +{} | Delay +{} | Minimum level {}",
                                    weapon.damage, weapon.client_delay, weapon.level
                                )
                            } else {
                                format!(
                                    "Base DMG {} | Client delay {} | Minimum level {}",
                                    weapon.damage, weapon.client_delay, weapon.level
                                )
                            }) + (if self.career.weapon_timing_enabled() {
                                format!(
                                    " | Melee cycle {:.2}s",
                                    f32::from(
                                        if world_core::midgame::is_hand_to_hand(weapon.item) {
                                            world_core::hand_to_hand::BASE_PAIR_TICKS
                                                + weapon.client_delay
                                        } else {
                                            weapon.client_delay
                                        }
                                    ) / 60.
                                )
                            } else {
                                " | Legacy timing".into()
                            })
                            .as_str()
                        },
                    ),
                self.career
                    .main()
                    .filter(|_| self.career.equipment_enabled())
                    .map_or_else(
                        || "Enable starter weapons near Guide to earn hunt gear".into(),
                        |job| {
                            format!(
                                "B Claim {} once at Guide | {}",
                                world_core::equipment_upgrades::for_job(job).name,
                                self.hunt_weapon_blocker().unwrap_or("Hunt reward ready")
                            )
                        },
                    ),
                format!(
                    "Items: {}",
                    self.inventory
                        .stacks
                        .iter()
                        .filter_map(|stack| stack.item.map(|item| format!(
                            "{} x{}",
                            if !self.development_controls() && item == Item::TrainingSalve {
                                "Salve"
                            } else {
                                item.label()
                            },
                            stack.count
                        )))
                        .collect::<Vec<_>>()
                        .join("; ")
                ),
                self.progress_line(),
                self.magic_line(),
                format!(
                    "Trail Token x{} | Training Salve x{}",
                    self.inventory.count(Item::TrailToken),
                    self.inventory.count(Item::TrainingSalve)
                ),
                "1 Heal 30 HP | H Rest (+5 HP/MP per 2s)".into(),
                self.npcs
                    .iter()
                    .find(|n| n.id == world_core::journey::GUIDE)
                    .map_or(
                        "G Exchange token for 2 salves + blade near Guide".into(),
                        |guide| {
                            format!(
                                "G: 1 token -> salves + blade | Guide {:.1}m {}",
                                guide.position.distance(self.player.position),
                                compass(guide.position - self.player.position)
                            )
                        },
                    ),
                "X Quick equip/unequip | I/Esc Close | Time continues unless paused".into(),
            ];
            if !self.development_controls() {
                lines.retain(|line| {
                    !line.contains("Guide")
                        && !line.contains("Trail Token")
                        && !line.contains("training")
                        && !line.contains("Training")
                });
            }
            if let Some(notice) = &self.notice {
                lines.push(notice.clone());
            }
            return lines;
        }

        if let Some(round) = self
            .practice
            .as_ref()
            .filter(|_| !self.conversation.is_open())
        {
            let (shown_player_hp, shown_enemy_hp) = self.shown_round_hp(round);
            let mut lines = vec![
                {
                    let mut line = if self.health.resting.is_some() || self.health.hp == 0 {
                        format!(
                            "{} | {} {}/{}",
                            self.health_line(),
                            self.opponent_name(round.opponent),
                            shown_enemy_hp,
                            round.max_hp()
                        )
                    } else {
                        format!(
                            "{} | C Auto {} | You {}/{} HP | {} {}/{} HP",
                            match (round.opponent, round.active()) {
                                (world_core::practice::Opponent::Scout, true) => "Sparring",
                                (world_core::practice::Opponent::Scout, false) => "Last spar",
                                (world_core::practice::Opponent::Rival, true) => "Encounter",
                                (world_core::practice::Opponent::Rival, false) => "Last encounter",
                                (world_core::practice::Opponent::Area(_), true) => "Encounter",
                                (world_core::practice::Opponent::Area(_), false) =>
                                    "Last encounter",
                            },
                            if self.auto_attack.is_some() {
                                "ON"
                            } else {
                                "OFF"
                            },
                            shown_player_hp,
                            self.resource_caps().hp,
                            self.opponent_name(round.opponent),
                            shown_enemy_hp,
                            round.max_hp()
                        )
                    };
                    if self.tactical.enabled()
                        && self.health.hp > 0
                        && self.health.resting.is_none()
                    {
                        line.push_str(&format!(" | TP {}/3000", self.tactical.amount()));
                    }
                    line
                },
                self.objective_line(),
                self.progress_line(),
                self.magic_line(),
                if self.career.resources_enabled() {
                    format!(
                        "Win: {} job EXP | HP/MP caps follow main job level",
                        round.reward()
                    )
                } else {
                    "Win: 25 training XP | 100 XP/level | Max level 10".into()
                },
                round.notice.into(),
                if round.active() {
                    format!(
                        "C Attack/Disengage | Space Strike | 1 Salve | {} | CD {:.1}s",
                        if round.opponent == world_core::practice::Opponent::Scout {
                            "F Stop"
                        } else {
                            "Flee to escape"
                        },
                        f32::from(self.effective_melee_remaining()) / 60.
                    )
                } else {
                    if self.development_controls() {
                        "F Spar near Scout | H Rest | R Return/heal"
                    } else {
                        "H Rest | R Return after defeat"
                    }
                    .into()
                },
                self.equipment_line(),
                self.camera_lock_line(),
                "WASD Move/Dodge | P Pause | E Talk to friendly NPC".into(),
                self.clock.label(),
            ];
            if round.active()
                && !self.party_battle.used()
                && self
                    .career
                    .party()
                    .is_active(world_core::party::Member::SanDoriaHealer)
            {
                let cure = if let Some(elapsed) = round.companion_cure_cast_elapsed() {
                    format!("Cure casting {:.1}/2.0s", f32::from(elapsed) / 60.)
                } else if self.career.healer_companion_cure_recast() > 0 {
                    format!(
                        "Cure recast {:.1}s",
                        f32::from(self.career.healer_companion_cure_recast()) / 60.
                    )
                } else {
                    "Cure ready".into()
                };
                lines.insert(
                    1,
                    format!(
                        "Healer MP {}/24 | {cure}",
                        self.career.healer_companion_mp()
                    ),
                );
            }
            if let Some(notice) = &self.notice {
                lines.push(notice.clone());
            }
            return lines;
        }

        let mut lines = if let Some((name, text)) = self.conversation.page(&self.npcs) {
            let text = self.resident_text(text);
            vec![
                format!("{name}: {text}"),
                "Enter/E Continue   Esc Close".into(),
            ]
        } else if let Some(npc) = Conversation::talked_to(
            &self.collision,
            self.player.position,
            &self.talkable(),
            self.selected_target,
        ) {
            vec![format!("E Talk to {}", npc.name)]
        } else {
            vec!["Approach a character to talk".into()]
        };
        if !self.development_controls() {
            lines.insert(0, self.objective_line());
        }
        if !self.conversation.is_open()
            && (self.player.motion == world_core::falling::Motion::Recovering
                || self
                    .notice
                    .as_deref()
                    .is_some_and(|n| n.starts_with("Returned to safe footing")))
        {
            // Recovery must be visible on the first HUD page. Replace the
            // ordinary proximity hint so the objective keeps its existing slot.
            lines[0] = "Safe footing restored | Movement stopped".into();
        }
        if self.career.main().is_some() {
            lines.push(self.health_line());
            lines.push(self.progress_line());
        } else {
            lines.push(format!(
                "{} | Lv{} XP{}",
                self.health_line(),
                self.progression.level(),
                self.progression.xp()
            ));
        }
        lines.push(self.magic_line());
        if self.player.motion.airborne() {
            lines.push("Falling | Land before acting or travelling".into());
        }
        if self.development_controls() {
            lines.push(self.objective_line());
        }
        if let Some(scout) = self
            .npcs
            .iter()
            .find(|npc| npc.id == world_core::journey::SCOUT)
        {
            lines.push(format!(
                "F Spar with Scout ({:.1}m {})",
                scout.position.distance(self.player.position),
                compass(scout.position - self.player.position)
            ));
        }
        if let Some(rival) = self.rival {
            lines.push(format!(
                "Rival: {:?} | {:.1}m | Aggro 5m; flee beyond home",
                rival.record.phase,
                rival.record.position.distance(self.player.position)
            ));
        }
        if let Some(line) = self.artifact_line() {
            lines.push(line);
        }
        lines.push(if let Some(emote) = self.emote {
            format!("Emote: {} | WASD cancels", emote.kind.label())
        } else if !self.development_controls() {
            "V Wave   B Bow   I Inventory   K Job/Scrolls   H Rest".into()
        } else {
            "V Wave   B Bow   I Inventory   1 Salve   G Exchange".into()
        });
        lines.push(self.equipment_line());
        lines.push(self.camera_lock_line());
        lines.push(self.clock.label());
        if let Some(notice) = &self.notice {
            lines.push(notice.clone());
        }
        lines
    }

    /// The main job's next artifact piece with its own readiness, so the coffer,
    /// quest and encounter routes are visible in ordinary play.
    fn artifact_line(&self) -> Option<String> {
        if self.career.main() == Some(world_core::jobs::Job::Puppetmaster) {
            return self.puppetmaster_artifact_line();
        }
        if self.career.main() == Some(world_core::jobs::Job::Summoner) {
            return self.summoner_artifact_line();
        }
        if self.career.main() == Some(world_core::jobs::Job::Dragoon) {
            return self.dragoon_artifact_line();
        }
        if self.career.main() == Some(world_core::jobs::Job::Beastmaster) {
            return self.beastmaster_artifact_line();
        }
        if self.career.main() == Some(world_core::jobs::Job::Ranger) {
            return self.ranger_artifact_line();
        }
        if self.career.main() == Some(world_core::jobs::Job::Samurai) {
            return self.samurai_artifact_line();
        }
        if self.career.main() == Some(world_core::jobs::Job::DarkKnight) {
            let step = self.dark_knight_rewards.next()?;
            let state = self
                .dark_knight_artifact_blocker(step.piece)
                .unwrap_or(match step.route {
                    world_core::artifact_chains::Route::Encounter => "win the encounter",
                    world_core::artifact_chains::Route::Coffer => "E opens the coffer with its key",
                    world_core::artifact_chains::Route::Quest => "E at the source",
                });
            return Some(format!(
                "Artifact {} (Lv{}) | {} in area{}: {state}",
                step.item.label(),
                step.level,
                step.source,
                step.area
            ));
        }
        if self.career.main() == Some(world_core::jobs::Job::Paladin) {
            let step = self.paladin_rewards.next()?;
            let area = match step.area {
                230 => "Southern San d'Oria",
                143 => "Palborough Mines",
                141 => "Fort Ghelsba",
                112 => "Xarcabard",
                145 => "Giddeus",
                _ => "the authored source area",
            };
            let state = self
                .paladin_artifact_blocker(step.piece)
                .unwrap_or(match step.route {
                    world_core::artifact_chains::Route::Encounter => "win the encounter",
                    world_core::artifact_chains::Route::Coffer => "E opens the coffer with its key",
                    world_core::artifact_chains::Route::Quest => "E earns the sword",
                });
            return Some(format!(
                "Artifact {} (Lv{}) | {} in {area}: {state}",
                step.item.label(),
                step.level,
                step.source
            ));
        }
        let (chain, piece, blocker) = self.artifact_next()?;
        let step = world_core::artifact_chains::step(chain, piece);
        Some(match blocker {
            None => format!(
                "Artifact {}: ready here ({})",
                step.reward,
                match step.route {
                    world_core::artifact_chains::Route::Coffer => "E at the coffer",
                    world_core::artifact_chains::Route::Quest => "E at the source",
                    world_core::artifact_chains::Route::Encounter => "win the encounter",
                }
            ),
            Some(reason) => format!("Artifact {}: {}", step.reward, reason),
        })
    }

    pub(crate) fn snapshot(&self, zone: u64) -> crate::save::Snapshot {
        let mut population = self.area_combat;
        let mut fire_witness = self.fire_witness.clone();
        fire_witness.observe_population(&mut population);
        if fire_witness
            .validate_bound(
                self.area.as_ref().map_or(0, |area| area.identity()),
                &population,
                self.clock.ticks(),
            )
            .is_err()
            || fire_witness.validate_cast(self.real_magic).is_err()
        {
            fire_witness = fire_witness.without_admission();
        }
        crate::save::Snapshot::new(world_host::save::SnapshotData {
            thf: self.thf,
            support_abilities: self.support_abilities,
            mnk_toolkit: self.mnk_toolkit,
            skillchains: self.skillchains,
            merit_weapon_skills: self.merit_weapon_skills,
            merit_weapon_skill_book: self.merit_weapon_skill_book,
            merits: self.merits,
            general_merits: self.general_merits,
            group1_merits: self.group1_merits,
            artifacts: self.artifacts,
            weapon_skill_unlocks: self.weapon_skill_unlocks,
            area_identity: self.area.as_ref().map_or(0, |a| a.identity()),
            area_combat: population,
            area_motion: self.area_motion,
            area_loot: self.area_loot,
            area_shop: self.area_shop,
            storage: self.home_storage(),
            wallet: self.wallet,
            area_objective: self.area_objective,
            nation_mission: self.nation_mission,
            other_nations: self.other_nations,
            windurst_experiment: self.windurst_experiment,
            windurst_charge: self.windurst_charge,
            warp_book: self.warp_book,
            wotg: self.wotg,
            abyssea: self.abyssea,
            soa: self.soa,
            titles: self.titles,
            claimed: self.claimed,
            crafts: self.crafts,
            fishing: self.fishing,
            angling: self.angling,
            meal: self.meal,
            conquest: self.conquest,
            roe: self.roe,
            mog_room: self.mog_room.clone(),
            side: self.side.clone(),
            acp: self.acp,
            post75_abilities: self.post75_abilities,
            job_kit: self.job_kit.clone(),
            item_uses: self.item_uses.clone(),
            dynamis: self.dynamis,
            amk: self.amk,
            asa: self.asa,
            rov: self.rov,
            assault: self.assault,
            nyzul: self.nyzul,
            weapon_points: self.weapon_points,
            magic_skills: self.magic_skills,
            quest_log: self.quest_log,
            trust: self.trust,
            mog_house: self.mog_house,
            fire_witness,
            paladin: self.paladin,
            paladin_rewards: self.paladin_rewards,
            dark_knight: self.dark_knight,
            dark_magic: self.dark_magic,
            dark_knight_rewards: self.dark_knight_rewards,
            ranger: self.ranger,
            ranger_rewards: self.ranger_rewards,
            samurai: self.samurai,
            samurai_rewards: self.samurai_rewards,
            pets: self.pets,
            beastmaster: self.beastmaster,
            beastmaster_rewards: self.beastmaster_rewards,
            dragoon: self.dragoon,
            dragoon_rewards: self.dragoon_rewards,
            summoner: self.summoner,
            summoner_rewards: self.summoner_rewards,
            bard_rewards: self.bard_rewards,
            ninja_shadows: self.ninja_shadows,
            ninja_runtime: self.ninja_runtime,
            blue_book: self.blue_book,
            corsair_roll: self.corsair_roll,
            dancer_state: self.dancer_state,
            key_items: self.key_items,
            zilart: self.zilart,
            battlefields: self.battlefields,
            cop: self.cop,
            cop_battlefields: self.cop_battlefields,
            aht: self.aht,
            aht_battlefields: self.aht_battlefields,
            scholar_state: self.scholar_state,
            summoner_wards: self.summoner_wards,
            puppetmaster: self.puppetmaster,
            puppetmaster_rewards: self.puppetmaster_rewards,
            puppetmaster_effects: self.puppetmaster_effects,
            puppetmaster_triggers: self.puppetmaster_triggers,
            puppetmaster_feedback: self.puppetmaster_feedback,
            puppetmaster_circuits: self.puppetmaster_circuits,
            puppetmaster_damage: self.puppetmaster_damage,
            puppetmaster_toolkit: self.puppetmaster_toolkit,
            puppetmaster_trial: self.puppetmaster_trial,
            puppetmaster_witness: self.puppetmaster_witness,
            puppetmaster_instance: self.puppetmaster_instance,
            puppetmaster_trial_effects: self.puppetmaster_trial_effects,
            puppetmaster_trial_runtime: self.puppetmaster_trial_runtime,
            puppetmaster_stringing: self.puppetmaster_stringing,
            puppetmaster_auxiliary: self.puppetmaster_auxiliary,
            puppetmaster_gear_effects: self.puppetmaster_gear_effects,
            bard_knowledge: self.bard_knowledge,
            bard_runtime: self.bard_runtime,
            bard_effects: self.bard_effects,
            bard_tempo: self.bard_tempo,
            pet_effects: self.pet_effects,
            royal_mission: self.royal_mission,
            stars: self.stars,
            qubia_challenge: self.qubia_challenge,
            horlais_challenge: self.horlais_challenge,
            castle_zvahl_challenge: self.castle_zvahl_challenge,
            steal: self.steal,
            steal_claims: self.steal_claims,
            special: self.special,
            maat: self.maat,
            item_use: self.item_use,
            medicine: self.medicine,
            projectile: self.projectile,
            ranged_weapon_skill: self.ranged_weapon_skill,
            weapon_skills: self.weapon_skills,
            weapon_skill_effects: self.weapon_skill_effects,
            party_abilities: self.party_abilities,
            enmity: self.enmity,
            kazham: self.kazham,
            rank_seven: self.rank_seven,
            marauder: self.marauder,
            secret_weapon: self.secret_weapon,
            afflictions: self.afflictions,
            field_magic: self.field_magic,
            finale: self.finale,
            fountain: self.fountain,
            lightbringer: self.lightbringer,
            quests: self.quests,
            limit_break: self.limit_break,
            battle_group: self.battle_group,
            ambient: self.ambient,
            mixed: self.mixed.clone(),
            battle_magic: self.battle_magic,
            party_battle: self.party_battle,
            zone,
            position: self.player.position.to_array(),
            motion: self.player.motion,
            heading: self.player.heading,
            walked: self.player.distance_walked,
            yaw: self.yaw,
            pitch: self.pitch,
            distance: self.distance,
            journey: self.journey,
            clock: self.clock,
            inventory: self.inventory,
            progression: self.progression,
            career: self.career,
            magic: self.magic,
            real_magic: self.real_magic,
            tactical: self.tactical,
            sword_study: self.sword_study,
            staff_study: self.staff_study,
            dagger_study: self.dagger_study,
            hand_study: self.hand_study,
            poison: self.poison,
            loot: self.loot,
            role: self.role,
            health: self.health,
            brace: self.brace,
            rival: self.rival.map(|r| r.record),
            practice: self.practice,
        })
    }

    /// Validate the entire snapshot before mutating any live state.
    #[cfg(test)]
    pub fn restore(&mut self, snapshot: crate::save::Snapshot, zone: u64) -> Result<(), String> {
        snapshot.validate()?;
        if snapshot.zone != zone {
            return Err("save belongs to a different zone".into());
        }
        if let Some(store) = &self.storage {
            store.write({
                let mut updated = (snapshot).clone();
                updated.zone = store.zone;
                updated
            })?;
            self.authority.load(store)?;
        } else {
            self.authority.restore_diagnostic(Checkpoint::new(
                world_core::authority::CheckpointData {
                    thf: snapshot.thf,
                    support_abilities: snapshot.support_abilities,
                    mnk_toolkit: snapshot.mnk_toolkit,
                    skillchains: snapshot.skillchains,
                    merit_weapon_skills: snapshot.merit_weapon_skills,
                    merit_weapon_skill_book: snapshot.merit_weapon_skill_book,
                    merits: snapshot.merits,
                    general_merits: snapshot.general_merits,
                    group1_merits: snapshot.group1_merits,
                    artifacts: snapshot.artifacts,
                    weapon_skill_unlocks: snapshot.weapon_skill_unlocks,
                    area_identity: snapshot.area_identity,
                    area_combat: snapshot.area_combat,
                    area_motion: snapshot.area_motion,
                    area_loot: snapshot.area_loot,
                    area_shop: snapshot.area_shop,
                    storage: snapshot.storage,
                    wallet: snapshot.wallet,
                    area_objective: snapshot.area_objective,
                    nation_mission: snapshot.nation_mission,
                    other_nations: snapshot.other_nations,
                    windurst_experiment: snapshot.windurst_experiment,
                    windurst_charge: snapshot.windurst_charge,
                    warp_book: snapshot.warp_book,
                    wotg: snapshot.wotg,
                    abyssea: snapshot.abyssea,
                    soa: snapshot.soa,
                    titles: snapshot.titles,
                    claimed: snapshot.claimed,
                    crafts: snapshot.crafts,
                    fishing: snapshot.fishing,
                    angling: snapshot.angling,
                    meal: snapshot.meal,
                    conquest: snapshot.conquest,
                    roe: snapshot.roe,
                    mog_room: snapshot.mog_room.clone(),
                    side: snapshot.side.clone(),
                    acp: snapshot.acp,
                    post75_abilities: snapshot.post75_abilities,
                    job_kit: snapshot.job_kit.clone(),
                    item_uses: snapshot.item_uses.clone(),
                    dynamis: snapshot.dynamis,
                    amk: snapshot.amk,
                    asa: snapshot.asa,
                    rov: snapshot.rov,
                    assault: snapshot.assault,
                    nyzul: snapshot.nyzul,
                    weapon_points: snapshot.weapon_points,
                    magic_skills: snapshot.magic_skills,
                    quest_log: snapshot.quest_log,
                    trust: snapshot.trust,
                    mog_house: snapshot.mog_house,
                    fire_witness: snapshot.fire_witness.clone(),
                    paladin: snapshot.paladin,
                    paladin_rewards: snapshot.paladin_rewards,
                    dark_knight: snapshot.dark_knight,
                    dark_magic: snapshot.dark_magic,
                    dark_knight_rewards: snapshot.dark_knight_rewards,
                    ranger: snapshot.ranger,
                    ranger_rewards: snapshot.ranger_rewards,
                    samurai: snapshot.samurai,
                    samurai_rewards: snapshot.samurai_rewards,
                    pets: snapshot.pets,
                    beastmaster: snapshot.beastmaster,
                    beastmaster_rewards: snapshot.beastmaster_rewards,
                    dragoon: snapshot.dragoon,
                    dragoon_rewards: snapshot.dragoon_rewards,
                    summoner: snapshot.summoner,
                    summoner_rewards: snapshot.summoner_rewards,
                    bard_rewards: snapshot.bard_rewards,
                    ninja_shadows: snapshot.ninja_shadows,
                    ninja_runtime: snapshot.ninja_runtime,
                    blue_book: snapshot.blue_book,
                    corsair_roll: snapshot.corsair_roll,
                    dancer_state: snapshot.dancer_state,
                    key_items: snapshot.key_items,
                    zilart: snapshot.zilart,
                    battlefields: snapshot.battlefields,
                    cop: snapshot.cop,
                    cop_battlefields: snapshot.cop_battlefields,
                    aht: snapshot.aht,
                    aht_battlefields: snapshot.aht_battlefields,
                    scholar_state: snapshot.scholar_state,
                    summoner_wards: snapshot.summoner_wards,
                    puppetmaster: snapshot.puppetmaster,
                    puppetmaster_rewards: snapshot.puppetmaster_rewards,
                    puppetmaster_effects: snapshot.puppetmaster_effects,
                    puppetmaster_triggers: snapshot.puppetmaster_triggers,
                    puppetmaster_feedback: snapshot.puppetmaster_feedback,
                    puppetmaster_circuits: snapshot.puppetmaster_circuits,
                    puppetmaster_damage: snapshot.puppetmaster_damage,
                    puppetmaster_toolkit: snapshot.puppetmaster_toolkit,
                    puppetmaster_trial: snapshot.puppetmaster_trial,
                    puppetmaster_witness: snapshot.puppetmaster_witness,
                    puppetmaster_instance: snapshot.puppetmaster_instance,
                    puppetmaster_trial_effects: snapshot.puppetmaster_trial_effects,
                    puppetmaster_trial_runtime: snapshot.puppetmaster_trial_runtime,
                    puppetmaster_stringing: snapshot.puppetmaster_stringing,
                    puppetmaster_auxiliary: snapshot.puppetmaster_auxiliary,
                    puppetmaster_gear_effects: snapshot.puppetmaster_gear_effects,
                    bard_knowledge: snapshot.bard_knowledge,
                    bard_runtime: snapshot.bard_runtime,
                    bard_effects: snapshot.bard_effects,
                    bard_tempo: snapshot.bard_tempo,
                    pet_effects: snapshot.pet_effects,
                    royal_mission: snapshot.royal_mission,
                    stars: snapshot.stars,
                    qubia_challenge: snapshot.qubia_challenge,
                    horlais_challenge: snapshot.horlais_challenge,
                    castle_zvahl_challenge: snapshot.castle_zvahl_challenge,
                    steal: snapshot.steal,
                    steal_claims: snapshot.steal_claims,
                    special: snapshot.special,
                    maat: snapshot.maat,
                    item_use: snapshot.item_use,
                    medicine: snapshot.medicine,
                    projectile: snapshot.projectile,
                    ranged_weapon_skill: snapshot.ranged_weapon_skill,
                    weapon_skills: snapshot.weapon_skills,
                    weapon_skill_effects: snapshot.weapon_skill_effects,
                    party_abilities: snapshot.party_abilities,
                    enmity: snapshot.enmity,
                    kazham: snapshot.kazham,
                    rank_seven: snapshot.rank_seven,
                    marauder: snapshot.marauder,
                    secret_weapon: snapshot.secret_weapon,
                    afflictions: snapshot.afflictions,
                    field_magic: snapshot.field_magic,
                    finale: snapshot.finale,
                    fountain: snapshot.fountain,
                    lightbringer: snapshot.lightbringer,
                    quests: snapshot.quests,
                    limit_break: snapshot.limit_break,
                    battle_group: snapshot.battle_group,
                    ambient: snapshot.ambient,
                    mixed: snapshot.mixed.clone(),
                    battle_magic: snapshot.battle_magic,
                    party_battle: snapshot.party_battle,
                    position: Vec3::from(snapshot.position),
                    motion: snapshot.motion,
                    heading: snapshot.heading,
                    walked: snapshot.walked,
                    journey: snapshot.journey,
                    clock: snapshot.clock,
                    inventory: snapshot.inventory,
                    progression: snapshot.progression,
                    career: snapshot.career,
                    magic: snapshot.magic,
                    real_magic: snapshot.real_magic,
                    tactical: snapshot.tactical,
                    sword_study: snapshot.sword_study,
                    staff_study: snapshot.staff_study,
                    dagger_study: snapshot.dagger_study,
                    hand_study: snapshot.hand_study,
                    poison: snapshot.poison,
                    loot: snapshot.loot,
                    role: snapshot.role,
                    health: snapshot.health,
                    brace: snapshot.brace,
                    rival: snapshot.rival,
                    practice: snapshot.practice,
                },
            ))?;
        }
        self.yaw = snapshot.yaw;
        self.pitch = snapshot.pitch;
        self.distance = snapshot.distance;
        self.camera_lock = None;
        self.journal_page = self.journal_page.map(|_| 0);
        Ok(())
    }

    pub fn saving(&self) -> bool {
        self.saving.is_some()
    }
    pub fn loading(&self) -> bool {
        self.loading.is_some()
    }
    pub fn storage_pending(&self) -> bool {
        self.saving.is_some() || self.loading.is_some()
    }
    pub fn poll_storage(&mut self) {
        self.poll_save();
        let Some(request) = &mut self.loading else {
            return;
        };
        let Some(result) = request.poll(&mut self.authority) else {
            return;
        };
        self.loading = None;
        match result {
            Ok(camera) => {
                self.yaw = camera.yaw;
                self.pitch = camera.pitch;
                self.distance = camera.distance;
                self.camera_lock = None;
                self.journal_page = self.journal_page.map(|_| 0);
                self.set_notice(Some("Loaded character and exploration.".into()));
            }
            Err(error) => self.set_notice(Some(format!("Load failed: {error}"))),
        }
    }
    /// The log's colours.
    pub fn set_log_colours(&mut self, colours: viewer::log_colours::Colours) {
        self.log_colours = colours;
    }
    /// The "Save only while resting" setting.
    pub fn set_save_resting(&mut self, on: bool) {
        self.save_resting = on;
    }
    /// The "Autosave" setting, in minutes (0: off).
    pub fn set_autosave(&mut self, minutes: u16) {
        self.autosave_every = u64::from(minutes) * 60 * 60;
    }
    /// Save by itself once the setting's time has passed since the last
    /// save, at the first quiet moment: out of a fight, no window open and
    /// nothing under way. A walk goes on for a minute past the time at
    /// most. The camera lock and the notices stay as they are.
    pub fn autosave(&mut self, store: &crate::save::SaveStore) {
        let now = self.clock.ticks();
        let seen = std::mem::replace(&mut self.autosave_seen, now);
        // The time counts from the entry: a journey just loaded brings its
        // own clock (hours past the title screen's, or behind another
        // journey's), and its world stands still until its first frame shows.
        if self.pending_presentation_restore().is_some()
            || now < seen
            || now - seen > AUTOSAVE_CLOCK_JUMP
        {
            self.autosave_from = Some(now);
            return;
        }
        let from = *self.autosave_from.get_or_insert(now);
        if self.autosave_every == 0 || now - from < self.autosave_every {
            return;
        }
        let late = now - from >= self.autosave_every + 60 * 60;
        let quiet = self.online()
            && self.career.campaign().is_some()
            && !self.storage_pending()
            && !self.paused
            && self.pause_menu.is_none()
            && !self.preferences.open()
            && self.health.hp > 0
            && !self.conversation.is_open()
            && self.shop.is_none()
            && !self.player.motion.airborne()
            && self.magic.casting.is_none()
            && self.real_magic.cast().is_none()
            && !self.item_use.busy()
            && !self.practice.as_ref().is_some_and(|r| r.active())
            && !self.ambient.has_rounds()
            && self.mixed.owners.is_empty()
            && (late || !self.moving)
            && self.manual_save_blocker().is_none();
        if !quiet {
            return;
        }
        let lock = self.camera_lock;
        match self.begin_save(store, false, false) {
            Ok(()) => {
                self.camera_lock = lock;
                if let Some(saving) = &mut self.saving {
                    saving.auto = true;
                }
            }
            Err(error) => {
                log::error!("Autosave failed: {error}");
                self.set_notice(Some(format!("Autosave failed: {error}")));
                self.autosave_from = Some(now);
            }
        }
    }
    /// Why F5 (or the game menu's Save) does not save now. A character with
    /// nothing to rest for is refused Rest, so it counts as rested unless it
    /// fights. Leaving the game or returning to the title always saves.
    pub fn manual_save_blocker(&self) -> Option<&'static str> {
        use world_core::authority::Action;
        (self.save_resting
            && self.health.resting.is_none()
            && (self.action_blocker(Action::Rest) != Some("Full HP")
                || self.practice.as_ref().is_some_and(|r| r.active())))
        .then_some("Rest first (H): the game saves only while you rest.")
    }
    fn begin_save(
        &mut self,
        store: &crate::save::SaveStore,
        exit: bool,
        menu: bool,
    ) -> Result<(), String> {
        let camera = crate::save::Camera {
            yaw: self.yaw,
            pitch: self.pitch,
            distance: self.distance,
        };
        let request = if self.weather_checkpoint_enabled {
            SaveRequest::Preparing(self.authority.begin_presentation_save(store, camera)?)
        } else {
            SaveRequest::Pending(self.authority.begin_save(store, camera)?)
        };
        self.saving = Some(Saving {
            request,
            weather_omitted: false,
            exit,
            title: false,
            menu,
            auto: false,
        });
        self.guide.saves += 1;
        self.autosave_from = Some(self.clock.ticks());
        self.camera_lock = None;
        Ok(())
    }
    /// Poll even while paused, unfocused or hidden. Never send another host
    /// mutation while the single submitted save's outcome is unresolved.
    pub fn poll_save(&mut self) {
        let Some(result) = self.poll_save_request() else {
            return;
        };
        let saving = self.saving.take().unwrap();
        match result {
            Ok(()) => {
                self.saved_exit = saving.exit;
                self.saved_title = saving.title;
                if saving.auto {
                    log::info!("Autosaved");
                } else if saving.menu {
                    if let Some(menu) = &mut self.pause_menu {
                        menu.message = Some(
                            if saving.weather_omitted {
                                "Journey saved; weather will restart on Continue."
                            } else {
                                "Journey saved."
                            }
                            .into(),
                        );
                        menu.error_detail = None;
                    }
                } else {
                    self.set_notice(Some(
                        if saving.weather_omitted {
                            "Saved character and exploration; weather will restart on Continue."
                        } else {
                            "Saved character and exploration. F9 loads them."
                        }
                        .into(),
                    ));
                }
            }
            Err(error) => {
                log::error!("Save failed: {error}");
                if saving.title && self.authority.online() {
                    self.title_save_failed(&error);
                } else if saving.menu {
                    if let Some(menu) = &mut self.pause_menu {
                        menu.message = Some(if self.authority.online() {
                            "Save failed: session remains open. Retry or Esc Resume.".into()
                        } else {
                            "Save outcome unknown: connection stopped. Reopen the saved journey."
                                .into()
                        });
                        menu.error_detail = Some(error);
                    }
                } else {
                    self.set_notice(Some(if saving.auto {
                        format!("Autosave failed: {error}")
                    } else {
                        format!("Save failed: {error}")
                    }));
                }
            }
        }
    }
    pub fn take_saved_exit(&mut self) -> bool {
        std::mem::take(&mut self.saved_exit)
    }
    #[cfg(test)]
    pub fn wait_for_save(&mut self) -> KeyAction {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(31);
        while self.storage_pending() {
            self.poll_storage();
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        if self.take_saved_exit() {
            KeyAction::Exit
        } else {
            KeyAction::Handled
        }
    }
    #[cfg(test)]
    pub fn save_key_and_wait(
        &mut self,
        key: KeyCode,
        repeat: bool,
        store: &crate::save::SaveStore,
    ) -> KeyAction {
        let action = self.save_key(key, repeat, store);
        if self.storage_pending() {
            self.wait_for_save()
        } else {
            action
        }
    }
    pub fn save_key(
        &mut self,
        key: KeyCode,
        repeat: bool,
        store: &crate::save::SaveStore,
    ) -> KeyAction {
        if self.storage_pending() {
            return KeyAction::Handled;
        }
        if self.preferences.open() {
            return if repeat {
                KeyAction::Handled
            } else {
                self.preferences_key(key, Some(store))
            };
        }
        if self.pause_menu.is_some() {
            return self.pause_menu_key(key, repeat, Some(store));
        }
        if repeat {
            return KeyAction::Ignored;
        }
        if self.help_open || self.shop.is_some() {
            return self.key(key, false);
        }
        if key == KeyCode::F5 {
            if let Some(reason) = self.manual_save_blocker() {
                self.set_notice(Some(reason.into()));
                self.hud_nav
                    .sounds
                    .push(asset_cache::ui_sounds::UiSound::Error);
                return KeyAction::Handled;
            }
        }
        let result = match key {
            KeyCode::F5 => self.begin_save(store, false, false),
            KeyCode::F9 => self
                .authority
                .begin_load(store)
                .map(|request| self.loading = Some(request)),
            _ => return self.key(key, repeat),
        };
        self.set_notice(Some(match result {
            Ok(()) if key == KeyCode::F5 => "Saving journey… please wait.".into(),
            Ok(()) => "Loading journey… please wait.".into(),
            Err(error) => {
                log::error!("persistence {:?} at {}: {error}", key, store.path.display());
                format!(
                    "{} failed: {error}",
                    if key == KeyCode::F5 { "Save" } else { "Load" }
                )
            }
        }));
        KeyAction::Handled
    }

    pub fn toggle_pause(&mut self) {
        self.command(Command::TogglePause);
    }
    pub fn respawn(&mut self) {
        if self.career.campaign().is_some() && self.health.hp > 0 {
            self.set_notice(Some(
                "Return to home point is available after defeat.".into(),
            ));
            return;
        }
        self.command(Command::Respawn);
        self.camera_lock = None;
        self.notice = None;
    }
    fn health_line(&self) -> String {
        let mut line = if self.career.main().is_some()
            && self.health.hp > 0
            && self.health.resting.is_none()
        {
            format!(
                "HP {}/{} | H Rest | 1 Salve",
                self.health.hp,
                self.resource_caps().hp
            )
        } else {
            self.health.label_for_cap(self.resource_caps().hp)
        };
        if self.tactical.enabled() {
            line.push_str(&format!(" | TP {}/3000", self.tactical.amount()));
        }
        line
    }
    fn progress_line(&self) -> String {
        let mut line = if self.career.main().is_some() {
            self.career_line()
        } else {
            self.progression.label()
        };
        if let world_core::authority::Action::WeaponSkill(id) = self.primary_weapon_skill() {
            line.push_str(&format!(" | 5 {} | F12 Weapon skills", id.name()));
        }
        if self.hand_study.enabled() {
            line.push_str(&format!(
                " | Hand {}/5{}",
                self.hand_study.proficiency(),
                if self.hand_study.learned() {
                    " | 5 Combo"
                } else {
                    ""
                }
            ));
        }
        if self.sword_study.enabled() {
            line.push_str(&format!(
                " | Sword {}/5{}",
                self.sword_study.proficiency(),
                if self.sword_study.learned() {
                    " | 5 Fast Blade"
                } else {
                    ""
                }
            ));
        }
        if self.dagger_study.enabled() {
            line.push_str(&format!(
                " | Dagger {}/5{}",
                self.dagger_study.proficiency(),
                if self.dagger_study.learned() {
                    " | 5 Wasp Sting"
                } else {
                    ""
                }
            ));
        }
        if let Some(effect) = self.poison.effect() {
            line.push_str(&format!(
                " | {} poison {:.1}s",
                self.opponent_name(effect.target),
                f32::from(effect.remaining) / 60.
            ));
        }
        if self.staff_study.enabled() {
            line.push_str(&format!(
                " | Staff {}/5{}",
                self.staff_study.proficiency(),
                if self.staff_study.learned() {
                    " | 5 Heavy Swing"
                } else {
                    ""
                }
            ));
        }
        line
    }
    fn magic_line(&self) -> String {
        if let Some(cast) = self.summoner.summon() {
            return format!(
                "MP {}/{} | Summoning {} {:.1}/{:.1}s | Move to interrupt; payment retained",
                self.magic.mana,
                self.resource_caps().mp,
                cast.summon.label(),
                f32::from(cast.windup - cast.remaining) / 60.,
                f32::from(cast.windup) / 60.
            );
        }
        if let Some(cast) = self.dark_magic.cast() {
            return format!(
                "MP {}/{} | {} casting {:.1}/{:.1}s | Move to interrupt; payment retained",
                self.magic.mana,
                self.resource_caps().mp,
                cast.spell.label(),
                f32::from(cast.spell.definition().cast_ticks - cast.remaining) / 60.,
                f32::from(cast.spell.definition().cast_ticks) / 60.
            );
        }
        if self.medicine.busy(0) {
            return format!(
                "{} {:.1}/1.0s | Move or Esc to cancel | consumes1 on completion",
                self.medicine.current_item(0).label(),
                f32::from(world_core::medicine::ACTIVATION - self.medicine.remaining(0)) / 60.
            );
        }
        if self.medicine.aftercast(0) > 0 {
            return format!(
                "Item recovery {:.1}s",
                f32::from(self.medicine.aftercast(0)) / 60.
            );
        }
        if self.item_use.busy() {
            return format!(
                "Instant Warp {:.1}/10.0s | {}",
                f32::from(world_core::item_use::WARP_TICKS - self.item_use.remaining()) / 60.,
                if self.item_use.ready().is_some() {
                    "Loading home point"
                } else {
                    "Move or Esc to cancel | item paid on arrival"
                }
            );
        }
        if self.career.real_spells_enabled() {
            use world_core::spellbook::Spell;
            let state = if let Some(cast) = self.real_magic.cast() {
                format!(
                    "{} casting {:.2}/{:.2}s{}",
                    cast.spell.definition().label,
                    f32::from(cast.elapsed) / 60.,
                    f32::from(self.real_cast_ticks().unwrap_or(1)) / 60.,
                    if cast.free { " (Manafont)" } else { "" }
                )
            } else {
                format!("{:?}", self.real_magic.event())
            };
            let mut line = format!(
                "MP {}/{} | {state} | Cure CD {:.1}s | Stone CD {:.1}s",
                self.magic.mana,
                self.resource_caps().mp,
                f32::from(self.effective_spell_recast(Spell::Cure)) / 60.,
                f32::from(self.effective_spell_recast(Spell::Stone)) / 60.
            );
            if self.career.manafont_remaining() > 0 {
                line.push_str(&format!(
                    " | Manafont {:.1}s",
                    f32::from(self.career.manafont_remaining()) / 60.
                ));
            }
            return line;
        }
        if self.career.main().is_some() {
            let mut line = self.magic.label_for_cap(true, self.resource_caps().mp);
            if self.career.manafont_remaining() > 0 {
                line.push_str(&format!(
                    " | Manafont {:.1}s",
                    f32::from(self.career.manafont_remaining()) / 60.
                ));
            }
            return line;
        }
        if self.role == world_core::roles::Role::Guard {
            format!(
                "MP {}/40 | Guard +5 | 3 Brace {:.2}s | CD {:.1}s | Restore needs Medic",
                self.magic.mana,
                f32::from(self.brace.active) / 60.,
                f32::from(self.brace.cooldown) / 60.
            )
        } else {
            self.magic.label()
        }
    }
    fn equipment_choices(&self) -> Vec<Option<world_core::inventory::Item>> {
        let mut choices = vec![None];
        choices.extend(
            world_core::equipment::all_weapons()
                .filter(|weapon| self.gear_count(weapon.item) > 0)
                .map(|weapon| Some(weapon.item)),
        );
        if self
            .inventory
            .count(world_core::inventory::Item::TrainingBlade)
            > 0
        {
            choices.push(Some(world_core::inventory::Item::TrainingBlade));
        }
        choices
    }
    fn current_strike_detail(&self) -> String {
        if self.party_battle.physical.enabled() {
            "Damage varies with target defense".into()
        } else {
            format!("Current strike: {}", self.strike_damage())
        }
    }
    fn strike_summary(&self, show_hands: bool) -> String {
        if self.party_battle.physical.enabled() {
            "Damage varies with target defense".into()
        } else {
            format!(
                "Strike {}{}",
                self.strike_damage(),
                if show_hands && world_core::hand_to_hand::hands(self.career, self.inventory) == 2 {
                    " x2"
                } else {
                    ""
                }
            )
        }
    }
    fn equipment_line(&self) -> String {
        if let Some(job) = self
            .career
            .main()
            .filter(|_| !self.career.training_actions_allowed())
        {
            return format!(
                "{} | {} | {} | X Equip | K Careers",
                job.label(),
                self.inventory.weapon.map_or("Unarmed", |i| i.label()),
                self.strike_summary(true)
            );
        }
        format!(
            "{} | {} | {} | X Equip | J Role near Guide",
            self.role.label(),
            self.inventory.weapon.map_or("Unarmed", |i| i.label()),
            self.strike_summary(false)
        )
    }
    pub fn locked_npc(&self) -> Option<u32> {
        self.camera_lock
    }
    /// Whether `id` is one of the area's hostile actors.
    pub(crate) fn hostile(&self, id: u32) -> bool {
        self.area.as_ref().is_some_and(|a| {
            a.actor(id)
                .is_some_and(|a| a.role == world_core::area::Role::Hostile)
        })
    }
    /// Engaged, or an enemy is the selected target.
    fn enemy_in_hand(&self) -> bool {
        self.auto_attack.is_some() || self.selected_target.is_some_and(|id| self.hostile(id))
    }
    /// Whether `id` is a notorious monster (its emblem stands by its name).
    pub fn notorious(&self, id: u32) -> bool {
        self.hostile(id)
            && self.career.encounters_enabled()
            && world_core::enemies::builtin()
                .ok()
                .and_then(|c| c.actor(id).ok())
                .is_some_and(|d| d.notorious())
    }
    /// The level shown beside a monster's name (Settings > Interface >
    /// Enemy levels): its definition's, `None` for anything else.
    pub fn shown_level(&self, id: u32) -> Option<u8> {
        if !self.enemy_levels || !self.hostile(id) || !self.career.encounters_enabled() {
            return None;
        }
        world_core::enemies::builtin()
            .ok()?
            .actor(id)
            .ok()
            .map(|d| d.level)
    }
    /// A monster's name with its level ("Walking Sapling Lv. 4").
    pub fn shown_name(&self, npc: &Npc) -> String {
        match self.shown_level(npc.id) {
            Some(level) => format!("{} Lv. {level}", npc.name),
            None => npc.name.clone(),
        }
    }
    pub fn select_camera_npc(&mut self, id: u32) -> bool {
        if !self.online()
            || self.editing()
            || self.conversation.is_open()
            || !self
                .npcs
                .iter()
                .any(|npc| npc.id == id && self.npc_visible(id) && self.selectable(npc))
        {
            return false;
        }
        if !self.command(Command::SelectTarget(Some(id))) {
            return false;
        }
        self.camera_lock = Some(id);
        self.refresh_camera_lock();
        true
    }
    /// A field door was clicked: it is selected, and used when the player
    /// stands in reach of it.
    pub fn click_door(&mut self, id: u32) -> bool {
        if !self.online() || self.editing() || self.conversation.is_open() {
            return false;
        }
        let Some(near) = self
            .field_doors
            .door(id)
            .map(|d| d.in_reach(self.player.position))
        else {
            return false;
        };
        let selected =
            self.selected_target == Some(id) || self.command(Command::SelectTarget(Some(id)));
        if selected && near {
            self.interact();
        }
        selected
    }
    /// Whether `npc` stands within `range` units of the player and in sight.
    fn within(&self, npc: &Npc, range: f32) -> bool {
        self.target_spot(npc).distance_squared(self.player.position) <= range * range
            && self.target_in_sight(npc)
    }
    /// A name plate that may be clicked to select its actor: the authority's
    /// targeting range, 50 units, whatever the Tab reach is set to. A plate
    /// clicked past the lock's reach selects the actor without the camera
    /// holding it ([`Self::refresh_camera_lock`] releases the lock there).
    fn selectable(&self, npc: &Npc) -> bool {
        self.within(npc, world_core::authority::TARGET_RANGE)
    }
    /// A target the camera lock holds: the same reach Tab offers, so a target
    /// the player can no longer pick is one the lock lets go. Walking past it
    /// releases the lock; the selected target stays selected until it is
    /// cleared (Backspace) or another is taken.
    fn lock_reach(&self, npc: &Npc) -> bool {
        self.within(npc, self.target_range)
    }
    /// Whether a body or doorway at `feet` is on the screen as last drawn.
    fn on_screen(&self, feet: Vec3) -> bool {
        self.drawn_view
            .is_none_or(|view| crate::nameplates::on_screen(view, feet, 1.75))
    }
    pub fn cycle_target(&mut self, reverse: bool, repeat: bool) -> KeyAction {
        if repeat {
            return KeyAction::Ignored;
        }
        // The bag window's Tab shows the next bag.
        if self.inventory_open && self.storage_menu.is_some() {
            self.next_container(!reverse);
            return KeyAction::Handled;
        }
        if self.editing() || self.conversation.is_open() || !self.online() {
            return KeyAction::Handled;
        }
        // Candidates (stage G2): within the Target range setting (50 units at
        // its widest), in sight, visible. re719: their order follows the
        // Target system setting;
        // Classic uses the Auto-target setting (any direction takes the
        // nearest all round the player, the original rule keeps to the front
        // and the view), Modern weighs distance against the view. The engine
        // keeps an engaged opponent first either way.
        let player = self.player.position;
        // In a fight Tab steps through the enemies only (when one is in
        // reach): the townspeople and doors nearby are not in the way.
        let enemies_only = self.auto_attack.is_some()
            && self.npcs.iter().any(|npc| {
                self.hostile(npc.id)
                    && self.npc_visible(npc.id)
                    && self.on_screen(npc.position)
                    && self.within(npc, self.target_range)
            });
        let candidates: Vec<_> = self
            .npcs
            .iter()
            .filter(|npc| self.npc_visible(npc.id) && self.within(npc, self.target_range))
            // Only what the screen shows.
            .filter(|npc| self.on_screen(self.target_spot(npc)))
            .filter(|npc| !enemies_only || self.hostile(npc.id))
            .map(|npc| {
                let at = self.target_spot(npc);
                targeting::Candidate {
                    id: npc.id,
                    offset: Vec2::new(at.x - player.x, at.z - player.z),
                }
            })
            // re735: the zone's field doors are targets too (within the
            // same 50 units, their doorway in sight).
            .chain(
                self.field_doors
                    .doors()
                    .iter()
                    .filter(|d| !enemies_only && !self.npcs.iter().any(|n| n.id == d.id))
                    .filter(|d| d.centre.distance(player) <= self.target_range)
                    .filter(|d| self.on_screen(d.sill()))
                    .filter(|d| d.in_sight(&self.collision, player + Vec3::Y))
                    .map(|d| targeting::Candidate {
                        id: d.id,
                        offset: Vec2::new(d.centre.x - player.x, d.centre.z - player.z),
                    }),
            )
            .collect();
        // Nothing on the screen to take: the target in hand stays.
        if candidates.is_empty() && self.drawn_view.is_some() {
            return KeyAction::Handled;
        }
        // Presses that follow one another step through the order the
        // first of them found: each lock turns the camera, and an order
        // read again from the new view would jump about.
        let now = self.clock.ticks();
        let kept = self.tab_cycle.take().filter(|(order, at)| {
            now.saturating_sub(*at) <= TAB_CYCLE_TICKS
                && self.selected_target.is_some_and(|id| order.contains(&id))
        });
        let order: Vec<u32> = match kept {
            Some((order, _)) => {
                let fresh =
                    targeting::order(self.target_mode(), self.targeting_frame(), &candidates);
                let mut order: Vec<u32> = order
                    .into_iter()
                    .filter(|id| fresh.iter().any(|c| c.id == *id))
                    .collect();
                // Arrivals join at the end, in the order of the view.
                order.extend(
                    fresh
                        .iter()
                        .map(|c| c.id)
                        .filter(|id| !order.contains(id))
                        .collect::<Vec<_>>(),
                );
                order
            }
            None => targeting::order(self.target_mode(), self.targeting_frame(), &candidates)
                .iter()
                .map(|c| c.id)
                .collect(),
        };
        let target = match order
            .iter()
            .position(|id| Some(*id) == self.selected_target)
        {
            Some(index) => {
                let n = order.len();
                Some(
                    order[if reverse {
                        (index + n - 1) % n
                    } else {
                        (index + 1) % n
                    }],
                )
            }
            None => targeting::first(
                self.target_mode(),
                self.targeting_frame(),
                &candidates,
                self.combat_target(),
            ),
        };
        self.tab_cycle = Some((order, now));
        if let Some(c) = target.and_then(|id| candidates.iter().find(|c| c.id == id)) {
            let facing = Vec2::new(self.player.heading.sin(), self.player.heading.cos());
            log::info!(
                "target cycle ({:?}): {:#010x} at {:.1} units, {:.0} degrees from facing, of {}",
                self.target_mode(),
                c.id,
                c.offset.length(),
                c.offset.angle_to(facing).abs().to_degrees(),
                candidates.len()
            );
        }
        if self.command(Command::SelectTarget(target)) {
            // Settings > Controls: with the lock off Tab only selects, and a
            // lock held on the previous target lets go with it.
            self.camera_lock = target.filter(|_| self.tab_lock);
            self.refresh_camera_lock();
        }
        KeyAction::Handled
    }
    /// The player's facing and the camera yaw the target order is read in.
    fn targeting_frame(&self) -> targeting::Frame {
        targeting::Frame {
            heading: self.player.heading,
            yaw: self.yaw,
        }
    }
    /// The order Tab and the sub-target cursor follow: the Target system
    /// setting, with the Auto-target setting as its Classic choice.
    fn target_mode(&self) -> targeting::Mode {
        targeting::Mode::of(self.target_system, self.auto_target)
    }
    /// Whether Esc lets the target go: there is one, the camera is not locked
    /// on it and the player is not engaged.
    fn idle_target(&self) -> bool {
        self.camera_lock.is_none()
            && self.auto_attack.is_none()
            && (self.selected_target.is_some() || self.targets.friend.is_some())
    }
    fn clear_target(&mut self) {
        if self.targets.friend.take().is_some() {
            return;
        }
        if !self.editing()
            && !self.conversation.is_open()
            && self.online()
            && self.command(Command::SelectTarget(None))
        {
            self.camera_lock = None;
        }
    }
    /// Keep the camera lock on its target while it is in reach: turn the view
    /// onto it, or let it go when it leaves the reach ([`Self::lock_reach`]).
    fn refresh_camera_lock(&mut self) {
        let target = self.camera_lock.and_then(|id| {
            self.npcs
                .iter()
                .find(|npc| npc.id == id && self.npc_visible(npc.id) && self.lock_reach(npc))
                .map(|npc| npc.position)
        });
        if let Some(target) = target {
            let delta = target - self.player.position;
            if delta.x * delta.x + delta.z * delta.z > 0.0001 {
                self.yaw = (-delta.x).atan2(-delta.z);
                // re895: the steering bearing; the view is drawn apart.
                self.lock_view.set_raw(self.yaw);
            }
        } else {
            self.camera_lock = None;
        }
    }
    pub fn orbit_horizontal(&mut self, radians: f32) {
        self.camera_lock = None;
        self.yaw += radians;
    }
    pub fn orbit_pointer_delta(&mut self, horizontal: f32, vertical: f32) {
        if !horizontal.is_finite() || !vertical.is_finite() {
            return;
        }
        if horizontal == 0. && vertical == 0. {
            return;
        }
        self.orbit_horizontal(-horizontal * 0.005);
        if let Some(look) = &mut self.first_person {
            *look = (*look + vertical * 0.005).clamp(-FIRST_PERSON_PITCH, FIRST_PERSON_PITCH);
        } else {
            self.pitch = (self.pitch + vertical * 0.005).clamp(-0.1, 1.3);
        }
        self.camera_rig.input_seen();
    }
    /// re728: Num5 toggles the original's first-person view (its V/Num5
    /// action; V is this engine's wave). Returns whether the view changed.
    pub fn toggle_first_person(&mut self) -> bool {
        if !self.online() || self.editing() || self.conversation.is_open() {
            return false;
        }
        self.first_person_look = Vec2::ZERO;
        self.first_person = match self.first_person {
            Some(_) => None,
            None => {
                self.camera_lock = None;
                Some(0.)
            }
        };
        true
    }
    pub fn first_person(&self) -> bool {
        self.first_person.is_some()
    }
    /// re728 first person: tank turning. `side` is the side input
    /// (+ right), turned at the original's 2 degrees per tick.
    pub fn first_person_turn(&mut self, side: f32, dt: f32) {
        if self.first_person.is_none() || !side.is_finite() || !dt.is_finite() || dt <= 0. {
            return;
        }
        self.yaw -= side * FIRST_PERSON_TURN * dt.min(0.1);
    }
    fn camera_lock_line(&self) -> String {
        self.camera_lock
            .and_then(|id| self.npcs.iter().find(|npc| npc.id == id))
            .map_or("Tab: Cycle targets | Shift+Tab: Previous".into(), |npc| {
                format!("Camera lock: {} | Tab Next | Backspace Clear", npc.name)
            })
    }
    /// Wheel zoom (stage G1): the original zooms by changing the focal
    /// value, not the distance; see [`follow_camera::zoom`].
    /// re728: the zoom target moves at once and the drawn focal value eases
    /// toward it on the camera ticks.
    pub fn zoom(&mut self, amount: f32) {
        self.camera_rig.zoom(amount);
    }
    /// re728 Settings > Controls: auto-recentre, smoothing and the rest
    /// zoom (field of view). A changed rest zoom becomes the zoom target; a
    /// camera not yet placed starts there.
    pub fn set_camera_prefs(&mut self, prefs: follow_camera::Prefs) {
        if prefs.rest_focal != self.camera_prefs.rest_focal && prefs.rest_focal.is_finite() {
            self.camera_rig.focal_target = follow_camera::zoom(prefs.rest_focal, 0., 0.);
            if self.camera_rig.look.is_none() {
                self.camera_rig.focal = self.camera_rig.focal_target;
            }
        }
        self.camera_prefs = prefs;
    }
    /// Home: ease the eye to behind the player (stage G1).
    pub fn recentre_camera(&mut self) {
        self.camera_lock = None;
        self.camera_rig.recentre = Some(follow_camera::RECENTRE_SECONDS);
    }
    /// The appearance whose model height the camera uses, if measured.
    pub fn model_height_of(&self) -> Option<world_core::appearance::Appearance> {
        self.model_height_of
    }
    /// The player model's height (feet to top).
    pub fn model_height(&self) -> f32 {
        self.model_height
    }
    /// The character name used by the original battle-message wording.
    pub fn set_log_name(&mut self, name: Option<&str>) {
        if self.log_name.as_deref() != name {
            self.log_name = name.map(str::to_owned);
        }
    }
    /// re721: whether the character's body takes "her" in the battle log.
    pub fn set_log_female(&mut self, female: bool) {
        self.log_female = female;
    }
    /// The look the model height was measured with, if measured.
    pub fn model_height_look(&self) -> Option<world_core::appearance::Look> {
        self.model_height_look
    }
    /// The player's presented look: its size scales the drawn body about its
    /// feet, and the camera focus and own nameplate follow the scaled height.
    /// `height` is the unscaled posed model height.
    pub fn set_player_presentation(
        &mut self,
        appearance: world_core::appearance::Appearance,
        look: world_core::appearance::Look,
        height: Option<f32>,
    ) {
        let scale = appearance.presented_scale(look.size());
        self.player_scale = if scale.is_finite() && (0.5..=2.).contains(&scale) {
            scale
        } else {
            1.
        };
        self.model_height_look = Some(look);
        self.set_model_height(appearance, height.map(|h| h * self.player_scale));
    }
    #[cfg(test)]
    pub fn player_scale(&self) -> f32 {
        self.player_scale
    }
    /// The player model's height (feet to top), from its posed bounds.
    pub fn set_model_height(
        &mut self,
        appearance: world_core::appearance::Appearance,
        height: Option<f32>,
    ) {
        self.model_height_of = Some(appearance);
        self.model_height = height
            .filter(|h| h.is_finite() && (0.3..=6.).contains(h))
            .unwrap_or(DEFAULT_MODEL_HEIGHT);
    }
    /// The rider's hips in its riding clip, while its body is drawn on the
    /// mount (`None`: not riding, or the mount stands in for the body).
    pub fn set_ride_seat(&mut self, hips: Option<f32>) {
        self.ride_seat = hips.filter(|h| h.is_finite() && *h > 0.);
    }
    /// How much higher a rider's body is than on foot: its hips in the
    /// riding clip over its standing hips (ENGINE: half the model height).
    fn ride_lift(&self) -> f32 {
        if self.ride.is_none() {
            return 0.;
        }
        ride_lift(self.ride_seat, self.player_scale, self.model_height)
    }
    /// Where the look-at point is headed: the player raised by 0.6 × the
    /// model height (lower for the rest and downed poses). A rider's is
    /// raised by 0.6 × its height in the saddle, held at
    /// [`MOUNTED_LOOK_SPAN`] as the client holds a mounted actor's
    /// (ENGINE: the height in the saddle is the standing height plus
    /// [`Self::ride_lift`]).
    fn look_target(&self) -> Vec3 {
        let scale = self.model_height / DEFAULT_MODEL_HEIGHT;
        let lift = self.ride_lift();
        let height = if self.health.hp == 0 {
            0.3 * scale
        } else if self.health.resting.is_some() {
            0.65 * scale
        } else if lift > 0. {
            mounted_look_height(self.model_height, lift)
        } else {
            follow_camera::LOOK_HEIGHT * self.model_height
        };
        // re775: in the Mog House the camera follows the room walk.
        self.room().map_or(self.drawn_position(), |r| r.position) + Vec3::Y * height
    }
    /// re880: where the player is drawn: between the host's last two ticks
    /// (see [`tick_lerp`]), the host position itself when it has placed the
    /// player since or under test stepping.
    pub fn drawn_position(&self) -> Vec3 {
        let at = self.drawn.position(self.player.position);
        if self.player.motion.airborne() {
            return at;
        }
        self.on_ramp(at)
    }
    /// `at` with its height drawn over stairs as over a ramp
    /// ([`world_core::collision::CollisionWorld::ramp`]).
    fn on_ramp(&self, at: Vec3) -> Vec3 {
        Vec3::new(at.x, self.ramps.height(&self.collision, at), at.z)
    }
    /// re880: feed the drawn player this frame's host tick and position,
    /// seen at `now` seconds on the drawn clock.
    pub fn observe_drawn(&mut self, now: f64) {
        let (tick, position) = (self.clock.ticks(), self.player.position);
        // re891: and every host-moved actor (world NPCs and monsters by id,
        // companion seats by [`companion_key`]).
        let npcs: Vec<(u32, Vec3)> = self
            .npcs
            .iter()
            .map(|n| (n.id, npc_host_position(self, n)))
            .chain(world_core::party::Member::ALL.into_iter().map(|m| {
                (
                    tick_lerp::companion_key(m),
                    self.party_battle.actor(m).position,
                )
            }))
            .chain(
                [self.pets.player(), self.pets.hostile()]
                    .into_iter()
                    .zip(0..)
                    .filter(|(p, _)| p.placed())
                    .map(|(p, slot)| (crate::pet_body::entity(slot), p.position())),
            )
            .collect();
        for (id, at) in &npcs {
            let fights = self
                .area_motion
                .pose(*id)
                .is_some_and(|p| p.phase == world_core::area_motion::Phase::Engaged);
            if fights {
                self.drawn.observe_leap(*id, *at, now);
            }
        }
        self.drawn.observe_all(tick, position, npcs, now);
    }
    /// re891: where `npc` is drawn this frame: between the host's last two
    /// ticks (see [`tick_lerp`]), the host's own placement when it has
    /// moved the actor since or under test stepping.
    pub fn npc_drawn_position(&self, npc: &Npc) -> Vec3 {
        self.on_ramp(
            self.drawn
                .actor_position(npc.id, npc_host_position(self, npc)),
        ) + self.knockback.offset(npc.id)
    }
    /// re891: where companion seat `member` is drawn this frame.
    pub fn companion_drawn_position(&self, member: world_core::party::Member) -> Vec3 {
        self.on_ramp(self.drawn.actor_position(
            tick_lerp::companion_key(member),
            self.party_battle.actor(member).position,
        )) + self
            .knockback
            .offset(crate::combat_presence::companion_entity(member))
    }
    /// Where the pet of `slot` (0 the player's, 1 an enemy's), at `host`, is
    /// drawn this frame.
    pub fn pet_drawn_position(&self, slot: u32, host: Vec3) -> Vec3 {
        self.drawn
            .actor_position(crate::pet_body::entity(slot), host)
    }
    /// re775: the collision the camera meets: the room's in the Mog House.
    fn view_collision(&self) -> &CollisionWorld {
        self.room().map_or(&self.collision, |r| &r.collision)
    }
    fn camera_direction(yaw: f32, pitch: f32) -> Vec3 {
        Vec3::new(
            yaw.sin() * pitch.cos(),
            pitch.sin(),
            yaw.cos() * pitch.cos(),
        )
    }
    /// Advance the presentation camera (stage G1): look-at lag, the eye
    /// dragged along and trailing toward 6, arrow yaw/height input and the
    /// Home recentre. Writes back the saved yaw/pitch/distance, held to
    /// their save ranges. Never touches the world.
    /// The original's zoom value f (the field of view is 2·atan(192/f)).
    pub fn camera_focal(&self) -> f32 {
        self.camera_rig.focal
    }
    pub fn camera_tick(&mut self, dt: f32, input: follow_camera::Input) {
        // A paused world keeps its exact camera snapshot (the follow rig is
        // simulation-clocked like the original's 60 Hz ticks).
        if !dt.is_finite() || dt <= 0. || self.paused {
            return;
        }
        self.view_clock += f64::from(dt.min(0.1));
        let input = if self.editing() {
            follow_camera::Input::default()
        } else {
            input
        };
        if self.first_person.is_some() {
            // First person: as in the original the camera keys and stick
            // look around without turning the body, and the view springs
            // back ahead when they are released; the follow rig waits (it
            // snaps back to the player on return).
            self.first_person_look =
                follow_camera::head_look(self.first_person_look, input, dt, self.camera_prefs);
            self.camera_rig.look = None;
            self.camera_rig.clear = None;
            self.camera_rig.heading = None;
            self.lock_view.reset();
            return;
        }
        if input.yaw != 0. {
            self.camera_lock = None;
        }
        // re895: travel or respawn starts the lock view over.
        let now = self.look_target();
        if self
            .camera_rig
            .look
            .filter(|l| l.is_finite() && l.distance(now) < follow_camera::LOOK_SNAP)
            .is_none()
        {
            self.lock_view.reset();
        }
        // re895: the lock view follows the drawn player and target through
        // its springs; a lock that ended hands the free camera the drawn
        // bearing (plus any turn given since), so the release never steps.
        let yaw_before = self.lock_view.view(self.yaw).0;
        let aim = self.lock_aim();
        self.yaw = self
            .lock_view
            .step(dt, self.yaw, aim, self.camera_prefs.smoothing);
        let offset = Self::camera_direction(self.yaw, self.pitch) * self.distance;
        let head = (1. - follow_camera::LOOK_HEIGHT) * self.model_height;
        // re728: the motion auto-recentre compares with is the host's facing
        // while it reports the player moving.
        let heading = self.player.heading;
        let motion = if self.moving && heading.is_finite() {
            Vec2::new(heading.sin(), heading.cos())
        } else {
            Vec2::ZERO
        };
        // A camera lock (re719) owns the bearing, so it never auto-recentres.
        let prefs = follow_camera::Prefs {
            auto_recentre: self.camera_prefs.auto_recentre && self.camera_lock.is_none(),
            ..self.camera_prefs
        };
        // The follow keeps pace with a faster player (the Gameplay page's
        // movement speed, a mount, Flee, Chocobo Jig, Bolter's Roll: the
        // host's own step, `State::player_pace`); at rest it is the
        // original's.
        self.camera_rig.pace = if self.moving { self.player_pace() } else { 1. };
        let rel = self.camera_rig.step_with(
            dt,
            offset,
            follow_camera::Actor {
                look_target: self.look_target(),
                heading,
                head,
                motion,
            },
            input,
            prefs,
        );
        if !rel.is_finite() {
            return;
        }
        let d = Vec2::new(rel.x, rel.z).length();
        // A camera lock owns the bearing; the free camera follows its eye.
        if self.camera_lock.is_none() && d > 1e-4 {
            self.yaw = rel.x.atan2(rel.z);
        }
        self.pitch = rel.y.atan2(d.max(1e-4)).clamp(-0.1, 1.3);
        self.distance = rel.length().clamp(2.0, 18.0);
        // re728: wall collision pushes the eye in at once and eases it back
        // out; the tick measures with a 16:9 near plane, the drawn frame
        // re-checks its own (see `camera`).
        let (target, dir, distance, radius) = self.eye_ray(16. / 9.);
        let hit = self.wall_travel(target, dir, distance, radius);
        // re880: probes a little either side of and below the eye meet a
        // pillar, corner or rising ground coming toward the ray first, so the
        // eye eases in rather than jumping when the ray itself is blocked;
        // the probe on the side the eye is orbiting toward leads by where
        // the orbit takes it next.
        let d = distance.max(0.5);
        let side = Vec3::new(dir.z, 0., -dir.x).normalize_or_zero();
        let below = side.cross(dir).normalize_or_zero();
        let swing = if dt > 0. {
            let turned = (self.lock_view.view(self.yaw).0 - yaw_before + std::f32::consts::PI)
                .rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            (turned / dt * follow_camera::ORBIT_LEAD * d).clamp(
                -follow_camera::ORBIT_LEAD_MAX,
                follow_camera::ORBIT_LEAD_MAX,
            )
        } else {
            0.
        };
        let a = follow_camera::ANTICIPATE;
        // The probe below reaches further down while the eye stands high
        // above the ground (ground rising mid-ray, a crest), never into
        // the ground under a low eye.
        let eye = target + dir * distance;
        let low = self
            .view_collision()
            .ground(Vec2::new(eye.x, eye.z), eye.y)
            .map_or(a, |g| {
                (eye.y - g.height - follow_camera::GROUND_PROBE_MARGIN)
                    .clamp(a, follow_camera::GROUND_PROBE)
            });
        let soft = [
            side * (a + swing.max(0.)),
            -side * (a - swing.min(0.)),
            below * low,
        ]
        .into_iter()
        .map(|offset| {
            let probe = (dir + offset / d).normalize_or_zero();
            self.wall_travel(target, probe, distance, radius)
        })
        .fold(hit, f32::min);
        self.camera_rig.ease_clear(hit, soft, dt, self.camera_prefs);
        // re728: the drawn body turns smoothly toward the host's facing.
        self.camera_rig
            .ease_heading(heading, self.moving, dt, self.camera_prefs);
    }

    /// re895: where the lock aims this frame, from the drawn player and the
    /// drawn target (`None` when free or the target is gone).
    fn lock_aim(&self) -> Option<target_view::Aim> {
        let id = self.camera_lock?;
        let npc = self
            .npcs
            .iter()
            .find(|npc| npc.id == id && self.npc_visible(id) && self.lock_reach(npc))?;
        Some(target_view::Aim::framed(
            self.drawn_position(),
            self.npc_drawn_position(npc),
            self.camera_rig.focal,
        ))
    }
    /// re899: the drawn lock bearing (the camera yaw when free), for the
    /// camera trace.
    pub fn view_yaw(&self) -> f32 {
        self.lock_view.view(self.yaw).0
    }
    /// re895: seconds of camera frames so far (paused frames do not count).
    pub fn view_clock(&self) -> f64 {
        self.view_clock
    }

    /// Gate E1: the play camera's look-at point and vertical FOV.
    pub fn camera_look(&self) -> (Vec3, f32) {
        let now = self.look_target();
        let target = self
            .camera_rig
            .look
            .filter(|l| l.is_finite() && l.distance(now) < follow_camera::LOOK_SNAP)
            .unwrap_or(now);
        let (_, reach, shift, _) = self.lock_framing();
        (
            target + shift * reach,
            follow_camera::vertical_fov(self.camera_rig.focal),
        )
    }
    /// The drawn bearing, the weight of the lock framing, the look-at shift
    /// toward the target and the lock's distance band (see
    /// [`target_view::Aim::framed`]). A lock no camera frame has drawn yet
    /// frames exactly.
    fn lock_framing(&self) -> (f32, f32, Vec3, (f32, f32)) {
        if self.lock_view.presented() || self.camera_lock.is_none() {
            let (yaw, reach) = self.lock_view.view(self.yaw);
            let (shift, band) = self.lock_view.framing();
            (yaw, reach, shift, band)
        } else {
            self.lock_aim()
                .map_or((self.yaw, 0., Vec3::ZERO, (0., f32::INFINITY)), |aim| {
                    (self.yaw, 1., aim.shift, aim.band)
                })
        }
    }
    /// The eye's ray this frame: the look-at point, the direction toward
    /// the eye, the unobstructed distance and the near-plane sphere radius.
    fn eye_ray(&self, aspect: f32) -> (Vec3, Vec3, f32, f32) {
        let now = self.look_target();
        let target = self
            .camera_rig
            .look
            .filter(|l| l.is_finite() && l.distance(now) < follow_camera::LOOK_SNAP)
            .unwrap_or(now);
        // The original's lock framing: the camera looks at the point midway
        // between the player and the target, the eye stays in a cone behind
        // the player and within a distance band (re895: drawn from the drawn
        // positions and eased in and out). Presentation only: the saved
        // distance (the player's zoom) is kept.
        let (yaw, reach, shift, band) = self.lock_framing();
        let target = target + shift * reach;
        let dir = Self::camera_direction(yaw, self.pitch);
        let distance = target_view::locked_distance(self.distance, reach, band);
        let fov = follow_camera::vertical_fov(self.camera_rig.focal);
        // Enclose the complete near plane, including ultrawide viewports, and
        // the original's ±0.17 side probes.
        let near = follow_camera::NEAR;
        let half_height = near * (fov * 0.5).tan();
        let radius = Vec3::new(half_height * aspect, half_height, near)
            .length()
            .max(follow_camera::FLOOR_CLEARANCE);
        (target, dir, distance, radius)
    }
    /// How far along the eye ray the eye may sit before wall collision.
    fn wall_travel(&self, target: Vec3, dir: Vec3, distance: f32, radius: f32) -> f32 {
        // A blocked eye sits 0.5 in front of the hit, 0.2 while locked (the
        // original's two wall rules; the sphere radius keeps part of that).
        let clearance = if self.camera_lock.is_some() {
            follow_camera::LOCK_WALL_CLEARANCE
        } else {
            follow_camera::WALL_CLEARANCE
        };
        let back_off = (clearance - radius).max(0.01);
        self.view_collision()
            .swept_sphere_hit(target, target + dir * distance, radius)
            .map_or(distance, |t| (distance * t - back_off).max(0.001))
    }
    pub fn camera(&self, aspect: f32) -> (Mat4, Vec3) {
        let aspect = if aspect.is_finite() && aspect > 0. {
            aspect.max(0.01)
        } else {
            1.
        };
        let near = follow_camera::NEAR;
        if let Some(look) = self.first_person {
            // re728: the original's first person (focal 280, about 69
            // degrees), the eye at the player's eye height.
            let fov = follow_camera::vertical_fov(FIRST_PERSON_FOCAL);
            let eye = self.drawn_position()
                + Vec3::Y * (FIRST_PERSON_EYE * self.model_height + self.ride_lift());
            let head = self.first_person_look;
            let pitch = (look - head.y).clamp(
                -follow_camera::HEAD_LOOK_PITCH,
                follow_camera::HEAD_LOOK_PITCH,
            );
            let forward = -Self::camera_direction(self.yaw + head.x, pitch);
            let view = Mat4::look_at_rh(eye, eye + forward, Vec3::Y);
            return (renderer::perspective(fov, aspect, near, 2500.0) * view, eye);
        }
        let (target, dir, distance, radius) = self.eye_ray(aspect);
        let fov = follow_camera::vertical_fov(self.camera_rig.focal);
        // re728: a wall in the way now pulls the eye in at once; one that has
        // just cleared lets it ease back out (the rig's eased distance).
        let travel = self
            .wall_travel(target, dir, distance, radius)
            .min(self.camera_rig.clear.unwrap_or(f32::INFINITY));
        let mut eye = target + dir * travel;
        // re728: an eye pulled in close by a wall rises over the player's
        // head (engine-authored) rather than sitting inside the body; the
        // rise stops at anything overhead.
        let rise = (follow_camera::BODY_CLEARANCE - travel).max(0.);
        if rise > 0. {
            let up = Vec3::Y * rise;
            let room = self
                .view_collision()
                .segment_hit(eye, eye + up)
                .unwrap_or(1.);
            eye += up * (room - 0.05).max(0.);
        }
        // Keep the eye 0.17 above the floor and below any ceiling within 10.
        let clear = follow_camera::FLOOR_CLEARANCE;
        if let Some(floor) = self.view_collision().ground(Vec2::new(eye.x, eye.z), eye.y) {
            if eye.y - floor.height < clear && eye.y - floor.height < follow_camera::FLOOR_PROBE {
                eye.y = floor.height + clear;
            }
        }
        let up = Vec3::Y * follow_camera::FLOOR_PROBE;
        if let Some(t) = self.view_collision().segment_hit(eye, eye + up) {
            let room = t * follow_camera::FLOOR_PROBE;
            if room < clear {
                eye.y -= clear - room;
            }
        }
        let view = Mat4::look_at_rh(eye, target, Vec3::Y);
        (renderer::perspective(fov, aspect, near, 2500.0) * view, eye)
    }

    /// Stage S3q: the gain of a sound the player's body plays, heard from
    /// the follow camera with the creation foley's positional falloff at
    /// the body's hips.
    pub fn own_sound_gain(&self, aspect: f32) -> f32 {
        let hips = self.player.position + Vec3::Y * (0.5 * self.model_height);
        self.sound_gain(aspect, hips)
    }
    /// How loud a foley sound at `at` is heard from the camera.
    pub fn sound_gain(&self, aspect: f32, at: Vec3) -> f32 {
        let (_, eye) = self.camera(aspect);
        let forward = (self.look_target() - eye).normalize_or_zero();
        asset_cache::creation_sounds::foley_gain(eye.into(), forward.into(), at.into())
    }
    /// Where actor `id` stands as drawn, and whether it
    /// walks.
    pub fn walker(&self, id: u32) -> Option<(Vec3, bool)> {
        let npc = self.npcs.iter().find(|n| n.id == id)?;
        let shown = self.npc_visible(id);
        Some((self.npc_drawn_position(npc), shown && self.npc_moving(id)))
    }

    pub fn actor_model(&self) -> Mat4 {
        if let Some((position, heading)) = self.event_pose {
            return self.sized(Mat4::from_rotation_translation(
                glam::Quat::from_rotation_y(heading),
                position,
            ));
        }
        // Movement and accepted combat actions publish one host-owned heading.
        // Retain it through the finishing gesture, saves and pauses.
        // re728: while moving, the drawn body eases toward it; re895: at
        // rest too (a turn to face a target), settling on the host's.
        // re922: an angler faces the float.
        let heading = self
            .fishing_heading()
            .or(self.camera_rig.heading)
            .filter(|h| h.is_finite())
            .unwrap_or(self.player.heading);
        let rotation = glam::Quat::from_rotation_y(heading);
        // re880: drawn between host ticks; a knockback displaces the body
        // (not the camera).
        let position =
            self.drawn_position() + self.knockback.offset(crate::combat_presence::PLAYER_ENTITY);
        if self.health.hp == 0 || self.health.resting.is_some() {
            if let Some(hit) = self
                .collision
                .ground(Vec2::new(position.x, position.z), position.y + 0.02)
            {
                // Low poses span the ground rather than standing above it. Keep their
                // presentation tangent to the support plane, with clearance for skin depth.
                return self.sized(Mat4::from_rotation_translation(
                    glam::Quat::from_rotation_arc(Vec3::Y, hit.normal) * rotation,
                    position + hit.normal * 0.06,
                ));
            }
        }
        self.sized(Mat4::from_rotation_translation(rotation, position))
    }
    /// Where a rented chocobo under the player is drawn
    /// (`chocobo_ride`): the player's drawn position and heading, unscaled.
    pub fn ride_model(&self) -> Mat4 {
        let heading = self
            .camera_rig
            .heading
            .filter(|h| h.is_finite())
            .unwrap_or(self.player.heading);
        Mat4::from_rotation_translation(glam::Quat::from_rotation_y(heading), self.drawn_position())
    }
    /// The size's uniform root scale; medium leaves the transform unchanged.
    fn sized(&self, model: Mat4) -> Mat4 {
        if self.player_scale == 1. {
            model
        } else {
            model * Mat4::from_scale(Vec3::splat(self.player_scale))
        }
    }
}

/// re750: how far from the player a town resident is drawn and animated
/// (the authority's target range, `TARGET_RANGE`).
pub const RESIDENT_RANGE: f32 = 50.;

/// re750: whether `id` is a town resident (`State::town_residents`) that is
/// set aside for an event or out of [`RESIDENT_RANGE`] of the player: not
/// drawn, animated or named. re763: or whose body presentation does not
/// hold (`PlayState::streamed_residents`).
/// re843: the game menu's Return to Title row (last, after Withdraw from
/// Holla when that is offered, and Settings).
pub fn pause_title_row(retreat: bool) -> usize {
    ui::game::pause_title_row(retreat)
}
pub fn resident_far(state: &PlayState, id: u32) -> bool {
    if state.event_set_aside.contains(&id) {
        return true;
    }
    // re772: a streamed field spawn without a body, or beyond the draw
    // distance unless it is the target or fighting.
    if state.field_streaming.contains(&id) {
        return !state.streamed_field.contains(&id)
            || (!field_kept(state, id) && beyond(state, id, state.draw_range));
    }
    state.town_residents.contains(&id)
        && (!state.streamed_residents.contains(&id) || beyond(state, id, state.draw_range))
}

/// An event starts: the town residents stop streaming, and the field
/// bodies of the residents it names (`in_cast`: those it draws with
/// a body of its own) stand aside, all but the resident whose own
/// talk event it is. Every other resident stays drawn: an ordinary talk
/// event (a message or a menu) hides no one, and a staged scene hides the
/// non-participants itself through its presentation mode word (op 0x38,
/// `engine::event::mode`), every frame, until it ends. Before, every town
/// resident stood aside for any event, so talking to a resident whose talk
/// is an owned event made all the others vanish.
///
/// `played` says whether the event plays an actor with the area's own body.
pub fn set_aside_event_cast(
    state: &mut PlayState,
    in_cast: impl Fn(u32) -> bool,
    played: impl Fn(u32) -> bool,
) {
    state.residents_parked = true;
    let shown: Vec<u32> = world_core::lsb_npcs::DOUBLES
        .into_iter()
        .filter(|(double, shown)| in_cast(*double) && !played(*shown))
        .map(|(_, shown)| shown)
        .collect();
    state.event_set_aside =
        event_cast_set_aside(&state.town_residents, state.talking_resident, in_cast);
    // The one shown makes room for the double the event draws in its place.
    state.event_set_aside.extend(shown);
}

/// The residents among `residents` an event sets aside: those in its cast,
/// but the `talking` resident whose own talk event it is.
pub fn event_cast_set_aside(
    residents: &[u32],
    talking: Option<u32>,
    in_cast: impl Fn(u32) -> bool,
) -> std::collections::HashSet<u32> {
    residents
        .iter()
        .copied()
        .filter(|id| talking != Some(*id) && in_cast(*id))
        .collect()
}

/// The event ended (finished, skipped or torn down): every resident it set
/// aside returns and the residents stream again.
pub fn return_event_cast(state: &mut PlayState) {
    state.residents_parked = false;
    state.talking_resident = None;
    state.event_set_aside.clear();
}

/// Which hide bit of an event's presentation mode word (op 0x38) applies
/// to the drawn actor `id`. The client goes by the entity id: player
/// characters (a zero top byte) under bit 0x2, everything else (NPCs,
/// monsters, pets, Trusts) under bit 0x10. The party seats have engine ids
/// (from 0xfff00000): a Trust or an engine companion is an NPC, and an
/// alter ego, another character of the saves folder, stands for another
/// player's character and is a PC (ENGINE mapping).
pub fn presentation_class(state: &PlayState, id: u32) -> engine::event::mode::Class {
    use engine::event::mode::Class;
    let alter_ego = id >= 0xfff0_0000
        && world_core::party::Member::ALL
            .into_iter()
            .find(|m| 0xfff0_0000 + u32::from(*m as u8) == id)
            .is_some_and(|m| state.trust.seat(m).kind == world_core::trust::Kind::AlterEgo);
    if alter_ego {
        Class::Pc
    } else {
        Class::of(id)
    }
}

/// Whether actor `id` stands farther than `range` from the player.
fn beyond(state: &PlayState, id: u32, range: f32) -> bool {
    state
        .npcs
        .iter()
        .find(|n| n.id == id)
        .is_some_and(|n| n.position.distance_squared(state.player.position) > range * range)
}

/// re772: a field spawn that keeps its body (and is drawn) wherever it is:
/// the selected target, and one engaged or returning to its post.
pub fn field_kept(state: &PlayState, id: u32) -> bool {
    state.selected_target == Some(id)
        || state.area_motion.pose(id).is_some_and(|p| {
            matches!(
                p.phase,
                world_core::area_motion::Phase::Engaged | world_core::area_motion::Phase::Returning
            )
        })
}

/// Where the player's body is and whether it walks, for its walk and run
/// clips: a cutscene's own actor first, then the Mog House room walk (the
/// host stands still at the street arrival while the room is open), then
/// the host's player.
pub fn body_motion(
    event: Option<(Vec3, bool)>,
    room: Option<(Vec3, bool)>,
    host: (Vec3, bool),
) -> (Vec3, bool) {
    event.or(room).unwrap_or(host)
}

/// ENGINE-AUTHORED: the seconds a streamed actor takes to fade in when it
/// comes within the draw distance, and to fade out when it leaves it.
pub const FADE_SECS: f32 = 0.5;

/// Whether actor `id` streams by distance (a town resident or a streamed
/// field spawn), and so fades in and out.
pub fn is_streamed(state: &PlayState, id: u32) -> bool {
    state.town_residents.contains(&id) || state.field_streaming.contains(&id)
}

/// How far actor `id` has faded in (0..=1); 1 for an actor that does not
/// stream.
pub fn presence(state: &PlayState, id: u32) -> f32 {
    if state.event_set_aside.contains(&id) {
        return 0.;
    }
    if is_streamed(state, id) {
        state.presence.get(&id).copied().unwrap_or(0.)
    } else {
        1.
    }
}

/// Whether actor `id`'s body is drawn: in range, or still fading out.
pub fn actor_drawn(state: &PlayState, id: u32) -> bool {
    !resident_far(state, id) || presence(state, id) > 0.
}

/// Advance actor `id`'s fade by `dt` seconds toward whole (in range) or
/// gone (out of range), and return it. A resident set aside for an event
/// goes at once, as before. The first frame an actor shows is logged
/// (target `stream`, with its distance), to find where actors pop in.
pub fn step_presence(state: &mut PlayState, id: u32, dt: f32) -> f32 {
    if !is_streamed(state, id) {
        return presence(state, id);
    }
    let near = !resident_far(state, id);
    let parked = state.event_set_aside.contains(&id);
    let step = if dt.is_finite() && dt > 0. {
        dt / FADE_SECS
    } else {
        0.
    };
    let before = presence(state, id);
    let after = if parked {
        0.
    } else if near {
        (before + step).min(1.)
    } else {
        (before - step).max(0.)
    };
    state.presence.insert(id, after);
    if before <= 0. && after > 0. && log::log_enabled!(target: "stream", log::Level::Debug) {
        let distance = state
            .npcs
            .iter()
            .find(|n| n.id == id)
            .map_or(f32::NAN, |n| n.position.distance(state.player.position));
        log::debug!(target: "stream", "fade in {id:#010x} at {distance:.1} (draw distance {})", state.draw_range);
    }
    after
}

/// The layer opacity for a fade: a few steps, so actors fading together
/// share one off-screen layer (`MeshRenderer::set_layer_opacity`).
pub fn fade_opacity(presence: f32) -> f32 {
    if presence >= 1. {
        1.
    } else {
        (presence.max(0.) * 8.).ceil() / 8.
    }
}

/// re891: where the host places `npc` this tick (an area monster at its
/// motion pose, everything else at its record), before tick interpolation.
pub fn npc_host_position(state: &PlayState, npc: &Npc) -> Vec3 {
    if npc.id != world_core::rival::ID || state.rival.is_none() {
        if let Some(pose) = state.area_motion.pose(npc.id) {
            return pose.position;
        }
    }
    npc.position
}
/// Authored scene transform; the Guide faces the player's initial spawn.
pub fn npc_model(state: &PlayState, npc: &Npc) -> Mat4 {
    // re891: drawn between the host's ticks like the player
    // ([`PlayState::npc_drawn_position`]); headings stay the host's.
    let drawn = state.npc_drawn_position(npc);
    if npc.id == world_core::rival::ID {
        if let Some(r) = state.rival {
            let heading = if r.record.phase == world_core::rival::Phase::Engaged {
                let d = state.player.position - npc.position;
                d.x.atan2(d.z)
            } else {
                r.record.heading
            };
            return Mat4::from_rotation_translation(glam::Quat::from_rotation_y(heading), drawn);
        }
    }
    // An escort or ally faces where it walks (`world_core::escort`).
    if let Some((_, heading)) = state.escort.pose(npc.id) {
        return Mat4::from_rotation_translation(glam::Quat::from_rotation_y(heading), drawn);
    }
    if let Some(pose) = state.area_motion.pose(npc.id) {
        // In a fight too: the host turns a monster to whoever tops its
        // enmity (the player, an alter ego or a pet).
        return Mat4::from_rotation_translation(glam::Quat::from_rotation_y(pose.heading), drawn);
    }
    // re750: a town NPC at its retail spot keeps its retail facing
    // (`lsb_npcs`); re707: a town shopkeeper at its authored shop spot faces
    // out of its shop (`town_vendors`), not the arrival point.
    if let Some(heading) = world_core::lsb_npcs::heading_at(npc.id, npc.position)
        .or_else(|| world_core::town_vendors::heading_at(npc.id, npc.position))
    {
        return Mat4::from_rotation_translation(glam::Quat::from_rotation_y(heading), drawn);
    }
    let target = if Some(npc.id) == state.combat_target() {
        state.player.position
    } else {
        state.spawn
    };
    let delta = target - npc.position;
    Mat4::from_rotation_translation(glam::Quat::from_rotation_y(delta.x.atan2(delta.z)), drawn)
}

/// Fallback NPC presentation for standalone zone diagnostics without an install.
pub fn append_npcs(mesh: &mut MeshData, state: &PlayState) {
    for npc in &state.npcs {
        if !state.npc_visible(npc.id) {
            continue;
        }
        let transform = npc_model(state, npc);
        let mut body = avatar_mesh_tinted([0.7, 0.45, 0.1]);
        for vertex in &mut body.vertices {
            vertex.position = transform
                .transform_point3(Vec3::from(vertex.position))
                .to_array();
            vertex.normal = transform
                .transform_vector3(Vec3::from(vertex.normal))
                .to_array();
        }
        mesh.append(&body);
    }
}

pub fn avatar_mesh() -> MeshData {
    avatar_mesh_tinted([0.12, 0.3, 0.75])
}

fn avatar_mesh_tinted(blue: [f32; 3]) -> MeshData {
    let mut mesh = MeshData::new();
    let boots = [0.12, 0.10, 0.08];
    let skin = [0.8, 0.58, 0.38];
    for x in [-0.16, 0.16] {
        add_box(
            &mut mesh,
            Vec3::new(x, 0.38, 0.0),
            Vec3::new(0.12, 0.38, 0.16),
            boots,
        );
    }
    add_box(
        &mut mesh,
        Vec3::new(0.0, 1.02, 0.0),
        Vec3::new(0.28, 0.28, 0.18),
        blue,
    );
    add_box(
        &mut mesh,
        Vec3::new(0.0, 1.56, 0.0),
        Vec3::new(0.18, 0.22, 0.18),
        skin,
    );
    for x in [-0.40, 0.40] {
        add_box(
            &mut mesh,
            Vec3::new(x, 1.02, 0.0),
            Vec3::new(0.1, 0.3, 0.1),
            blue,
        );
    }
    mesh
}

pub(crate) use viewer::scene_primitives::add_box;

#[cfg(test)]
mod tests {
    /// Exercises the production PlayState/Playback path using the separately
    /// captured controlled disk save. No user profile or owned DAT is changed.
    #[test]
    fn mammet_owned_playback_from_cold_encounter_and_catalog_fallback() {
        let (Some(catalog), Some(cache), Some(fixture), Some(data)) = (
            std::env::var_os("FFXI_MAMMET_TEST_CATALOG"),
            std::env::var_os("FFXI_MAMMET"),
            std::env::var_os("FFXI_MAMMET_HOST_FIXTURE"),
            owned_tests::reference(),
        ) else {
            return;
        };
        use asset_cache::mammet::{AuthoredPolicy, Motion};
        use std::{path::Path, sync::Arc};
        use world_core::promathia_zones::LINN_FOES;
        let catalog = Path::new(&catalog);
        let root = catalog.parent().unwrap();
        let rows = std::fs::read_to_string(catalog).unwrap();
        let row: Vec<_> = rows
            .lines()
            .find(|line| line.split('\t').next() == Some("Monarch Linn"))
            .expect("Monarch Linn catalog row")
            .split('\t')
            .collect();
        let bundle = asset_cache::bundle::ExplorationBundle::read(&root.join(row[1])).unwrap();
        let area = asset_cache::area::read(&root.join(row[2])).unwrap();
        let make_authority = || {
            let (collision, center) = viewer::scene_authority::world(&bundle.terrain).unwrap();
            world_core::authority::Authority::new_area(
                collision,
                center,
                bundle.zone,
                Arc::new(area.clone()),
            )
            .unwrap()
            .with_zilart_content(true)
            .unwrap()
            .with_cop_content(true)
            .unwrap()
            .with_cop_spires(true)
            .unwrap()
            .with_cop_chapter_two(true)
            .unwrap()
            .with_cop_chapter_three(true)
            .unwrap()
            .with_cop_chapter_four(true)
            .unwrap()
            .with_cop_chapter_five(true)
            .unwrap()
            .with_cop_louverance(true)
            .unwrap()
            .with_cop_three_paths(true)
            .unwrap()
            .with_cop_chapters_six_seven(true)
            .unwrap()
        };
        let mut client = world_host::transport::Client::diagnostic(make_authority()).unwrap();
        let store = world_host::save::SaveStore::new(
            &Path::new(&fixture).join("linn-host-disk"),
            bundle.zone,
        );
        client.load(&store).unwrap();
        let mut play = PlayState::from_client(client, None);
        let (battlefield, remaining) = play.cop_battlefields.active().unwrap();
        let elapsed = battlefield.limit - remaining;
        let fallback = Arc::new(
            asset_cache::creature::Creature::load_owned_mammet(
                Path::new(&data),
                Path::new("ROM3/5/23.DAT"),
            )
            .unwrap(),
        );
        let rig = Arc::new(asset_cache::mammet::Mammet::read(Path::new(&cache)).unwrap());
        assert!(crate::npc_body::mammet("not a Mammet").is_none());
        assert_eq!(
            crate::npc_body::mammet("Mammet-19 Epsilon")
                .unwrap()
                .identity()
                .unwrap(),
            rig.identity().unwrap()
        );
        assert!(crate::npc_body::mammet("Mammet-22 Zeta").is_some());
        let mut plain = crate::npc_animation::Playback::creature(fallback.clone());
        plain.update(&play, LINN_FOES[0].id, false, 0.).unwrap();
        assert_eq!(
            plain.mesh().unwrap(),
            fallback
                .mesh(asset_cache::creature::Motion::Idle, 0.)
                .unwrap()
        );
        let mut actors = Vec::new();
        for foe in &LINN_FOES {
            assert!(battlefield.opponent(foe.id).is_some());
            assert!(play.npc_visible(foe.id));
            let mut playback = crate::npc_animation::Playback::creature(fallback.clone());
            playback.attach_mammet(rig.clone());
            playback.update(&play, foe.id, false, 0.).unwrap();
            let mut expected = AuthoredPolicy::default();
            expected.sync(foe.id, Some(elapsed));
            assert_eq!(
                playback.mesh().unwrap(),
                rig.mesh_for(expected.state(), Motion::Idle, elapsed as f32 * 0.5)
                    .unwrap()
            );
            let pose = playback.mesh().unwrap();
            assert!(playback
                .update(&play, foe.id, false, 100.)
                .unwrap()
                .is_none());
            assert_eq!(playback.mesh().unwrap(), pose);
            actors.push((playback, expected));
        }
        assert_ne!(
            actors[0].1.state(),
            actors[1].1.state(),
            "actor schedules remain independent"
        );
        let mut fresh = crate::npc_animation::Playback::creature(fallback.clone());
        fresh.attach_mammet(rig.clone());
        assert!(!fresh.restore_mammet_corpse(&play, LINN_FOES[0].id, elapsed));
        fresh.update(&play, LINN_FOES[0].id, false, 0.).unwrap();
        assert_eq!(
            fresh.mesh().unwrap(),
            actors[0].0.mesh().unwrap(),
            "fresh playback reconstructs the saved encounter clock"
        );
        // Optional destructive-to-new-directory-only acceptance: stage a won
        // round and closed ledger, then save via the real host capsule barrier.
        // This is a controlled checkpoint, not an earned victory.
        if let Some(output) = std::env::var_os("FFXI_MAMMET_CORPSE_OUTPUT") {
            let output = Path::new(&output);
            let parent = output.parent().unwrap().canonicalize().unwrap();
            let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .canonicalize()
                .unwrap();
            assert!(!parent.starts_with(repo));
            assert!(!parent
                .ancestors()
                .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file()));
            std::fs::create_dir(output).unwrap();
            let id = LINN_FOES[0].id;
            let mut corpse = play.snapshot(bundle.zone);
            corpse
                .cop_battlefields
                .resolve(world_core::battlefield::Outcome::Lost)
                .unwrap();
            let mut round = world_core::practice::Round::for_opponent(
                world_core::practice::Opponent::Area(id),
                corpse.health.hp,
            );
            round.enemy_hp = 0;
            round.finish(world_core::practice::Outcome::Won);
            corpse.practice = Some(round);
            let mut population = corpse.area_combat.encode();
            let rows = &mut population[16..];
            assert_eq!(rows.len() % 8, 0);
            let entry = rows
                .chunks_mut(8)
                .find(|row| u32::from_le_bytes(row[..4].try_into().unwrap()) == id)
                .unwrap();
            entry[4..8]
                .copy_from_slice(&(world_core::area_combat::respawn_ticks(id) - 10).to_le_bytes());
            corpse.area_combat = world_core::area_combat::Population::decode(&population).unwrap();
            corpse.area_motion = world_core::area_motion::Motion::from_population(
                &area,
                &corpse.area_combat,
                corpse.practice,
            );
            play.restore(corpse, bundle.zone).unwrap();
            let mut live = actors.remove(0).0;
            live.update(&play, id, false, 0.).unwrap();
            let expected = live.mesh().unwrap();
            let record = live.mammet_corpse_checkpoint(&play, id).unwrap();
            assert!(live
                .mammet_corpse_checkpoint(&play, LINN_FOES[1].id)
                .is_none());
            let payload = crate::presentation_checkpoint::encode(None, &[record]).unwrap();
            let store = world_host::save::SaveStore::new(output, bundle.zone);
            let camera = world_host::save::Camera {
                yaw: 0.,
                pitch: 0.35,
                distance: 6.,
            };
            let mut pending = play
                .authority
                .begin_presentation_save(&store, camera)
                .unwrap();
            let ticket = loop {
                if let Some(result) = pending.poll(&mut play.authority) {
                    break result.unwrap();
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            };
            let mut pending = play
                .authority
                .commit_presentation_save(ticket, payload)
                .unwrap();
            loop {
                if let Some(result) = pending.poll(&mut play.authority) {
                    result.unwrap();
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            drop(play);
            let mut client = world_host::transport::Client::diagnostic(make_authority()).unwrap();
            client.load(&store).unwrap();
            let cold = PlayState::from_client(client, None);
            let capsule = cold.restored_weather().unwrap();
            let decoded = crate::presentation_checkpoint::decode(capsule.payload()).unwrap();
            assert_eq!(decoded.mammets, vec![record]);
            let mut resumed = crate::npc_animation::Playback::creature(fallback);
            resumed.attach_mammet(rig);
            assert!(!resumed.restore_mammet_corpse(&cold, LINN_FOES[1].id, record.1));
            assert!(resumed.restore_mammet_corpse(&cold, id, record.1));
            resumed.update(&cold, id, false, 0.).unwrap();
            assert_eq!(resumed.mesh().unwrap(), expected);
            assert!(resumed.reset_mammet_presentation());
            resumed.update(&cold, id, false, 0.).unwrap();
            assert_ne!(
                resumed.mesh().unwrap(),
                expected,
                "legacy/no-capsule load cannot inherit a previous character's corpse policy"
            );
        }
    }
    mod stars_fixture {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/examples/support/stars_fixture.rs"
        ));
    }
    #[test]
    #[ignore = "Requires private owned item-use stage and exclusive external capture directory"]
    fn owned_timed_item_inventory_control_and_complete_supply_gate() {
        use std::path::{Path, PathBuf};
        use ui::game::{GameHud, Hit, Modal};
        use world_core::{inventory::Item, jobs::Job};
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let base = root.join("target/owned-zone-discovery/sandoria-stars-preview-connected");
        let stage = root.join("target/owned-zone-discovery/item-use-v1-staging");
        let out = PathBuf::from(
            std::env::var_os("FFXI_PRIVATE_ITEM_OUTPUT").expect("Set an exclusive private output"),
        );
        assert!(!out
            .parent()
            .unwrap()
            .canonicalize()
            .unwrap()
            .starts_with(&root));
        std::fs::create_dir(&out).unwrap();
        let choices = crate::area_catalog::read(&stage.join("world-item-use.areas")).unwrap();
        assert!(choices
            .iter()
            .all(|c| c.area.as_ref().unwrap().item_use_available));
        let paths = choices
            .iter()
            .find(|c| c.name == "West Ronfaure")
            .unwrap()
            .area_paths()
            .unwrap();
        let bundle =
            asset_cache::bundle::ExplorationBundle::read(Path::new(&paths.bundle)).unwrap();
        let content = crate::area_scene::Content::read(
            &paths,
            bundle.creature.as_ref(),
            Some(&bundle.character),
        )
        .unwrap();
        let mut a = content.authority(&bundle.terrain, bundle.zone).unwrap();
        let (mut template, _) =
            stars_fixture::load(&base, &base, &base.join("horlais.bin"), Job::RedMage).unwrap();
        stars_fixture::prepare(&mut template, Job::RedMage).unwrap();
        let mut cp = template.checkpoint();
        let local = a.checkpoint();
        let area = a.state().area.as_ref().unwrap();
        cp.area_identity = local.area_identity;
        cp.area_combat = local.area_combat;
        cp.area_motion = local.area_motion;
        cp.area_loot = local.area_loot;
        cp.area_objective = local.area_objective;
        cp.area_shop = local.area_shop;
        cp.loot = local.loot;
        cp.steal_claims = world_core::steal::Claims::new(area);
        cp.position = a.state().spawn;
        {
            let cp = cp.data_mut();

            cp.item_use.adopt(cp.career, true)
        }
        .unwrap();
        assert!(cp.inventory.add(Item::InstantWarp, 1));
        a.restore(cp.clone()).unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(a).unwrap(), None);
        play.debug_tools = false;
        play.key(KeyCode::KeyI, false);
        play.key(KeyCode::KeyO, false);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ChooseItem(Item::InstantWarp as u32)));
        let shown = play.game_modal().unwrap();
        assert!(matches!(
            &shown,
            Modal::Items {
                use_blocker: None,
                ..
            }
        ));
        let mut hud = GameHud::new(bundle.font).unwrap();
        let skin = asset_cache::ui_skin::read(&base.join("window.skin")).unwrap();
        hud.set_window_skin(Some(Arc::new(
            ui::skin::WindowSkin::new(skin.images.map(|i| i.rgba)).unwrap(),
        )));
        let art = asset_cache::ui_art::read(&base.join("menu.art")).unwrap();
        hud.set_ui_art(Some(Arc::new(
            ui::art::UiArt::new(art.glyphs, art.pointer).unwrap(),
        )));
        let model = play.game_ui_model("Private item use");
        hud.update(model, (1280, 720), 1.);
        let point = hud
            .hit_center(Hit::UseItem(Item::InstantWarp as u32))
            .expect("Item Use button not painted");
        let (painted, hit) = hud.modal_hit(point, (1280, 720), 1.).unwrap();
        assert_eq!(painted, shown);
        assert!(play.modal_input(&painted, hit));
        assert!(play.item_use.busy());
        assert!(
            play.game_modal().is_none(),
            "Reading must return control to the world"
        );
        assert_eq!(play.inventory.count(Item::InstantWarp), 1);
        assert!(!play.modal_input(&painted, hit));
        for _ in 0..120 {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        assert_eq!(play.item_use.remaining(), 480);
        let model = play.game_ui_model("Private item use");
        assert!(model.status.contains("Instant Warp"));
        hud.update(model, (1280, 720), 1.);
        let c = hud.canvas();
        renderer::OffscreenFrame {
            width: c.width,
            height: c.height,
            bytes_per_row: c.width * 4,
            pixels: c.pixels.clone(),
        }
        .write_png(&out.join("item-use.png"))
        .unwrap();
        assert!(matches!(
            play.key(KeyCode::Escape, false),
            KeyAction::Handled
        ));
        assert!(!play.item_use.busy());
        assert_eq!(play.inventory.count(Item::InstantWarp), 1);
        // Metadata-only negative gate: a valid clock marker without its supplier
        // must reject, never silently enable inaccessible item progression.
        let meta = out.join("catalog");
        std::fs::create_dir(&meta).unwrap();
        let mut lines = Vec::new();
        for line in std::fs::read_to_string(stage.join("world-item-use.areas"))
            .unwrap()
            .lines()
        {
            if line == "FFXI_AREAS_V1" || line.is_empty() || line.starts_with('#') {
                lines.push(line.to_string());
                continue;
            }
            let mut fields = line.split('\t').map(String::from).collect::<Vec<_>>();
            for field in &mut fields[1..] {
                if field != "-" {
                    *field = stage.join(&*field).to_str().unwrap().into();
                }
            }
            if fields[0] == "Port San d'Oria" {
                fields[6] = base
                    .join("port-sandoria-party-magic.shop")
                    .to_str()
                    .unwrap()
                    .into();
            }
            lines.push(fields.join("\t"));
        }
        std::fs::write(meta.join("world.areas"), lines.join("\n") + "\n").unwrap();
        for name in [
            "stars.rules",
            "stars-world.rules",
            "steal.rules",
            "maat.rules",
            "special-abilities.rules",
            "item-use.rules",
            "item-use-supply.rules",
        ] {
            std::fs::copy(stage.join(name), meta.join(name)).unwrap();
        }
        assert!(crate::area_catalog::read(&meta.join("world.areas")).is_err());
    }
    #[test]
    #[ignore = "Requires private owned arena staging and an exclusive external capture directory"]
    fn owned_stars_circle_pointer_entry_and_return_reject_stale_dialogue() {
        use std::path::{Path, PathBuf};
        use ui::game::{GameHud, Hit, Modal};
        use world_core::{jobs::Job, limit_break::stars::world};
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let base = root.join("target/owned-zone-discovery/sandoria-special-abilities-connected");
        let stage = root.join("target/owned-zone-discovery/stars-arenas-v2-staging");
        let raw = root.join("target/owned-zone-discovery/stars-v1-staging/horlais-raw.bin");
        let out = PathBuf::from(
            std::env::var_os("FFXI_PRIVATE_STARS_OUTPUT")
                .expect("Set an exclusive private output directory"),
        );
        assert!(!out
            .parent()
            .unwrap()
            .canonicalize()
            .unwrap()
            .starts_with(&root));
        std::fs::create_dir(&out).unwrap();
        let (mut a, font) = stars_fixture::load(&base, &stage, &raw, Job::RedMage).unwrap();
        stars_fixture::prepare(&mut a, Job::RedMage).unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(a).unwrap(), None);
        play.debug_tools = false;
        play.key(KeyCode::KeyE, false);
        let shown = play.game_modal().unwrap();
        assert!(
            matches!(&shown,Modal::Dialogue{trial:Some(offer),battlefield:Some(_),..} if offer.blocker.is_none())
        );
        let mut forged = shown.clone();
        if let Modal::Dialogue { actor, .. } = &mut forged {
            *actor += 1;
        }
        assert!(!play.modal_input(&forged, Hit::StarsCircle));
        let mut hud = GameHud::new(font).unwrap();
        let skin = asset_cache::ui_skin::read(&base.join("window.skin")).unwrap();
        hud.set_window_skin(Some(Arc::new(
            ui::skin::WindowSkin::new(skin.images.map(|i| i.rgba)).unwrap(),
        )));
        let art = asset_cache::ui_art::read(&base.join("menu.art")).unwrap();
        hud.set_ui_art(Some(Arc::new(
            ui::art::UiArt::new(art.glyphs, art.pointer).unwrap(),
        )));
        let capture = |hud: &mut GameHud, play: &PlayState, file: &str, intent: Hit| {
            let model = play.game_ui_model("Private trial fixture");
            let modal = model.modal.clone().unwrap();
            hud.update(model.clone(), (1280, 720), 1.);
            for _ in 0..32 {
                if !hud.dialogue_more(&modal) {
                    break;
                }
                hud.page(true);
                hud.update(model.clone(), (1280, 720), 1.);
            }
            let point = hud
                .hit_center(intent)
                .expect("Usable solo service button must be painted");
            let c = hud.canvas();
            renderer::OffscreenFrame {
                width: c.width,
                height: c.height,
                bytes_per_row: c.width * 4,
                pixels: c.pixels.clone(),
            }
            .write_png(&out.join(file))
            .unwrap();
            hud.modal_hit(point, (1280, 720), 1.).unwrap()
        };
        let (painted, hit) = capture(&mut hud, &play, "entry.png", Hit::StarsCircle);
        let before = play.inventory;
        assert!(play.modal_input(&painted, hit));
        assert!(play.stars.inside());
        assert_eq!(play.maat.job(), Some(Job::RedMage));
        assert!(!play.modal_input(&painted, hit));
        assert_eq!(
            play.inventory
                .count(world_core::inventory::Item::RedMageTestimony),
            before.count(world_core::inventory::Item::RedMageTestimony) - 1
        );
        let layout = world::for_job(Job::RedMage);
        let mut cp = play.snapshot(layout.scene);
        let (a, _) = stars_fixture::load(&base, &stage, &raw, Job::RedMage).unwrap();
        cp.position = stars_fixture::approach(&a, layout.exit_home)
            .unwrap()
            .to_array();
        play.restore(cp.clone(), layout.scene).unwrap();
        play.key(KeyCode::KeyE, false);
        let (painted, hit) = capture(&mut hud, &play, "return.png", Hit::StarsCircle);
        assert!(play.modal_input(&painted, hit));
        assert!(!play.stars.inside());
        assert!(!play.modal_input(&painted, hit));
        assert!(play.player.position.distance(layout.lobby) < 0.03);
        assert_eq!(
            play.inventory
                .count(world_core::inventory::Item::RedMageTestimony),
            0
        );
        let package = root.join("target/owned-zone-discovery/sandoria-stars-preview-connected");
        // Small catalog metadata proves optional services cannot leak into the
        // frozen preview, and rejects incompatible/missing content before entry.
        let catalog_root = out.join("catalog");
        std::fs::create_dir(&catalog_root).unwrap();
        let mut catalog = String::new();
        for line in std::fs::read_to_string(package.join("world-stars.areas"))
            .unwrap()
            .lines()
        {
            if line == "FFXI_AREAS_V1" || line.is_empty() || line.starts_with('#') {
                catalog.push_str(line);
            } else {
                let mut fields = line.split('\t').map(String::from).collect::<Vec<_>>();
                for field in &mut fields[1..] {
                    if field != "-" {
                        *field = package.join(&*field).to_str().unwrap().into();
                    }
                }
                catalog.push_str(&fields.join("\t"));
            }
            catalog.push('\n');
        }
        let catalog_path = catalog_root.join("world.areas");
        std::fs::write(&catalog_path, catalog).unwrap();
        for name in [
            "stars.rules",
            "stars-world.rules",
            "steal.rules",
            "maat.rules",
            "special-abilities.rules",
        ] {
            std::fs::copy(package.join(name), catalog_root.join(name)).unwrap();
        }
        assert!(crate::area_catalog::read(&catalog_path)
            .unwrap()
            .iter()
            .all(|c| !c.area.as_ref().unwrap().maat_transport_available));
        let marker = catalog_root.join("stars-transport.rules");
        std::fs::write(&marker, world_core::limit_break::stars::transport::SOURCE).unwrap();
        assert!(crate::area_catalog::read(&catalog_path)
            .unwrap()
            .iter()
            .all(|c| c.area.as_ref().unwrap().maat_transport_available));
        std::fs::write(&marker, b"unknown revision").unwrap();
        assert!(crate::area_catalog::read(&catalog_path).is_err());
        std::fs::write(&marker, world_core::limit_break::stars::transport::SOURCE).unwrap();
        std::fs::remove_file(catalog_root.join("stars.rules")).unwrap();
        assert!(crate::area_catalog::read(&catalog_path).is_err());

        let bundle =
            asset_cache::bundle::ExplorationBundle::read(&package.join("rulude-raw.bin")).unwrap();
        let area = Arc::new(asset_cache::area::read(&package.join("rulude-limit.area")).unwrap());
        let collision = CollisionWorld::new(
            bundle
                .terrain
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
        );
        let mut giver = Authority::new_area(collision, Vec2::ZERO, bundle.zone, area.clone())
            .unwrap()
            .with_character_storage()
            .unwrap()
            .with_clouds_content(true)
            .unwrap()
            .with_control_content(true)
            .unwrap()
            .with_royal_content(true)
            .unwrap()
            .with_stars_content(true)
            .unwrap()
            .with_steal_content(true)
            .unwrap()
            .with_special_content(true)
            .unwrap()
            .with_maat_transport_content(true)
            .unwrap();
        let (mut source, _) = stars_fixture::load(&base, &stage, &raw, Job::RedMage).unwrap();
        stars_fixture::prepare(&mut source, Job::RedMage).unwrap();
        let mut cp = source.checkpoint();
        cp.area_identity = area.identity();
        cp.area_combat = world_core::area_combat::Population::new(&area);
        cp.area_motion =
            world_core::area_motion::Motion::from_population(&area, &cp.area_combat, None);
        cp.steal_claims = world_core::steal::Claims::new(&area);
        cp.position = stars_fixture::approach(
            &giver,
            area.actor(world_core::limit_break::MAAT).unwrap().home,
        )
        .unwrap();
        giver.restore(cp.clone()).unwrap();
        let mut traveler = PlayState::from_client(Client::diagnostic(giver).unwrap(), None);
        traveler.debug_tools = false;
        traveler.key(KeyCode::KeyE, false);
        let (painted, hit) = capture(
            &mut hud,
            &traveler,
            "maat-transport.png",
            Hit::MaatTransport,
        );
        let before = traveler.inventory;
        let mut forged = painted.clone();
        if let Modal::Dialogue { actor, .. } = &mut forged {
            *actor += 1;
        }
        assert!(!traveler.modal_input(&forged, hit));
        assert!(traveler.modal_input(&painted, hit));
        assert_eq!(
            traveler.pending_service(),
            Some(world::for_job(Job::RedMage).scene)
        );
        assert_eq!(traveler.inventory, before);
        assert!(!traveler.stars.inside());
        assert!(!traveler.modal_input(&painted, hit));
    }

    #[test]
    fn combat_skills_panel_opens_from_career_and_has_scaled_close_control() {
        use ui::game::{Hit, Modal};
        let area = Arc::new(
            world_core::area::Definition::new_with_spawn(
                world_core::area::Binding {
                    scene: 42,
                    area_ordinal: 100,
                    entity_slot: 6820,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let authority = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            42,
            area,
        )
        .unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        play.debug_tools = false;
        play.key(KeyCode::KeyK, false);
        let career = play.game_modal().unwrap();
        assert!(play.modal_input(&career, Hit::CareerSkills));
        let shown = play.game_modal().unwrap();
        assert!(
            matches!(&shown, Modal::Skills { rows, summary, .. } if rows.len()==6 && summary.contains("Legacy"))
        );
        let mut hud = crate::load_hud().unwrap();
        hud.set_ui_art(crate::load_ui_art().unwrap());
        hud.set_window_skin(crate::load_ui_skin().unwrap());
        for (size, dpi) in [((800, 600), 1.), ((480, 360), 1.), ((1600, 1200), 2.)] {
            hud.update_game(play.game_ui_model("SkillsPreview"), size, dpi)
                .unwrap();
            let (x, y) = hud.modal_hit_center(Hit::SkillsClose).unwrap();
            assert!(x >= 0. && y >= 0. && x < size.0 as f32 && y < size.1 as f32);
        }
        assert!(play.modal_input(&shown, Hit::SkillsClose));
        assert!(!play.editing());
        assert!(!play.modal_input(&shown, Hit::SkillsClose));
        play.key(KeyCode::F8, false);
        assert!(matches!(play.game_modal(), Some(Modal::Skills { .. })));
        play.key(KeyCode::Escape, false);
        assert!(!play.editing());
    }
    #[test]
    fn journey_halver_report_works_in_game_mode_and_rejects_stale_trade() {
        use std::sync::Arc;
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            authority::Authority,
            campaign::Campaign,
            collision::CollisionWorld,
            jobs::{Career, Job},
            nation_mission::{journey, Progress},
        };
        let area = Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: journey::CHATEAU,
                    area_ordinal: 233,
                    entity_slot: 6953,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id: journey::HALVER,
                    source_row: 7,
                    name: "Halver".into(),
                    role: Role::Interactable,
                    home: Vec3::new(2., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                }],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let mut authority = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            glam::Vec2::ZERO,
            journey::CHATEAU,
            area,
        )
        .unwrap()
        .with_character_storage()
        .unwrap();
        let mut cp = authority.checkpoint();
        cp.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        cp.magic.clamp_to_cap(0);
        let mut record = [0u8; 24];
        record[..8].copy_from_slice(b"FFXIMISS");
        record[8..12].copy_from_slice(&5u32.to_le_bytes());
        record[12..16].copy_from_slice(&31u32.to_le_bytes());
        record[16] = 6;
        record[17] = 15;
        record[18..20].copy_from_slice(&5u16.to_le_bytes());
        record[23] = 1;
        cp.nation_mission = Progress::decode(&record).unwrap();
        authority.restore(cp.clone()).unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        play.debug_tools = false;
        play.key(KeyCode::KeyE, false);
        let shown = play.game_modal().unwrap();
        assert!(
            matches!(&shown,ui::game::Modal::Dialogue{trade:Some(offer),..}if offer.blocker.is_none())
        );
        let gil = play.wallet.gil();
        assert!(play.modal_input(&shown, ui::game::Hit::DialogueTrade));
        assert_eq!(play.wallet.gil(), gil + 3000);
        assert_eq!(play.nation_mission.rank(), 3);
        assert!(!play.modal_input(&shown, ui::game::Hit::DialogueTrade));
        assert_eq!(play.wallet.gil(), gil + 3000);
        assert!(play.journal_pages()[0]
            .2
            .contains("Journey Abroad — Completed"));
    }

    /// By a supplier who buys bat wings for 10 gil, with `wings` of them.
    fn supplies_play(wings: u16) -> PlayState {
        use world_core::{
            area_shop::{Definition, Offer},
            inventory::Item,
            jobs::Job,
        };
        let base = menu_play(Job::Warrior);
        let area = base.area.as_ref().unwrap().clone();
        let def = std::sync::Arc::new(
            Definition::new(
                &area,
                0x106e25a,
                vec![
                    Offer {
                        item: Item::TrainingSalve,
                        buy: 5,
                        sell: 0,
                    },
                    Offer {
                        item: Item::BatWing,
                        buy: 0,
                        sell: 10,
                    },
                ],
            )
            .unwrap(),
        );
        let mut host = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            42,
            area,
        )
        .unwrap()
        .with_area_shop(def)
        .unwrap();
        let mut cp = base.snapshot(42);
        cp.area_shop = host.state().area_shop;
        cp.wallet = host.state().wallet;
        cp.loot = host.state().loot;
        cp.position = [-4., 0., 1.2];
        assert!(cp.inventory.add(Item::BatWing, wings));
        let mut checkpoint = host.checkpoint();
        checkpoint.position = cp.position.into();
        checkpoint.career = cp.career;
        checkpoint.health = cp.health;
        checkpoint.magic = cp.magic;
        checkpoint.inventory = cp.inventory;
        host.restore(checkpoint.clone()).unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(host).unwrap(), None);
        play.debug_tools = false;
        play
    }

    /// A book of the area's own population: its regimes first, and its last
    /// row leads to its area's page.
    fn open_book_services(play: &mut PlayState) {
        use ui::game::{Hit, Modal};
        let book = play.game_modal().unwrap();
        let Modal::Warp { rows, .. } = &book else {
            panic!("no regimes: {book:?}")
        };
        assert!(rows.len() > 1);
        let last = rows.last().unwrap();
        assert_eq!(last.label, "Field practice and supplies");
        assert!(play.modal_input(&book, Hit::PassageAction(last.id)));
        assert!(matches!(play.game_modal(), Some(Modal::Dialogue { .. })));
    }

    #[test]
    fn sell_all_asks_once_then_sells_every_piece_listed() {
        use ui::game::{Hit, Modal};
        use world_core::inventory::Item;
        let mut play = supplies_play(12);
        assert!(play.interact());
        open_book_services(&mut play);
        let dialogue = play.game_modal().unwrap();
        assert!(play.modal_input(&dialogue, Hit::OpenSupplies(0x106e25a)));
        let buy = play.game_modal().unwrap();
        assert!(play.modal_input(&buy, Hit::ShopTab(true)));
        let sell = play.game_modal().unwrap();
        assert!(play.modal_input(&sell, Hit::ShopSellAll));
        let prompt = play.game_modal().unwrap();
        assert!(matches!(&prompt, Modal::Shop { confirmation: Some(c), .. }
            if !c.yes && c.count == 12 && c.total == 120));
        assert_eq!(play.inventory.count(Item::BatWing), 12, "only asked");
        assert!(play.modal_input(&prompt, Hit::ShopCancel));
        assert_eq!(play.inventory.count(Item::BatWing), 12);
        let sell = play.game_modal().unwrap();
        assert!(play.modal_input(&sell, Hit::ShopSellAll));
        let prompt = play.game_modal().unwrap();
        assert!(play.modal_input(&prompt, Hit::ShopConfirm));
        assert_eq!(play.inventory.count(Item::BatWing), 0);
        assert_eq!(play.wallet.gil(), 120);
        // Nothing is left to ask about.
        let sell = play.game_modal().unwrap();
        play.modal_input(&sell, Hit::ShopSellAll);
        assert!(matches!(
            play.game_modal(),
            Some(Modal::Shop {
                confirmation: None,
                ..
            })
        ));
    }

    #[test]
    fn save_only_while_resting_waits_for_a_rest_or_full_health() {
        let mut play = menu_play(world_core::jobs::Job::Warrior);
        let mut hurt = play.snapshot(42);
        hurt.health.hp = 5;
        play.restore(hurt.clone(), 42).unwrap();
        assert_eq!(play.manual_save_blocker(), None, "the setting is off");
        play.set_save_resting(true);
        assert!(play.manual_save_blocker().is_some());
        if play.paused {
            play.toggle_pause();
        }
        assert!(play.command(Command::Rest));
        assert_eq!(play.manual_save_blocker(), None, "resting");
        hurt.health.hp = world_core::resources::caps(hurt.career).hp;
        play.restore(hurt, 42).unwrap();
        assert_eq!(play.manual_save_blocker(), None, "nothing to rest for");
    }

    #[test]
    fn supplies_menu_cancel_confirmation_stale_clicks_quantity_and_owned_ui() {
        use ui::game::{Hit, Modal};
        use world_core::inventory::Item;
        let mut play = supplies_play(1);
        assert!(play.interact());
        open_book_services(&mut play);
        let dialogue = play.game_modal().unwrap();
        assert!(play.modal_input(&dialogue, Hit::OpenSupplies(0x106e25a)));
        let buy = play.game_modal().unwrap();
        assert!(matches!(
            &buy,
            Modal::Shop {
                gil: 0,
                blocker: Some(_),
                ..
            }
        ));
        assert!(!play.modal_input(&buy, Hit::ShopTrade));
        assert!(play.modal_input(&buy, Hit::ShopTab(true)));
        let sell = play.game_modal().unwrap();
        assert!(play.modal_input(&sell, Hit::ShopTrade));
        let prompt = play.game_modal().unwrap();
        assert!(matches!(&prompt,Modal::Shop{confirmation:Some(c),..} if !c.yes && c.total==10));
        let before = play.snapshot(42);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.snapshot(42), before);
        let sell = play.game_modal().unwrap();
        assert!(play.modal_input(&sell, Hit::ShopTrade));
        let prompt = play.game_modal().unwrap();
        let mut hud = ui::hud::SceneHud::new(crate::load_font().unwrap()).unwrap();
        hud.set_ui_art(crate::load_ui_art().unwrap());
        hud.set_window_skin(crate::load_ui_skin().unwrap());
        for size in [(640, 480), (1280, 720)] {
            let frozen = play.snapshot(42);
            let model = play.game_ui_model("NativeArea");
            hud.update_game(model.clone(), size, 1.).unwrap();
            assert!(hud.modal_hit_center(Hit::ShopConfirm).is_some());
            assert!(hud.modal_hit_center(Hit::ShopCancel).is_some());
            assert!(hud
                .visible_lines()
                .iter()
                .any(|l| l.contains("Field Supplies")));
            assert_eq!(play.snapshot(42), frozen);
        }
        assert!(play.modal_input(&prompt, Hit::ShopConfirm));
        assert_eq!(play.wallet.gil(), 10);
        assert_eq!(play.inventory.count(Item::BatWing), 0);
        assert!(!play.modal_input(&prompt, Hit::ShopConfirm));
        let sold = play.game_modal().unwrap();
        assert!(play.modal_input(&sold, Hit::ShopTab(false)));
        let one = play.game_modal().unwrap();
        assert!(play.modal_input(&one, Hit::ShopQuantity(true)));
        assert!(!play.modal_input(&one, Hit::ShopTrade));
        let two = play.game_modal().unwrap();
        assert!(play.modal_input(&two, Hit::ShopTrade));
        let prompt = play.game_modal().unwrap();
        assert!(
            matches!(&prompt,Modal::Shop{confirmation:Some(c),..} if c.count==2 && c.total==10)
        );
        assert!(play.modal_input(&prompt, Hit::ShopConfirm));
        assert_eq!(play.wallet.gil(), 0);
        assert_eq!(play.inventory.count(Item::TrainingSalve), 5);
        assert!(!play.modal_input(&prompt, Hit::ShopConfirm));
        assert!(play.chat_key(Some(KeyCode::KeyT), false, None).is_none());
        assert!(!play.chat.open());
        let packet = world_core::authority::Request {
            sequence: play.authority.next_sequence() + 1,
            command: Command::CloseShop,
        }
        .encode()
        .unwrap();
        assert!(play.authority.receive(&packet).is_err());
        // An abandoned receipt disables every connection clone without retry.
        // This diagnostic host has no storage or profile to load.
        let pending = play.authority.begin_continue().unwrap();
        drop(pending);
        assert!(!play.online());
        let before = play.snapshot(42);
        play.key(KeyCode::Escape, false);
        let offline = play.game_modal().unwrap();
        assert!(matches!(&offline, Modal::Pause { online: false, .. }));
        assert_eq!(play.snapshot(42), before);
        assert!(play.modal_input(&offline, Hit::PauseChoice(3)));
        assert!(matches!(
            play.game_modal(),
            Some(Modal::Pause {
                confirm_exit: true,
                ..
            })
        ));
    }
    pub(super) fn menu_play(job: world_core::jobs::Job) -> PlayState {
        use world_core::area::{Actor, Binding, Definition, Role};
        use world_core::{inventory::Item, jobs::Career};
        let area = std::sync::Arc::new(
            Definition::new(
                Binding {
                    scene: 42,
                    area_ordinal: 110,
                    entity_slot: 6830,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id: 0x106e25a,
                    source_row: 1,
                    name: "Fixture manual".into(),
                    home: Vec3::new(-4., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                }],
            )
            .unwrap(),
        );
        let authority = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            42,
            area,
        )
        .unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        let mut cp = play.snapshot(42);
        cp.career = Career::start_timed(job).unwrap();
        cp.health.hp = world_core::resources::caps(cp.career).hp;
        cp.magic.mana = world_core::resources::caps(cp.career).mp;
        assert!(cp.inventory.add(Item::CureScroll, 2));
        assert!(cp.inventory.add(Item::StoneScroll, 2));
        play.restore(cp.clone(), 42).unwrap();
        if play.paused {
            play.toggle_pause();
        }
        play.debug_tools = false;
        play
    }
    #[test]
    fn equipment_panel_selects_slots_gates_wrong_job_and_level_and_unequips_without_consumption() {
        use ui::game::{Hit, Modal};
        use world_core::{
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
            loadout::Slot,
        };
        let mut play = menu_play(Job::Warrior);
        let mut saved = play.snapshot(42);
        saved.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        {
            let saved = saved.data_mut();
            saved.inventory.enable_loadout(saved.career, saved.journey)
        }
        .unwrap();
        for i in [Item::BronzeHarness, Item::Robe, Item::LeatherVest] {
            assert!(saved.inventory.add(i, 1));
        }
        play.restore(saved.clone(), 42).unwrap();
        play.key(KeyCode::KeyI, false);
        let shown = play.game_modal().unwrap();
        assert!(matches!(shown, Modal::Equipment { .. }));
        assert!(play.modal_input(&shown, Hit::GearSlot(Slot::Body as u8)));
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ChooseWeapon(Some(Item::Robe as u32))));
        assert!(
            matches!(play.game_modal(),Some(Modal::Equipment{equip_enabled:false,status,..})if status.contains("job"))
        );
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ChooseWeapon(Some(Item::LeatherVest as u32))));
        assert!(
            matches!(play.game_modal(),Some(Modal::Equipment{equip_enabled:false,status,..})if status.contains("level"))
        );
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ChooseWeapon(Some(Item::BronzeHarness as u32))));
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::Equip(Some(Item::BronzeHarness as u32))));
        assert_eq!(play.inventory.loadout.defense(), 4);
        assert_eq!(play.inventory.stacks, saved.inventory.stacks);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ChooseWeapon(None)));
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::Equip(None)));
        assert_eq!(play.inventory.loadout.defense(), 0);
        assert_eq!(play.health, saved.health);
        assert_eq!(play.magic.mana, saved.magic.mana);
    }
    #[test]
    fn authored_equipment_modifier_rows_appear_and_equip_on_the_ordinary_gear_page() {
        use ui::game::{Hit, Modal};
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
            loadout::Slot,
        };
        let authority = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            42,
            std::sync::Arc::new(
                Definition::new(
                    Binding {
                        scene: 42,
                        area_ordinal: 110,
                        entity_slot: 6830,
                        entity_source: 91,
                        area_source: 92,
                    },
                    vec![Actor {
                        id: 0x106e25a,
                        source_row: 1,
                        name: "Fixture manual".into(),
                        home: Vec3::new(-4., 0., 0.),
                        radius: 0.3,
                        height: 1.8,
                        role: Role::Interactable,
                    }],
                )
                .unwrap(),
            ),
        )
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_additional_content(true)
        .unwrap()
        .with_absorption_content(true)
        .unwrap()
        .with_attribute_content(true)
        .unwrap()
        .with_physical_content(true)
        .unwrap()
        .with_progression_gear_content(true)
        .unwrap()
        .with_combat_family_content(true)
        .unwrap()
        .with_defense_content(true)
        .unwrap()
        .with_ranged_content(true)
        .unwrap()
        .with_clouds_content(true)
        .unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        let mut saved = play.snapshot(42);
        let original = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        let mut encoded = original
            .encode(world_core::job_content::rules_for(original).unwrap())
            .unwrap();
        let rules = world_core::campaign::level_seventy_rules().unwrap();
        encoded[8..16].copy_from_slice(&rules.identity().to_le_bytes());
        let xp_at = 16 + (Job::Warrior as usize - 1) * 4;
        encoded[xp_at..xp_at + 4].copy_from_slice(
            &world_core::campaign::progression()
                .unwrap()
                .threshold(world_core::equipment_mods::LEVEL_MIN)
                .unwrap()
                .to_le_bytes(),
        );
        let career = Career::decode(&encoded, rules).unwrap();
        saved.career = career;
        let mut proof = [0; world_core::limit_break::RECORD_SIZE];
        proof[..8].copy_from_slice(b"FFXILIMT");
        proof[8..12].copy_from_slice(&4u32.to_le_bytes());
        proof[12..16].copy_from_slice(
            &(world_core::limit_break::QUEST_ID | (2u32 << 8) | (15 << 10)).to_le_bytes(),
        );
        let id = world_core::limit_break::identity()
            ^ world_core::limit_break::mountains::identity()
            ^ world_core::limit_break::crests::identity()
            ^ world_core::limit_break::clouds::identity();
        proof[16..24].copy_from_slice(&id.to_le_bytes());
        proof[24] = 2;
        proof[25] = 2 | (7 << 2);
        proof[26] = 2 | (7 << 2) | (5 << 5);
        proof[27] = 15;
        saved.limit_break = world_core::limit_break::Progress::decode(&proof, career).unwrap();
        saved.health.hp = world_core::resources::caps(career).hp;
        saved.magic.mana = world_core::resources::caps(career).mp;
        saved.tactical = world_core::tactical::Tactical::start(career).unwrap();
        saved.tactical.adopt_melee(career, [0; 4]).unwrap();
        saved.sword_study = world_core::sword_study::Study::from_skill_projection(0);
        saved.staff_study = world_core::staff_study::Study::from_skill_projection(0);
        saved.dagger_study = world_core::dagger_study::Study::from_skill_projection(0);
        saved.hand_study = world_core::hand_study::Study::from_skill_projection(0);
        {
            let saved = saved.data_mut();
            saved.inventory.enable_loadout(career, saved.journey)
        }
        .unwrap();
        {
            let saved = saved.data_mut();
            saved
                .party_battle
                .attributes
                .adopt(career, saved.inventory, true)
        }
        .unwrap();
        saved.tactical.skills.adopt_extension(career, true).unwrap();
        saved.tactical.skills.adopt_defense(career, true).unwrap();
        saved.tactical.skills.adopt_ranged(career, true).unwrap();
        assert_eq!(career.campaign(), Some(Campaign::SanDoria));
        assert!(
            saved.party_battle.attributes.enabled(),
            "attributes disabled"
        );
        assert!(saved.tactical.skills.enabled(), "skills disabled");
        saved.real_magic.adopt(career).unwrap();
        saved.real_magic.adopt_party(career).unwrap();
        saved.real_magic.adopt_support(career).unwrap();
        saved.real_magic.adopt_control(career, true).unwrap();
        saved.party_battle.adopt_tiered_magic().unwrap();
        saved.tactical.abilities.adopt(career, true).unwrap();
        {
            let saved = saved.data_mut();
            saved.party_battle.physical.adopt(
                career,
                saved.party_battle.attributes,
                saved.tactical.skills,
                true,
            )
        }
        .unwrap();
        saved.afflictions.adopt(career, true).unwrap();
        for item in [
            Item::AuthoredHasteGear,
            Item::AuthoredRangedAmmo,
            Item::AuthoredRangedWeapon,
        ] {
            assert!(saved.inventory.add(item, 1));
        }
        play.restore(saved.clone(), 42).unwrap();
        play.inventory_open = true;
        play.gear_slot = Slot::Back;
        play.equipment_choice = Some(Item::AuthoredHasteGear);
        let gear = play.gear_modal();
        assert!(matches!(
            &gear,
            Modal::Equipment {
                choices,
                details,
                equip_enabled: true,
                owner: None,
                ..
            } if choices.iter().any(|c| c.id == Some(Item::AuthoredHasteGear as u32))
                && details[0].contains("Haste +15%")
        ));
        assert!(play.modal_input(&gear, Hit::Equip(Some(Item::AuthoredHasteGear as u32))));
        assert_eq!(
            play.inventory.equipped(Slot::Back),
            Some(Item::AuthoredHasteGear)
        );
        play.gear_slot = Slot::Ammo;
        play.equipment_choice = Some(Item::AuthoredRangedAmmo);
        let gear = play.gear_modal();
        assert!(matches!(
            &gear,
            Modal::Equipment { choices, details, .. }
                if choices.iter().any(|c| c.id == Some(Item::AuthoredRangedAmmo as u32))
                    && details[0].contains("DMG 40")
                    && details[0].contains("Delay 120")
        ));
        play.gear_slot = Slot::Range;
        play.equipment_choice = Some(Item::AuthoredRangedWeapon);
        let gear = play.gear_modal();
        assert!(matches!(
            &gear,
            Modal::Equipment { choices, details, .. }
                if choices.iter().any(|c| c.id == Some(Item::AuthoredRangedWeapon as u32))
                    && details[0].contains("DMG 60")
                    && details[0].contains("Delay 360")
        ));
    }
    #[test]
    fn expanded_inventory_pages_select_and_equip_later_weapons_without_moving_items() {
        use ui::game::{Hit, Modal};
        use world_core::{
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
        };
        let mut play = menu_play(Job::Warrior);
        let mut saved = play.snapshot(42);
        saved.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        let rules = world_core::job_content::rules_for(saved.career).unwrap();
        saved
            .career
            .award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(40)
                    .unwrap(),
                rules,
            )
            .unwrap();
        {
            let saved = saved.data_mut();
            saved.inventory.expand(saved.career, saved.journey)
        }
        .unwrap();
        for weapon in world_core::equipment::all_weapons().filter(|w| {
            w.item != Item::AshStaff
                && !world_core::puppetmaster_stringing::is_weapon(w.item)
                && !world_core::progression_gear::contains(w.item)
                && world_core::family_weapons::definition(w.item).is_none()
                && !world_core::gear_extensions::contains(w.item)
                && world_core::blade_gear::definition(w.item).is_none()
                && !world_core::kept_gear::is_gear(w.item)
        }) {
            saved.inventory.add(weapon.item, 1);
        }
        play.restore(saved.clone(), 42).unwrap();
        let before = play.snapshot(42);
        play.key(KeyCode::KeyI, false);
        play.key(KeyCode::PageDown, false);
        assert_eq!(play.equipment_choice, play.equipment_choices()[9]);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ChooseWeapon(Some(Item::Longsword as u32))));
        let selected = play.game_modal().unwrap();
        assert!(play.modal_input(&selected, Hit::Equip(Some(Item::Longsword as u32))));
        assert_eq!(play.inventory.weapon, Some(Item::Longsword));
        assert_eq!(play.inventory.stacks, before.inventory.stacks);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::InventoryItems));
        play.key(KeyCode::PageDown, false);
        let choices = match play.game_modal().unwrap() {
            Modal::Items { choices, .. } => choices.into_iter().map(|i| i.id).collect::<Vec<_>>(),
            _ => panic!("Items panel missing"),
        };
        assert!(
            matches!(play.game_modal(), Some(Modal::Items { selected: Some(id), bag_capacity:30, .. }) if id == choices[8])
        );
        play.key(KeyCode::PageUp, false);
        assert!(
            matches!(play.game_modal(), Some(Modal::Items { selected: Some(id), .. }) if id == choices[0])
        );
        assert_eq!(play.inventory.stacks, before.inventory.stacks);
    }
    #[test]
    fn quest_journal_reads_saved_progress_and_blocks_stale_clicks_without_grants() {
        use ui::game::{Hit, Modal};
        use world_core::{
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
        };
        let mut play = menu_play(Job::Warrior);
        let mut saved = play.snapshot(42);
        saved.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        saved.quests.accept(1).unwrap();
        saved.quests.accept(2).unwrap();
        saved.wallet = saved.wallet.prepare();
        saved.loot = {
            let saved = saved.data_mut();
            saved.loot.prepare_rabbit(saved.progression.wins)
        }
        .unwrap();
        saved.inventory.add(Item::RabbitHide, 3);
        {
            let saved = saved.data_mut();
            saved
                .quests
                .hand_in(2, &mut saved.inventory, &mut saved.wallet)
        }
        .unwrap();
        play.restore(saved.clone(), 42).unwrap();
        let before = play.snapshot(42);
        assert_eq!(play.key(KeyCode::F4, false), KeyAction::Handled);
        assert_eq!(play.hud_context(), HudContext::Journal);
        assert!(play.editing());
        let first = play.game_modal().unwrap();
        assert!(matches!(
            &first,
            Modal::Journal {
                page: 0,
                pages: 6,
                ..
            }
        ));
        assert!(play.modal_input(&first, Hit::JournalPage(true)));
        assert!(!play.modal_input(&first, Hit::JournalPage(true)));
        // Records of Eminence come before the quests.
        assert!(matches!(
            play.game_modal(),
            Some(Modal::Journal {
                kind: ui::game::JournalKind::Eminence,
                ..
            })
        ));
        play.key(KeyCode::ArrowRight, false);
        assert!(
            matches!(play.game_modal(), Some(Modal::Journal {title, body, ..}) if title == "Fear of the Dark" && body.contains("Active"))
        );
        play.key(KeyCode::ArrowRight, false);
        assert!(
            matches!(play.game_modal(), Some(Modal::Journal {title, body, ..}) if title == "The Merchant's Bidding" && body.contains("Completed 1 times"))
        );
        // The way to the first alter ego follows until a permit is held.
        play.key(KeyCode::ArrowRight, false);
        assert!(
            matches!(play.game_modal(), Some(Modal::Journal { body, .. }) if body.contains("Reach level 5"))
        );
        // The key items come last.
        play.key(KeyCode::ArrowRight, false);
        let last = play.game_modal().unwrap();
        assert!(matches!(&last, Modal::Journal { title, .. } if title.starts_with("Key Items")));
        assert!(!play.modal_input(&last, Hit::JournalPage(true)));
        play.key(KeyCode::KeyE, false);
        play.key(KeyCode::KeyG, false);
        assert_eq!(
            play.snapshot(42),
            before,
            "reading the journal cannot accept or pay quests"
        );
        assert!(play.modal_input(&last, Hit::JournalClose));
        assert!(!play.editing());
        assert!(!play.modal_input(&last, Hit::JournalClose));
    }

    #[test]
    fn party_panel_uses_intro_home_capacity_live_orders_and_stale_hit_checks() {
        use ui::game::{Hit, Modal};
        use world_core::{
            area::{Binding, Definition},
            campaign::{Campaign, INITIAL_HOME, SOUTHERN_SAN_DORIA},
            jobs::{Career, Job},
            party::Member,
        };
        let authority = Authority::new_area(
            CollisionWorld::new([
                [[-140., 0., -80.], [-80., 0., -20.], [-80., 0., -80.]],
                [[-140., 0., -80.], [-140., 0., -20.], [-80., 0., -20.]],
            ]),
            Vec2::new(-110., -49.),
            SOUTHERN_SAN_DORIA,
            Arc::new(
                Definition::new_with_spawn(
                    Binding {
                        scene: SOUTHERN_SAN_DORIA,
                        area_ordinal: 230,
                        entity_slot: 6950,
                        entity_source: 91,
                        area_source: 92,
                    },
                    vec![],
                    INITIAL_HOME.into(),
                )
                .unwrap(),
            ),
        )
        .unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        let mut cp = play.snapshot(SOUTHERN_SAN_DORIA);
        cp.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        cp.magic.clamp_to_cap(0);
        play.restore(cp.clone(), SOUTHERN_SAN_DORIA).unwrap();
        if play.paused {
            play.toggle_pause();
        }
        play.debug_tools = false;
        play.key(KeyCode::KeyN, false);
        let locked = play.game_modal().unwrap();
        assert!(matches!(&locked,Modal::Party{rows,recruit_blocker:Some(_),..} if rows.len()==6));
        assert!(!play.modal_input(&locked, Hit::PartyChoose(7)));
        play.modal_input(&locked, Hit::PartyClose);
        let mut cp = play.snapshot(SOUTHERN_SAN_DORIA);
        cp.career.recruit_companion(Member::SanDoriaHealer).unwrap();
        play.restore(cp.clone(), SOUTHERN_SAN_DORIA).unwrap();
        play.key(KeyCode::KeyN, false);
        let ready = play.game_modal().unwrap();
        assert!(matches!(
            &ready,
            Modal::Party {
                recruit_blocker: None,
                ..
            }
        ));
        assert!(play.modal_input(&ready, Hit::PartyRecruit));
        assert!(!play.modal_input(&ready, Hit::PartyRecruit));
        assert!(play.party_battle.used());
        for m in Member::ALL[..5].iter().copied() {
            let current = play.game_modal().unwrap();
            assert!(play.modal_input(&current, Hit::PartyChoose(m as u8)));
            let chosen = play.game_modal().unwrap();
            assert!(play.modal_input(&chosen, Hit::PartyToggle));
        }
        let current = play.game_modal().unwrap();
        play.modal_input(&current, Hit::PartyChoose(6));
        let full = play.game_modal().unwrap();
        assert!(
            matches!(&full,Modal::Party{toggle_blocker:Some(s),..} if s.contains("five companions"))
        );
        assert!(play.modal_input(&full, Hit::PartyOrder(3)));
        assert_eq!(
            play.party_battle.order(),
            world_core::party_battle::Order::Hold
        );
        assert!(!play.modal_input(&full, Hit::PartyOrder(2)));
        assert_eq!(play.career.party().members().count(), 5);
        let mut hud = crate::load_hud().unwrap();
        hud.set_ui_art(crate::load_ui_art().unwrap());
        hud.set_window_skin(crate::load_ui_skin().unwrap());
        for (size, dpi) in [((800, 600), 1.), ((480, 360), 1.), ((1600, 1200), 2.)] {
            let model = play.game_ui_model("PartyPreview");
            let canvas = hud.update_game(model, size, dpi).unwrap();
            if let Some(output) = std::env::var_os("FFXI_PARTY_UI_OUTPUT") {
                let path =
                    std::path::PathBuf::from(output).join(format!("party-{}x{}", size.0, size.1));
                std::fs::write(path.with_extension("rgba"), &canvas.pixels).unwrap();
                std::fs::write(
                    path.with_extension("size"),
                    format!("{} {}", canvas.width, canvas.height),
                )
                .unwrap();
            }
            for hit in [
                Hit::PartyClose,
                Hit::PartyOrder(1),
                Hit::PartyOrder(2),
                Hit::PartyOrder(3),
                Hit::PartyOrder(4),
            ] {
                let (x, y) = hud.modal_hit_center(hit).expect("party control visible");
                assert!(x >= 0. && y >= 0. && x < size.0 as f32 && y < size.1 as f32);
            }
        }
        let current = play.game_modal().unwrap();
        assert!(play.modal_input(&current, Hit::PartyClose));
        assert!(!play.editing());
    }

    #[test]
    fn physical_home_adoption_paints_totals_and_progression_gear_reject_stale_hits() {
        use ui::game::{Hit, Modal};
        use world_core::{
            area::{Binding, Definition},
            campaign::{Campaign, INITIAL_HOME, SOUTHERN_SAN_DORIA},
            inventory::Item,
            jobs::{Career, Job},
            loadout::Slot,
        };
        let authority = Authority::new_area(
            CollisionWorld::new([
                [[-130., 0., -70.], [-90., 0., -30.], [-90., 0., -70.]],
                [[-130., 0., -70.], [-130., 0., -30.], [-90., 0., -30.]],
            ]),
            Vec2::new(-110., -49.),
            SOUTHERN_SAN_DORIA,
            Arc::new(
                Definition::new_with_spawn(
                    Binding {
                        scene: SOUTHERN_SAN_DORIA,
                        area_ordinal: 230,
                        entity_slot: 6950,
                        entity_source: 91,
                        area_source: 92,
                    },
                    vec![],
                    INITIAL_HOME.into(),
                )
                .unwrap(),
            ),
        )
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_additional_content(true)
        .unwrap()
        .with_absorption_content(true)
        .unwrap()
        .with_attribute_content(true)
        .unwrap()
        .with_physical_content(true)
        .unwrap()
        .with_progression_gear_content(true)
        .unwrap()
        .with_combat_family_content(true)
        .unwrap()
        .with_defense_content(true)
        .unwrap()
        .with_ranged_content(true)
        .unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        let mut cp = play.snapshot(SOUTHERN_SAN_DORIA);
        cp.career = Career::start_campaign_encounters(Job::WhiteMage, Campaign::SanDoria).unwrap();
        {
            let cp = cp.data_mut();
            cp.career.award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(10)
                    .unwrap(),
                world_core::job_content::rules_for(cp.career).unwrap(),
            )
        }
        .unwrap();
        {
            let cp = cp.data_mut();
            cp.inventory.enable_loadout(cp.career, cp.journey)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt(cp.career)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt_party(cp.career)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt_support(cp.career)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt_control(cp.career, true)
        }
        .unwrap();
        cp.party_battle.adopt_tiered_magic().unwrap();
        cp.tactical = world_core::tactical::Tactical::start(cp.career).unwrap();
        {
            let cp = cp.data_mut();

            cp.tactical.adopt_melee(cp.career, [0; 4])
        }
        .unwrap();
        cp.sword_study = world_core::sword_study::Study::from_skill_projection(0);
        cp.staff_study = world_core::staff_study::Study::from_skill_projection(0);
        cp.dagger_study = world_core::dagger_study::Study::from_skill_projection(0);
        cp.hand_study = world_core::hand_study::Study::from_skill_projection(0);
        {
            let cp = cp.data_mut();

            cp.tactical.abilities.adopt(cp.career, true)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.afflictions.adopt(cp.career, true)
        }
        .unwrap();
        cp.health.hp = 17;
        cp.magic.mana = 3;
        play.restore(cp.clone(), SOUTHERN_SAN_DORIA).unwrap();
        if play.paused {
            play.toggle_pause();
        }
        play.debug_tools = false;
        play.gear_slot = Slot::RingLeft;
        play.equipment_choice = Some(Item::SaintlyRing);
        play.key(KeyCode::F8, false);
        let mut hud = crate::load_hud().unwrap();
        let locked = play.game_modal().unwrap();
        assert!(matches!(
            &locked,
            Modal::Skills {
                physical_blocker: Some(_),
                ..
            }
        ));
        hud.update_game(play.game_ui_model("PhysicalTest"), (720, 480), 1.)
            .unwrap();
        assert!(hud.modal_hit_center(Hit::AdoptPhysical).is_none());
        assert!(!play.modal_input(&locked, Hit::AdoptPhysical));
        let point = hud
            .modal_hit_center(Hit::AdoptAttributes)
            .expect("home attribute adoption painted");
        let (painted, hit) = hud.modal_hit(point, (720, 480), 1.).unwrap();
        assert_eq!(painted, locked);
        assert!(play.modal_input(&painted, hit));
        assert!(!play.modal_input(&painted, hit));
        assert!(!play.modal_input(&locked, Hit::AdoptPhysical));
        // A trusted diagnostic fixture supplies gear only after ATS1 exists;
        // the adoption commands themselves must grant nothing.
        let mut gear_fixture = play.snapshot(SOUTHERN_SAN_DORIA);
        gear_fixture.inventory.add(Item::SaintlyRing, 1);
        play.restore(gear_fixture.clone(), SOUTHERN_SAN_DORIA)
            .unwrap();
        assert!(
            matches!(play.gear_modal(), Modal::Equipment{details,..} if details[1].contains("melee pending"))
        );
        let ready = play.game_modal().unwrap();
        assert!(
            matches!(&ready, Modal::Skills{physical_blocker:None,combat,..} if combat.contains("Legacy melee"))
        );
        assert_eq!(
            play.current_strike_detail(),
            format!("Current strike: {}", play.strike_damage())
        );
        assert!(play.equipment_line().contains(" | Strike "));
        for (size, dpi) in [
            ((1280, 720), 1.),
            ((720, 480), 1.),
            ((480, 360), 1.),
            ((1600, 1200), 2.),
        ] {
            hud.update_game(play.game_ui_model("PhysicalTest"), size, dpi)
                .unwrap();
            let point = hud
                .modal_hit_center(Hit::AdoptPhysical)
                .expect("home melee adoption painted");
            assert!(
                point.0 >= 0.
                    && point.1 >= 0.
                    && point.0 < size.0 as f32
                    && point.1 < size.1 as f32
            );
            assert_eq!(
                hud.modal_hit(point, size, dpi),
                Some((ready.clone(), Hit::AdoptPhysical))
            );
            assert!(hud.modal_hit(point, (size.0 + 1, size.1), dpi).is_none());
        }
        play.toggle_pause();
        let paused = play.game_modal().unwrap();
        assert!(matches!(
            &paused,
            Modal::Skills {
                physical_blocker: Some(_),
                ..
            }
        ));
        hud.update_game(play.game_ui_model("PhysicalTest"), (720, 480), 1.)
            .unwrap();
        assert!(hud.modal_hit_center(Hit::AdoptPhysical).is_none());
        assert!(!play.modal_input(&ready, Hit::AdoptPhysical));
        assert!(!play.modal_input(&paused, Hit::AdoptPhysical));
        play.toggle_pause();
        let ready = play.game_modal().unwrap();
        let before = play.snapshot(SOUTHERN_SAN_DORIA);
        hud.update_game(play.game_ui_model("PhysicalTest"), (720, 480), 1.)
            .unwrap();
        let point = hud.modal_hit_center(Hit::AdoptPhysical).unwrap();
        let (painted, hit) = hud.modal_hit(point, (720, 480), 1.).unwrap();
        assert_eq!(painted, ready);
        assert!(play.modal_input(&painted, hit));
        assert!(!play.modal_input(&painted, hit));
        let after = play.snapshot(SOUTHERN_SAN_DORIA);
        let mut expected = before.clone();
        {
            let expected = expected.data_mut();
            expected.party_battle.physical.adopt(
                expected.career,
                expected.party_battle.attributes,
                expected.tactical.skills,
                true,
            )
        }
        .unwrap();
        assert_eq!(
            after, expected,
            "adoption changes only MEL1; no grants or timer resets"
        );
        assert_eq!(
            play.current_strike_detail(),
            "Damage varies with target defense"
        );
        let equipment = play.equipment_line();
        assert!(equipment.contains("Damage varies with target defense"));
        assert!(!equipment.contains("Strike "));
        let f = world_core::physical::player(&play);
        let active = play.game_modal().unwrap();
        assert!(
            matches!(&active, Modal::Skills{combat,summary,attributes,physical_blocker:Some(_),..}
            if combat == &format!("ATK {} | DEF {} | ACC {} | EVA {} | Rank 1 | Rank points | [----------] 0/4000",f.attack,f.defense,f.accuracy,f.evasion)
            && attributes.len()==7 && summary.contains("DEX: ACC/crit") && summary.contains("INT/CHR combat pending"))
        );
        hud.update_game(play.game_ui_model("PhysicalTest"), (720, 480), 1.)
            .unwrap();
        assert!(hud.modal_hit_center(Hit::AdoptPhysical).is_none());
        for (size, dpi) in [
            ((1280, 720), 1.),
            ((720, 480), 1.),
            ((480, 360), 1.),
            ((1600, 1200), 2.),
        ] {
            hud.update_game(play.game_ui_model("PhysicalTest"), size, dpi)
                .unwrap();
            let text = hud.visible_lines().join(" ");
            assert!(text.contains(&format!(
                "ATK {} | DEF {} | ACC {} | EVA {}",
                f.attack, f.defense, f.accuracy, f.evasion
            )));
            for a in world_core::attributes::Attribute::ALL {
                assert!(
                    text.contains(a.label()),
                    "missing painted attribute {}",
                    a.label()
                );
            }
            assert!(
                text.contains("INT/CHR combat pending"),
                "pending consumers clipped: {text}"
            );
            assert!(
                text.contains("distribution approximate."),
                "approximation disclosure clipped: {text}"
            );
            assert!(hud.modal_hit_center(Hit::AdoptPhysical).is_none());
        }
        assert!(!play.modal_input(&active, Hit::AdoptPhysical));
        assert!(
            matches!(play.gear_modal(), Modal::Equipment{details,..} if details[1].contains("Melee active") && details[1].contains("INT/CHR pending"))
        );
        assert!(play.modal_input(&active, Hit::SkillsClose));
        assert!(!play.modal_input(&active, Hit::SkillsClose));
        play.inventory_open = true;
        let inventory_text = play.interaction_lines().join(" ");
        assert!(inventory_text.contains("Damage varies with target defense"));
        assert!(!inventory_text.contains(" | Strike "));
        let mut cp = play.snapshot(SOUTHERN_SAN_DORIA);
        {
            let cp = cp.data_mut();
            cp.career.award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(12)
                    .unwrap(),
                world_core::job_content::rules_for(cp.career).unwrap(),
            )
        }
        .unwrap();
        assert!(cp.inventory.add(Item::LinenRobe, 1));
        play.restore(cp.clone(), SOUTHERN_SAN_DORIA).unwrap();
        play.inventory_open = true;
        play.gear_slot = Slot::Body;
        play.equipment_choice = Some(Item::LinenRobe);
        let before = play.snapshot(SOUTHERN_SAN_DORIA);
        let gear = play.gear_modal();
        assert!(
            matches!(&gear, Modal::Equipment { choices, selected, details, equip_enabled: true, .. }
            if choices.iter().any(|c| c.id == Some(Item::LinenRobe as u32))
            && *selected == Some(Item::LinenRobe as u32) && details[0].contains("DEF+10"))
        );
        hud.update_game(play.game_ui_model("ProgressionGear"), (720, 480), 1.)
            .unwrap();
        assert!(hud.visible_lines().join(" ").contains("Linen Robe"));
        assert!(play.modal_input(&gear, Hit::Equip(Some(Item::LinenRobe as u32))));
        assert!(!play.modal_input(&gear, Hit::Equip(Some(Item::LinenRobe as u32))));
        let after = play.snapshot(SOUTHERN_SAN_DORIA);
        assert_eq!(after.inventory.equipped(Slot::Body), Some(Item::LinenRobe));
        assert_eq!(after.health, before.health);
        assert_eq!(after.magic, before.magic);
        assert_eq!(after.career, before.career);
        assert_eq!(after.wallet, before.wallet);
        let mut cp = after.clone();
        assert!(cp.inventory.add(Item::VelaJustaucorps, 1));
        play.restore(cp.clone(), SOUTHERN_SAN_DORIA).unwrap();
        play.inventory_open = true;
        play.gear_slot = Slot::Body;
        play.equipment_choice = Some(Item::VelaJustaucorps);
        let blocked = play.gear_modal();
        assert!(
            matches!(&blocked, Modal::Equipment { details, status, equip_enabled:false, .. }
            if details[1] == "WHM/BLM/RDM; INT/CHR pending" && status.contains("higher main-job level"))
        );
        for size in [(720, 480), (480, 360)] {
            hud.update_game(play.game_ui_model("ProgressionGear"), size, 1.)
                .unwrap();
            let text = hud.visible_lines().join(" ");
            assert!(
                text.contains("WHM/BLM/RDM; INT/CHR pending"),
                "requirements/consumer disclosure clipped: {text}"
            );
        }
        assert!(!play.modal_input(&blocked, Hit::Equip(Some(Item::VelaJustaucorps as u32))));
        assert_eq!(play.snapshot(SOUTHERN_SAN_DORIA), cp);
        // The new page keeps all five families reachable without hiding the
        // six original rows or adopting anything while merely paging.
        play.key(KeyCode::KeyI, false);
        play.key(KeyCode::F8, false);
        let base = play.game_modal().unwrap();
        assert!(matches!(&base, Modal::Skills { page:0,rows,.. } if rows.len()==6));
        hud.update_game(play.game_ui_model("FamilySkills"), (720, 480), 1.)
            .unwrap();
        let point = hud.modal_hit_center(Hit::SkillsPage(1)).unwrap();
        let (painted, hit) = hud.modal_hit(point, (720, 480), 1.).unwrap();
        let before = play.snapshot(SOUTHERN_SAN_DORIA);
        assert!(play.modal_input(&painted, hit));
        assert!(!play.modal_input(&painted, hit));
        assert_eq!(play.snapshot(SOUTHERN_SAN_DORIA), before);
        let ready = play.game_modal().unwrap();
        assert!(
            matches!(&ready, Modal::Skills { page:1,rows,family_blocker:None,.. } if rows.len()==7)
        );
        assert!(!play.modal_input(&ready, Hit::SkillsPage(7)));
        for (size, dpi) in [
            ((1280, 720), 1.),
            ((720, 480), 1.),
            ((480, 360), 1.),
            ((1600, 1200), 2.),
        ] {
            hud.update_game(play.game_ui_model("FamilySkills"), size, dpi)
                .unwrap();
            let text = hud.visible_lines().join(" ");
            for skill in world_core::melee_skills::Skill::EXTENDED {
                assert!(text.contains(skill.label()), "new family clipped: {text}");
            }
            assert!(
                text.contains("Weapon skills need separate adoption; press W for requirements."),
                "WS scope clipped: {text}"
            );
            assert!(hud.modal_hit_center(Hit::AdoptCombatFamilies).is_some());
        }
        let mut expected = before.clone();
        {
            let expected = expected.data_mut();
            expected
                .tactical
                .skills
                .adopt_extension(expected.career, true)
        }
        .unwrap();
        assert!(play.modal_input(&ready, Hit::AdoptCombatFamilies));
        assert!(!play.modal_input(&ready, Hit::AdoptCombatFamilies));
        assert_eq!(play.snapshot(SOUTHERN_SAN_DORIA), expected);
        assert_eq!(
            expected.tactical.skills.encode(),
            before.tactical.skills.encode()
        );
        play.key(KeyCode::PageUp, false);
        assert!(matches!(
            play.game_modal(),
            Some(Modal::Skills { page: 0, .. })
        ));
        play.key(KeyCode::PageDown, false);
        let active = play.game_modal().unwrap();
        assert!(matches!(
            &active,
            Modal::Skills {
                page: 1,
                family_blocker: Some(_),
                ..
            }
        ));
        hud.update_game(play.game_ui_model("FamilySkills"), (720, 480), 1.)
            .unwrap();
        assert!(hud.modal_hit_center(Hit::AdoptCombatFamilies).is_none());
        assert!(!play.modal_input(&active, Hit::AdoptCombatFamilies));
        play.key(KeyCode::PageDown, false);
        let ready = play.game_modal().unwrap();
        assert!(
            matches!(&ready, Modal::Skills { page:2, rows, defense_blocker:None, .. } if rows.len()==4)
        );
        assert!(!play.modal_input(&ready, Hit::SkillsPage(7)));
        for (size, dpi) in [
            ((1280, 720), 1.),
            ((720, 480), 1.),
            ((480, 360), 1.),
            ((1600, 1200), 2.),
        ] {
            hud.update_game(play.game_ui_model("DefenseSkills"), size, dpi)
                .unwrap();
            let text = hud.visible_lines().join(" ");
            for skill in world_core::melee_skills::Skill::DEFENSIVE {
                assert!(text.contains(skill.label()), "defense clipped: {text}");
            }
            assert!(
                text.contains("authored approximations."),
                "defense scope clipped: {text}"
            );
            assert!(hud.modal_hit_center(Hit::AdoptDefenses).is_some());
        }
        let before = play.snapshot(SOUTHERN_SAN_DORIA);
        let mut expected = before.clone();
        {
            let expected = expected.data_mut();
            expected
                .tactical
                .skills
                .adopt_defense(expected.career, true)
        }
        .unwrap();
        hud.update_game(play.game_ui_model("DefenseSkills"), (720, 480), 1.)
            .unwrap();
        let point = hud.modal_hit_center(Hit::AdoptDefenses).unwrap();
        let (painted, hit) = hud.modal_hit(point, (720, 480), 1.).unwrap();
        assert!(play.modal_input(&painted, hit));
        assert!(!play.modal_input(&painted, hit));
        assert_eq!(play.snapshot(SOUTHERN_SAN_DORIA), expected);
        assert_eq!(
            expected.tactical.skills.encode(),
            before.tactical.skills.encode()
        );
        assert_eq!(
            expected.tactical.skills.encode_extension(),
            before.tactical.skills.encode_extension()
        );
        hud.update_game(play.game_ui_model("DefenseSkills"), (720, 480), 1.)
            .unwrap();
        assert!(hud.modal_hit_center(Hit::AdoptDefenses).is_none());
        assert!(!play.modal_input(&play.game_modal().unwrap(), Hit::AdoptDefenses));
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::SkillsClose));
        let mut owned = play.snapshot(SOUTHERN_SAN_DORIA);
        assert!(owned.inventory.add(Item::MapleShield, 1)); // Isolated owned-equipment fixture.
        play.restore(owned.clone(), SOUTHERN_SAN_DORIA).unwrap();
        play.key(KeyCode::KeyI, false);
        play.gear_slot = Slot::Sub;
        play.equipment_choice = Some(Item::MapleShield);
        let shown = play.game_modal().unwrap();
        assert!(
            matches!(&shown,Modal::Equipment { equip_enabled:true, details,.. }
            if details.iter().any(|s|s.contains("shield type2")))
        );
        hud.update_game(play.game_ui_model("ShieldEquip"), (720, 480), 1.)
            .unwrap();
        assert!(hud.visible_lines().join(" ").contains("WHM"));
        let point = hud
            .modal_hit_center(Hit::Equip(Some(Item::MapleShield as u32)))
            .unwrap();
        let (painted, hit) = hud.modal_hit(point, (720, 480), 1.).unwrap();
        assert!(play.modal_input(&painted, hit));
        assert!(!play.modal_input(&painted, hit));
        assert_eq!(play.inventory.equipped(Slot::Sub), Some(Item::MapleShield));
        assert_eq!(play.health, owned.health);
        assert_eq!(play.magic, owned.magic);
        assert_eq!(play.career, owned.career);
        play.key(KeyCode::KeyI, false);
        play.key(KeyCode::F8, false);
        for _ in 0..3 {
            play.key(KeyCode::PageDown, false);
        }
        let ready = play.game_modal().unwrap();
        assert!(
            matches!(&ready,Modal::Skills{page:3,rows,ranged_blocker:None,fire_blocker:Some(_),..} if rows.len()==3)
        );
        let before = play.snapshot(SOUTHERN_SAN_DORIA);
        let mut expected = before.clone();
        {
            let expected = expected.data_mut();
            expected.tactical.skills.adopt_ranged(expected.career, true)
        }
        .unwrap();
        for (size, dpi) in [
            ((1280, 720), 1.),
            ((720, 480), 1.),
            ((480, 360), 1.),
            ((1600, 1200), 2.),
        ] {
            hud.update_game(play.game_ui_model("RangedSkills"), size, dpi)
                .unwrap();
            let text = hud.visible_lines().join(" ");
            for skill in world_core::melee_skills::Skill::RANGED {
                assert!(text.contains(skill.label()), "ranged skill clipped: {text}");
            }
            assert!(
                text.contains("without refund."),
                "ammo policy clipped: {text}"
            );
            assert!(
                text.contains("authored approximations."),
                "ranged disclosure clipped: {text}"
            );
            assert!(
                text.contains("provisional."),
                "ranged status scope clipped: {text}"
            );
            assert!(hud.modal_hit_center(Hit::AdoptRanged).is_some());
            assert!(hud.modal_hit_center(Hit::FireRanged).is_none());
        }
        hud.update_game(play.game_ui_model("RangedSkills"), (720, 480), 1.)
            .unwrap();
        let point = hud.modal_hit_center(Hit::AdoptRanged).unwrap();
        let (painted, hit) = hud.modal_hit(point, (720, 480), 1.).unwrap();
        assert!(play.modal_input(&painted, hit));
        assert!(!play.modal_input(&painted, hit));
        assert_eq!(play.snapshot(SOUTHERN_SAN_DORIA), expected);
        assert_eq!(
            expected.tactical.skills.encode(),
            before.tactical.skills.encode()
        );
        assert_eq!(
            expected.tactical.skills.encode_extension(),
            before.tactical.skills.encode_extension()
        );
        assert_eq!(
            expected.tactical.skills.encode_defense(),
            before.tactical.skills.encode_defense()
        );
        assert!(!play.modal_input(&play.game_modal().unwrap(), Hit::AdoptRanged));
        play.key(KeyCode::F8, false);
        let mut owned = play.snapshot(SOUTHERN_SAN_DORIA);
        assert!(owned.inventory.add(Item::Pebble, 12));
        play.restore(owned.clone(), SOUTHERN_SAN_DORIA).unwrap();
        play.key(KeyCode::KeyI, false);
        play.gear_slot = Slot::Ammo;
        play.equipment_choice = Some(Item::Pebble);
        let shown = play.game_modal().unwrap();
        assert!(
            matches!(&shown,Modal::Equipment{equip_enabled:true,choices,details,..}
            if choices.iter().any(|c|c.id==Some(Item::Pebble as u32)&&c.label.contains("x12"))
            &&details[1].contains("x12/99"))
        );
        assert!(play.modal_input(&shown, Hit::Equip(Some(Item::Pebble as u32))));
        assert!(!play.modal_input(&shown, Hit::Equip(Some(Item::Pebble as u32))));
        assert_eq!(play.inventory.equipped(Slot::Ammo), Some(Item::Pebble));
        play.key(KeyCode::KeyI, false);
        play.key(KeyCode::F8, false);
        for _ in 0..3 {
            play.key(KeyCode::PageDown, false);
        }
        assert!(
            matches!(play.game_modal(),Some(Modal::Skills{combat,..}) if combat.contains("RATK") && combat.contains("RACC") && combat.contains("Ammo 12"))
        );
        play.key(KeyCode::F8, false);
        let before = play.snapshot(SOUTHERN_SAN_DORIA);
        play.key(KeyCode::F11, false); // No target: the ordinary validated path must spend nothing.
        assert_eq!(play.snapshot(SOUTHERN_SAN_DORIA), before);
        play.key(KeyCode::F11, true);
        assert_eq!(play.snapshot(SOUTHERN_SAN_DORIA), before);
    }

    #[test]
    fn stoneskin_attributes_painted_modal_learns_casts_cancels_and_rejects_stale_hits() {
        use ui::game::{Hit, Modal};
        use world_core::{
            area::{Binding, Definition},
            campaign::Campaign,
            jobs::{Career, Job},
            spellbook::{Scroll, Spell},
        };
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: 42,
                    area_ordinal: 100,
                    entity_slot: 6820,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let a = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            42,
            area,
        )
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_additional_content(true)
        .unwrap()
        .with_absorption_content(true)
        .unwrap()
        .with_attribute_content(true)
        .unwrap()
        .with_race_attribute_content(true)
        .unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(a).unwrap(), None);
        let mut cp = play.snapshot(42);
        cp.career = Career::start_campaign_encounters(Job::WhiteMage, Campaign::SanDoria).unwrap();
        {
            let cp = cp.data_mut();
            cp.career.award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(50)
                    .unwrap(),
                world_core::job_content::rules_for(cp.career).unwrap(),
            )
        }
        .unwrap();
        {
            let cp = cp.data_mut();
            cp.inventory.enable_loadout(cp.career, cp.journey)
        }
        .unwrap();
        {
            let cp = cp.data_mut();
            cp.party_battle
                .attributes
                .adopt(cp.career, cp.inventory, true)
        }
        .unwrap();
        cp.inventory
            .add(world_core::inventory::Item::SaintlyRing, 2);
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt(cp.career)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt_party(cp.career)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt_support(cp.career)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt_control(cp.career, true)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt_additional(cp.career, true)
        }
        .unwrap();
        cp.party_battle.adopt_tiered_magic().unwrap();
        cp.party_battle.adopt_additional().unwrap();
        cp.tactical = world_core::tactical::Tactical::start(cp.career).unwrap();
        {
            let cp = cp.data_mut();

            cp.tactical.adopt_melee(cp.career, [0; 4])
        }
        .unwrap();
        cp.sword_study = world_core::sword_study::Study::from_skill_projection(0);
        cp.staff_study = world_core::staff_study::Study::from_skill_projection(0);
        cp.dagger_study = world_core::dagger_study::Study::from_skill_projection(0);
        cp.hand_study = world_core::hand_study::Study::from_skill_projection(0);
        {
            let cp = cp.data_mut();

            cp.tactical.abilities.adopt(cp.career, true)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.afflictions.adopt(cp.career, true)
        }
        .unwrap();
        cp.party_battle.enhancing.adopt();
        cp.inventory.add(Scroll::Stoneskin.item(), 1);
        cp.magic.mana = world_core::resources::caps(cp.career).mp;
        cp.health.hp = world_core::resources::caps(cp.career).hp;
        // Trusted diagnostic policy fixture; no new character profile is admitted.
        // WHM50 with no support or equipped modifiers: Elvaan MND26 + WHM29=55,
        // compared with the frozen Hume contribution20 + WHM29=49.
        let mut selected = cp.clone();
        {
            let selected = selected.data_mut();
            selected.party_battle.race_attributes.adopt(
                selected.career,
                selected.inventory,
                selected.party_battle.attributes,
                world_core::attributes::Race::Elvaan,
                true,
            )
        }
        .unwrap();
        // An Elvaan has less MP than the Hume saved above.
        let caps = world_core::race_resources::apply(
            world_core::resources::caps(selected.career),
            selected.career,
            selected.party_battle.race_attributes.race(),
        );
        selected.magic.mana = selected.magic.mana.min(caps.mp);
        selected.health.hp = caps.hp;
        play.restore(selected.clone(), 42).unwrap();
        if play.paused {
            play.toggle_pause();
        }
        play.debug_tools = false;
        play.key(KeyCode::F8, false);
        let stats = play.game_modal().unwrap();
        assert!(matches!(&stats, Modal::Skills { attributes, summary, .. }
            if attributes.iter().map(String::as_str).eq(["STR 46 (approx)", "DEX 31 (approx)", "VIT 43 (approx)",
                "AGI 31 (approx)", "INT 31 (approx)", "MND 55 (approx)", "CHR 43 (approx)"])
            && summary.contains("Race attributes: Elvaan (approx); its HP and MP, too.")));
        assert!(play.modal_input(&stats, Hit::SkillsClose));
        play.key(KeyCode::KeyK, false);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ChooseSpell(54)));
        let shown = play.game_modal().unwrap();
        assert!(matches!(&shown, Modal::Career { spells, .. }
            if spells.iter().find(|s| s.id == 54).unwrap().details[1].contains("MND~55")));
        assert!(play.modal_input(&shown, Hit::CareerClose));
        play.restore(cp.clone(), 42).unwrap();
        assert_eq!(
            play.player_attributes()
                .get(world_core::attributes::Attribute::Mind),
            49
        );
        if play.paused {
            play.toggle_pause();
        }
        play.debug_tools = false;
        play.key(KeyCode::KeyK, false);
        let initial = play.game_modal().unwrap();
        assert!(play.modal_input(&initial, Hit::ChooseSpell(54)));
        let selected = play.game_modal().unwrap();
        assert!(play.modal_input(&selected, Hit::LearnSpell(54)));
        assert!(!play.modal_input(&selected, Hit::CastSpell(54)));
        let learned = play.game_modal().unwrap();
        assert!(play.modal_input(&learned, Hit::CastSpell(54)));
        let paid = play.magic.mana;
        for _ in 0..420 {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        play.key(KeyCode::KeyK, false);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ChooseSpell(54)));
        let shown = play.game_modal().unwrap();
        assert!(
            matches!(&shown,Modal::Career{spells,..} if spells.iter().find(|s|s.id==54).unwrap().details[1].contains("MND~"))
        );
        assert!(play.modal_input(&shown, Hit::CancelStoneskin));
        assert!(!play.modal_input(&shown, Hit::CancelStoneskin));
        assert_eq!(play.party_battle.absorption.at(0).capacity, 0);
        assert_eq!(play.magic.mana, paid);
        assert_eq!(play.real_magic.remaining(Spell::Stoneskin), 1380);
        play.key(KeyCode::KeyK, false);
        play.key(KeyCode::F8, false);
        let stats = play.game_modal().unwrap();
        assert!(
            matches!(&stats,Modal::Skills{attributes,attribute_blocker,..} if attributes.len()==7 && attribute_blocker.is_some())
        );
        assert!(!play.modal_input(&stats, Hit::AdoptAttributes));
        assert!(play.modal_input(&stats, Hit::SkillsClose));
        play.key(KeyCode::KeyI, false);
        let gear = play.game_modal().unwrap();
        assert!(play.modal_input(
            &gear,
            Hit::GearSlot(world_core::loadout::Slot::RingLeft as u8)
        ));
        let gear = play.game_modal().unwrap();
        assert!(play.modal_input(
            &gear,
            Hit::ChooseWeapon(Some(world_core::inventory::Item::SaintlyRing as u32))
        ));
        let chosen = play.game_modal().unwrap();
        assert!(matches!(&chosen,Modal::Equipment{details,..} if details[0].contains("MND+2")));
        assert!(play.modal_input(
            &chosen,
            Hit::Equip(Some(world_core::inventory::Item::SaintlyRing as u32))
        ));
        assert!(!play.modal_input(
            &chosen,
            Hit::Equip(Some(world_core::inventory::Item::SaintlyRing as u32))
        ));
        let gear = play.game_modal().unwrap();
        assert!(play.modal_input(
            &gear,
            Hit::GearSlot(world_core::loadout::Slot::RingRight as u8)
        ));
        let gear = play.game_modal().unwrap();
        assert!(play.modal_input(
            &gear,
            Hit::ChooseWeapon(Some(world_core::inventory::Item::SaintlyRing as u32))
        ));
        let gear = play.game_modal().unwrap();
        assert!(play.modal_input(
            &gear,
            Hit::Equip(Some(world_core::inventory::Item::SaintlyRing as u32))
        ));
        assert_eq!(
            world_core::attributes::equipped(play.inventory)
                [world_core::attributes::Attribute::Mind as usize],
            4
        );
        assert_eq!(play.magic.mana, paid);
    }
    #[test]
    fn campaign_magic_panel_pages_learns_and_casts_expanded_spells_through_authority() {
        use ui::game::{Hit, Modal};
        use world_core::{
            area::{Binding, Definition},
            campaign::{Campaign, INITIAL_HOME, SOUTHERN_SAN_DORIA},
            jobs::{Career, Job},
            spellbook::{Scroll, Spell},
        };
        let authority = Authority::new_area(
            CollisionWorld::new([
                [[-130., 0., -70.], [-90., 0., -30.], [-90., 0., -70.]],
                [[-130., 0., -70.], [-130., 0., -30.], [-90., 0., -30.]],
            ]),
            Vec2::new(-110., -49.),
            SOUTHERN_SAN_DORIA,
            std::sync::Arc::new(
                Definition::new_with_spawn(
                    Binding {
                        scene: SOUTHERN_SAN_DORIA,
                        area_ordinal: 230,
                        entity_slot: 6950,
                        entity_source: 91,
                        area_source: 92,
                    },
                    vec![],
                    INITIAL_HOME.into(),
                )
                .unwrap(),
            ),
        )
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_additional_content(true)
        .unwrap()
        .with_royal_content(true)
        .unwrap()
        .with_special_content(true)
        .unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);

        let mut cp = play.snapshot(SOUTHERN_SAN_DORIA);
        cp.career = Career::start_campaign_encounters(Job::RedMage, Campaign::SanDoria).unwrap();
        {
            let cp = cp.data_mut();
            cp.career.award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(14)
                    .unwrap(),
                world_core::job_content::rules_for(cp.career).unwrap(),
            )
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt(cp.career)
        }
        .unwrap();
        cp.inventory.add(Scroll::CureII.item(), 1);
        cp.health.hp = 17;
        cp.magic.mana = world_core::resources::caps(cp.career).mp;
        play.restore(cp.clone(), SOUTHERN_SAN_DORIA).unwrap();
        if play.paused {
            play.toggle_pause();
        }
        play.debug_tools = false;
        play.key(KeyCode::KeyK, false);
        let shown = play.game_modal().unwrap();
        assert!(
            matches!(&shown,Modal::Career{spells,..} if spells.len()==29 + world_core::dark_magic::Spell::EVERY.len())
        );
        assert!(!play.modal_input(&shown, Hit::ChooseSpell(148)));
        assert!(play.modal_input(&shown, Hit::ChooseSpell(Spell::CureII as u16)));
        // Spell rows start after the twenty job rows.
        assert_eq!(
            play.career_choice,
            Some(PlayState::MAGIC_BASE + 2),
            "spell band follows the roster band"
        );
        let selected = play.game_modal().unwrap();
        assert!(!play.modal_input(&selected, Hit::CastSpell(Spell::CureII as u16)));
        assert!(play.modal_input(&selected, Hit::LearnSpell(Spell::CureII as u16)));
        assert!(play.real_magic.knows(play.career, Spell::CureII));
        assert_eq!(play.inventory.count(Scroll::CureII.item()), 0);
        let learned = play.game_modal().unwrap();
        assert!(play.modal_input(&learned, Hit::CastSpell(Spell::CureII as u16)));
        assert!(play.career_choice.is_none());
        assert_eq!(play.real_magic.cast().unwrap().spell, Spell::CureII);
        play.key(KeyCode::KeyK, false);
        play.key(KeyCode::PageDown, false);
        assert_eq!(play.career_choice, Some(5));
        for _ in 0..play.magic_row_count() {
            play.key(KeyCode::PageDown, false);
        }
        assert_eq!(
            play.career_choice,
            Some(PlayState::MAGIC_BASE + play.magic_row_count() - 1),
            "paging stops at the last spell row"
        );
        let last = play.game_modal().unwrap();
        assert!(matches!(&last, Modal::Career { selected: 1011, .. }));
        assert!(play.modal_input(&last, Hit::ChooseSpell(Spell::ThunderIV as u16)));
        let late = play.game_modal().unwrap();
        assert!(
            matches!(&late,Modal::Career{spells,..} if spells.iter().find(|s|s.id==167).unwrap().cast_blocker.is_some())
        );
        // Upgrade the same fixture: real modal hits select a typed ally target.
        use world_core::{
            party::Member,
            party_battle::{Order, State as PartyBattle},
        };
        let mut cp = play.snapshot(SOUTHERN_SAN_DORIA);
        cp.real_magic.interrupt();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt_party(cp.career)
        }
        .unwrap();
        cp.inventory.add(Scroll::Cure.item(), 1);
        {
            let cp = cp.data_mut();
            cp.real_magic
                .learn_scroll(&mut cp.career, &mut cp.inventory, Scroll::Cure, cp.journey)
        }
        .unwrap();
        cp.career.recruit_companion(Member::SanDoriaHealer).unwrap();
        cp.career
            .recruit_companion(Member::SanDoriaGuardian)
            .unwrap();
        cp.career
            .invite_companion(Member::SanDoriaGuardian)
            .unwrap();
        cp.party_battle = PartyBattle::adopt(cp.career).unwrap();
        cp.party_battle.adopt_shared_spells().unwrap();
        cp.party_battle.set_order(Order::Hold);
        cp.party_battle.hurt(Member::SanDoriaGuardian, 20);
        cp.magic.mana = world_core::resources::caps(cp.career).mp;
        play.restore(cp.clone(), SOUTHERN_SAN_DORIA).unwrap();
        // A restored menu can exist before companion placement; no panic or cast.
        play.career_choice = Some(0);
        let shown = play.game_modal().unwrap();
        assert!(
            matches!(&shown, Modal::Career {spells, targets,..} if spells.len()==36 + world_core::dark_magic::Spell::EVERY.len() && targets.len()==2)
        );
        assert!(play.modal_input(&shown, Hit::MagicTarget(true)));
        assert_eq!(play.magic_friend(), Some(Member::SanDoriaGuardian));
        assert!(!play.modal_input(&shown, Hit::MagicTarget(false))); // stale modal
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::MagicTarget(false)));
        assert_eq!(play.magic_friend(), None);
        play.key(KeyCode::ArrowRight, false);
        assert_eq!(play.magic_friend(), Some(Member::SanDoriaGuardian));
        play.update(Vec2::ZERO, 1. / 60.);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::CastSpell(Spell::Cure as u16)));
        assert_eq!(
            play.real_magic.cast().unwrap().friend,
            Some(Member::SanDoriaGuardian)
        );
        // Stale selection after dismissal falls back to self, including display.
        let mut cp = play.snapshot(SOUTHERN_SAN_DORIA);
        cp.real_magic.interrupt();
        cp.career
            .dismiss_companion(Member::SanDoriaGuardian)
            .unwrap();
        play.restore(cp.clone(), SOUTHERN_SAN_DORIA).unwrap();
        play.career_choice = Some(0);
        assert_eq!(play.magic_friend(), None);
        assert!(
            matches!(play.game_modal().unwrap(), Modal::Career {selected_target:0, targets,..} if targets.len()==1)
        );
        // Upgrade the same live adapter to the keyed support catalog.
        let mut cp = play.snapshot(SOUTHERN_SAN_DORIA);
        cp.party_battle.adopt_tiered_magic().unwrap();
        {
            let cp = cp.data_mut();
            cp.inventory.enable_loadout(cp.career, cp.journey)
        }
        .unwrap();
        {
            let cp = cp.data_mut();
            cp.career.award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(48)
                    .unwrap(),
                world_core::job_content::rules_for(cp.career).unwrap(),
            )
        }
        .unwrap();
        cp.tactical = world_core::tactical::Tactical::start(cp.career).unwrap();
        {
            let cp = cp.data_mut();

            cp.tactical.adopt_melee(cp.career, [0; 4])
        }
        .unwrap();
        cp.sword_study = world_core::sword_study::Study::from_skill_projection(0);
        cp.staff_study = world_core::staff_study::Study::from_skill_projection(0);
        cp.dagger_study = world_core::dagger_study::Study::from_skill_projection(0);
        cp.hand_study = world_core::hand_study::Study::from_skill_projection(0);
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt_support(cp.career)
        }
        .unwrap();
        cp.inventory.add(Scroll::Protect.item(), 1);
        cp.inventory.add(Scroll::Haste.item(), 1);
        play.restore(cp.clone(), SOUTHERN_SAN_DORIA).unwrap();
        play.career_choice = Some(0);
        let shown = play.game_modal().unwrap();
        assert!(
            matches!(&shown,Modal::Career{spells,..} if spells.len()==63 + world_core::dark_magic::Spell::EVERY.len())
        );
        assert!(play.modal_input(&shown, Hit::ChooseSpell(Spell::Protect as u16)));
        let selected = play.game_modal().unwrap();
        assert!(play.modal_input(&selected, Hit::LearnSpell(Spell::Protect as u16)));
        let learned = play.game_modal().unwrap();
        assert!(play.modal_input(&learned, Hit::CastSpell(Spell::Protect as u16)));
        for _ in 0..60 {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        assert_eq!(play.real_magic.effects.power(0, 0), 10);
        play.key(KeyCode::KeyK, false);
        let shown = play.game_modal().unwrap();
        play.modal_input(&shown, Hit::ChooseSpell(Spell::Protect as u16));
        let shown = play.game_modal().unwrap();
        assert!(
            matches!(&shown,Modal::Career{spells,..} if spells.iter().find(|s|s.id==43).unwrap().details[2].contains("Protect 1800s"))
        );
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ChooseSpell(Spell::Haste as u16)));
        let selected = play.game_modal().unwrap();
        assert!(play.modal_input(&selected, Hit::LearnSpell(Spell::Haste as u16)));
        assert_eq!(play.inventory.count(Scroll::Haste.item()), 0);
        let learned = play.game_modal().unwrap();
        assert!(play.modal_input(&learned, Hit::CastSpell(Spell::Haste as u16)));
        for _ in 0..u32::from(world_core::support_magic::definition(Spell::Haste).casting_ticks) {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        assert_eq!(play.real_magic.effects.haste_percent(0), 15);
        play.key(KeyCode::KeyK, false);
        for _ in 0..20 {
            play.key(KeyCode::PageDown, false);
        }
        assert!(match play.game_modal() {
            Some(Modal::Career {
                selected, spells, ..
            }) => {
                spells.iter().any(|spell| spell.id == selected)
            }
            _ => false,
        });
        // Content capability is supplied before creation; adoption exposes typed
        // controls while preserving the base spell-presentation ordering.
        let mut cp = play.snapshot(SOUTHERN_SAN_DORIA);
        {
            let cp = cp.data_mut();

            cp.tactical.abilities.adopt(cp.career, true)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt_control(cp.career, true)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt_additional(cp.career, true)
        }
        .unwrap();
        cp.party_battle.adopt_additional().unwrap();
        {
            let cp = cp.data_mut();

            cp.afflictions.adopt(cp.career, true)
        }
        .unwrap();
        cp.inventory.add(Scroll::Bind.item(), 1);
        play.restore(cp.clone(), SOUTHERN_SAN_DORIA).unwrap();
        let controls = play.game_modal().unwrap();
        let control_spell_count = match &controls {
            Modal::Career { spells, .. } => spells.len(),
            _ => 0,
        };
        assert!(
            matches!(&controls,Modal::Career{spells,..} if spells.iter().any(|spell| spell.id == Spell::Repose as u16)),
            "control spell panel count {control_spell_count}"
        );
        assert_eq!(
            control_spell_count,
            // re801: the frozen 208 slots, then the expansion spells.
            world_core::spellbook::Spell::SHARED.len() + world_core::dark_magic::Spell::EVERY.len()
        );
        assert!(
            matches!(&controls, Modal::Career { spells, .. } if world_core::elemental_area_magic::SPELLS.iter().all(|s| spells.iter().any(|row| row.id == *s as u16 && row.label == s.definition().label)))
        );
        assert!(matches!(&controls, Modal::Career { spells, .. }
            if spells.iter().any(|spell| spell.id == Spell::ParalyzeII as u16
                && spell.label == "Paralyze II")));
        assert!(matches!(&controls, Modal::Career { spells, .. }
            if spells.iter().any(|spell| spell.id == Spell::Stun as u16)));
        assert!(matches!(&controls,Modal::Career{spells,..}
        if [Spell::Banishga, Spell::BanishgaII, Spell::Blink].iter().all(|spell| spells.iter().any(|row| {
            row.id == *spell as u16 && row.label == spell.definition().label
        })) && spells.iter().any(|row| {
            row.id == Spell::Sacrifice as u16 && row.label == "Sacrifice"
        })));
        assert!(play.modal_input(&controls, Hit::ChooseSpell(Spell::Bind as u16)));
        let selected = play.game_modal().unwrap();
        assert!(play.modal_input(&selected, Hit::LearnSpell(Spell::Bind as u16)));
        assert_eq!(play.inventory.count(Scroll::Bind.item()), 0);
        let learned = play.game_modal().unwrap();
        assert!(
            matches!(&learned,Modal::Career{spells,..} if spells.iter().find(|s|s.id==258).unwrap().details[2].contains("No active effect"))
        );
        assert!(!play.modal_input(&learned, Hit::CastSpell(Spell::Bind as u16)));
        assert!(play.modal_input(&learned, Hit::ChooseSpell(Spell::SleepII as u16)));
        let unavailable = play.game_modal().unwrap();
        assert!(!play.modal_input(&unavailable, Hit::LearnSpell(Spell::SleepII as u16)));
        play.key(KeyCode::KeyK, false);
        assert!(play.command(world_core::authority::Command::SelectJob(Job::Warrior)));
        assert_eq!(play.real_magic.effects, Default::default());
        let mut cp = play.snapshot(SOUTHERN_SAN_DORIA);
        {
            let cp = cp.data_mut();
            cp.career.award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(50)
                    .unwrap(),
                world_core::job_content::rules_for(cp.career).unwrap(),
            )
        }
        .unwrap();
        {
            let cp = cp.data_mut();
            cp.party_battle.reconcile_level(cp.career)
        };
        {
            let cp = cp.data_mut();

            cp.tactical.abilities.adopt(cp.career, true)
        }
        .unwrap();
        play.restore(cp.clone(), SOUTHERN_SAN_DORIA).unwrap();
        play.key(KeyCode::KeyK, false);
        let career = play.game_modal().unwrap();
        assert!(play.modal_input(&career, Hit::CareerAbilities));
        let abilities = play.game_modal().unwrap();
        // The earned Provoke row joins the legacy service catalogue. Opening
        // this panel may preselect it; using Berserk below requires selection.
        let Modal::Abilities { selected, rows } = &abilities else {
            panic!("abilities modal missing: {abilities:?}");
        };
        assert!(
            rows.iter().any(|row| row.id == *selected),
            "selected row absent: {selected}"
        );
        assert_eq!(
            rows.len(),
            38 + world_core::puppetmaster_rewards::Component::ALL.len(),
            "unexpected WAR service catalogue: {rows:?}"
        );
        assert_eq!(
            rows.iter()
                .map(|row| row.id)
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            rows.len(),
            "visible ability IDs must remain distinct: {rows:?}"
        );
        let row = |id| {
            rows.iter()
                .find(|row| row.id == id)
                .unwrap_or_else(|| panic!("missing ability row{id}: {rows:?}"))
        };
        assert_eq!(
            row(8000).label,
            "Provoke",
            "earned WAR action is part of this catalogue"
        );
        for component in world_core::puppetmaster_rewards::Component::ALL {
            row(1243 + component as u16);
        }
        for (ability, detail) in [
            (
                world_core::job_abilities::Ability::Chakra,
                "Instant | Recast 300s",
            ),
            (
                world_core::job_abilities::Ability::Convert,
                "Instant | Recast 600s",
            ),
            (
                world_core::job_abilities::Ability::DivineSeal,
                "Duration 60s | Recast 600s",
            ),
            (
                world_core::job_abilities::Ability::ChiBlast,
                "Instant | Recast 180s",
            ),
        ] {
            let row = row(ability as u16);
            assert!(
                row.blocker.is_some(),
                "wrong-job action must be blocked: {row:?}"
            );
            assert!(
                row.details.iter().any(|line| line == detail),
                "missing {detail}: {row:?}"
            );
        }
        assert!(row(world_core::job_abilities::Ability::Chakra as u16)
            .details
            .iter()
            .any(|line| line.starts_with("Heal basis: cap/4 =")
                && line.ends_with("HP (attribute pack not adopted)")));
        let boost = row(world_core::job_abilities::Ability::Boost as u16);
        assert!(
            boost.blocker.is_some()
                && boost
                    .details
                    .iter()
                    .any(|line| line.starts_with("Stored punches: 0 of 3")),
            "incorrect Boost preview: {boost:?}"
        );
        let counter = row(world_core::job_abilities::Ability::Counterstance as u16);
        assert!(
            counter.blocker.is_some()
                && counter
                    .details
                    .iter()
                    .any(|line| line.starts_with("Duration 300s | Recast 300s")),
            "incorrect Counterstance preview: {counter:?}"
        );
        assert!(row(u16::from(world_core::steal::MENU_ID)).blocker.is_some());
        for prefix in [
            "General DEX merit:",
            "General AGI merit:",
            "General INT merit:",
            "General MND merit:",
            "General CHR merit:",
        ] {
            let merit = rows
                .iter()
                .find(|row| row.label.starts_with(prefix))
                .unwrap_or_else(|| panic!("missing {prefix}: {rows:?}"));
            assert!(
                merit.blocker.is_some(),
                "level50 merit spend must be blocked: {merit:?}"
            );
        }
        for (prefix, detail) in [
            ("Group-1 Evasion merit: 0/4", "Evasion skill bonus +0"),
            ("Group-1 HP merit: 0/8", "maximum HP bonus +0"),
            ("Group-1 MP merit: 0/8", "maximum MP bonus +0"),
            (
                "Group-1 Enhancing Magic merit: 0/8",
                "player Stoneskin Enhancing skill bonus +0",
            ),
            (
                "Group-1 Enfeebling Magic merit: 0/8",
                "player enfeebling spell resist chance +0%",
            ),
            (
                "Group-1 Elemental Magic merit: 0/8",
                "player elemental magic attack bonus +0%",
            ),
            (
                "Group-1 Healing Magic merit: 0/8",
                "direct player healing potency +0%",
            ),
            (
                "Group-1 Divine Magic merit: 0/8",
                "player Banish/Holy magic attack bonus +0%",
            ),
        ] {
            let merit = rows
                .iter()
                .find(|row| row.label.starts_with(prefix))
                .unwrap_or_else(|| panic!("missing {prefix}: {rows:?}"));
            assert!(
                merit.blocker.is_some(),
                "level50 merit spend must be blocked: {merit:?}"
            );
            assert!(
                merit.details.iter().any(|line| line.contains(detail)),
                "missing {detail}: {merit:?}"
            );
        }
        assert!(play.modal_input(&abilities, Hit::ChooseAbility(1)));
        let abilities = play.game_modal().unwrap();
        let _ = play.take_ability_uses();
        assert!(play.modal_input(&abilities, Hit::UseAbility(1)));
        assert_eq!(play.tactical.abilities.physical(0, 100), 125);
        // re711: the accepted use queues Berserk's owned presentation by
        // its owned client id, on the user, at the accepted tick.
        let uses = play.take_ability_uses();
        assert_eq!(uses.len(), 1);
        assert_eq!((uses[0].client, uses[0].target), (31, None));
        assert_eq!(uses[0].tick, play.clock.ticks());
        assert!(!play.modal_input(&abilities, Hit::UseAbility(1))); // host rejects stale ready view
        assert!(
            play.take_ability_uses().is_empty(),
            "a refused use presents nothing"
        );
        let active = play.game_modal().unwrap();
        assert!(play.modal_input(&active, Hit::CancelAbility(1)));
        assert_eq!(
            play.tactical
                .abilities
                .remaining(0, world_core::job_abilities::Ability::Berserk),
            0
        );
        let removed = play.game_modal().unwrap();
        assert!(play.modal_input(&removed, Hit::AbilitiesClose));
        assert!(matches!(play.game_modal(), Some(Modal::Career { .. })));
        let mut cp = play.snapshot(SOUTHERN_SAN_DORIA);
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt_control(cp.career, true)
        }
        .unwrap();
        cp.royal_mission.adopt(true, true).unwrap();
        {
            let cp = cp.data_mut();

            cp.special.adopt(cp.career, true)
        }
        .unwrap();
        play.restore(cp.clone(), SOUTHERN_SAN_DORIA).unwrap();
        let career = play.game_modal().unwrap();
        assert!(play.modal_input(&career, Hit::CareerAbilities));
        let all = play.game_modal().unwrap();
        // Eleven job actions, Steal, the three party rows, Holy and six special
        // abilities share the paged menu, beside the support-pack and
        // merit-weapon-skill and general-merit rows and the four WAR group-2
        // merit rows of the JAB7 packs plus the eight shared Group-1 rows
        // and the earned Provoke action.
        let Modal::Abilities { rows, .. } = &all else {
            panic!("expanded abilities modal missing: {all:?}");
        };
        assert_eq!(
            rows.len(),
            44 + world_core::puppetmaster_rewards::Component::ALL.len(),
            "expanded WAR catalogue includes earned Provoke: {rows:?}"
        );
        assert_eq!(
            rows.iter()
                .map(|row| row.id)
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            rows.len(),
            "expanded visible ability IDs must remain distinct: {rows:?}"
        );
        assert!(play.modal_input(&all, Hit::AbilitiesPage(true)));
        let all = play.game_modal().unwrap();
        let mighty = world_core::special_abilities::Ability::MightyStrikes;
        assert!(play.modal_input(&all, Hit::ChooseAbility(u16::from(mighty.menu_id()))));
        let selected = play.game_modal().unwrap();
        assert!(play.modal_input(&selected, Hit::UseAbility(u16::from(mighty.menu_id()))));
        assert_eq!(play.special.actor(0).active(), Some(mighty));
        assert!(!play.modal_input(&selected, Hit::UseAbility(u16::from(mighty.menu_id()))));
        assert!(!play.modal_input(&selected, Hit::CancelAbility(u16::from(mighty.menu_id()))));
        let shown = play.game_modal().unwrap();
        let last = match &shown {
            Modal::Abilities { rows, .. } => rows.last().expect("paged rows").id,
            _ => panic!("abilities modal missing"),
        };
        let blocked = match &shown {
            Modal::Abilities { rows, .. } => rows.last().expect("paged rows").blocker.is_some(),
            _ => unreachable!(),
        };
        assert!(play.modal_input(&shown, Hit::AbilitiesPage(true)));
        // Paging past the final block clamps onto a listed row of the last page.
        let clamped = play.ability_choice.unwrap();
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ChooseAbility(clamped)));
        assert_eq!(play.ability_choice, Some(clamped));
        if blocked && clamped == last {
            assert!(!play.modal_input(&play.game_modal().unwrap(), Hit::UseAbility(last)));
        }
    }
    #[test]
    fn campaign_job_panel_uses_host_readiness_and_rejects_stale_or_forged_hits() {
        use ui::game::{Hit, Modal};
        use world_core::{
            area::{Binding, Definition},
            campaign::{Campaign, INITIAL_HOME, SOUTHERN_SAN_DORIA},
            jobs::{Career, Job},
        };
        let authority = Authority::new_area(
            CollisionWorld::new([
                [[-130., 0., -70.], [-90., 0., -30.], [-90., 0., -70.]],
                [[-130., 0., -70.], [-130., 0., -30.], [-90., 0., -30.]],
            ]),
            Vec2::new(-110., -49.),
            SOUTHERN_SAN_DORIA,
            std::sync::Arc::new(
                Definition::new_with_spawn(
                    Binding {
                        scene: SOUTHERN_SAN_DORIA,
                        area_ordinal: 230,
                        entity_slot: 6950,
                        entity_source: 91,
                        area_source: 92,
                    },
                    vec![],
                    INITIAL_HOME.into(),
                )
                .unwrap(),
            ),
        )
        .unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        let mut cp = play.snapshot(SOUTHERN_SAN_DORIA);
        cp.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        cp.magic.mana = 0;
        play.restore(cp.clone(), SOUTHERN_SAN_DORIA).unwrap();
        if play.paused {
            play.toggle_pause();
        }
        play.debug_tools = false;
        play.key(KeyCode::KeyK, false);
        let shown = play.game_modal().unwrap();
        // Past the roster is forged; inside it is a real row, gated or not.
        assert!(!play.modal_input(
            &shown,
            Hit::ChooseJob(world_core::jobs::Job::ROSTER.len() as u8)
        ));
        assert!(!play.modal_input(&shown, Hit::ChangeJob(2)));
        assert!(play.modal_input(&shown, Hit::ChooseJob(2)));
        assert!(
            !play.modal_input(&shown, Hit::ChangeJob(2)),
            "stale selection"
        );
        // An unavailable job is a real, listed row whose change is refused by the
        // authored access gate, not by being absent from the roster.
        let gated = world_core::jobs::Job::Bard;
        let row = world_core::jobs::Job::ROSTER
            .iter()
            .position(|job| *job == gated)
            .unwrap() as u8;
        // A fresh panel: the hit guard rejects a stale modal.
        let fresh_panel = play.game_modal().unwrap();
        assert!(play.modal_input(&fresh_panel, Hit::ChooseJob(row)));
        let picked = play.game_modal().unwrap();
        assert!(
            !play.modal_input(&picked, Hit::ChangeJob(row)),
            "a job with no authored content must not be selectable"
        );
        // Completed packs change the actual job through the same command path.
        for job in [Job::Paladin, Job::Beastmaster, Job::Dragoon, Job::Summoner] {
            let row = Job::ROSTER.iter().position(|j| *j == job).unwrap() as u8;
            let panel = play.game_modal().unwrap();
            assert!(play.modal_input(&panel, Hit::ChooseJob(row)));
            let ready = play.game_modal().unwrap();
            assert!(
                play.modal_input(&ready, Hit::ChangeJob(row)),
                "{job:?} must be selectable at the station"
            );
            assert_eq!(play.career.main(), Some(job));
        }
        // Return the panel to the shipped job the rest of this test drives.
        let back = play.game_modal().unwrap();
        assert!(play.modal_input(&back, Hit::ChooseJob(2)));
        let selected = play.game_modal().unwrap();
        assert!(
            matches!(&selected, Modal::Career {selected: 0, jobs: Some(j), ..} if j.selected == Some(2) && j.blocker.is_none())
        );
        assert!(play.modal_input(&selected, Hit::ChangeJob(2)));
        assert_eq!(play.career.main(), Some(Job::WhiteMage));
        assert_eq!(play.magic.mana, 0, "job changes cannot refill MP");
        assert!(
            !play.modal_input(&selected, Hit::ChangeJob(2)),
            "stale successful action"
        );
        let already = play.game_modal().unwrap();
        assert!(!play.modal_input(&already, Hit::ChangeJob(2)));
        play.key(KeyCode::ArrowDown, false);
        assert_eq!(play.career_choice, Some(5));
        play.toggle_pause();
        let blocked = play.game_modal().unwrap();
        assert!(
            matches!(&blocked, Modal::Career {jobs: Some(j), ..} if j.blocker.as_deref() == Some("Paused"))
        );
        assert!(!play.modal_input(&blocked, Hit::ChangeJob(3)));
        play.toggle_pause();
        // With the job quests on, a job still to earn is grey and neither the
        // pointer nor the keys choose it, as main job or support job.
        play.set_session_rules(world_core::session_rules::Rules::default().with_job_quests(true));
        let shown = play.game_modal().unwrap();
        let bard = Job::ROSTER.iter().position(|j| *j == Job::Bard).unwrap() as u8;
        let Modal::Career { jobs: Some(j), .. } = &shown else {
            panic!("no job list");
        };
        assert!(j.locked.contains(&bard) && !j.locked.contains(&2));
        assert!(!play.modal_input(&shown, Hit::ChooseJob(bard)));
        assert!(play.support_selection_blocker(Some(Job::Bard)).is_some());
        for key in [
            KeyCode::ArrowDown,
            KeyCode::PageDown,
            KeyCode::PageUp,
            KeyCode::ArrowUp,
        ] {
            for _ in 0..30 {
                play.key(key, false);
                let at = play.career_choice.unwrap();
                assert!(!play.choice_locked(at), "{key:?} chose row {at}");
            }
        }
        play.set_session_rules(Default::default());
        play.key(KeyCode::Escape, false);
        play.key(KeyCode::KeyI, false);
        let inventory = play.game_modal().unwrap();
        assert!(play.modal_input(&inventory, Hit::InventoryStorage));
        let storage = play.game_modal().unwrap();
        assert!(matches!(
            &storage,
            Modal::Storage {
                deposit: true,
                owned: 3,
                quantity: 1,
                blocker: None,
                ..
            }
        ));
        assert!(!play.modal_input(&storage, Hit::StorageChoose(999999)));
        let mut hud = ui::hud::SceneHud::new(crate::load_font().unwrap()).unwrap();
        for (screen, dpi) in [((1280, 720), 1.), ((640, 480), 1.), ((320, 240), 2.)] {
            let model = play.game_ui_model("StorageTest");
            hud.update_game(model.clone(), screen, dpi).unwrap();
            for hit in [
                Hit::StorageTab(true),
                Hit::StorageTab(false),
                Hit::StorageTransfer,
                Hit::StorageQuantity(true),
                Hit::StorageAll,
                Hit::StorageClose,
            ] {
                let point = hud
                    .modal_hit_center(hit)
                    .expect("reachable storage control");
                assert_eq!(
                    hud.modal_hit(point, screen, dpi),
                    Some((model.modal.clone().unwrap(), hit))
                );
            }
        }
        assert!(play.modal_input(&storage, Hit::StorageAll));
        let all = play.game_modal().unwrap();
        assert!(
            !play.modal_input(&storage, Hit::StorageTransfer),
            "stale quantity"
        );
        assert!(play.modal_input(&all, Hit::StorageTransfer));
        assert_eq!(
            play.inventory
                .count(world_core::inventory::Item::TrainingSalve),
            0
        );
        assert_eq!(
            play.stored_count(world_core::inventory::Item::TrainingSalve),
            3
        );
        assert!(
            !play.modal_input(&all, Hit::StorageTransfer),
            "stale source stack"
        );
        let empty = play.game_modal().unwrap();
        assert!(play.modal_input(&empty, Hit::StorageTab(false)));
        let withdraw = play.game_modal().unwrap();
        assert!(play.modal_input(&withdraw, Hit::StorageTransfer));
        assert_eq!(
            play.inventory
                .count(world_core::inventory::Item::TrainingSalve),
            1
        );
        assert_eq!(
            play.stored_count(world_core::inventory::Item::TrainingSalve),
            2
        );
        play.key(KeyCode::Escape, false);
        assert!(matches!(play.game_modal(), Some(Modal::Inventory { .. })));
        // A field character can read job progress but cannot use the station.
        let mut field = menu_play(Job::Warrior);
        let mut cp = field.snapshot(42);
        cp.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        field.restore(cp.clone(), 42).unwrap();
        if field.paused {
            field.toggle_pause();
        }
        field.key(KeyCode::KeyK, false);
        let shown = field.game_modal().unwrap();
        assert!(field.modal_input(&shown, Hit::ChooseJob(2)));
        let blocked = field.game_modal().unwrap();
        assert!(
            matches!(&blocked, Modal::Career {jobs: Some(j), ..} if j.blocker.as_deref() == Some("Visit the San d'Oria home job station"))
        );
        let before = field.snapshot(42);
        assert!(!field.modal_input(&blocked, Hit::ChangeJob(2)));
        field.key(KeyCode::Enter, false);
        assert_eq!(field.snapshot(42), before);
    }

    #[test]
    fn support_menu_uses_host_unlock_and_station_rules_without_refilling_resources() {
        use ui::game::{Hit, Modal};
        use world_core::{
            area::{Binding, Definition},
            campaign::{Campaign, INITIAL_HOME, SOUTHERN_SAN_DORIA},
            jobs::{Career, Job},
        };
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: SOUTHERN_SAN_DORIA,
                    area_ordinal: 230,
                    entity_slot: 6950,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![],
                INITIAL_HOME.into(),
            )
            .unwrap(),
        );
        let authority = Authority::new_area(
            CollisionWorld::new([
                [[-130., 0., -70.], [-90., 0., -30.], [-90., 0., -70.]],
                [[-130., 0., -70.], [-130., 0., -30.], [-90., 0., -30.]],
            ]),
            Vec2::new(-110., -49.),
            SOUTHERN_SAN_DORIA,
            area,
        )
        .unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        let mut cp = play.snapshot(SOUTHERN_SAN_DORIA);
        cp.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        cp.magic.mana = 0;
        play.restore(cp.clone(), SOUTHERN_SAN_DORIA).unwrap();
        if play.paused {
            play.toggle_pause();
        }
        play.debug_tools = false;
        play.key(KeyCode::KeyK, false);
        let main = play.game_modal().unwrap();
        assert!(play.modal_input(&main, Hit::SupportMode(true)));
        assert!(
            !play.modal_input(&main, Hit::ChooseJob(2)),
            "obsolete main-mode frame"
        );
        let locked = play.game_modal().unwrap();
        assert!(
            matches!(&locked, Modal::Career{jobs:Some(j), ..} if j.support_mode && j.blocker.as_deref()==Some("Complete Elder Memories in Selbina at level18"))
        );
        let before = play.snapshot(SOUTHERN_SAN_DORIA);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.snapshot(SOUTHERN_SAN_DORIA), before);
        // A bounded fixture represents a completed quest, not a leveling run.
        {
            let cp = cp.data_mut();
            cp.career.award(
                39750,
                world_core::job_content::rules_for(cp.career).unwrap(),
            )
        }
        .unwrap();
        assert!(cp.career.accept_elder_memories().unwrap());
        for item in world_core::support_job::ITEMS {
            assert!(cp.inventory.add(item, 1));
            assert_eq!(
                {
                    let cp = cp.data_mut();
                    cp.career.trade_elder_memories(&mut cp.inventory)
                },
                Some(item)
            );
        }
        assert!(cp.career.observe_support_zone());
        play.key(KeyCode::Escape, false);
        play.restore(cp.clone(), SOUTHERN_SAN_DORIA).unwrap();
        if play.paused {
            play.toggle_pause();
        }
        play.key(KeyCode::KeyK, false);
        play.key(KeyCode::Tab, false);
        let support = play.game_modal().unwrap();
        assert!(play.modal_input(&support, Hit::ChooseJob(2)));
        let selected = play.game_modal().unwrap();
        assert!(!play.modal_input(&support, Hit::ChangeJob(2)));
        assert!(play.modal_input(&selected, Hit::ChangeJob(2)));
        assert_eq!(play.career.main(), Some(Job::Warrior));
        assert_eq!(play.career.support().selected(), Some(Job::WhiteMage));
        assert_eq!(play.magic.mana, 0);
        assert!(world_core::resources::caps(play.career).mp > 0);
        assert!(
            !play.modal_input(&selected, Hit::ChangeJob(2)),
            "successful selection cannot replay"
        );
        // Completed support jobs survive the actual host snapshot/restore path.
        for job in [Job::Paladin, Job::Beastmaster, Job::Dragoon, Job::Summoner] {
            let row = Job::ROSTER.iter().position(|j| *j == job).unwrap() as u8;
            let shown = play.game_modal().unwrap();
            assert!(play.modal_input(&shown, Hit::ChooseJob(row)));
            let shown = play.game_modal().unwrap();
            assert!(play.modal_input(&shown, Hit::ChangeJob(row)));
            assert_eq!(play.career.support().selected(), Some(job));
            let saved = play.snapshot(SOUTHERN_SAN_DORIA);
            play.restore(saved.clone(), SOUTHERN_SAN_DORIA).unwrap();
            if play.paused {
                play.toggle_pause();
            }
            assert_eq!(play.career.support().selected(), Some(job));
            play.career_choice = Some(PlayState::JOB_BASE);
            play.support_menu = true;
        }
        play.career_choice = Some(PlayState::JOB_BASE);
        play.support_menu = true;
        let gated = Job::ROSTER
            .iter()
            .position(|job| *job == Job::Puppetmaster)
            .unwrap() as u8;
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ChooseJob(gated)));
        let shown = play.game_modal().unwrap();
        assert!(
            matches!(&shown, Modal::Career { jobs:Some(j), .. } if j.blocker.as_ref().is_some_and(|reason| reason.contains("Puppetmaster")))
        );
        assert!(!play.modal_input(&shown, Hit::ChangeJob(gated)));
        // Arrow navigation reaches the whole roster and all spells, including
        // the job/spell boundary; it no longer clamps at the old six-job band.
        for _ in 0..(play.magic_row_count() + Job::ROSTER.len() + 5) {
            play.key(KeyCode::ArrowDown, false);
        }
        assert_eq!(
            play.career_choice,
            Some((PlayState::MAGIC_BASE + play.magic_row_count()).saturating_sub(1))
        );
        play.career_choice = Some(PlayState::MAGIC_BASE - 1);
        play.key(KeyCode::ArrowDown, false);
        if !play.real_magic.spells().is_empty() {
            assert_eq!(play.career_choice, Some(PlayState::MAGIC_BASE));
        }
        let mut hud = ui::hud::SceneHud::new(crate::load_font().unwrap()).unwrap();
        hud.set_ui_art(crate::load_ui_art().unwrap());
        hud.set_window_skin(crate::load_ui_skin().unwrap());
        for (screen, dpi) in [((1280, 720), 1.), ((640, 480), 1.), ((320, 240), 2.)] {
            let model = play.game_ui_model("SupportFixture");
            hud.update_game(model.clone(), screen, dpi).unwrap();
            for hit in [Hit::SupportMode(false), Hit::ClearSupport, Hit::CareerClose] {
                let point = hud
                    .modal_hit_center(hit)
                    .expect("reachable support control");
                assert_eq!(
                    hud.modal_hit(point, screen, dpi),
                    Some((model.modal.clone().unwrap(), hit))
                );
            }
        }
        if let Some(path) = std::env::var_os("FFXI_SUPPORT_CAPTURE") {
            let canvas = hud
                .update_game(play.game_ui_model("SupportFixture"), (1280, 720), 1.)
                .unwrap();
            renderer::offscreen::OffscreenFrame {
                width: canvas.width,
                height: canvas.height,
                bytes_per_row: canvas.width * 4,
                pixels: canvas.pixels.clone(),
            }
            .write_png(std::path::Path::new(&path))
            .unwrap();
        }
        let selected = play.game_modal().unwrap();
        assert!(play.modal_input(&selected, Hit::ClearSupport));
        assert_eq!(play.career.support().selected(), None);
        assert!(!play.modal_input(&selected, Hit::ClearSupport));
    }

    #[test]
    fn game_magic_panel_has_exact_job_scroll_readiness_and_typed_learning() {
        use ui::game::{Hit, Modal};
        use world_core::{inventory::Item, jobs::Job};
        for job in Job::ALL {
            let mut play = menu_play(job);
            let before = play.snapshot(42);
            play.key(KeyCode::KeyK, false);
            let shown = play.game_modal().unwrap();
            let Modal::Career {
                selected,
                spells,
                progress,
                ..
            } = &shown
            else {
                panic!("career panel");
            };
            assert_eq!(*selected, 1);
            assert_eq!(progress.len(), world_core::jobs::Job::ROSTER.len());
            // Every roster job is listed; a gated one says so and an enabled one
            // never does.
            for job in world_core::jobs::Job::ROSTER {
                assert!(
                    progress.iter().any(|line| line.contains(job.label())),
                    "{job:?} must be listed"
                );
                let marked = progress
                    .iter()
                    .any(|line| line.contains(job.label()) && line.contains("unavailable"));
                assert_eq!(
                    marked,
                    !world_core::job_access::enabled(job),
                    "{job:?} unavailability marker"
                );
            }
            assert!(progress
                .iter()
                .any(|s| s.starts_with(&format!("* {}", job.label()))));
            assert_eq!(spells[0].blocker.is_none(), job == Job::WhiteMage);
            assert_eq!(spells[1].blocker.is_none(), job == Job::BlackMage);
            assert_eq!(play.snapshot(42), before, "read-only projection");
            assert!(!play.modal_input(&shown, Hit::ChooseSpell(999)));
            assert!(
                !play.modal_input(&shown, Hit::LearnSpell(159)),
                "wrong selected spell"
            );
            assert!(
                !play.modal_input(&shown, Hit::PauseChoice(0)),
                "wrong panel"
            );
            assert!(play.modal_input(&shown, Hit::ChooseSpell(159)));
            assert!(
                !play.modal_input(&shown, Hit::LearnSpell(1)),
                "stale selection"
            );
            let stone = play.game_modal().unwrap();
            if job == Job::BlackMage {
                assert!(play.modal_input(&stone, Hit::LearnSpell(159)));
                assert_eq!(play.inventory.count(Item::StoneScroll), 1);
                assert!(
                    !play.modal_input(&stone, Hit::LearnSpell(159)),
                    "stale learned state"
                );
            } else {
                assert!(!play.modal_input(&stone, Hit::LearnSpell(159)));
                assert_eq!(play.snapshot(42), before);
            }
            let shown = play.game_modal().unwrap();
            assert!(play.modal_input(&shown, Hit::ChooseSpell(1)));
            let cure = play.game_modal().unwrap();
            if job == Job::WhiteMage {
                assert!(play.modal_input(&cure, Hit::LearnSpell(1)));
                assert_eq!(play.inventory.count(Item::CureScroll), 1);
                let learned = play.snapshot(42);
                assert!(!play.modal_input(&cure, Hit::LearnSpell(1)));
                play.key(KeyCode::Enter, false);
                assert_eq!(
                    play.snapshot(42),
                    learned,
                    "repeat cannot consume a second scroll"
                );
                play.toggle_pause();
                let paused = play.game_modal().unwrap();
                assert!(!play.modal_input(&paused, Hit::LearnSpell(159)));
                play.toggle_pause();
                let root = std::env::temp_dir()
                    .join(format!("ffxi-game-magic-panel-{}", std::process::id()));
                let store = crate::save::SaveStore::new(&root, 42);
                let shown = play.game_modal().unwrap();
                assert!(play.modal_input(&shown, Hit::CareerClose));
                play.save_key_and_wait(KeyCode::F5, false, &store);
                let saved = store.read().unwrap();
                let mut restart = menu_play(Job::WhiteMage);
                restart.restore(saved.clone(), 42).unwrap();
                assert_eq!(restart.inventory, learned.inventory);
                assert_eq!(restart.career, learned.career);
                std::fs::remove_dir_all(root).unwrap();
            } else {
                assert!(!play.modal_input(&cure, Hit::LearnSpell(1)));
            }
        }
        let mut play = menu_play(Job::WhiteMage);
        play.key(KeyCode::KeyK, false);
        let ready = play.game_modal().unwrap();
        play.toggle_pause();
        assert!(
            !play.modal_input(&ready, ui::game::Hit::LearnSpell(1)),
            "changed host readiness"
        );
        play.key(KeyCode::Enter, false);
        assert_eq!(play.inventory.count(Item::CureScroll), 2);
    }
    #[test]
    fn game_pause_pointer_path_freezes_saves_retries_confirms_and_restores_prior_pause() {
        use ui::game::{Hit, Modal};
        let root =
            std::env::temp_dir().join(format!("ffxi-game-pause-panel-{}", std::process::id()));
        let store = crate::save::SaveStore::new(&root, 42);
        let mut play = menu_play(world_core::jobs::Job::WhiteMage);
        play.help_open = true;
        play.open_pause_menu();
        assert!(
            matches!(play.game_modal(), Some(Modal::Pause { .. })),
            "window-close pause takes priority over underlying help"
        );
        play.help_open = false;
        let frozen = play.snapshot(42);
        let shown = play.game_modal().unwrap();
        assert!(matches!(
            shown,
            Modal::Pause {
                busy: false,
                confirm_exit: false,
                ..
            }
        ));
        // Rows 4 to 6 are Tutorial, Settings and Return to Title (no Holla offer); 7 is none.
        assert!(!play.modal_input_with_storage(&shown, Hit::PauseChoice(7), Some(&store)));
        assert!(!play.modal_input_with_storage(&shown, Hit::PauseConfirmExit, Some(&store)));
        assert!(!play.modal_input_with_storage(&shown, Hit::LearnSpell(1), Some(&store)));
        play.update(Vec2::X, 1.);
        assert_eq!(play.snapshot(42), frozen);
        assert!(play.modal_input_with_storage(&shown, Hit::PauseChoice(1), Some(&store)));
        let busy = play.game_modal().unwrap();
        assert!(matches!(busy, Modal::Pause { busy: true, .. }));
        assert!(!play.modal_input_with_storage(&shown, Hit::PauseChoice(0), Some(&store)));
        assert!(!play.modal_input_with_storage(&busy, Hit::PauseChoice(3), Some(&store)));
        assert_eq!(play.wait_for_save(), KeyAction::Handled);
        assert_eq!(store.read().unwrap(), frozen);
        let saved_bytes = std::fs::read(&store.path).unwrap();
        let shown = play.game_modal().unwrap();
        assert!(matches!(&shown,Modal::Pause{message:Some(s),..} if s=="Journey saved."));
        assert!(play.modal_input_with_storage(&shown, Hit::PauseChoice(3), Some(&store)));
        let confirm = play.game_modal().unwrap();
        assert!(!play.modal_input_with_storage(&shown, Hit::PauseConfirmExit, Some(&store)));
        assert!(!play.modal_input_with_storage(&confirm, Hit::PauseChoice(1), Some(&store)));
        assert!(!play.take_saved_exit());
        assert!(play.modal_input_with_storage(&confirm, Hit::PauseCancelExit, Some(&store)));
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input_with_storage(&shown, Hit::PauseChoice(0), Some(&store)));
        assert!(!play.paused && !play.pause_menu_open());
        play.toggle_pause();
        play.open_pause_menu();
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input_with_storage(&shown, Hit::PauseChoice(0), Some(&store)));
        assert!(
            play.paused,
            "preserves pause that existed before opening menu"
        );
        play.toggle_pause();
        play.open_pause_menu();
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input_with_storage(&shown, Hit::PauseChoice(3), Some(&store)));
        let confirm = play.game_modal().unwrap();
        assert!(play.modal_input_with_storage(&confirm, Hit::PauseConfirmExit, Some(&store)));
        assert!(play.take_saved_exit());
        assert!(!play.take_saved_exit());
        assert_eq!(
            std::fs::read(&store.path).unwrap(),
            saved_bytes,
            "exit without save leaves disk intact"
        );
        std::fs::remove_dir_all(&root).unwrap();
        // A failed pointer Save & Exit stays in the menu; retry follows normal async Save.
        std::fs::write(&root, b"preserve").unwrap();
        let mut play = menu_play(world_core::jobs::Job::WhiteMage);
        play.open_pause_menu();
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input_with_storage(&shown, Hit::PauseChoice(2), Some(&store)));
        assert_eq!(play.wait_for_save(), KeyAction::Handled);
        assert!(
            matches!(play.game_modal(),Some(Modal::Pause{message:Some(s),error_detail:Some(_),..}) if s.contains("Save failed"))
        );
        assert_eq!(std::fs::read(&root).unwrap(), b"preserve");
        std::fs::remove_file(&root).unwrap();
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input_with_storage(&shown, Hit::PauseChoice(2), Some(&store)));
        assert_eq!(play.wait_for_save(), KeyAction::Exit);
        assert_eq!(store.read().unwrap(), play.snapshot(42));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn normal_mode_hut_dialogue_enters_linked_rescue_through_button() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
            nation_mission::{self, Id},
        };
        let scene = nation_mission::GHELSBA_SCENE;
        let actors = [
            (
                nation_mission::HUT_DOOR,
                Role::Interactable,
                Vec3::new(0., 0., -2.),
            ),
            (
                nation_mission::RESCUE_BOSSES[0],
                Role::Hostile,
                Vec3::new(2., 0., 0.),
            ),
            (
                nation_mission::RESCUE_BOSSES[1],
                Role::Hostile,
                Vec3::new(0., 0., 2.),
            ),
            (
                nation_mission::RESCUE_BOSSES[2],
                Role::Hostile,
                Vec3::new(-2., 0., 0.),
            ),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (id, role, home))| Actor {
            id,
            source_row: i as u32 + 1,
            name: format!("Actor{id:x}"),
            role,
            home,
            radius: 0.3,
            height: 1.8,
        })
        .collect();
        let area = Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: 140,
                    entity_slot: 6860,
                    entity_source: 91,
                    area_source: 92,
                },
                actors,
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let mut authority = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            scene,
            area,
        )
        .unwrap();
        let mut cp = authority.checkpoint();
        cp.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        cp.health.hp = world_core::resources::caps(cp.career).hp;
        {
            let cp = cp.data_mut();
            cp.magic
                .clamp_to_cap(world_core::resources::caps(cp.career).mp)
        };
        cp.nation_mission.accept(Id::SmashTheOrcishScouts);
        cp.inventory.add(Item::OrcishAxe, 1);
        {
            let cp = cp.data_mut();

            cp.nation_mission.hand_in(&mut cp.inventory)
        };
        cp.nation_mission.accept(Id::BatHunt);
        cp.inventory.add(Item::OrcishMailScales, 1);
        cp.nation_mission.visit_tombstone();
        {
            let cp = cp.data_mut();

            cp.nation_mission.hand_in(&mut cp.inventory)
        };
        cp.nation_mission.accept(Id::SaveTheChildren);
        cp.nation_mission.visit_arnau();
        authority.restore(cp.clone()).unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        play.debug_tools = false;
        play.key(KeyCode::KeyE, false);
        let shown = play.game_modal().unwrap();
        assert!(
            matches!(&shown,ui::game::Modal::Dialogue{battlefield:Some(offer),..}if offer.blocker.is_none())
        );
        assert!(play.modal_input(&shown, ui::game::Hit::BattlefieldEnter));
        assert!(play.battle_group.active());
        assert_eq!(play.nation_mission.stage(), 3);
        assert!(!play.conversation.is_open());
        assert!(!play.modal_input(&shown, ui::game::Hit::BattlefieldEnter));
    }

    #[test]
    fn normal_game_quest_trade_button_and_g_key_preserve_once_only_deliveries() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
        };
        let scene = 0x572c254b7c1962fe;
        let area = Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: 231,
                    entity_slot: 6951,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id: 0x010e70a0,
                    source_row: 160,
                    name: "Secodiand".into(),
                    home: Vec3::new(2., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                }],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let mut authority = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            scene,
            area,
        )
        .unwrap();
        let mut cp = authority.checkpoint();
        cp.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        cp.health.hp = world_core::resources::caps(cp.career).hp;
        {
            let cp = cp.data_mut();
            cp.magic
                .clamp_to_cap(world_core::resources::caps(cp.career).mp)
        };
        cp.wallet = cp.wallet.prepare();
        cp.loot = {
            let cp = cp.data_mut();
            cp.loot.prepare_rabbit(cp.progression.wins)
        }
        .unwrap();
        cp.inventory.add(Item::BatWing, 4);
        authority.restore(cp.clone()).unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        play.debug_tools = false;
        assert_eq!(play.key(KeyCode::KeyE, false), KeyAction::Handled);
        let shown = play.game_modal().unwrap();
        assert!(
            matches!(&shown,ui::game::Modal::Dialogue{trade:Some(offer),..} if offer.item==Item::BatWing as u32 && offer.blocker.is_none())
        );
        assert!(play.modal_input(&shown, ui::game::Hit::DialogueTrade));
        assert_eq!(play.wallet.gil(), 200);
        assert_eq!(play.inventory.count(Item::BatWing), 2);
        assert_eq!(play.quests.completions(1), 1);
        assert!(!play.modal_input(&shown, ui::game::Hit::DialogueTrade));
        play.key(KeyCode::KeyG, false);
        assert_eq!(play.wallet.gil(), 200);
        play.key(KeyCode::Escape, false);
        play.key(KeyCode::KeyE, false);
        play.key(KeyCode::KeyG, false);
        assert_eq!(play.wallet.gil(), 400);
        assert_eq!(play.inventory.count(Item::BatWing), 0);
        assert_eq!(play.quests.completions(1), 2);
    }

    #[test]
    fn maat_dialogue_exposes_three_item_trade_and_earned_cap_without_gil_notice() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            campaign::Campaign,
            jobs::{Career, Job},
            limit_break as lb,
        };
        let area = Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: lb::RULUDE,
                    area_ordinal: 243,
                    entity_slot: 6963,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id: lb::MAAT,
                    source_row: 49,
                    name: "Maat".into(),
                    home: Vec3::new(2., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                }],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let mut authority = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            lb::RULUDE,
            area,
        )
        .unwrap();
        let mut cp = authority.checkpoint();
        cp.career = Career::start_campaign_encounters(Job::WhiteMage, Campaign::SanDoria).unwrap();
        let rules = world_core::job_content::rules_for(cp.career).unwrap();
        cp.career
            .award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(50)
                    .unwrap(),
                rules,
            )
            .unwrap();
        cp.health.hp = 17;
        cp.magic.mana = 5;
        for item in lb::ITEMS {
            assert!(cp.inventory.add(item, 1));
        }
        authority.restore(cp.clone()).unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        play.debug_tools = false;
        play.key(KeyCode::KeyE, false);
        let shown = play.game_modal().unwrap();
        assert!(
            matches!(&shown,ui::game::Modal::Dialogue {trade:Some(offer),..} if offer.item==lb::QUEST_ID && offer.label.contains("Coal") && offer.blocker.is_none())
        );
        assert!(play.modal_input(&shown, ui::game::Hit::DialogueTrade));
        assert!(play.limit_break.completed());
        assert_eq!(
            world_core::job_content::rules_for(play.career)
                .unwrap()
                .level_cap(),
            55
        );
        assert_eq!(play.health.hp, 17);
        assert_eq!(play.magic.mana, 5);
        assert!(play.notice.as_ref().unwrap().contains("55"));
        assert!(!play.notice.as_ref().unwrap().contains("gil"));
        assert!(!play.modal_input(&shown, ui::game::Hit::DialogueTrade));
    }

    #[test]
    fn actual_area_objective_hud_and_dialogue_survive_completed_encounter() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_objective::Phase,
            inventory::Item,
            jobs::{Career, Job},
        };
        let area = std::sync::Arc::new(
            Definition::new(
                Binding {
                    scene: 71,
                    area_ordinal: 110,
                    entity_slot: 6830,
                    entity_source: 91,
                    area_source: 92,
                },
                [
                    (
                        0x106e00b,
                        Role::Hostile,
                        Vec3::new(4., 0., 0.),
                        "Fixture enemy",
                    ),
                    (
                        0x106e25a,
                        Role::Interactable,
                        Vec3::new(-4., 0., 0.),
                        "Fixture manual",
                    ),
                ]
                .into_iter()
                .enumerate()
                .map(|(row, (id, role, home, name))| Actor {
                    id,
                    source_row: row as u32 + 1,
                    name: name.into(),
                    home,
                    radius: 0.3,
                    height: 1.8,
                    role,
                })
                .collect(),
            )
            .unwrap(),
        );
        let def = std::sync::Arc::new(
            world_core::area_objective::Definition::new(&area, 0x106e25a, vec![0x106e00b], 1, 75)
                .unwrap()
                .with_equipment_reward()
                .unwrap(),
        );
        let mut authority = Authority::new_area_with_objective(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            71,
            area,
            def,
        )
        .unwrap();
        let mut cp = authority.checkpoint();
        cp.position = Vec3::new(-4., 0., 1.2);
        cp.career = Career::start_timed(Job::Warrior).unwrap();
        cp.magic.mana = world_core::resources::caps(cp.career).mp;
        assert!(cp.inventory.add(Item::OnionSword, 1));
        assert!({
            let cp = cp.data_mut();

            cp.inventory.equip(Some(Item::OnionSword), cp.career)
        });
        authority.restore(cp.clone()).unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        play.debug_tools = false;
        assert_eq!(
            crate::local_map::npc_marker(&play, 0x106e00b),
            ([238, 77, 67, 255], false)
        );
        assert_eq!(
            crate::local_map::npc_marker(&play, 0x106e25a),
            ([96, 236, 131, 255], true)
        );
        assert!(play.gameplay_presentation());
        let before = play.snapshot(71);
        for key in [
            KeyCode::KeyJ,
            KeyCode::KeyF,
            KeyCode::KeyG,
            KeyCode::KeyL,
            KeyCode::KeyR,
        ] {
            play.key(key, false);
            assert_eq!(play.snapshot(71), before, "development shortcut {key:?}");
        }
        play.key(KeyCode::KeyK, false);
        for _ in 0..20 {
            play.key(KeyCode::ArrowDown, false);
        }
        assert_eq!(play.career_choice, Some(1));
        assert!(!play.interaction_lines().join(" ").contains("Guide"));
        play.key(KeyCode::Enter, false);
        assert_eq!(play.snapshot(71), before, "no free scroll/job grants");
        play.key(KeyCode::KeyK, false);
        play.key(KeyCode::KeyI, false);
        let shown = play.game_modal().unwrap();
        let frozen = play.snapshot(71);
        assert_eq!(play.game_ui_model("Player").modal, Some(shown.clone()));
        assert_eq!(play.snapshot(71), frozen, "UI model is read-only");
        assert!(!play.modal_input(&shown, ui::game::Hit::ChooseWeapon(Some(99999))));
        assert!(!play.modal_input(&shown, ui::game::Hit::DialogueClose));
        assert!(play.modal_input(&shown, ui::game::Hit::ChooseWeapon(None)));
        assert_eq!(
            play.snapshot(71),
            frozen,
            "selection is not equipment mutation"
        );
        assert!(
            !play.modal_input(&shown, ui::game::Hit::Equip(Some(Item::OnionSword as u32))),
            "stale selection"
        );
        let shown = play.game_modal().unwrap();
        play.toggle_pause();
        let paused = play.snapshot(71);
        assert!(
            !play.modal_input(&shown, ui::game::Hit::Equip(None)),
            "stale readiness"
        );
        assert_eq!(play.snapshot(71), paused);
        play.toggle_pause();
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, ui::game::Hit::Equip(None)));
        assert!(play.inventory.weapon.is_none());
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(
            &shown,
            ui::game::Hit::ChooseWeapon(Some(Item::OnionSword as u32))
        ));
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, ui::game::Hit::Equip(Some(Item::OnionSword as u32))));
        assert_eq!(play.inventory, frozen.inventory);
        assert!(!play.interaction_lines().join(" ").contains("Training"));
        assert!(!play.interaction_lines().join(" ").contains("Guide"));
        play.key(KeyCode::KeyI, false);
        assert!(play.objective_line().contains("E at Fixture manual"));
        let mut hud = ui::hud::ExplorationHud::new(crate::load_font().unwrap()).unwrap();
        hud.set_gameplay_mode(true);
        hud.set_interaction(play.interaction_lines(), false);
        hud.update([0.; 3], 12., false, (1280, 720), 1.);
        assert!(hud
            .visible_lines()
            .join(" ")
            .contains(&play.objective_line()));
        assert!(!hud.visible_lines().join(" ").contains("Walked"));
        hud.set_gameplay_mode(false);
        hud.set_interaction(vec![], false);
        hud.update([0.; 3], 12., false, (1280, 720), 1.);
        assert!(hud.visible_lines().join(" ").contains("Walked"));
        assert!(play.interact());
        let mut stale = play.game_modal().unwrap();
        if let ui::game::Modal::Dialogue { actor, .. } = &mut stale {
            *actor += 1;
        }
        let frozen = play.snapshot(71);
        assert!(!play.modal_input(&stale, ui::game::Hit::DialogueContinue));
        assert_eq!(play.snapshot(71), frozen, "actor-bound conversation input");
        assert_eq!(play.area_objective.phase(), Phase::Active);
        hud.set_gameplay_mode(true);
        hud.set_interaction(play.interaction_lines(), true);
        hud.update([0.; 3], 12., false, (1280, 720), 1.);
        assert!(hud
            .visible_lines()
            .join(" ")
            .contains(&play.objective_line()));
        assert!(play
            .interaction_lines()
            .iter()
            .any(|l| l.contains("accepted for Warrior")));
        assert!(play.interact());
        let mut saved = play.snapshot(71);
        saved.position = [4., 0., 1.2];
        saved.heading = std::f32::consts::PI; // facing the enemy
        play.restore(saved.clone(), 71).unwrap();
        assert!(play.command(Command::SelectTarget(Some(0x106e00b))));
        assert!(play.command(Command::Engage));
        let before_ui = play.snapshot(71);
        let game_model = play.game_ui_model("Traveler");
        assert_eq!(game_model.target.as_ref().unwrap().name, "Fixture enemy");
        assert_eq!(game_model.target.as_ref().unwrap().hp, Some((48, 48)));
        assert_eq!(game_model.hp, (play.health.hp, play.resource_caps().hp));
        // Classic's target window shows the enemy while it is the target.
        assert_eq!(play.enemy_gauge(), None);
        assert_eq!(play.snapshot(71), before_ui, "UI cannot mutate authority");
        let mut creature = owned_tests::reference().map(|root| {
            let rig = std::sync::Arc::new(
                asset_cache::creature::Creature::load_bat(std::path::Path::new(&root)).unwrap(),
            );
            (
                crate::npc_animation::Playback::creature(rig.clone()),
                rig,
                false,
            )
        });
        for _ in 0..120 {
            if play.practice.is_some_and(|r| !r.active()) {
                break;
            }
            play.update(Vec2::ZERO, 0.1);
            if let Some((animation, rig, saw_strike)) = &mut creature {
                animation.update(&play, 0x106e00b, false, 0.).unwrap();
                if let Some(elapsed) = play
                    .practice
                    .filter(|r| r.active())
                    .and_then(|r| r.enemy_swing)
                {
                    *saw_strike = true;
                    assert_eq!(
                        animation.mesh().unwrap(),
                        rig.mesh(
                            asset_cache::creature::Motion::Strike,
                            // The swing at the strike clip's own rate.
                            crate::npc_animation::attack_frame(
                                elapsed,
                                rig.frames_per_tick(asset_cache::creature::Motion::Strike)
                                    .unwrap()
                            )
                            .min(rig.period(asset_cache::creature::Motion::Strike).unwrap())
                        )
                        .unwrap()
                    );
                }
            }
        }
        assert_eq!(play.area_objective.phase(), Phase::Ready);
        if let Some((mut animation, rig, saw_strike)) = creature {
            assert!(saw_strike);
            assert!(!play.npc_visible(0x106e00b));
            assert!(animation.visible(&play, 0x106e00b));
            let mut restarted = crate::npc_animation::Playback::creature(rig);
            restarted.update(&play, 0x106e00b, false, 0.).unwrap();
            assert_eq!(animation.mesh().unwrap(), restarted.mesh().unwrap());
            assert!(animation
                .update(&play, 0x106e00b, false, 100.)
                .unwrap()
                .is_none());
            assert_eq!(animation.mesh().unwrap(), restarted.mesh().unwrap());
        }
        play.battle_view = true;
        let battle = play.chat_lines().join(" ");
        assert!(battle.contains("Fixture enemy defeated"));
        assert!(!battle.contains("0x"));
        assert!(play.objective_line().contains("report to Fixture manual"));
        let mut saved = play.snapshot(71);
        saved.position = [-4., 0., 1.2];
        play.restore(saved.clone(), 71).unwrap();
        assert!(play.interact());
        assert_eq!(play.area_objective.phase(), Phase::Claimed);
        assert!(!crate::local_map::npc_marker(&play, 0x106e25a).1);
        assert!(play
            .interaction_lines()
            .iter()
            .any(|l| l.contains("reward claimed")));
        assert!(!play
            .interaction_lines()
            .iter()
            .any(|l| l.contains("Last encounter")));
        assert!(play.objective_line().contains("Reward claimed"));
        open_book_services(&mut play);
        let offered = play.game_modal().unwrap();
        assert!(
            matches!(&offered, ui::game::Modal::Dialogue {reward: Some(r), ..} if r.item == Item::BronzeSword as u32 && r.blocker.is_none())
        );
        let before = play.snapshot(71);
        assert!(!play.modal_input(
            &offered,
            ui::game::Hit::ClaimAreaEquipment(Item::AshStaff as u32)
        ));
        play.toggle_pause();
        assert!(
            !play.modal_input(
                &offered,
                ui::game::Hit::ClaimAreaEquipment(Item::BronzeSword as u32)
            ),
            "stale readiness"
        );
        play.key(KeyCode::KeyY, false);
        assert_eq!(play.snapshot(71), before, "blocked keyboard claim");
        play.toggle_pause();
        assert!(play.modal_input(
            &offered,
            ui::game::Hit::ClaimAreaEquipment(Item::BronzeSword as u32)
        ));
        assert_eq!(play.inventory.count(Item::BronzeSword), 1);
        assert_eq!(play.inventory.weapon, Some(Item::OnionSword));
        assert_eq!(
            play.area_objective.equipment_claimed(),
            Some(Item::BronzeSword)
        );
        let after = play.snapshot(71);
        assert!(
            !play.modal_input(
                &offered,
                ui::game::Hit::ClaimAreaEquipment(Item::BronzeSword as u32)
            ),
            "stale offer"
        );
        play.key(KeyCode::KeyY, false);
        assert_eq!(play.snapshot(71), after, "once-only keyboard claim");
        play.key(KeyCode::Escape, false);
        play.key(KeyCode::KeyI, false);
        let inventory = play.game_modal().unwrap();
        assert!(
            !play.modal_input(
                &inventory,
                ui::game::Hit::ClaimAreaEquipment(Item::BronzeSword as u32)
            ),
            "wrong panel"
        );
        assert!(play.modal_input(
            &inventory,
            ui::game::Hit::ChooseWeapon(Some(Item::BronzeSword as u32))
        ));
        let inventory = play.game_modal().unwrap();
        assert!(play.modal_input(
            &inventory,
            ui::game::Hit::Equip(Some(Item::BronzeSword as u32))
        ));
        assert_eq!(play.inventory.weapon, Some(Item::BronzeSword));
    }
    #[test]
    fn combo_guide_adoption_key5_feedback_pose_and_saved_learning() {
        use world_core::{
            inventory::Item,
            jobs::{Career, Job},
        };
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let guide = play.npcs.iter().find(|n| n.id == GUIDE).unwrap().position;
        let scout = play.npcs.iter().find(|n| n.id == SCOUT).unwrap().position;
        let mut saved = play.snapshot(42);
        saved.position = (guide + Vec3::Z * 1.2).to_array();
        saved.career = Career::start_timed(Job::Monk).unwrap();
        saved.magic.mana = 0;
        saved.tactical = world_core::tactical::Tactical::start(saved.career).unwrap();
        play.restore(saved.clone(), 42).unwrap();
        play.key(KeyCode::KeyK, false);
        for _ in 0..16 {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        play.key(KeyCode::ArrowDown, false);
        assert!(play
            .career_lines(17)
            .iter()
            .any(|l| l.contains("18/18: Enable hand study")));
        play.key(KeyCode::Enter, false);
        assert!(play.hand_study.enabled());
        let before = play.snapshot(42);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.snapshot(42), before);
        play.key(KeyCode::KeyK, false);
        let mut saved = play.snapshot(42);
        saved.position = (scout + Vec3::Z * 1.2).to_array();
        saved.inventory.weapon = Some(Item::Cesti);
        let mut b = saved.hand_study.encode();
        b[4..6].copy_from_slice(&5u16.to_le_bytes());
        saved.hand_study = world_core::hand_study::Study::decode(&b).unwrap();
        let mut b = saved.tactical.encode();
        b[4..6].copy_from_slice(&1000u16.to_le_bytes());
        saved.tactical = world_core::tactical::Tactical::decode(&b).unwrap();
        play.restore(saved.clone(), 42).unwrap();
        play.key(KeyCode::Tab, false);
        play.key(KeyCode::KeyF, false);
        let before = play.snapshot(42);
        play.key(KeyCode::Digit5, true);
        assert_eq!(play.snapshot(42), before);
        play.key(KeyCode::Digit5, false);
        // Landed weapon-skill hits now return TP under the shared normal-impact
        // policy; this legacy skills-disabled profile keeps authored +100/hit.
        assert_eq!(play.tactical.amount(), 300);
        assert_eq!(play.progression.wins, 1);
        assert_eq!(play.action_pose(), Some(0));
        assert!(play.progress_line().contains("Hand 5/5 | 5 Combo"));
        assert_eq!(
            play.battle
                .entries()
                .iter()
                .filter(|e| matches!(
                    e.kind,
                    world_core::battle::Kind::Hit {
                        source: world_core::battle::Source::Combo,
                        ..
                    }
                ))
                .count(),
            3
        );
        play.key(KeyCode::KeyP, false);
        let saved = play.snapshot(42);
        for _ in 0..8 {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        assert_eq!(play.snapshot(42), saved);
        play.restore(saved.clone(), 42).unwrap();
        assert!(play.hand_study.learned());
        assert_eq!(play.action_pose(), None);
    }
    #[test]
    fn hand_to_hand_guide_menu_inventory_and_manual_strike_use_additions() {
        use world_core::{
            inventory::Item,
            jobs::{Career, Job},
        };
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let guide = play.npcs.iter().find(|n| n.id == GUIDE).unwrap().position;
        let scout = play.npcs.iter().find(|n| n.id == SCOUT).unwrap().position;
        let mut saved = play.snapshot(42);
        saved.position = (guide + Vec3::Z * 1.2).to_array();
        saved.career = Career::start_timed(Job::Monk).unwrap();
        saved.magic.mana = 0;
        saved.inventory.add(Item::OnionStaff, 1);
        saved.inventory.weapon = Some(Item::OnionStaff);
        play.restore(saved.clone(), 42).unwrap();
        play.key(KeyCode::KeyK, false);
        for _ in 0..20 {
            play.key(KeyCode::ArrowDown, false);
        }
        assert_eq!(play.career_choice, Some(17));
        play.key(KeyCode::ArrowUp, false);
        assert_eq!(play.career_choice, Some(16));
        assert!(play
            .career_lines(16)
            .iter()
            .any(|line| line.contains("17/18: Enable hand-to-hand")));
        play.key(KeyCode::Enter, false);
        assert!(play.career.hand_to_hand_enabled());
        assert_eq!(play.inventory.count(Item::Cesti), 1);
        assert_eq!(play.inventory.weapon, Some(Item::OnionStaff));
        let before = play.snapshot(42);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.snapshot(42), before);
        play.key(KeyCode::KeyK, false);
        play.key(KeyCode::KeyI, false);
        play.key(KeyCode::ArrowDown, false);
        assert_eq!(play.equipment_choice, Some(Item::Cesti));
        play.key(KeyCode::Enter, false);
        assert_eq!(play.inventory.weapon, Some(Item::Cesti));
        assert!(play
            .interaction_lines()
            .iter()
            .any(|line| line.contains("DMG +1 | Delay +48") && line.contains("8.80s")));
        assert!(play.equipment_line().contains("Strike 29 x2"));
        play.key(KeyCode::KeyI, false);
        let mut saved = play.snapshot(42);
        saved.position = (scout + Vec3::Z * 1.2).to_array();
        play.restore(saved.clone(), 42).unwrap();
        play.key(KeyCode::KeyF, false);
        play.key(KeyCode::Space, false);
        assert_eq!(play.practice.unwrap().hands(), 2);
        assert_eq!(play.practice.unwrap().cycle_ticks, 528);
        play.key(KeyCode::KeyP, false);
        let before = play.snapshot(42);
        play.key(KeyCode::Space, true);
        assert_eq!(play.snapshot(42), before);
    }
    use super::*;
    use glam::Vec3Swizzles;
    #[test]
    fn actor_direction_follows_host_through_walking_and_finishing_combat() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let mut saved = play.snapshot(42);
        saved.position = (play.npcs[1].position + Vec3::Z * 1.5).to_array();
        saved.heading = 1.234;
        play.restore(saved.clone(), 42).unwrap();
        assert!(play.command(Command::Practice));
        play.update(Vec2::X, 1. / 60.);
        let rendered = play.actor_model().transform_vector3(Vec3::Z).normalize();
        assert!(
            rendered.dot(Vec3::X) > 0.99999,
            "active combat must not replace the walking model direction"
        );
        // The player turns to the enemy: it only strikes what it faces.
        play.update(Vec2::Y, 1. / 60.);
        play.update(Vec2::ZERO, 1. / 60.);
        for _ in 0..3 {
            assert!(play.command(Command::Attack));
            for _ in 0..61 {
                play.update(Vec2::ZERO, 1. / 60.);
            }
        }
        assert_eq!(
            play.practice.unwrap().outcome,
            world_core::practice::Outcome::Won
        );
        assert!(
            play.actor_model()
                .transform_vector3(Vec3::Z)
                .normalize()
                .dot(-Vec3::Z)
                > 0.99999,
            "without the camera lock no attack turns the player"
        );
        play.key(KeyCode::KeyP, false);
        let saved = play.snapshot(42);
        let model = play.actor_model();
        play.restore(saved.clone(), 42).unwrap();
        play.update(Vec2::X, 0.1);
        assert_eq!(
            play.actor_model(),
            model,
            "paused restore must retain the model direction"
        );
    }
    #[test]
    fn inventory_names_claims_and_selects_earned_staff_once() {
        use world_core::{
            inventory::Item,
            jobs::{Career, Job},
        };
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let mut saved = play.snapshot(42);
        saved.career = Career::start_equipped(Job::WhiteMage).unwrap();
        {
            let saved = saved.data_mut();
            saved
                .magic
                .clamp_to_cap(world_core::resources::caps(saved.career).mp)
        };
        saved.journey = Journey::ForestCleared;
        saved.progression.wins = 1;
        saved.position = (play.npcs[0].position + Vec3::Z * 1.2).to_array();
        assert!(saved.inventory.add(Item::OnionRod, 1));
        play.restore(saved.clone(), 42).unwrap();
        let before = play.snapshot(42);
        assert_eq!(play.inventory.count(Item::AshStaff), 0);
        play.key(KeyCode::KeyI, false);
        assert!(play
            .interaction_lines()
            .iter()
            .any(|line| line.contains("B Claim Ash Staff once")));
        play.key(KeyCode::KeyB, true);
        assert_eq!(play.snapshot(42), before);
        play.key(KeyCode::KeyB, false);
        assert!(
            play.career.upgrades_enabled(),
            "{:?}",
            play.interaction_lines()
        );
        assert_eq!(play.inventory.count(Item::AshStaff), 1);
        let once = play.snapshot(42);
        play.key(KeyCode::KeyB, false);
        assert_eq!(play.snapshot(42), once);
        play.key(KeyCode::ArrowDown, false); // Onion Rod
        play.key(KeyCode::ArrowDown, false); // Ash Staff
        play.key(KeyCode::Enter, false);
        assert_eq!(play.inventory.weapon, Some(Item::AshStaff));
        assert!(play
            .interaction_lines()
            .iter()
            .any(|line| line.contains("Base DMG 5")));
    }
    #[test]
    fn inventory_collects_pending_loot_with_pause_repeat_capacity_and_save_gates() {
        use world_core::{inventory::Item, loot::Pool};
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let mut saved = play.snapshot(42);
        saved.progression.wins = 1;
        saved.health.hp = 50;
        assert!(saved.inventory.add(Item::TrainingSalve, 96));
        let mut bytes = Pool::start().encode();
        bytes[16..20].copy_from_slice(&(Item::TrainingSalve as u32).to_le_bytes());
        bytes[20..22].copy_from_slice(&1u16.to_le_bytes());
        saved.loot = Pool::decode(&bytes, 1).unwrap();
        play.restore(saved.clone(), 42).unwrap();
        play.key(KeyCode::KeyI, false);
        assert!(play
            .interaction_lines()
            .iter()
            .any(|s| s.contains("1 pending | U Collect")));
        let full = play.snapshot(42);
        play.key(KeyCode::KeyU, false);
        assert_eq!(play.snapshot(42), full);
        play.key(KeyCode::Digit1, false);
        assert_eq!(play.inventory.count(Item::TrainingSalve), 98);
        play.key(KeyCode::KeyP, false);
        let paused = play.snapshot(42);
        play.key(KeyCode::KeyU, false);
        assert_eq!(play.snapshot(42), paused);
        play.key(KeyCode::KeyP, false);
        play.key(KeyCode::KeyU, true);
        assert_eq!(play.loot.pending(), 1);
        play.key(KeyCode::KeyU, false);
        assert_eq!(play.loot.pending(), 0);
        assert_eq!(play.inventory.count(Item::TrainingSalve), 99);
        let collected = play.snapshot(42);
        play.key(KeyCode::KeyU, false);
        assert_eq!(play.snapshot(42), collected);
        play.restore(collected.clone(), 42).unwrap();
        assert_eq!(play.loot, collected.loot);
    }
    #[test]
    fn items_confirmation_binds_stack_quantity_cancel_equipped_protection_and_collection() {
        use ui::game::{Hit, Modal};
        use world_core::{inventory::Item, jobs::Job, loot::Pool};
        let mut play = menu_play(Job::Warrior);
        let mut saved = play.snapshot(42);
        saved.progression.wins = 1;
        assert!(saved.inventory.add(Item::BatWing, 99));
        let mut bytes = Pool::start().prepare_materials(0).unwrap().encode();
        bytes[16..20].copy_from_slice(&(Item::BatWing as u32).to_le_bytes());
        bytes[20..22].copy_from_slice(&2u16.to_le_bytes());
        saved.loot = Pool::decode(&bytes, 1).unwrap();
        play.restore(saved.clone(), 42).unwrap();
        play.key(KeyCode::KeyI, false);
        let weapons = play.game_modal().unwrap();
        assert!(play.modal_input(&weapons, Hit::InventoryItems));
        let items = play.game_modal().unwrap();
        assert!(play.modal_input(&items, Hit::ChooseItem(Item::BatWing as u32)));
        let selected = play.game_modal().unwrap();
        assert!(matches!(
            &selected,
            Modal::Items {
                owned: 99,
                quantity: 1,
                use_blocker: Some(_),
                ..
            }
        ));
        assert!(!play.modal_input(&selected, Hit::UseItem(Item::BatWing as u32)));
        assert!(!play.modal_input(&selected, Hit::DiscardItem(Item::BatFang as u32)));
        assert!(play.modal_input(&selected, Hit::ItemQuantity(true)));
        let selected = play.game_modal().unwrap();
        let before = play.snapshot(42);
        assert!(play.modal_input(&selected, Hit::DiscardItem(Item::BatWing as u32)));
        let prompt = play.game_modal().unwrap();
        assert!(
            matches!(&prompt,Modal::Items{confirmation:Some(c),..} if c.count==2&&c.expected==99&&!c.yes)
        );
        assert_eq!(play.snapshot(42), before);
        assert!(!play.modal_input(&selected, Hit::DiscardItem(Item::BatWing as u32)));
        play.key(KeyCode::Enter, false);
        assert_eq!(play.snapshot(42), before, "default Cancel");
        let selected = play.game_modal().unwrap();
        assert!(play.modal_input(&selected, Hit::DiscardItem(Item::BatWing as u32)));
        let prompt = play.game_modal().unwrap();
        assert!(play.modal_input(&prompt, Hit::ItemCancelDiscard));
        assert_eq!(play.snapshot(42), before);
        let selected = play.game_modal().unwrap();
        assert!(play.modal_input(&selected, Hit::DiscardItem(Item::BatWing as u32)));
        let prompt = play.game_modal().unwrap();
        play.key(KeyCode::KeyP, false);
        assert!(!play.modal_input(&prompt, Hit::ItemConfirmDiscard));
        play.key(KeyCode::KeyP, false);
        let prompt = play.game_modal().unwrap();
        assert!(play.modal_input(&prompt, Hit::ItemConfirmDiscard));
        let removed = play.snapshot(42);
        let mut expected = before.clone();
        assert!(expected.inventory.remove(Item::BatWing, 2));
        assert_eq!(removed, expected);
        assert!(!play.modal_input(&prompt, Hit::ItemConfirmDiscard));
        let ready = play.game_modal().unwrap();
        assert!(play.modal_input(&ready, Hit::Collect));
        assert_eq!(play.inventory.count(Item::BatWing), 99);
        assert_eq!(play.loot.pending(), 0);
        assert!(!play.modal_input(&ready, Hit::Collect));
        let current = play.game_modal().unwrap();
        assert!(play.modal_input(&current, Hit::ItemsWeapons));
        assert!(matches!(play.game_modal(), Some(Modal::Inventory { .. })));
    }
    #[test]
    fn items_use_existing_salve_scroll_and_equipment_actions_with_stale_readiness_checks() {
        use ui::game::Hit;
        use world_core::{
            inventory::Item,
            jobs::{Job, SpellId},
        };
        let mut play = menu_play(Job::WhiteMage);
        let mut cp = play.snapshot(42);
        cp.health.hp = 30;
        play.restore(cp.clone(), 42).unwrap();
        play.key(KeyCode::KeyI, false);
        play.key(KeyCode::KeyO, false);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ChooseItem(Item::TrainingSalve as u32)));
        let shown = play.game_modal().unwrap();
        let before = play.snapshot(42);
        assert!(matches!(&shown,ui::game::Modal::Items{label,..} if label=="Salve"));
        assert!(play.modal_input(&shown, Hit::UseItem(Item::TrainingSalve as u32)));
        assert!(!play.notice.as_deref().unwrap().contains("Training"));
        assert_eq!(
            play.inventory.count(Item::TrainingSalve),
            before.inventory.count(Item::TrainingSalve) - 1
        );
        assert_eq!(play.health.hp, 60.min(play.resource_caps().hp));
        assert!(!play.modal_input(&shown, Hit::UseItem(Item::TrainingSalve as u32)));
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ChooseItem(Item::CureScroll as u32)));
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::UseItem(Item::CureScroll as u32)));
        assert!(play.career.knows(SpellId::new(1).unwrap()));
        assert_eq!(play.inventory.count(Item::CureScroll), 1);
        assert!(!play.modal_input(&shown, Hit::UseItem(Item::CureScroll as u32)));
        let mut equipped = play.snapshot(42);
        assert!(equipped.inventory.add(Item::OnionRod, 1));
        play.restore(equipped.clone(), 42).unwrap();
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ChooseItem(Item::OnionRod as u32)));
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::UseItem(Item::OnionRod as u32)));
        assert_eq!(play.inventory.weapon, Some(Item::OnionRod));
        assert!(!play.modal_input(&shown, Hit::UseItem(Item::OnionRod as u32)));
        let learned = play.snapshot(42);
        play.restore(learned.clone(), 42).unwrap();
        assert_eq!(play.snapshot(42), learned);
    }
    #[test]
    fn stale_item_confirmation_cannot_discard_a_changed_stack_or_repeat_a_key() {
        use ui::game::Hit;
        use world_core::{inventory::Item, jobs::Job};
        let mut play = menu_play(Job::Warrior);
        let mut cp = play.snapshot(42);
        assert!(cp.inventory.add(Item::BatWing, 3));
        cp.loot = {
            let cp = cp.data_mut();
            cp.loot.prepare_materials(cp.progression.wins)
        }
        .unwrap();
        play.restore(cp.clone(), 42).unwrap();
        play.key(KeyCode::KeyI, false);
        play.key(KeyCode::KeyO, false);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ChooseItem(Item::BatWing as u32)));
        play.key(KeyCode::Delete, true);
        assert!(matches!(
            play.game_modal(),
            Some(ui::game::Modal::Items {
                confirmation: None,
                ..
            })
        ));
        play.key(KeyCode::Delete, false);
        let shown = play.game_modal().unwrap();
        let mut cp = play.snapshot(42);
        assert!(cp.inventory.remove(Item::BatWing, 1));
        play.restore(cp.clone(), 42).unwrap();
        let before = play.snapshot(42);
        assert!(!play.modal_input(&shown, Hit::ItemConfirmDiscard));
        let current = play.game_modal().unwrap();
        assert!(!play.modal_input(&current, Hit::ItemConfirmDiscard));
        play.key(KeyCode::ArrowRight, false);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.snapshot(42), before);
        play.key(KeyCode::Escape, false);
        play.key(KeyCode::KeyI, false);
        assert!(play.game_modal().is_none());
    }
    #[test]
    fn material_overflow_inventory_names_quantities_readiness_and_clicked_collection_are_exact() {
        use world_core::{inventory::Item, loot::Pool};
        let mut play = menu_play(world_core::jobs::Job::Warrior);
        let mut saved = play.snapshot(42);
        saved.progression.wins = 1;
        assert!(saved.inventory.add(Item::BatWing, 99));
        let mut bytes = Pool::start().prepare_materials(0).unwrap().encode();
        bytes[16..20].copy_from_slice(&(Item::BatWing as u32).to_le_bytes());
        bytes[20..22].copy_from_slice(&2u16.to_le_bytes());
        saved.loot = Pool::decode(&bytes, 1).unwrap();
        play.restore(saved.clone(), 42).unwrap();
        play.key(KeyCode::KeyI, false);
        let shown = play.game_modal().unwrap();
        assert!(
            matches!(&shown, ui::game::Modal::Inventory {pending:2, pending_details:Some(detail), collect_enabled:false, ..} if detail.contains("Bat Wing x2") && detail.contains("Make room"))
        );
        let before = play.snapshot(42);
        assert!(!play.modal_input(&shown, ui::game::Hit::Collect));
        assert_eq!(play.snapshot(42), before);
        let mut space = before.clone();
        assert!(space.inventory.remove(Item::BatWing, 2));
        play.restore(space.clone(), 42).unwrap();
        let ready = play.game_modal().unwrap();
        assert!(
            matches!(&ready,ui::game::Modal::Inventory {pending:2, pending_details:Some(detail), collect_enabled:true, ..} if detail.contains("Bat Wing x2") && detail.contains("U or Collect"))
        );
        assert!(!play.modal_input(&shown, ui::game::Hit::Collect));
        assert!(play.modal_input(&ready, ui::game::Hit::Collect));
        assert_eq!(play.inventory.count(Item::BatWing), 99);
        assert_eq!(play.loot.pending(), 0);
        let collected = play.snapshot(42);
        assert!(!play.modal_input(&ready, ui::game::Hit::Collect));
        assert_eq!(play.snapshot(42), collected);
    }
    #[test]
    fn inventory_selects_owned_weapons_rejects_job_pause_and_repeat_and_retains_loadout() {
        use world_core::{
            inventory::{Bag, Item},
            jobs::{Career, Job},
        };
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let mut saved = play.snapshot(42);
        saved.career = Career::start_equipped(Job::Warrior).unwrap();
        saved.magic.clamp_to_cap(0);
        saved.journey = Journey::Complete;
        saved.inventory = Bag::legacy(Journey::Complete);
        assert!(saved.inventory.exchange());
        for item in [Item::OnionSword, Item::BronzeSword, Item::OnionRod] {
            assert!(saved.inventory.add(item, 1));
        }
        play.restore(saved.clone(), 42).unwrap();
        play.key(KeyCode::KeyI, false);
        play.key(KeyCode::ArrowDown, false);
        assert_eq!(play.equipment_choice, Some(Item::OnionSword));
        play.key(KeyCode::Enter, false);
        assert_eq!(play.inventory.weapon, Some(Item::OnionSword));
        play.key(KeyCode::ArrowDown, false);
        let before = play.snapshot(42);
        play.key(KeyCode::Enter, true);
        assert_eq!(play.snapshot(42), before);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.inventory.weapon, Some(Item::BronzeSword));
        assert_eq!(play.strike_damage(), 30);
        play.key(KeyCode::ArrowDown, false);
        assert_eq!(play.equipment_choice, Some(Item::OnionRod));
        assert!(play
            .interaction_lines()
            .iter()
            .any(|s| s.starts_with("Not allowed for this job or level | Current:")));
        let before = play.snapshot(42);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.snapshot(42), before);
        play.key(KeyCode::ArrowDown, false);
        assert_eq!(play.equipment_choice, Some(Item::TrainingBlade));
        play.key(KeyCode::KeyP, false);
        let paused = play.snapshot(42);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.snapshot(42), paused);
        assert!(play
            .interaction_lines()
            .iter()
            .any(|s| s.starts_with("Paused | Current:")));
        play.key(KeyCode::KeyP, false);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.inventory.weapon, Some(Item::TrainingBlade));
        let selected = play.snapshot(42);
        let mut fresh = PlayState::new(&lock_test_floor(false)).unwrap();
        fresh.restore(selected.clone(), 42).unwrap();
        assert_eq!(fresh.snapshot(42), selected);
        play.key(KeyCode::KeyX, false);
        assert_eq!(play.inventory.weapon, None);
        play.key(KeyCode::KeyX, false);
        assert_eq!(play.inventory.weapon, Some(Item::OnionSword));
        // A removed selection cannot turn into a different item on Enter.
        let mut removed = play.snapshot(42);
        assert!(removed.inventory.remove(Item::TrainingBlade, 1));
        play.restore(removed.clone(), 42).unwrap();
        assert_eq!(play.equipment_choice, Some(Item::TrainingBlade));
        let before = play.snapshot(42);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.snapshot(42), before);
        assert!(play.notice.as_ref().unwrap().contains("not owned"));
        play.key(KeyCode::Escape, false);
        play.key(KeyCode::KeyI, false);
        assert_eq!(play.equipment_choice, play.inventory.weapon);
    }
    #[test]
    fn sword_choice_and_fast_blade_input_pose_do_not_replay_after_restore() {
        use world_core::{
            inventory::Item,
            jobs::{Career, Job},
        };
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let guide = play.npcs.iter().find(|n| n.id == GUIDE).unwrap().position;
        let scout = play.npcs.iter().find(|n| n.id == SCOUT).unwrap().position;
        let mut saved = play.snapshot(42);
        saved.position = (guide + Vec3::Z * 1.2).to_array();
        saved.career = Career::start_equipped(Job::Warrior).unwrap();
        saved.magic.clamp_to_cap(0);
        saved.inventory.add(Item::OnionSword, 1);
        saved.inventory.weapon = Some(Item::OnionSword);
        let mut tp = [0u8; 16];
        tp[..4].copy_from_slice(b"TPC1");
        tp[4..6].copy_from_slice(&1000u16.to_le_bytes());
        tp[8..].copy_from_slice(&world_core::tactical::identity().to_le_bytes());
        saved.tactical = world_core::tactical::Tactical::decode(&tp).unwrap();
        play.restore(saved.clone(), 42).unwrap();
        play.key(KeyCode::KeyK, false);
        for _ in 0..20 {
            play.key(KeyCode::ArrowDown, false);
        }
        assert_eq!(play.career_choice, Some(17));
        play.key(KeyCode::ArrowUp, false);
        assert_eq!(play.career_choice, Some(16));
        play.key(KeyCode::ArrowUp, false);
        play.key(KeyCode::ArrowUp, false);
        play.key(KeyCode::ArrowUp, false);
        play.key(KeyCode::ArrowUp, false);
        play.key(KeyCode::ArrowUp, false);
        assert_eq!(play.career_choice, Some(11));
        assert!(play
            .career_lines(11)
            .iter()
            .any(|s| s.contains("12/18: Enable sword study")));
        play.key(KeyCode::Enter, false);
        assert!(play.sword_study.enabled());
        let before = play.snapshot(42);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.snapshot(42), before);
        play.key(KeyCode::KeyK, false);
        let mut saved = play.snapshot(42);
        saved.position = (scout + Vec3::Z * 1.2).to_array();
        let mut study = [0u8; 16];
        study[..4].copy_from_slice(b"SWP1");
        study[4..6].copy_from_slice(&5u16.to_le_bytes());
        study[8..].copy_from_slice(&world_core::sword_study::identity().to_le_bytes());
        saved.sword_study = world_core::sword_study::Study::decode(&study).unwrap();
        play.restore(saved.clone(), 42).unwrap();
        play.key(KeyCode::Tab, false);
        assert_eq!(play.selected_target, Some(SCOUT));
        play.key(KeyCode::KeyF, false);
        let before = play.snapshot(42);
        play.key(KeyCode::Digit5, true);
        assert_eq!(play.snapshot(42), before);
        play.key(KeyCode::Digit5, false);
        // Fast Blade's two landed hits each return TP under the shared policy.
        assert_eq!(play.tactical.amount(), 200);
        assert_eq!(play.practice.unwrap().enemy_hp, 2);
        assert_eq!(play.action_pose(), Some(0));
        assert!(play
            .chat_lines()
            .iter()
            .any(|s| s == "Fast Blade hits Scout: 58 HP (2 hits)."));
        play.key(KeyCode::KeyP, false);
        for _ in 0..8 {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        assert_eq!(play.action_pose(), Some(0));
        play.key(KeyCode::KeyP, false);
        let saved = play.snapshot(42);
        play.restore(saved.clone(), 42).unwrap();
        assert_eq!(play.action_pose(), None);
        assert!(play.sword_study.learned());
    }

    #[test]
    fn dagger_adoption_input_and_poison_hud_keep_legacy_gate_and_do_not_replay_pose() {
        use world_core::{
            inventory::Item,
            jobs::{Career, Job},
        };
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let guide = play.npcs.iter().find(|n| n.id == GUIDE).unwrap().position;
        let scout = play.npcs.iter().find(|n| n.id == SCOUT).unwrap().position;
        let mut saved = play.snapshot(42);
        saved.position = (guide + Vec3::Z * 1.2).to_array();
        saved.career = Career::start_equipped(Job::Thief).unwrap();
        saved.magic.mana = 0;
        saved.inventory.add(Item::OnionDagger, 1);
        saved.inventory.weapon = Some(Item::OnionDagger);
        saved.tactical = world_core::tactical::Tactical::start(saved.career).unwrap();
        play.restore(saved.clone(), 42).unwrap();
        play.key(KeyCode::Digit5, false);
        assert_eq!(
            play.notice.as_deref(),
            Some("Enable dagger study near Guide")
        );
        play.key(KeyCode::KeyK, false);
        for _ in 0..20 {
            play.key(KeyCode::ArrowDown, false);
        }
        assert_eq!(play.career_choice, Some(17));
        play.key(KeyCode::ArrowUp, false);
        assert_eq!(play.career_choice, Some(16));
        play.key(KeyCode::ArrowUp, false);
        assert_eq!(play.career_choice, Some(15));
        assert!(play
            .career_lines(15)
            .iter()
            .any(|s| s.contains("16/18: Enable dagger study")));
        play.key(KeyCode::Enter, false);
        assert!(play.dagger_study.enabled());
        let before = play.snapshot(42);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.snapshot(42), before);
        play.key(KeyCode::KeyK, false);
        let mut saved = play.snapshot(42);
        saved.position = (scout + Vec3::Z * 1.2).to_array();
        let mut study = saved.dagger_study.encode();
        study[4..6].copy_from_slice(&5u16.to_le_bytes());
        saved.dagger_study = world_core::dagger_study::Study::decode(&study).unwrap();
        let mut tp = saved.tactical.encode();
        tp[4..6].copy_from_slice(&1000u16.to_le_bytes());
        saved.tactical = world_core::tactical::Tactical::decode(&tp).unwrap();
        play.restore(saved.clone(), 42).unwrap();
        play.key(KeyCode::Tab, false);
        play.key(KeyCode::KeyF, false);
        let before = play.snapshot(42);
        play.key(KeyCode::Digit5, true);
        assert_eq!(play.snapshot(42), before);
        play.key(KeyCode::Digit5, false);
        // Wasp Sting's one landed hit returns TP under the shared policy.
        assert_eq!(play.tactical.amount(), 100);
        assert_eq!(play.practice.unwrap().enemy_hp, 33);
        assert_eq!(play.action_pose(), Some(0));
        assert!(play.progress_line().contains("Dagger 5/5 | 5 Wasp Sting"));
        assert!(play.progress_line().contains("Scout poison 6.0s"));
        assert!(play
            .chat_lines()
            .iter()
            .any(|s| s == "Wasp Sting hits Scout: 27 HP."));
        play.key(KeyCode::KeyP, false);
        let saved = play.snapshot(42);
        play.restore(saved.clone(), 42).unwrap();
        assert_eq!(play.action_pose(), None);
        assert!(play.poison.effect().is_some());
    }

    #[test]
    fn staff_choice_and_heavy_swing_input_pose_do_not_replay_after_restore() {
        use world_core::{
            inventory::Item,
            jobs::{Career, Job},
        };
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let guide = play.npcs.iter().find(|n| n.id == GUIDE).unwrap().position;
        let scout = play.npcs.iter().find(|n| n.id == SCOUT).unwrap().position;
        let mut saved = play.snapshot(42);
        saved.position = (guide + Vec3::Z * 1.2).to_array();
        saved.career = Career::start_equipped(Job::BlackMage).unwrap();
        saved.inventory.add(Item::OnionStaff, 1);
        saved.inventory.weapon = Some(Item::OnionStaff);
        let mut tp = [0u8; 16];
        tp[..4].copy_from_slice(b"TPC1");
        tp[4..6].copy_from_slice(&1000u16.to_le_bytes());
        tp[8..].copy_from_slice(&world_core::tactical::identity().to_le_bytes());
        saved.tactical = world_core::tactical::Tactical::decode(&tp).unwrap();
        play.restore(saved.clone(), 42).unwrap();
        play.key(KeyCode::KeyK, false);
        for _ in 0..14 {
            play.key(KeyCode::ArrowDown, false);
        }
        assert_eq!(play.career_choice, Some(14));
        assert!(play
            .career_lines(14)
            .iter()
            .any(|s| s.contains("15/18: Enable staff study")));
        play.key(KeyCode::Enter, false);
        assert!(play.staff_study.enabled());
        let before = play.snapshot(42);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.snapshot(42), before);
        play.key(KeyCode::KeyK, false);
        let mut saved = play.snapshot(42);
        saved.position = (scout + Vec3::Z * 1.2).to_array();
        let mut study = [0u8; 16];
        study[..4].copy_from_slice(b"STP1");
        study[4..6].copy_from_slice(&5u16.to_le_bytes());
        study[8..].copy_from_slice(&world_core::staff_study::identity().to_le_bytes());
        saved.staff_study = world_core::staff_study::Study::decode(&study).unwrap();
        play.restore(saved.clone(), 42).unwrap();
        play.key(KeyCode::Tab, false);
        assert_eq!(play.selected_target, Some(SCOUT));
        play.key(KeyCode::KeyF, false);
        let before = play.snapshot(42);
        play.key(KeyCode::Digit5, true);
        assert_eq!(play.snapshot(42), before);
        play.key(KeyCode::Digit5, false);
        // Heavy Swing's one landed hit returns TP under the shared policy.
        assert_eq!(play.tactical.amount(), 100);
        assert_eq!(play.practice.unwrap().enemy_hp, 36);
        assert_eq!(play.action_pose(), Some(0));
        assert!(play
            .chat_lines()
            .iter()
            .any(|s| s == "Heavy Swing hits Scout: 24 HP."));
        play.key(KeyCode::KeyP, false);
        for _ in 0..8 {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        assert_eq!(play.action_pose(), Some(0));
        play.key(KeyCode::KeyP, false);
        let saved = play.snapshot(42);
        play.restore(saved.clone(), 42).unwrap();
        assert_eq!(play.action_pose(), None);
        assert!(play.staff_study.learned());
    }

    #[test]
    fn guide_tp_choice_is_reachable_bounded_and_persisted_in_hud() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let guide = play.npcs.iter().find(|n| n.id == GUIDE).unwrap().position;
        let mut saved = play.snapshot(42);
        saved.position = (guide + Vec3::Z * 1.2).to_array();
        saved.career =
            world_core::jobs::Career::start_equipped(world_core::jobs::Job::Warrior).unwrap();
        saved.magic.clamp_to_cap(0);
        play.restore(saved.clone(), 42).unwrap();
        play.key(KeyCode::KeyK, false);
        for _ in 0..10 {
            play.key(KeyCode::ArrowDown, false);
        }
        assert_eq!(play.career_choice, Some(10));
        assert!(play
            .career_lines(10)
            .iter()
            .any(|line| line.contains("11/18: Enable TP")));
        play.key(KeyCode::Enter, false);
        assert!(play.tactical.enabled());
        let before = play.snapshot(42);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.snapshot(42), before);
        play.key(KeyCode::KeyK, false);
        assert!(play.health_line().contains("TP 0/3000"));
        play.restore(before.clone(), 42).unwrap();
        assert!(play.tactical.enabled());
    }

    #[test]
    fn guide_equipment_choice_handles_legacy_eligibility_and_no_duplicate_kit() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let guide = play.npcs.iter().find(|n| n.id == GUIDE).unwrap().position;
        let mut saved = play.snapshot(42);
        saved.position = (guide + Vec3::Z * 1.2).to_array();
        play.restore(saved.clone(), 42).unwrap();
        play.key(KeyCode::KeyK, false);
        for _ in 0..9 {
            play.key(KeyCode::ArrowDown, false);
        }
        assert_eq!(play.career_choice, Some(9));
        play.key(KeyCode::Enter, false);
        assert!(play
            .notice
            .as_ref()
            .unwrap()
            .contains("enable Cure and Stone first"));
        for _ in 0..7 {
            play.key(KeyCode::ArrowUp, false);
        }
        play.key(KeyCode::Enter, false); // White Mage
        for _ in 0..6 {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false); // real cast rules
        play.key(KeyCode::ArrowDown, false);
        assert!(play
            .career_lines(9)
            .iter()
            .any(|line| line.contains("10/18: Enable starter weapons")));
        play.key(KeyCode::Enter, false);
        assert!(play.career.equipment_enabled());
        assert_eq!(
            play.inventory.count(world_core::inventory::Item::OnionRod),
            1
        );
        let before = play.snapshot(42);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.snapshot(42), before);
        play.key(KeyCode::KeyK, false);
        play.key(KeyCode::KeyX, false);
        assert_eq!(
            play.inventory.weapon,
            Some(world_core::inventory::Item::OnionRod)
        );
    }
    #[test]
    fn sub_target_chooses_cure_and_stone_targets_through_host_commands() {
        use super::sub_target::{SubAction, SubTarget};
        use world_core::{jobs::Job, spellbook::Spell};
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let guide = play.npcs.iter().find(|n| n.id == GUIDE).unwrap().position;
        let mut snapshot = play.snapshot(42);
        snapshot.position = (guide + Vec3::Z * 1.2).to_array();
        snapshot.health.hp = 70;
        play.restore(snapshot, 42).unwrap();
        // Plain Shift+2 before real magic is not a sub-target.
        assert_eq!(play.sub_target_key(KeyCode::Digit2, true, false), None);
        play.key(KeyCode::KeyK, false);
        for _ in 0..2 {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        assert_eq!(play.career.main(), Some(Job::WhiteMage));
        for _ in 0..6 {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        for _ in 0..2 {
            play.key(KeyCode::ArrowUp, false);
        }
        play.key(KeyCode::Enter, false);
        play.key(KeyCode::Enter, false);
        play.key(KeyCode::KeyK, false);
        assert!(play.career.real_spells_enabled());
        // Shift+2 starts Cure <st> on yourself; Escape cancels without a cast.
        assert_eq!(
            play.sub_target_key(KeyCode::Digit2, true, false),
            Some(KeyAction::Handled)
        );
        assert_eq!(
            play.sub_target(),
            Some(SubTarget {
                action: SubAction::Spell(Spell::Cure),
                candidate: SubCandidate::Own
            })
        );
        let mark = play.sub_target_mark().unwrap();
        assert_eq!(mark.distance, 0.);
        assert_eq!(mark.range, world_core::party_magic::CAST_RANGE);
        // Movement keys are left to ordinary handling.
        assert_eq!(play.sub_target_key(KeyCode::KeyW, false, false), None);
        assert!(play.sub_target().is_some());
        assert_eq!(
            play.sub_target_key(KeyCode::Escape, false, false),
            Some(KeyAction::Handled)
        );
        assert!(play.sub_target().is_none());
        assert!(play.real_magic.cast().is_none());
        // Tab with only yourself stays on yourself; Enter casts Cure.
        play.sub_target_key(KeyCode::Digit2, true, false);
        play.sub_target_key(KeyCode::Tab, false, false);
        assert_eq!(play.sub_target().unwrap().candidate, SubCandidate::Own);
        assert_eq!(
            play.sub_target_key(KeyCode::Enter, false, false),
            Some(KeyAction::Handled)
        );
        assert!(play.sub_target().is_none());
        assert_eq!(play.real_magic.cast().unwrap().spell, Spell::Cure);
        // The cast and the wait after it.
        for _ in 0..300 {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        // Black Mage Stone <st>: the default is the nearest valid actor in
        // front; Enter selects it and casts through the host.
        play.key(KeyCode::KeyK, false);
        for _ in 0..3 {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        assert_eq!(play.career.main(), Some(Job::BlackMage));
        for _ in 0..4 {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        play.key(KeyCode::KeyK, false);
        let scout = play.npcs.iter().find(|n| n.id == SCOUT).unwrap().position;
        let mut at_scout = play.snapshot(42);
        at_scout.position = (scout + Vec3::Z * 3.5).to_array();
        play.restore(at_scout, 42).unwrap();
        assert_eq!(play.selected_target, None);
        play.sub_target_key(KeyCode::Digit4, true, false);
        let sub = play.sub_target().unwrap();
        assert_eq!(sub.action, SubAction::Spell(Spell::Stone));
        let candidates = play.sub_candidates(SubAction::Spell(Spell::Stone));
        assert!(candidates.contains(&SubCandidate::Npc(SCOUT)));
        // Cycling visits every candidate and wraps back.
        let start = sub.candidate;
        for _ in 0..candidates.len() {
            play.sub_target_key(KeyCode::Tab, false, false);
        }
        assert_eq!(play.sub_target().unwrap().candidate, start);
        play.sub_target_key(KeyCode::Tab, true, false);
        play.sub_target_key(KeyCode::ArrowRight, false, false);
        assert_eq!(play.sub_target().unwrap().candidate, start);
        while play.sub_target().unwrap().candidate != SubCandidate::Npc(SCOUT) {
            play.sub_target_key(KeyCode::Tab, false, false);
        }
        let mark = play.sub_target_mark().unwrap();
        assert!((mark.distance - 3.5).abs() < 0.01);
        play.sub_target_key(KeyCode::Enter, false, false);
        assert_eq!(play.selected_target, Some(SCOUT));
        assert_eq!(play.real_magic.cast().unwrap().spell, Spell::Stone);
        assert!(play.sub_target().is_none());
        // Stage S3m: the K magic list's Shift+C needs the ordinary (area)
        // menu; the development menu here has no spell rows.
        play.key(KeyCode::KeyK, false);
        assert_eq!(play.sub_target_key(KeyCode::KeyC, true, false), None);
        play.key(KeyCode::KeyK, false);
        // Shift+Enter on Provoke in the party panel chooses an enemy; Warcry
        // has no single target and keeps its ordinary Enter.
        use world_core::party_abilities::Ability;
        play.open_party_abilities_with(Ability::Provoke);
        assert_eq!(
            play.sub_target_key(KeyCode::Enter, true, false),
            Some(KeyAction::Handled)
        );
        assert_eq!(play.party_ability_choice, None);
        let sub = play.sub_target().unwrap();
        assert_eq!(sub.action, SubAction::PartyAbility(Ability::Provoke));
        assert_eq!(sub.candidate, SubCandidate::Npc(SCOUT));
        assert_eq!(play.sub_target_mark().unwrap().range, 15.);
        play.sub_target_key(KeyCode::Escape, false, false);
        play.open_party_abilities_with(Ability::Warcry);
        assert_eq!(play.sub_target_key(KeyCode::Enter, true, false), None);
        assert_eq!(play.party_ability_choice, Some(Ability::Warcry));
        // A transfer with no party member present offers no candidate.
        play.open_party_abilities_with(Ability::Accomplice);
        play.sub_target_key(KeyCode::Enter, true, false);
        assert!(play.sub_target().is_none());
        assert_eq!(play.notice.as_deref(), Some("No valid target within range"));
    }
    #[test]
    fn real_career_panel_adopts_learns_casts_and_restores_through_host() {
        use world_core::{
            authority::Action,
            jobs::Job,
            real_magic::Event,
            spellbook::{Scroll, Spell},
        };
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let guide = play.npcs.iter().find(|n| n.id == GUIDE).unwrap().position;
        let mut snapshot = play.snapshot(42);
        snapshot.position = (guide + Vec3::Z * 1.2).to_array();
        snapshot.health.hp = 70;
        play.restore(snapshot.clone(), 42).unwrap();
        play.key(KeyCode::KeyK, false);
        for _ in 0..2 {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        assert_eq!(play.career.main(), Some(Job::WhiteMage));
        for _ in 0..6 {
            play.key(KeyCode::ArrowDown, false);
        }
        assert_eq!(play.career_choice, Some(8));
        play.key(KeyCode::Enter, false);
        assert!(play.career.real_casts_enabled());
        let adopted = play.snapshot(42);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.snapshot(42), adopted);
        for _ in 0..2 {
            play.key(KeyCode::ArrowUp, false);
        }
        play.key(KeyCode::Enter, true);
        assert_eq!(play.inventory.count(Scroll::Cure.item()), 1);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.inventory.count(Scroll::Cure.item()), 0);
        assert!(play
            .career_lines(6)
            .iter()
            .any(|s| s.contains("WHM 1 / RDM 3")));
        play.key(KeyCode::KeyK, false);
        assert_eq!(play.bar_actions()[2], Action::Cure);
        assert_eq!(play.bar_actions()[5], Action::Stone);
        play.key(KeyCode::Digit2, false);
        assert_eq!(play.real_magic.cast().unwrap().spell, Spell::Cure);
        assert!(play.magic_line().contains("Cure casting"));
        // The fixed key's hotbar slot (2) shows the recast in both interfaces.
        let left = u32::from(play.effective_spell_recast(Spell::Cure));
        assert!(left > 0);
        assert_eq!(play.modern_hotbar().0[1].recast, Some((left, left)));
        play.set_classic_hotbar(true);
        assert_eq!(
            play.classic_hotbar().unwrap().slots[1].recast,
            Some((left.div_ceil(60), left.div_ceil(60)))
        );
        play.set_classic_hotbar(false);
        for _ in 0..37 {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        let mid = play.snapshot(42);
        let mut resumed = PlayState::new(&lock_test_floor(false)).unwrap();
        resumed.restore(mid.clone(), 42).unwrap();
        for _ in 37..120 {
            resumed.update(Vec2::ZERO, 1. / 60.);
        }
        assert_eq!(resumed.real_magic.event(), Event::Healed);
        assert_eq!(resumed.health.hp, 100);
        assert_eq!(resumed.magic.mana, 32);
        assert!(resumed.magic_line().contains("Cure CD 3.0s"));
        assert!(resumed.career_line().contains("White Mage Lv 1"));
        resumed.key(KeyCode::KeyK, false);
        for _ in 0..3 {
            resumed.key(KeyCode::ArrowDown, false);
        }
        resumed.key(KeyCode::Enter, false);
        assert_eq!(resumed.career.main(), Some(Job::BlackMage));
        for _ in 0..4 {
            resumed.key(KeyCode::ArrowDown, false);
        }
        resumed.key(KeyCode::Enter, false);
        assert_eq!(resumed.inventory.count(Scroll::Stone.item()), 0);
        resumed.key(KeyCode::KeyK, false);
        let scout = resumed
            .npcs
            .iter()
            .find(|n| n.id == SCOUT)
            .unwrap()
            .position;
        let mut at_scout = resumed.snapshot(42);
        at_scout.position = (scout + Vec3::Z * 3.5).to_array();
        resumed.restore(at_scout.clone(), 42).unwrap();
        assert!(resumed.select_camera_npc(SCOUT));
        assert!(resumed.practice.is_none());
        resumed.key(KeyCode::Digit4, false);
        assert_eq!(resumed.real_magic.cast().unwrap().spell, Spell::Stone);
        assert_eq!(resumed.auto_attack, None);
        assert!(resumed.practice.unwrap().active());
        for _ in 0..30 {
            resumed.update(Vec2::ZERO, 1. / 60.);
        }
        assert_eq!(resumed.real_magic.event(), Event::Hit);
        assert_eq!(resumed.practice.unwrap().enemy_hp, 45);
        assert_eq!(resumed.magic.mana, 28);
        assert_eq!(resumed.bar_actions()[4], Action::Manafont);
        let mut arrived = resumed.snapshot(42);
        arrived.practice = None;
        resumed.restore(arrived.clone(), 42).unwrap();
        let lines = resumed.interaction_lines();
        assert!(lines.iter().any(|line| line.contains("Black Mage Lv 1")));
        assert!(!lines.iter().any(|line| line.contains("Medic Restore")));
        resumed.key(KeyCode::KeyI, false);
        assert!(!resumed
            .interaction_lines()
            .iter()
            .any(|line| line.contains("Medic Restore")));
    }

    #[test]
    fn career_panel_selects_learns_consumes_inputs_and_casts_through_real_adapter() {
        use world_core::{
            authority::Action, job_content::StarterScroll as Scroll, jobs::Job, magic::Spell,
        };
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let guide = play.npcs.iter().find(|n| n.id == GUIDE).unwrap().position;
        let mut snapshot = play.snapshot(42);
        snapshot.position = (guide + Vec3::Z * 1.2).to_array();
        snapshot.health.hp = 42;
        play.restore(snapshot.clone(), 42).unwrap();
        assert_eq!(play.key(KeyCode::KeyK, false), KeyAction::Handled);
        assert!(play.editing());
        assert_eq!(play.hud_context(), HudContext::Career);
        for _ in 0..2 {
            play.key(KeyCode::ArrowDown, false);
        }
        let before = play.snapshot(42);
        assert_eq!(play.key(KeyCode::Enter, true), KeyAction::Ignored);
        assert_eq!(play.snapshot(42), before);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.career.main(), Some(Job::WhiteMage));
        assert_eq!(play.inventory.count(Scroll::Healing.item()), 1);
        let before = play.snapshot(42);
        play.key(KeyCode::Space, false);
        play.update(Vec2::ZERO, 0.05);
        assert_eq!(play.player.position.to_array(), before.position);
        assert_eq!(play.health, before.health);
        for _ in 0..4 {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        assert!(play.career.knows(Scroll::Healing.spell()));
        assert_eq!(play.inventory.count(Scroll::Healing.item()), 0);
        let learned = play.snapshot(42);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.snapshot(42), learned);
        play.key(KeyCode::Escape, false);
        assert!(!play.editing());
        assert_eq!(play.bar_actions()[2], Action::Mend);
        assert_eq!(play.bar_actions().len(), 7);
        assert!(!play.bar_actions().contains(&Action::Brace));
        let before = play.snapshot(42);
        play.key(KeyCode::KeyJ, false);
        assert_eq!(play.snapshot(42), before);
        assert!(play.notice.as_ref().unwrap().contains("training-only"));
        play.key(KeyCode::Digit2, false);
        assert_eq!(play.magic.spell, Spell::Mend);
        assert_eq!(play.magic.mana, 32);
        assert_eq!(play.magic.casting, Some(0));
        for _ in 0..60 {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        assert_eq!(play.health.hp, 77);
        let magic = play.magic;
        play.key(KeyCode::Digit3, false);
        assert_eq!(play.health.hp, 100);
        assert_eq!(play.magic, magic);
        assert_eq!(
            play.career.benediction_cooldown(),
            world_core::job_content::BENEDICTION_RECAST
        );
        let used = play.snapshot(42);
        play.key(KeyCode::Digit3, true);
        assert_eq!(play.snapshot(42), used);
        play.key(KeyCode::Digit3, false);
        assert_eq!(play.snapshot(42), used);
        assert!(play
            .interaction_lines()
            .iter()
            .any(|line| line.contains("White Mage")));
    }

    #[test]
    fn game_menu_freezes_live_cast_blocks_shortcuts_and_restores_pause_choice() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let mut snapshot = play.snapshot(42);
        snapshot.health.hp = 70;
        assert!(snapshot.magic.begin());
        play.restore(snapshot.clone(), 42).unwrap();
        if play.paused {
            play.key(KeyCode::KeyP, false);
        }
        assert!(!play.paused);
        play.key(KeyCode::Escape, false);
        assert!(play.paused && play.pause_menu_open() && play.editing());
        let frozen = play.snapshot(42);
        for key in [
            KeyCode::KeyP,
            KeyCode::Digit4,
            KeyCode::Space,
            KeyCode::F9,
            KeyCode::KeyI,
            KeyCode::KeyT,
            KeyCode::KeyR,
        ] {
            play.key(key, false);
            play.update(Vec2::Y, 1. / 60.);
        }
        assert_eq!(play.snapshot(42), frozen);
        assert!(play
            .chat_key(Some(KeyCode::KeyT), false, Some("leak"))
            .is_none());
        play.key(KeyCode::Escape, false);
        assert!(!play.paused && !play.pause_menu_open());
        play.update(Vec2::ZERO, 1. / 60.);
        assert_ne!(play.magic, frozen.magic);
        play.key(KeyCode::KeyP, false);
        play.open_pause_menu();
        play.key(KeyCode::Enter, false);
        assert!(play.paused && !play.pause_menu_open());
    }
    #[test]
    fn asynchronous_menu_save_gates_duplicates_and_exits_only_after_receipt() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-pending-menu-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = crate::save::SaveStore::new(&root, 42);
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        play.open_pause_menu();
        play.save_key(KeyCode::ArrowDown, false, &store);
        play.save_key(KeyCode::ArrowDown, false, &store);
        let before = play.snapshot(42);
        assert_eq!(
            play.save_key(KeyCode::Enter, false, &store),
            KeyAction::Handled
        );
        assert!(play.saving() && play.editing() && play.online());
        assert!(!play.take_saved_exit());
        assert!(play
            .interaction_lines()
            .iter()
            .any(|line| line.contains("Saving journey")));
        for _ in 0..8 {
            for key in [
                KeyCode::F5,
                KeyCode::F9,
                KeyCode::Enter,
                KeyCode::Escape,
                KeyCode::KeyP,
                KeyCode::Digit4,
                KeyCode::KeyW,
            ] {
                assert_eq!(play.save_key(key, false, &store), KeyAction::Handled);
            }
            assert!(!play.take_saved_exit());
            assert_eq!(play.snapshot(42), before);
            assert!(play.pause_menu_open() && play.saving());
        }
        assert_eq!(play.wait_for_save(), KeyAction::Exit);
        assert!(!play.saving() && play.online());
        assert_eq!(store.read().unwrap(), before);
        assert!(play
            .interaction_lines()
            .iter()
            .any(|line| line == "Journey saved."));
        assert!(!play.take_saved_exit(), "receipt requested exit twice");
        drop(play);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn asynchronous_load_keeps_unsaved_state_camera_and_input_gates_until_receipt() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-pending-load-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = crate::save::SaveStore::new(&root, 42);
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        play.yaw = 0.8;
        play.pitch = 0.6;
        play.distance = 8.;
        play.save_key_and_wait(KeyCode::F5, false, &store);
        let saved = store.read().unwrap();
        let bytes = std::fs::read(&store.path).unwrap();
        play.update(Vec2::X, 0.1);
        play.yaw = 1.2;
        play.pitch = 0.4;
        play.distance = 6.;
        let before = play.snapshot(42);
        assert_ne!(before, saved);
        assert_eq!(
            play.save_key(KeyCode::F9, false, &store),
            KeyAction::Handled
        );
        assert!(play.loading() && play.storage_pending() && play.editing());
        assert!(!play.saving());
        assert!(play.interaction_lines()[0].contains("Loading journey"));
        for key in [
            KeyCode::F5,
            KeyCode::F9,
            KeyCode::Escape,
            KeyCode::KeyP,
            KeyCode::Space,
            KeyCode::KeyW,
        ] {
            assert_eq!(play.save_key(key, false, &store), KeyAction::Handled);
            assert_eq!(play.snapshot(42), before);
        }
        assert!(!play.take_saved_exit());
        play.wait_for_save();
        assert!(!play.storage_pending() && play.online());
        assert_eq!(play.snapshot(42), saved);
        assert_eq!(std::fs::read(&store.path).unwrap(), bytes);
        drop(play);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn game_menu_save_failure_retry_and_deliberate_discard_do_not_exit_early() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-game-menu-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        // A file in place of the save parent gives a deterministic write failure.
        std::fs::write(&root, b"preserve").unwrap();
        let store = crate::save::SaveStore::new(&root, 42);
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        play.open_pause_menu();
        for _ in 0..2 {
            play.save_key_and_wait(KeyCode::ArrowDown, false, &store);
        }
        assert_eq!(
            play.save_key_and_wait(KeyCode::Enter, true, &store),
            KeyAction::Handled
        );
        assert_eq!(
            play.save_key_and_wait(KeyCode::Enter, false, &store),
            KeyAction::Handled
        );
        assert!(play.pause_menu_open() && play.paused);
        assert!(play
            .interaction_lines()
            .iter()
            .any(|line| line.contains("Save failed:")));
        assert_eq!(std::fs::read(&root).unwrap(), b"preserve");
        std::fs::remove_file(&root).unwrap();
        assert_eq!(
            play.save_key_and_wait(KeyCode::Enter, false, &store),
            KeyAction::Exit
        );
        assert_eq!(store.read().unwrap(), play.snapshot(42));
        play.key(KeyCode::ArrowDown, false);
        assert_eq!(play.key(KeyCode::Enter, false), KeyAction::Handled);
        assert!(play.interaction_lines()[0].contains("Exit without saving?"));
        assert_eq!(play.key(KeyCode::Enter, true), KeyAction::Ignored);
        assert_eq!(play.key(KeyCode::Escape, false), KeyAction::Handled);
        assert!(play.pause_menu_open());
        assert_eq!(play.key(KeyCode::Enter, false), KeyAction::Handled);
        assert_eq!(play.key(KeyCode::Enter, false), KeyAction::Exit);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn elvaan_prepared_policy_failure_preserves_destination_and_active_state() {
        use world_core::{
            appearance::{
                assembly_for, calibration_identity, Appearance, AvatarDescriptor,
                PresentationCapabilities, REQUIRED_FEATURES,
            },
            area::{Binding, Definition},
            race_attributes::Readiness,
        };
        let root = std::env::temp_dir().join(format!(
            "ffxi-elvaan-prepared-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let build = |scene, ready| {
            let area = Arc::new(
                Definition::new_with_spawn(
                    Binding {
                        scene,
                        area_ordinal: 100,
                        entity_slot: 6820,
                        entity_source: 91,
                        area_source: 92,
                    },
                    vec![],
                    Vec3::ZERO,
                )
                .unwrap(),
            );
            Authority::new_area(
                CollisionWorld::new([
                    [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                    [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
                ]),
                Vec2::ZERO,
                scene,
                area,
            )
            .unwrap()
            .with_attribute_content(true)
            .unwrap()
            .with_race_attribute_content(ready)
            .unwrap()
        };
        let caps = |scene| {
            PresentationCapabilities::new(
                scene,
                [Appearance::Default, Appearance::ElvaanMale]
                    .into_iter()
                    .map(|a| {
                        AvatarDescriptor::verified(
                            a,
                            assembly_for(a).unwrap_or(1),
                            calibration_identity(a),
                            REQUIRED_FEATURES,
                        )
                        .unwrap()
                    })
                    .collect(),
            )
            .unwrap()
        };
        let mut client = Client::shared_with_campaign_admitted(
            build(42, true),
            root.clone(),
            crate::save::SaveStore::new(&root, 42),
            Arc::new(world_host::connections::Graph::default()),
            false,
            Some(world_core::campaign::Campaign::SanDoria),
            Some(caps(42)),
            Some(Readiness::from_source(42, world_core::race_attributes::SOURCE).unwrap()),
        )
        .unwrap();
        client
            .enter_with_starting_job(
                "ElvaanProof".into(),
                Appearance::ElvaanMale,
                Some(world_core::jobs::Job::Warrior),
            )
            .unwrap();
        let mut active = PlayState::from_client(client, None);
        let before = active.snapshot(42);
        let profile = std::fs::read(root.join("character.profile")).unwrap();
        for ready in [false, true] {
            // A presentation-only adapter deliberately has no gameplay receipt.
            let destination = Client::shared_with_campaign_presented(
                build(43, ready),
                root.clone(),
                crate::save::SaveStore::new(&root, 43),
                Arc::new(world_host::connections::Graph::default()),
                false,
                Some(world_core::campaign::Campaign::SanDoria),
                Some(caps(43)),
            )
            .unwrap();
            let mut prepared = PlayState::from_client(destination, None);
            let prior = prepared.snapshot(43);
            let error = active
                .begin_enter_prepared(
                    &mut prepared,
                    crate::save::SaveStore::new(&root, 43),
                    false,
                    None,
                )
                .err()
                .expect("missing policy proof");
            assert!(error.contains("race policy readiness"), "{error}");
            assert_eq!(active.snapshot(42), before);
            assert_eq!(prepared.snapshot(43), prior);
            assert_eq!(
                std::fs::read(root.join("character.profile")).unwrap(),
                profile
            );
            let retained = prepared
                .authority
                .take_prepared()
                .expect("rejection must not consume destination");
            assert_eq!(retained.state().race_attributes_available, ready);
            assert!(retained.state().career.main().is_none());
        }
        drop(active);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn shared_presentation_transfer_keeps_entry_camera_and_spent_items() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-viewer-transfer-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let first_store = crate::save::SaveStore::new(&root, 42);
        let second_store = crate::save::SaveStore::new(&root, 43);
        let floor = lock_test_floor(false);
        let (mut first, mut entry) =
            PlayState::connect_shared(&floor, root.clone(), first_store.clone()).unwrap();
        entry.key_and_wait(None, false, Some("Explorer"));
        entry.key_and_wait(Some(KeyCode::Enter), false, None);
        first.update(Vec2::ZERO, 0.);
        first.yaw = 0.8;
        first.pitch = 0.6;
        first.distance = 8.;
        first.key(KeyCode::KeyP, false);
        let original = first.snapshot(42);
        let (mut prepared, _) =
            PlayState::connect_shared(&floor, root.clone(), second_store.clone()).unwrap();
        let mut request = first
            .begin_enter_prepared(&mut prepared, second_store.clone(), false, None)
            .unwrap();
        assert_eq!(
            first.snapshot(42),
            original,
            "submission must retain the source presentation"
        );
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        let (mut second, second_entry) = loop {
            if let Some(result) = first.poll_enter_prepared(&mut request, second_store.clone()) {
                break result.unwrap();
            }
            assert_eq!(first.snapshot(42), original);
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(1));
        };
        assert!(second_entry.playing);
        assert_eq!(second_entry.name(), Some("Explorer"));
        assert!(second.paused);
        assert_eq!(second.inventory, original.inventory);
        second.key(KeyCode::KeyP, false);
        let scout = second.npcs.iter().find(|n| n.id == SCOUT).unwrap().position;
        walk_to(&mut second, scout, 1.9);
        second.update(Vec2::ZERO, 0.);
        assert!(second.command(Command::Practice));
        for _ in 0..240 {
            if !second.practice.unwrap().active() {
                break;
            }
            if second.practice.unwrap().cooldown == 0 {
                second.command(Command::Attack);
            }
            second.update(Vec2::ZERO, 1. / 60.);
        }
        assert_eq!(second.progression.wins, 1);
        assert!(second.command(Command::UseSalve));
        let spent = second.inventory;
        let (mut prepared, _) =
            PlayState::connect_shared(&floor, root.clone(), first_store.clone()).unwrap();
        let (mut returned, entry) = second
            .enter_prepared(&mut prepared, first_store.clone(), false, None)
            .unwrap();
        assert!(entry.playing);
        assert_eq!(returned.inventory, spent);
        assert_eq!(returned.progression.wins, 1);
        assert_eq!(
            (returned.yaw, returned.pitch, returned.distance),
            (original.yaw, original.pitch, original.distance)
        );
        assert!(!first_store.path.exists() && !second_store.path.exists());
        let bytes = std::fs::read(returned.save_path().unwrap()).unwrap();
        let (mut fresh, mut entry) =
            PlayState::connect_shared(&floor, root.clone(), second_store).unwrap();
        entry.key_and_wait(Some(KeyCode::Enter), false, None);
        fresh.update(Vec2::ZERO, 0.);
        let (mut prepared, _) =
            PlayState::connect_shared(&floor, root.clone(), first_store.clone()).unwrap();
        let (loaded, entry) = fresh
            .enter_prepared(&mut prepared, first_store.clone(), true, None)
            .unwrap();
        assert!(entry.playing);
        assert_eq!(loaded.inventory, spent);
        assert_eq!(loaded.progression.wins, 1);
        assert_eq!(std::fs::read(loaded.save_path().unwrap()).unwrap(), bytes);
        assert_eq!(
            returned.saved_record(&first_store).unwrap().inventory,
            spent
        );
        returned.active(false);
        std::fs::remove_dir_all(root).unwrap();
    }
    fn walk_to(play: &mut PlayState, target: Vec3, radius: f32) {
        for _ in 0..1800 {
            let delta = target - play.player.position;
            if delta.xz().length() < radius {
                return;
            }
            play.update(Vec2::new(delta.x, -delta.z).normalize_or_zero(), 1. / 60.);
        }
        panic!(
            "task route blocked: player={:?} target={target:?}",
            play.player.position
        );
    }

    /// Back away from `from` until the player is `to` units out. The camera
    /// lock keeps the view on the target, so the input is backwards in view
    /// space; walking towards a point behind the player would steer by the
    /// locked yaw and go nowhere.
    fn back_away(play: &mut PlayState, from: Vec3, to: f32) {
        for _ in 0..1800 {
            if from.distance(play.player.position) >= to {
                return;
            }
            play.update(Vec2::new(0., -1.), 1. / 60.);
        }
        panic!(
            "could not back {to} units off: player={:?}",
            play.player.position
        );
    }

    pub(super) fn lock_test_floor(wall: bool) -> MeshData {
        let mut mesh = MeshData::new();
        for t in [
            [[-50., 0., -50.], [50., 0., 50.], [50., 0., -50.]],
            [[-50., 0., -50.], [-50., 0., 50.], [50., 0., 50.]],
        ] {
            mesh.push_triangle(t[0], t[1], t[2], [0., 1., 0.], [1.; 3]);
        }
        if wall {
            for t in [
                [[20., 0., -50.], [20., 5., -50.], [20., 5., 50.]],
                [[20., 0., -50.], [20., 5., 50.], [20., 0., 50.]],
            ] {
                mesh.push_triangle(t[0], t[1], t[2], [1., 0., 0.], [1.; 3]);
            }
        }
        mesh
    }
    #[test]
    fn controls_panel_consumes_actions_and_movement_without_stopping_unpaused_time() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        assert_eq!(play.key(KeyCode::F1, true), KeyAction::Ignored);
        assert_eq!(play.hud_context(), HudContext::World);
        play.key(KeyCode::KeyI, false);
        play.key(KeyCode::F1, false);
        assert!(play.editing());
        assert_eq!(play.hud_context(), HudContext::Help);
        let before = play.snapshot(42);
        let path = std::env::temp_dir().join(format!("ffxi-help-no-write-{}", std::process::id()));
        let store = crate::save::SaveStore::new(&path, 42);
        for key in [
            KeyCode::KeyR,
            KeyCode::KeyE,
            KeyCode::Space,
            KeyCode::KeyV,
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::KeyJ,
            KeyCode::KeyI,
            KeyCode::F5,
            KeyCode::F9,
        ] {
            assert_eq!(
                play.save_key_and_wait(key, false, &store),
                KeyAction::Handled
            );
        }
        assert_eq!(play.snapshot(42), before);
        assert!(!store.path.exists());
        assert!(play
            .chat_key(Some(KeyCode::KeyT), false, Some("t"))
            .is_none());
        // The window does not stop the run.
        play.update(Vec2::X, 1. / 60.);
        assert_ne!(play.player.position.to_array(), before.position);
        assert!(play.clock.ticks() > before.clock.ticks());
        play.key(KeyCode::KeyP, false);
        assert!(play.paused);
        let clock = play.clock;
        play.update(Vec2::X, 1. / 60.);
        assert_eq!(play.clock, clock);
        assert_eq!(play.key(KeyCode::Escape, false), KeyAction::Handled);
        assert!(!play.editing());
        assert!(play.paused);
        assert_eq!(play.hud_context(), HudContext::World);
    }
    #[test]
    fn camera_volume_stops_before_close_wall_without_changing_zoom_or_gameplay() {
        let mut play = PlayState::new(&lock_test_floor(true)).unwrap();
        let mut saved = play.snapshot(42);
        saved.position = [19.65, 0., 0.];
        saved.yaw = std::f32::consts::FRAC_PI_2;
        saved.pitch = 0.15;
        play.restore(saved.clone(), 42).unwrap();
        for distance in [2., 8., 18.] {
            play.distance = distance;
            let before = play.snapshot(42);
            for aspect in [0.5, 16. / 9., 3.5, 8.] {
                let (vp, eye) = play.camera(aspect);
                assert!(vp.is_finite() && eye.is_finite());
                assert!(
                    eye.x < 19.85 && eye.x > 19.65,
                    "camera crossed nearby wall: {eye:?}"
                );
                let target = play.player.position + Vec3::Y * 1.15;
                let forward = (target - eye).normalize();
                let right = forward.cross(Vec3::Y).normalize();
                let up = right.cross(forward);
                // Stage G1: the original's near plane 0.1 and f = 350 FOV
                // (was 0.05 and 50°).
                let near = follow_camera::NEAR;
                let half_height =
                    near * (follow_camera::vertical_fov(follow_camera::FOCAL_DEFAULT) * 0.5).tan();
                for x in [-1., 1.] {
                    for y in [-1., 1.] {
                        let corner = eye
                            + forward * near
                            + right * x * half_height * aspect
                            + up * y * half_height;
                        assert!(corner.x < 20., "near plane crossed wall: {corner:?}");
                    }
                }
                assert_eq!(play.snapshot(42), before);
            }
        }
        play.yaw = -std::f32::consts::FRAC_PI_2;
        let target = play.player.position + Vec3::Y * 1.15;
        let (_, eye) = play.camera(16. / 9.);
        assert!(
            (eye.distance(target) - 18.).abs() < 1e-4,
            "clear view must recover requested zoom immediately"
        );
        for aspect in [f32::NAN, f32::INFINITY, 0.] {
            assert!(play.camera(aspect).0.is_finite());
        }
    }

    /// A closed room 3 units across and 2.6 high around the player (a
    /// tight interior: a Mog House corner, a ship cabin).
    fn tight_room() -> MeshData {
        let mut mesh = lock_test_floor(false);
        let (h, top) = (1.5f32, 2.6f32);
        let quad = |mesh: &mut MeshData, c: [[f32; 3]; 4], n: [f32; 3]| {
            mesh.push_triangle(c[0], c[1], c[2], n, [1.; 3]);
            mesh.push_triangle(c[0], c[2], c[3], n, [1.; 3]);
        };
        quad(
            &mut mesh,
            [[h, 0., -h], [h, top, -h], [h, top, h], [h, 0., h]],
            [-1., 0., 0.],
        );
        quad(
            &mut mesh,
            [[-h, 0., -h], [-h, 0., h], [-h, top, h], [-h, top, -h]],
            [1., 0., 0.],
        );
        quad(
            &mut mesh,
            [[-h, 0., h], [h, 0., h], [h, top, h], [-h, top, h]],
            [0., 0., -1.],
        );
        quad(
            &mut mesh,
            [[-h, 0., -h], [-h, top, -h], [h, top, -h], [h, 0., -h]],
            [0., 0., 1.],
        );
        quad(
            &mut mesh,
            [[-h, top, -h], [-h, top, h], [h, top, h], [h, top, -h]],
            [0., -1., 0.],
        );
        mesh
    }
    /// Headless probe of a tight interior: whatever the bearing, pitch,
    /// distance and zoom, and while orbiting, the eye and the whole near
    /// plane stay inside the room (the camera never clips through a wall,
    /// the floor or the ceiling).
    #[test]
    fn the_camera_never_leaves_a_tight_room() {
        let mut play = PlayState::new(&tight_room()).unwrap();
        let mut saved = play.snapshot(42);
        saved.position = [0.3, 0., -0.2];
        play.restore(saved, 42).unwrap();
        let inside = |p: Vec3| p.x.abs() < 1.5 && p.z.abs() < 1.5 && p.y > 0. && p.y < 2.6;
        let mut checked = 0;
        for focal in [follow_camera::FOCAL_MIN, follow_camera::FOCAL_MAX] {
            for pitch in [-0.1f32, 0.4, 1.2] {
                for distance in [2f32, 6., 18.] {
                    play.camera_rig = follow_camera::Rig {
                        focal,
                        focal_target: focal,
                        ..follow_camera::Rig::default()
                    };
                    play.pitch = pitch;
                    play.distance = distance;
                    play.yaw = 0.;
                    for frame in 0..90 {
                        // Orbit a full turn over the 90 frames.
                        play.orbit_horizontal(std::f32::consts::TAU / 90.);
                        play.camera_tick(1. / 60., follow_camera::Input::default());
                        play.pitch = pitch;
                        for aspect in [16. / 9., 3.5] {
                            let (vp, eye) = play.camera(aspect);
                            assert!(vp.is_finite());
                            assert!(
                                inside(eye),
                                "f {focal} pitch {pitch} d {distance} frame {frame}: {eye:?}"
                            );
                            let inverse = vp.inverse();
                            for x in [-1f32, 1.] {
                                for y in [-1f32, 1.] {
                                    let corner = inverse.project_point3(Vec3::new(x, y, 0.));
                                    assert!(
                                        inside(corner),
                                        "near plane out at f {focal} pitch {pitch} d {distance} \
                                         frame {frame}: {corner:?}"
                                    );
                                }
                            }
                            checked += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(checked, 2 * 3 * 3 * 90 * 2);
    }

    #[test]
    fn own_sounds_fall_off_with_the_follow_camera_distance() {
        // Stage S3q: the player's emote sounds use the creation falloff.
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        play.pitch = 0.2;
        play.distance = 3.;
        let near = play.own_sound_gain(16. / 9.);
        play.distance = 14.;
        let far = play.own_sound_gain(16. / 9.);
        assert!(near > 0.9 && near <= 1., "{near}");
        assert!(far > 0. && far < near, "{far}");
    }
    #[test]
    fn the_camera_looks_at_a_rider_in_the_saddle() {
        // A Hume-sized body whose hips ride 1.7 up: 0.74 above its
        // standing hips; the saddle height is held at 2.5.
        let lift = ride_lift(Some(1.7), 1., 1.92);
        assert!((lift - 0.74).abs() < 1e-5, "{lift}");
        assert!((mounted_look_height(1.92, lift) - 1.5).abs() < 1e-5);
        // A small body is not held: 0.6 of its height in the saddle.
        let small = ride_lift(Some(1.1), 1., 1.0);
        assert!((mounted_look_height(1.0, small) - 0.6 * 1.6).abs() < 1e-5);
        // A larger size scales the hips with the body.
        assert!((ride_lift(Some(1.0), 2., 2.0) - 1.).abs() < 1e-5);
        // No seat, a seat below the standing hips, or nonsense: no lift.
        assert_eq!(ride_lift(None, 1., 1.92), 0.);
        assert_eq!(ride_lift(Some(0.5), 1., 1.92), 0.);
        assert_eq!(ride_lift(Some(f32::NAN), 1., 1.92), 0.);
        assert_eq!(ride_lift(Some(1.7), 1., f32::INFINITY), 0.);
    }
    #[test]
    fn follow_camera_trails_zooms_by_focal_value_and_keeps_save_ranges() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let before = play.snapshot(42);
        // Zoom changes the focal value only, within the original band.
        play.distance = 10.;
        play.zoom(1.);
        assert_eq!(play.distance, 10.);
        // re728: the target moves at once; the drawn value eases to it.
        assert_eq!(play.camera_rig.focal_target, 350. + 30.);
        for _ in 0..120 {
            play.camera_tick(1. / 60., follow_camera::Input::default());
        }
        assert_eq!(play.camera_rig.focal, 350. + 30.);
        for _ in 0..100 {
            play.zoom(1.);
        }
        assert_eq!(play.camera_rig.focal_target, follow_camera::FOCAL_MAX);
        play.zoom(-1e9);
        assert_eq!(play.camera_rig.focal_target, follow_camera::FOCAL_MIN);
        play.distance = 10.;
        // The eye drifts toward a 6-unit trailing distance at any frame rate.
        play.pitch = 0.;
        play.distance = 12.;
        for _ in 0..600 {
            play.camera_tick(1. / 60., follow_camera::Input::default());
        }
        assert!((play.distance - 6.).abs() < 0.01, "{}", play.distance);
        // Eye height input raises the eye; pitch stays inside the save range.
        for _ in 0..600 {
            play.camera_tick(
                1. / 30.,
                follow_camera::Input {
                    yaw: 0.,
                    height: 1.,
                },
            );
        }
        assert!(play.pitch <= 1.3 && play.pitch > 1.2);
        assert!((2.0..=18.0).contains(&play.distance));
        // Yaw input: 0.0279 rad/tick at the reference distance 6.
        play.pitch = 0.;
        play.distance = 6.;
        let yaw = play.yaw;
        play.camera_tick(
            1. / 60.,
            follow_camera::Input {
                yaw: 1.,
                height: 0.,
            },
        );
        assert!((play.yaw - yaw - follow_camera::YAW_PER_TICK).abs() < 1e-4);
        // Home eases the eye behind the player's facing (heading 0 → +Z,
        // so behind is yaw π).
        play.key(KeyCode::Home, false);
        for _ in 0..30 {
            play.camera_tick(1. / 60., follow_camera::Input::default());
        }
        let behind = (play.yaw - std::f32::consts::PI + std::f32::consts::PI)
            .rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        assert!(behind.abs() < 0.6, "yaw {}", play.yaw);
        // The look-at point is 0.6 × the model height; the world is unchanged.
        play.set_model_height(world_core::appearance::Appearance::Default, Some(1.0));
        assert!((play.look_target().y - play.player.position.y - 0.6).abs() < 1e-5);
        play.set_model_height(world_core::appearance::Appearance::Default, Some(f32::NAN));
        assert!((play.look_target().y - play.player.position.y - 1.15).abs() < 1e-5);
        // Sizes: one uniform root scale; the focus follows the scaled height.
        use world_core::appearance::{Appearance, Hair, Look, Size};
        let plain = play.actor_model();
        play.set_player_presentation(
            Appearance::Galka,
            Look::new(4, Hair::B, Size::Medium).unwrap(),
            Some(2.0),
        );
        assert_eq!(play.player_scale(), 1.);
        assert_eq!(play.actor_model(), plain, "medium is unchanged");
        assert!((play.model_height() - 2.0).abs() < 1e-6);
        play.set_player_presentation(
            Appearance::Galka,
            Look::new(4, Hair::B, Size::Large).unwrap(),
            Some(2.0),
        );
        let scale = 1. / 0.96;
        assert!((play.player_scale() - scale).abs() < 1e-6);
        assert!((play.model_height() - 2.0 * scale).abs() < 1e-5);
        assert!((play.look_target().y - play.player.position.y - 1.2 * scale).abs() < 1e-5);
        let sized = play.actor_model();
        assert!((sized.transform_vector3(Vec3::Y).length() - scale).abs() < 1e-5);
        assert_eq!(sized.w_axis, plain.w_axis, "scaled about the feet");
        play.set_player_presentation(
            Appearance::Default,
            Look::new(7, Hair::A, Size::Small).unwrap(),
            Some(1.8),
        );
        assert!((play.player_scale() - 0.95).abs() < 1e-6);
        assert!((play.model_height() - 1.71).abs() < 1e-5);
        play.set_player_presentation(
            Appearance::Default,
            Appearance::Default.implied_look(),
            Some(f32::NAN),
        );
        assert_eq!(play.actor_model(), plain);
        for bad in [f32::NAN, 0., -1.] {
            play.camera_tick(bad, follow_camera::Input::default());
        }
        let mut after = play.snapshot(42);
        after.yaw = before.yaw;
        after.pitch = before.pitch;
        after.distance = before.distance;
        assert_eq!(after, before);
    }
    #[test]
    fn close_lock_separates_opponent_and_preserves_user_zoom_and_manual_camera() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let guide = play.npcs.iter().find(|n| n.id == GUIDE).unwrap().position;
        let mut saved = play.snapshot(42);
        saved.position = (guide - Vec3::Z * 2.).to_array();
        saved.pitch = 0.2;
        saved.distance = 2.;
        play.restore(saved.clone(), 42).unwrap();
        assert!(play.select_camera_npc(GUIDE));
        let before = play.snapshot(42);
        let (vp, eye) = play.camera(16. / 9.);
        let project = |point: Vec3| {
            let clip = vp * point.extend(1.);
            assert!(clip.w > 0.);
            clip.truncate() / clip.w
        };
        let player = project(play.player.position + Vec3::Y * 1.15);
        let opponent = project(guide + Vec3::Y * 1.15);
        // The original's framing: both in view and apart on screen, the
        // camera looking at the point between them from within its band.
        assert!(player.truncate().distance(opponent.truncate()) > 0.2);
        assert!(opponent.x.abs() < 0.95 && opponent.y.abs() < 0.95);
        assert!(player.x.abs() < 0.95 && player.y.abs() < 0.95);
        let mid = (play.player.position + guide) * 0.5 + Vec3::Y * 1.15;
        let (lo, hi) = target_view::band(guide.distance(play.player.position), 350.);
        let d = eye.distance(mid);
        assert!(d > lo - 1e-3 && d < hi + 1e-3, "{d} not in {lo}..{hi}");
        assert!(play.camera_look().0.distance(mid) < 1e-4);
        assert_eq!(play.snapshot(42), before);
        play.orbit_horizontal(0.);
        assert_eq!(play.locked_npc(), None);
        let (_, eye) = play.camera(16. / 9.);
        assert!((eye.distance(play.player.position + Vec3::Y * 1.15) - 2.).abs() < 0.001);
        assert_eq!(play.snapshot(42), before);
    }

    #[test]
    fn locked_side_camera_keeps_its_near_plane_in_front_of_wall() {
        let mut play = PlayState::new(&lock_test_floor(true)).unwrap();
        let mut saved = play.snapshot(42);
        saved.position = [19.65, 0., 0.];
        saved.pitch = 0.15;
        play.restore(saved.clone(), 42).unwrap();
        assert!(play.select_camera_npc(GUIDE));
        let before = play.snapshot(42);
        for aspect in [0.5, 16. / 9., 3.5, 8.] {
            let (vp, eye) = play.camera(aspect);
            assert!(vp.is_finite() && eye.x < 19.85);
            let forward = (play.player.position + Vec3::Y * 1.15 - eye).normalize();
            let right = forward.cross(Vec3::Y).normalize();
            let up = right.cross(forward);
            let half_height = 0.05 * 25f32.to_radians().tan();
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    let corner = eye
                        + forward * 0.05
                        + right * x * half_height * aspect
                        + up * y * half_height;
                    assert!(corner.x < 20., "locked near plane crossed wall: {corner:?}");
                }
            }
        }
        assert_eq!(play.snapshot(42), before);
    }

    /// A real host fight: the player's melee results reach the battle log,
    /// the target's shown HP and the feed consumers only when their blow
    /// lands on the body (`result_hold`), never before, the killing blow
    /// (which ends the round) included, and the defeat waits for it.
    #[test]
    fn a_host_melee_result_is_shown_when_the_blow_lands() {
        use crate::result_hold::{Inputs, PlayerRound};
        const LANDING: f32 = 36.;
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let scout = play
            .npcs
            .iter()
            .find(|npc| npc.id == SCOUT)
            .unwrap()
            .position;
        walk_to(&mut play, scout, 1.2);
        assert!(play.select_camera_npc(SCOUT));
        let hold = |play: &mut PlayState| {
            let now = play.clock.ticks();
            let player = play.strike_round().map(|(elapsed, hands)| PlayerRound {
                start: now - u64::from(elapsed),
                hands,
                landings: [Some(LANDING), Some(LANDING)],
            });
            play.update_result_hold(Inputs {
                now,
                scene: Some(1),
                player,
                monster_contact: &mut |_| None,
                action_delay: &mut |_| None,
                present: &|_| true,
                knocked_out: false,
            });
        };
        hold(&mut play);
        assert!(play.result_hold.primed());
        play.key(KeyCode::KeyC, false);
        let max = play.practice.unwrap().max_hp();
        let mut checked = 0;
        let mut defeat_held = false;
        for _ in 0..240 {
            play.update(Vec2::ZERO, 1. / 60.);
            hold(&mut play);
            let round = play.practice.unwrap();
            let now = play.clock.ticks();
            for entry in play.battle.entries() {
                let world_core::battle::Kind::Hit {
                    outgoing: true,
                    source: world_core::battle::Source::Strike,
                    ..
                } = entry.kind
                else {
                    continue;
                };
                let shown = play
                    .shown_battle()
                    .iter()
                    .any(|e| e.sequence == entry.sequence);
                // The impact is 15 ticks into the round; the blow lands at
                // LANDING.
                let lands = entry.tick - 15 + LANDING as u64;
                assert_eq!(shown, now >= lands, "entry at {} seen at {now}", entry.tick);
                if !shown {
                    checked += 1;
                    // The target window keeps the HP from before the hit.
                    assert!(play.shown_round_hp(&round).1 >= round.enemy_hp);
                }
            }
            // A defeat is not shown (nor its death clip started) before its
            // killing blow lands.
            let won_held = play.battle.entries().iter().any(|e| {
                matches!(e.kind, world_core::battle::Kind::Won { .. })
                    && !play.shown_battle().iter().any(|s| s.sequence == e.sequence)
            });
            if won_held {
                defeat_held = true;
                assert_eq!(play.shown_death_lag(SCOUT), None);
            }
            assert!(play.shown_round_hp(&round).1 <= max);
        }
        assert!(checked > 0, "no player hit was held");
        assert!(defeat_held, "the defeat was not held for its blow");
    }

    #[test]
    fn selected_attack_and_disengage_use_host_without_starting_on_selection() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let scout = play
            .npcs
            .iter()
            .find(|npc| npc.id == SCOUT)
            .unwrap()
            .position;
        walk_to(&mut play, scout, 3.5);
        assert!(play.select_camera_npc(SCOUT));
        assert_eq!(play.selected_target, Some(SCOUT));
        assert!(play.practice.is_none());
        play.orbit_horizontal(0.1);
        assert_eq!(play.locked_npc(), None);
        assert_eq!(play.selected_target, Some(SCOUT));
        play.key(KeyCode::KeyC, false);
        assert_eq!(
            play.auto_attack,
            Some(world_core::practice::Opponent::Scout)
        );
        let initial_hp = play.practice.unwrap().enemy_hp;
        for _ in 0..30 {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        assert_eq!(play.practice.unwrap().enemy_hp, initial_hp);
        play.orbit_horizontal(-play.yaw);
        walk_to(&mut play, scout, 1.2);
        play.update(Vec2::ZERO, 1. / 60.);
        let hp = play.practice.unwrap().enemy_hp;
        play.key(KeyCode::KeyC, false);
        assert_eq!(play.auto_attack, None);
        assert_eq!(play.practice.unwrap().player_swing, None);
        for _ in 0..90 {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        assert_eq!(play.practice.unwrap().enemy_hp, hp);
        assert!(play.practice.unwrap().active());
    }

    #[test]
    fn auto_attack_ui_toggles_and_cancels_for_panels_chat_and_focus() {
        // Field panels, chat, pause and the game menu (which pauses)
        // leave the fight engaged.
        for (key, cancels) in [
            (KeyCode::F1, false),
            (KeyCode::KeyI, false),
            (KeyCode::KeyK, false),
            (KeyCode::KeyT, false),
            (KeyCode::KeyP, false),
            (KeyCode::Escape, false),
        ] {
            let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
            let scout = play
                .npcs
                .iter()
                .find(|npc| npc.id == SCOUT)
                .unwrap()
                .position;
            walk_to(&mut play, scout, 1.2);
            play.key(KeyCode::KeyF, false);
            play.key(KeyCode::KeyC, false);
            assert_eq!(
                play.auto_attack,
                Some(world_core::practice::Opponent::Scout)
            );
            assert!(play
                .interaction_lines()
                .iter()
                .any(|line| line.contains("C Auto ON")));
            play.key(KeyCode::KeyC, true);
            assert!(
                play.auto_attack.is_some(),
                "OS repeat cannot toggle auto-attack"
            );
            if key == KeyCode::KeyT {
                play.chat_key(Some(key), false, None);
            } else {
                play.key(key, false);
            }
            play.update(Vec2::ZERO, 1. / 60.);
            if cancels {
                assert_eq!(play.auto_attack, None, "{key:?} stops auto-attack");
            } else {
                assert!(play.auto_attack.is_some(), "{key:?} keeps auto-attack");
            }
        }
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let scout = play
            .npcs
            .iter()
            .find(|npc| npc.id == SCOUT)
            .unwrap()
            .position;
        walk_to(&mut play, scout, 1.2);
        play.key(KeyCode::KeyF, false);
        play.key(KeyCode::KeyC, false);
        for _ in 0..15 {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        assert_eq!(play.practice.unwrap().enemy_hp, 40);
        // Another window in front: the fight waits and is still engaged
        // on the return.
        play.active(false);
        assert!(play.auto_attack.is_some());
        play.active(true);
        for _ in 0..90 {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        assert!(play.auto_attack.is_some() || play.practice.unwrap().enemy_hp < 40);
        assert!(
            play.practice.unwrap().enemy_hp < 40,
            "the fight goes on after the window comes back"
        );
    }
    #[test]
    fn held_strike_reuses_host_timing_and_stops_when_released_or_blocked() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let scout = play
            .npcs
            .iter()
            .find(|npc| npc.id == SCOUT)
            .unwrap()
            .position;
        walk_to(&mut play, scout, 1.2);
        play.key(KeyCode::KeyF, false);
        assert!(play.repeat_strike(true));
        for _ in 0..60 {
            play.update(Vec2::ZERO, 1. / 60.);
            assert!(!play.repeat_strike(false));
        }
        assert_eq!(
            play.practice.unwrap().enemy_hp,
            40,
            "release must prevent a second strike"
        );
        let ready = play.snapshot(42);
        assert!(!play.repeat_strike(false));
        assert_eq!(play.snapshot(42), ready);
        play.toggle_pause();
        let paused = play.snapshot(42);
        for _ in 0..8 {
            play.update(Vec2::ZERO, 1. / 60.);
            assert!(!play.repeat_strike(true));
        }
        assert_eq!(
            play.snapshot(42),
            paused,
            "paused held strike must not queue or mutate combat"
        );
        play.toggle_pause();
        play.key(KeyCode::F1, false);
        assert!(!play.repeat_strike(true));
        play.key(KeyCode::F1, false);
        let mut accepted = 1;
        for _ in 0..150 {
            accepted += usize::from(play.repeat_strike(true));
            play.update(Vec2::ZERO, 1. / 60.);
        }
        assert_eq!(
            accepted, 3,
            "host cooldown must admit exactly three strikes"
        );
        assert_eq!(
            play.practice.unwrap().outcome,
            world_core::practice::Outcome::Won
        );
        assert_eq!(play.progression.wins, 1);
        assert_eq!(play.progression.xp(), 25);
        assert!(
            !play.repeat_strike(true),
            "completed encounter cannot repeat or duplicate rewards"
        );
    }
    #[test]
    fn pointer_camera_delta_is_finite_clamped_and_preserves_gameplay() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        play.key(KeyCode::Tab, false);
        assert!(play.locked_npc().is_some());
        let before = play.snapshot(42);
        play.orbit_pointer_delta(0., 0.);
        play.orbit_pointer_delta(f32::NAN, 10.);
        assert_eq!(play.snapshot(42), before);
        assert!(play.locked_npc().is_some());
        play.orbit_pointer_delta(40., 20.);
        assert_eq!(play.locked_npc(), None);
        assert!((play.yaw - (before.yaw - 0.2)).abs() < 1e-6);
        assert!((play.pitch - (before.pitch + 0.1)).abs() < 1e-6);
        let mut after = play.snapshot(42);
        after.yaw = before.yaw;
        after.pitch = before.pitch;
        assert_eq!(
            after, before,
            "pointer camera changed authoritative gameplay"
        );
        play.orbit_pointer_delta(0., 10000.);
        assert_eq!(play.pitch, 1.3);
        play.orbit_pointer_delta(0., -10000.);
        assert_eq!(play.pitch, -0.1);
        assert!(play.camera(16. / 9.).0.is_finite());
    }
    #[test]
    fn target_cycle_visits_clear_npcs_wraps_reverses_and_clears_without_combat() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        // re719's order, which this test pins.
        play.target_system = targeting::TargetSystem::Classic;
        let expected: std::collections::HashSet<_> = play
            .npcs
            .iter()
            .filter(|npc| play.target_selection_blocker(Some(npc.id)).is_none())
            .map(|npc| npc.id)
            .collect();
        assert!(expected.len() > 1);
        let mut before = play.snapshot(42);
        let mut visited = Vec::new();
        for _ in 0..expected.len() {
            play.key(KeyCode::Tab, false);
            let id = play.selected_target.unwrap();
            assert_eq!(play.locked_npc(), Some(id));
            assert!(!visited.contains(&id));
            visited.push(id);
            let mut now = play.snapshot(42);
            now.yaw = before.yaw;
            assert_eq!(now, before);
        }
        assert_eq!(
            visited
                .iter()
                .copied()
                .collect::<std::collections::HashSet<_>>(),
            expected
        );
        play.key(KeyCode::Tab, false);
        assert_eq!(play.selected_target, Some(visited[0]));
        play.cycle_target(true, false);
        assert_eq!(play.selected_target, visited.last().copied());
        play.cycle_target(true, false);
        assert_eq!(play.selected_target, Some(visited[visited.len() - 2]));
        let selected = play.selected_target;
        play.cycle_target(true, true);
        assert_eq!(play.selected_target, selected);
        play.orbit_horizontal(0.2);
        assert_eq!(play.locked_npc(), None);
        assert_eq!(play.selected_target, selected);
        play.key(KeyCode::Tab, false);
        assert_ne!(
            play.selected_target, selected,
            "cycling starts from host target after orbit"
        );
        before = play.snapshot(42);
        play.key(KeyCode::Backspace, false);
        assert_eq!(play.selected_target, None);
        assert_eq!(play.locked_npc(), None);
        assert_eq!(play.snapshot(42), before);
    }
    #[test]
    fn battle_view_history_and_chat_never_mutate_combat() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let scout = play
            .npcs
            .iter()
            .find(|npc| npc.id == SCOUT)
            .unwrap()
            .position;
        walk_to(&mut play, scout, 1.2);
        play.key(KeyCode::KeyF, false);
        play.key(KeyCode::KeyC, false);
        for _ in 0..30 {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        assert!(play
            .chat_lines()
            .iter()
            .any(|line| line.contains("Strike hits Scout")));
        let before = play.snapshot(42);
        let auto = play.auto_attack;
        for _ in 0..100 {
            play.chat_key(Some(KeyCode::PageUp), false, None);
        }
        assert_eq!(play.battle_scroll, play.battle.entries().len() - 1);
        let scroll = play.battle_scroll;
        play.chat_key(Some(KeyCode::PageDown), true, None);
        assert_eq!(play.battle_scroll, scroll);
        play.chat_key(Some(KeyCode::F3), false, None);
        assert!(play.chat_lines()[0].starts_with("Local chat"));
        play.chat_key(Some(KeyCode::F3), true, None);
        assert!(!play.battle_view);
        play.chat_key(Some(KeyCode::F3), false, None);
        assert!(play.battle_view);
        assert_eq!(play.snapshot(42), before);
        assert_eq!(play.auto_attack, auto);
        play.key(KeyCode::KeyI, false);
        assert!(play.chat_key(Some(KeyCode::F3), false, None).is_none());
        assert!(play.battle_view);
        play.key(KeyCode::KeyI, false);
        play.chat_key(Some(KeyCode::KeyT), false, None);
        assert!(!play.battle_view);
        assert!(play.chat_open());
        play.chat_key(Some(KeyCode::F3), false, None);
        assert!(!play.battle_view);
        play.chat_key(Some(KeyCode::Escape), false, None);
        assert!(!play.chat_open());
    }
    #[test]
    fn target_cycle_and_clear_preserve_active_fight_and_obey_panel_gates() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        play.target_system = targeting::TargetSystem::Classic;
        let scout = play
            .npcs
            .iter()
            .find(|npc| npc.id == SCOUT)
            .unwrap()
            .position;
        walk_to(&mut play, scout, 1.2);
        play.key(KeyCode::KeyF, false);
        play.key(KeyCode::Tab, false);
        play.key(KeyCode::KeyC, false);
        let round = play.practice;
        let auto = play.auto_attack;
        play.key(KeyCode::Tab, false);
        assert_ne!(play.selected_target, Some(SCOUT));
        assert_eq!(play.practice, round);
        assert_eq!(play.auto_attack, auto);
        let selected = play.selected_target;
        play.key(KeyCode::KeyI, false);
        play.cycle_target(true, false);
        play.key(KeyCode::Backspace, false);
        assert_eq!(play.selected_target, selected);
        play.key(KeyCode::KeyI, false);
        play.key(KeyCode::Backspace, false);
        assert_eq!(play.selected_target, None);
        assert_eq!(play.practice, round);
    }

    /// Tester report 0.142.0-rc17: Tab steps only through what the screen
    /// shows, and leaves the target alone when it shows nothing.
    #[test]
    fn tab_takes_only_what_the_screen_shows() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let scout = play.npcs.iter().find(|n| n.id == SCOUT).unwrap().position;
        let mut saved = play.snapshot(1);
        saved.position = (scout + Vec3::Z * 3.).to_array();
        play.restore(saved, 1).unwrap();
        let eye = play.player.position + Vec3::Y * 2.;
        let look = |at: Vec3| {
            glam::Mat4::perspective_rh(0.8, 16. / 9., 0.1, 500.)
                * glam::Mat4::look_at_rh(eye, at, Vec3::Y)
        };
        // The camera looks away from the Scout, then at it.
        play.drawn_view = Some(look(eye + Vec3::Z * 5.));
        for _ in 0..12 {
            play.key(KeyCode::Tab, false);
            assert_ne!(play.selected_target, Some(SCOUT));
        }
        play.drawn_view = Some(look(scout + Vec3::Y));
        play.key(KeyCode::Backspace, false);
        let mut seen = false;
        for _ in 0..12 {
            play.key(KeyCode::Tab, false);
            let id = play.selected_target.expect("a target on the screen");
            let at = play.npcs.iter().find(|n| n.id == id).unwrap().position;
            assert!(play.on_screen(at));
            seen |= id == SCOUT;
        }
        assert!(seen);
        // Straight up: nothing to take, and the target is kept.
        let kept = play.selected_target;
        play.drawn_view = Some(
            glam::Mat4::perspective_rh(0.8, 16. / 9., 0.1, 500.)
                * glam::Mat4::look_at_rh(eye, eye + Vec3::Y, Vec3::Z),
        );
        play.key(KeyCode::Tab, false);
        assert_eq!(play.selected_target, kept);
    }
    #[test]
    fn re719_tab_takes_a_monster_behind_the_player_and_engaging_does_not_turn() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        play.target_system = targeting::TargetSystem::Classic;
        let scout = play.npcs.iter().find(|n| n.id == SCOUT).unwrap().position;
        // Stand three units past the Scout facing away from it, the camera
        // behind the player looking the same way: the Scout is behind both.
        let place = |play: &mut PlayState| {
            let mut saved = play.snapshot(1);
            saved.position = (scout + Vec3::Z * 3.).to_array();
            saved.heading = 0.;
            play.restore(saved, 1).unwrap();
            play.yaw = std::f32::consts::PI;
        };
        place(&mut play);
        let behind = Vec2::new(
            scout.x - play.player.position.x,
            scout.z - play.player.position.z,
        );
        assert!(
            behind.dot(Vec2::new(
                play.player.heading.sin(),
                play.player.heading.cos()
            )) < 0.
        );
        let nearest = play
            .npcs
            .iter()
            .filter(|n| play.npc_visible(n.id) && play.selectable(n))
            .min_by(|a, b| {
                a.position
                    .distance_squared(play.player.position)
                    .total_cmp(&b.position.distance_squared(play.player.position))
            })
            .unwrap()
            .id;
        assert_eq!(nearest, SCOUT, "fixture: the Scout is the nearest actor");
        // The original rule keeps to the front: it never takes the Scout first.
        play.auto_target = targeting::AutoTarget::InView;
        play.key(KeyCode::Tab, false);
        assert_ne!(play.selected_target, Some(SCOUT));
        play.key(KeyCode::Backspace, false);
        place(&mut play);
        // Any direction (the default): the nearest, behind the camera.
        play.auto_target = targeting::AutoTarget::default();
        assert_eq!(play.auto_target, targeting::AutoTarget::AnyDirection);
        play.key(KeyCode::Tab, false);
        assert_eq!(play.selected_target, Some(SCOUT));
        assert_eq!(play.locked_npc(), Some(SCOUT));
        // Esc leaves a locked target alone and opens the menu; it lets a
        // target neither locked nor fought go first.
        let held = play.selected_target;
        play.key(KeyCode::Escape, false);
        assert!(play.pause_menu_open());
        assert_eq!(play.selected_target, held);
        play.key(KeyCode::Escape, false);
        play.camera_lock = None;
        play.key(KeyCode::Escape, false);
        assert_eq!(play.selected_target, None);
        assert!(!play.pause_menu_open());
        play.key(KeyCode::Escape, false);
        assert!(play.pause_menu_open());
        play.key(KeyCode::Escape, false);
        assert!(!play.pause_menu_open());
        play.key(KeyCode::Tab, false);
        assert_eq!(play.selected_target, Some(SCOUT));
        // Each further Tab steps outward by distance and wraps to the Scout.
        let mut last = play.player.position.distance(scout);
        let mut count = 1;
        loop {
            play.key(KeyCode::Tab, false);
            let id = play.selected_target.unwrap();
            if id == SCOUT {
                break;
            }
            let d = play
                .npcs
                .iter()
                .find(|n| n.id == id)
                .unwrap()
                .position
                .distance(play.player.position);
            assert!(d >= last - 1e-4, "Tab order goes outward by distance");
            last = d;
            count += 1;
            assert!(count < 64);
        }
        // Engaging the Scout leaves the player's own facing (no camera lock).
        play.key(KeyCode::Backspace, false);
        place(&mut play);
        play.key(KeyCode::Tab, false);
        assert_eq!(play.selected_target, Some(SCOUT));
        let heading = play.player.heading;
        play.key(KeyCode::KeyC, false);
        assert!(play.auto_attack.is_some(), "{:?}", play.notice);
        assert_eq!(play.player.heading, heading, "engaging does not turn");
        // Opening the field windows and lists leaves the fight running.
        for key in [KeyCode::KeyK, KeyCode::F8, KeyCode::KeyI, KeyCode::F1] {
            play.key(key, false);
            play.update(Vec2::ZERO, 1. / 60.);
            assert!(play.editing(), "{key:?} opens a window");
            assert!(play.auto_attack.is_some(), "{key:?} keeps auto-attack");
            play.key(KeyCode::Escape, false);
            play.update(Vec2::ZERO, 1. / 60.);
        }
        play.open_weapon_skills();
        play.update(Vec2::ZERO, 1. / 60.);
        assert!(play.auto_attack.is_some(), "weapon skills keep auto-attack");
    }
    /// A downed player gets a window whose button (or Enter) returns them.
    #[test]
    fn a_downed_player_can_click_to_return() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        assert!(play.downed_modal().is_none());
        let mut saved = play.snapshot(1);
        saved.health.hp = 0;
        saved.health.resting = None;
        play.restore(saved.clone(), 1).unwrap();
        if play.paused {
            play.toggle_pause();
        }
        let shown = play.game_modal().expect("the down window is shown");
        assert_eq!(Some(&shown), play.downed_modal().as_ref());
        assert!(play.modal_input(&shown, ui::game::Hit::PassageAction(0)));
        assert!(play.health.hp > 0, "the button returned the player");
        assert!(play.downed_modal().is_none());
        play.restore(saved, 1).unwrap();
        if play.paused {
            play.toggle_pause();
        }
        assert_eq!(play.key(KeyCode::Enter, false), KeyAction::Handled);
        assert!(play.health.hp > 0, "Enter returned the player");
    }
    /// The complaint the modern target system answers: one actor three units
    /// behind the camera, another nine in front of it. Tab takes the one the
    /// view shows, and the one behind stays reachable for a further press.
    #[test]
    fn modern_tab_takes_the_actor_in_view_and_still_reaches_the_one_behind() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        assert_eq!(play.target_system, targeting::TargetSystem::Modern);
        let at =
            |play: &PlayState, id: u32| play.npcs.iter().find(|n| n.id == id).unwrap().position;
        let scout_position = at(&play, SCOUT);
        let guide = at(&play, GUIDE);
        // Stand between them, three units in front of the Scout, facing the
        // Guide: the Scout is behind the player and the camera both.
        let toward_guide = (guide - scout_position).normalize();
        let mut saved = play.snapshot(1);
        saved.position = (scout_position + toward_guide * 3.).to_array();
        saved.heading = toward_guide.x.atan2(toward_guide.z);
        play.restore(saved, 1).unwrap();
        play.yaw = (-toward_guide.x).atan2(-toward_guide.z);
        let offset = |play: &PlayState, id: u32| {
            let d = at(play, id) - play.player.position;
            Vec2::new(d.x, d.z)
        };
        let frame = play.targeting_frame();
        assert!(
            !frame.in_view(offset(&play, SCOUT)),
            "fixture: the Scout is behind the camera"
        );
        assert!(
            frame.in_view(offset(&play, GUIDE)),
            "fixture: the Guide is in view"
        );
        assert!(offset(&play, GUIDE).length() < 50.);
        // The old order takes the nearest, behind the camera.
        play.target_system = targeting::TargetSystem::Classic;
        play.key(KeyCode::Tab, false);
        assert_eq!(
            play.selected_target,
            Some(SCOUT),
            "fixture: the old order grabs what is behind"
        );
        // (The lock turned the camera onto the Scout, which is why the modern
        // order takes it too from here — the view is now what shows it.)
        play.target_system = targeting::TargetSystem::Modern;
        play.key(KeyCode::Backspace, false);
        play.key(KeyCode::Tab, false);
        assert_eq!(play.selected_target, Some(SCOUT));
        // Looking away again: the modern order takes what the view shows.
        play.key(KeyCode::Backspace, false);
        play.yaw = (-toward_guide.x).atan2(-toward_guide.z);
        play.key(KeyCode::Tab, false);
        assert_eq!(play.selected_target, Some(GUIDE));
        // Any direction still works: a further press reaches the Scout, which
        // is last because it stands behind the camera.
        let mut presses = 1;
        while play.selected_target != Some(SCOUT) {
            play.key(KeyCode::Tab, false);
            presses += 1;
            assert!(presses < 8, "the Scout stays reachable");
        }
        assert_eq!(presses, 2, "the actor behind the camera comes last");
        // The fixture's third actor stands 33 units out: past the Standard
        // reach, so Tab never offers it. Widening the reach does.
        assert!(at(&play, 3).distance(play.player.position) > play.target_range);
        play.key(KeyCode::Backspace, false);
        play.target_range = viewer::settings::TargetRange::Original.units();
        let mut seen = vec![];
        for _ in 0..3 {
            play.key(KeyCode::Tab, false);
            seen.push(play.selected_target);
        }
        assert!(
            seen.contains(&Some(3)),
            "the far actor is offered at the original reach: {seen:?}"
        );
    }
    #[test]
    fn camera_wall_push_in_is_immediate_and_eases_back_out() {
        // re728: beside the wall the eye is pulled in at once; turned away
        // from it, the eye eases back out over about a second instead of
        // jumping, and never touches gameplay.
        let mut play = PlayState::new(&lock_test_floor(true)).unwrap();
        let mut saved = play.snapshot(42);
        saved.position = [19.0, 0., 0.];
        saved.yaw = std::f32::consts::FRAC_PI_2;
        saved.pitch = 0.15;
        saved.distance = 6.;
        play.restore(saved, 42).unwrap();
        let before = play.snapshot(42);
        play.camera_tick(1. / 60., follow_camera::Input::default());
        let (_, eye) = play.camera(16. / 9.);
        assert!(eye.x < 19.85, "{eye:?}");
        let pulled = play.camera_rig.clear.unwrap();
        assert!(pulled < 1.5, "{pulled}");
        // Pulled in that close, the eye rises over the head.
        let look = play.camera_look().0;
        assert!(eye.y > look.y + 0.3, "{eye:?} {look:?}");
        // Swing the eye to the open side: the first frame is still close.
        play.yaw = -std::f32::consts::FRAC_PI_2;
        play.camera_tick(1. / 60., follow_camera::Input::default());
        let target = play.camera_look().0;
        let (_, eye) = play.camera(16. / 9.);
        assert!(eye.distance(target) < 1.5, "{}", eye.distance(target));
        for _ in 0..120 {
            play.camera_tick(1. / 60., follow_camera::Input::default());
        }
        let (_, eye) = play.camera(16. / 9.);
        assert!(
            (eye.distance(play.camera_look().0) - play.distance).abs() < 0.05,
            "{} vs {}",
            eye.distance(play.camera_look().0),
            play.distance
        );
        let after = play.snapshot(42);
        assert_eq!(after.position, before.position);
        assert_eq!(after.clock, before.clock);
    }
    #[test]
    fn an_orbit_into_a_pillar_eases_the_eye_in_instead_of_jumping() {
        // re880: orbiting the eye (arrow key) across a pillar 4 units out:
        // the probes meet it ahead of the ray, so the eye's distance falls
        // over several frames rather than in one, and it never sits beyond
        // the pillar.
        let mut mesh = lock_test_floor(false);
        let (x0, x1, z0, z1) = (-30.4f32, -29.6f32, 33.6f32, 34.4f32);
        let c = |x: f32, y: f32, z: f32| [x, y, z];
        for (a, b, cc, d) in [
            (c(x0, 0., z0), c(x1, 0., z0), c(x1, 5., z0), c(x0, 5., z0)),
            (c(x1, 0., z0), c(x1, 0., z1), c(x1, 5., z1), c(x1, 5., z0)),
            (c(x1, 0., z1), c(x0, 0., z1), c(x0, 5., z1), c(x1, 5., z1)),
            (c(x0, 0., z1), c(x0, 0., z0), c(x0, 5., z0), c(x0, 5., z1)),
        ] {
            mesh.push_triangle(a, b, cc, [0., 0., 1.], [1.; 3]);
            mesh.push_triangle(a, cc, d, [0., 0., 1.], [1.; 3]);
        }
        let mut play = PlayState::new(&mesh).unwrap();
        let mut saved = play.snapshot(42);
        saved.position = [-30., 0., 30.];
        saved.yaw = -1.2;
        saved.pitch = 0.1;
        saved.distance = 6.;
        play.restore(saved, 42).unwrap();
        let dt = 1. / 144.;
        let mut reach = Vec::new();
        for _ in 0..200 {
            play.camera_tick(
                dt,
                follow_camera::Input {
                    yaw: 1.,
                    height: 0.,
                },
            );
            let (_, eye) = play.camera(16. / 9.);
            reach.push(eye.xz().distance(play.camera_look().0.xz()));
        }
        let nearest = reach.iter().cloned().fold(f32::MAX, f32::min);
        assert!(nearest < 4., "the pillar pulled the eye in: {nearest}");
        let worst = reach.windows(2).map(|w| w[0] - w[1]).fold(0f32, f32::max);
        assert!(worst < 0.5, "largest one-frame pull {worst}");
    }
    #[test]
    fn the_drawn_player_moves_steadily_between_host_ticks_at_144_hz() {
        // re880: frames at 144 Hz see the host's 60 Hz ticks 0 or 1 at a
        // time; the drawn body (and the look-at point that follows it) move
        // the same distance every frame instead.
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        // Open ground away from the floor's actors.
        let mut saved = play.snapshot(42);
        saved.position = [-40., 0., 40.];
        play.restore(saved, 42).unwrap();
        let before = play.snapshot(42);
        let dt = 1. / 144.;
        let mut host = Vec::new();
        let mut drawn = Vec::new();
        for i in 0..432 {
            play.update(Vec2::new(0., 1.), dt as f32);
            play.observe_drawn(i as f64 * dt);
            play.camera_tick(dt as f32, follow_camera::Input::default());
            host.push(play.player.position);
            drawn.push(play.actor_model().w_axis.truncate());
            assert_eq!(play.drawn_position(), drawn[i]);
        }
        let speed = |v: &[Vec3]| -> Vec<f32> {
            v.windows(2)
                .skip(200)
                .map(|w| w[0].xz().distance(w[1].xz()) / dt as f32)
                .collect()
        };
        let (h, d) = (speed(&host), speed(&drawn));
        let spread = |v: &[f32]| {
            v.iter().cloned().fold(f32::MIN, f32::max) - v.iter().cloned().fold(f32::MAX, f32::min)
        };
        assert!(spread(&h) > 5., "host steps by whole ticks: {}", spread(&h));
        assert!(spread(&d) < 0.5, "drawn speed spread {}", spread(&d));
        let mean = d.iter().sum::<f32>() / d.len() as f32;
        assert!(
            (mean - world_core::collision::RUN_SPEED).abs() < 0.2,
            "{mean}"
        );
        // The drawn body is at most two ticks behind the host.
        let lag = host.last().unwrap().distance(*drawn.last().unwrap());
        assert!(
            lag <= 2. * world_core::collision::RUN_SPEED / 60. + 1e-3,
            "{lag}"
        );
        // Standing still, it settles on the host position exactly.
        for i in 432..480 {
            play.update(Vec2::ZERO, dt as f32);
            play.observe_drawn(i as f64 * dt);
        }
        assert_eq!(play.drawn_position(), play.player.position);
        // Presentation only: the host's own record is untouched by drawing.
        assert_ne!(play.snapshot(42).position, before.position);
    }
    #[test]
    fn the_camera_keeps_its_distance_at_the_gameplay_movement_speed() {
        // At the Gameplay page's 2x movement the follow keeps pace: after
        // five seconds' run the eye trails about as far as at 1x, well
        // inside its 18-unit limit, and the body stays as near the look-at
        // point; without the pace the eye rode that limit.
        let run = |percent: u16| {
            let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
            let mut saved = play.snapshot(42);
            saved.position = [-45., 0., 40.];
            saved.yaw = -std::f32::consts::FRAC_PI_2;
            play.restore(saved, 42).unwrap();
            play.set_session_rules(world_core::session_rules::Rules::new(
                100, 100, 100, 100, percent, 100, 100,
            ));
            let dt = 1. / 60.;
            for i in 0..300 {
                play.update(Vec2::new(0., 1.), dt as f32);
                play.observe_drawn(i as f64 * dt);
                play.camera_tick(dt as f32, follow_camera::Input::default());
            }
            let (look, _) = play.camera_look();
            let (_, eye) = play.camera(16. / 9.);
            (
                eye.xz().distance(look.xz()),
                look.xz().distance(play.drawn_position().xz()),
                play.player.distance_walked,
            )
        };
        let (trail, gap, walked) = run(100);
        let (fast_trail, fast_gap, fast_walked) = run(200);
        assert!((fast_walked - 2. * walked).abs() < 0.5, "{fast_walked}");
        assert!(trail > 8. && trail < 14., "{trail}");
        assert!((fast_trail - trail).abs() < 1.5, "{fast_trail} vs {trail}");
        assert!(fast_gap < gap * 1.1, "{fast_gap} vs {gap}");
    }
    #[test]
    fn first_person_puts_the_eye_at_the_head_and_turns_like_a_tank() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let before = play.snapshot(42);
        assert!(!play.first_person());
        assert!(play.toggle_first_person());
        assert!(play.first_person());
        let (vp, eye) = play.camera(16. / 9.);
        assert!(vp.is_finite());
        let feet = play.player.position;
        assert!((eye.y - feet.y - FIRST_PERSON_EYE * play.model_height()).abs() < 1e-4);
        assert!(eye.xz().distance(feet.xz()) < 1e-4);
        // A/D turn the view at 120 degrees per second.
        let yaw = play.yaw;
        for _ in 0..5 {
            play.first_person_turn(-1., 0.1);
        }
        assert!((play.yaw - yaw - 60f32.to_radians()).abs() < 1e-4);
        // The arrows look around (the original's head-look: 81 degrees up
        // or down, 108 to the side) without turning the body, and the view
        // springs back ahead when they are released.
        let yaw = play.yaw;
        let ahead = play.camera(16. / 9.).0;
        for _ in 0..600 {
            play.camera_tick(
                1. / 60.,
                follow_camera::Input {
                    yaw: 1.,
                    height: -1.,
                },
            );
        }
        assert_eq!(play.yaw, yaw);
        assert_eq!(
            play.first_person_look,
            Vec2::new(
                follow_camera::HEAD_LOOK_YAW,
                -follow_camera::HEAD_LOOK_PITCH
            )
        );
        assert_ne!(play.camera(16. / 9.).0, ahead);
        for _ in 0..120 {
            play.camera_tick(1. / 60., follow_camera::Input::default());
        }
        assert_eq!(play.first_person_look, Vec2::ZERO);
        assert_eq!(play.camera(16. / 9.).0, ahead);
        // Leaving restores the follow camera; nothing in the world moved.
        assert!(play.toggle_first_person());
        assert!(!play.first_person());
        let (_, eye) = play.camera(16. / 9.);
        assert!(eye.distance(feet) > 1.);
        assert_eq!(play.snapshot(42).position, before.position);
    }
    #[test]
    fn camera_lock_tracks_dodging_without_changing_host_rules() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let scout = play.npcs.iter().find(|n| n.id == SCOUT).unwrap().position;
        walk_to(&mut play, scout, 1.2);
        play.key(KeyCode::KeyF, false);
        assert!(play.practice.as_ref().unwrap().active());
        play.key(KeyCode::Tab, false);
        assert_eq!(play.locked_npc(), Some(SCOUT));
        play.key(KeyCode::Tab, true);
        assert_eq!(play.locked_npc(), Some(SCOUT));
        let start = play.player.position;
        for _ in 0..45 {
            play.update(Vec2::X, 1. / 60.);
            let (vp, eye) = play.camera(16. / 9.);
            let clip = vp * (scout + Vec3::Y * 1.15).extend(1.);
            assert!(eye.is_finite() && clip.w > 0.);
            assert!((clip.x / clip.w).abs() < 0.95 && (clip.y / clip.w).abs() < 0.95);
            // The original's framing looks between the two: the opponent
            // stands apart from the avatar on screen (above it, from behind).
            let own = vp * (play.drawn_position() + Vec3::Y * 1.15).extend(1.);
            let apart = Vec2::new(
                clip.x / clip.w - own.x / own.w,
                clip.y / clip.w - own.y / own.w,
            );
            assert!(
                apart.length() > 0.1,
                "locked opponent overlaps avatar: {apart}"
            );
            assert_eq!(play.locked_npc(), Some(SCOUT));
        }
        assert!(play.player.position.distance(start) > 1.);
        play.key(KeyCode::KeyI, false);
        play.key(KeyCode::Tab, false);
        assert_eq!(play.locked_npc(), Some(SCOUT));
        play.key(KeyCode::KeyI, false);
        play.orbit_horizontal(0.1);
        assert_eq!(play.locked_npc(), None);
        play.key(KeyCode::Tab, false);
        assert!(play.locked_npc().is_some());
        play.respawn();
        assert_eq!(play.locked_npc(), None);
        play.key(KeyCode::Tab, false);
        let save = play.snapshot(1);
        play.restore(save.clone(), 1).unwrap();
        assert_eq!(play.locked_npc(), None);
        play.camera_lock = Some(u32::MAX);
        play.update(Vec2::ZERO, 0.);
        assert_eq!(play.locked_npc(), None);
    }
    /// Tester feedback: locked on, holding back steps away facing the
    /// target (the host keeps the heading, the body plays the back step);
    /// with the lock released the same input turns round and runs.
    #[test]
    fn locked_back_input_back_steps_facing_the_target() {
        use world_core::collision::StepSide;
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let scout = play.npcs.iter().find(|n| n.id == SCOUT).unwrap().position;
        walk_to(&mut play, scout, 3.);
        play.key(KeyCode::Tab, false);
        assert_eq!(play.locked_npc(), Some(SCOUT));
        let facing = |play: &PlayState| {
            let toward = (scout - play.player.position).with_y(0.).normalize();
            let heading = play.player.heading;
            Vec3::new(heading.sin(), 0., heading.cos()).dot(toward)
        };
        let start = play.player.position.distance(scout);
        for _ in 0..20 {
            play.update(Vec2::new(0., -1.), 1. / 60.);
        }
        assert_eq!(
            play.facing_lock,
            Some(true),
            "the host holds the camera lock"
        );
        assert!(play.back_stepping());
        assert!(facing(&play) > 0.999, "the body keeps facing the target");
        assert!(play.player.position.distance(scout) > start);
        // A side step faces the target and plays the side step of its side.
        play.update(Vec2::X, 1. / 60.);
        assert!(!play.back_stepping());
        assert_eq!(play.step_side(), Some(StepSide::Right));
        assert!(facing(&play) > 0.999);
        play.update(-Vec2::X, 1. / 60.);
        assert_eq!(play.step_side(), Some(StepSide::Left));
        // Diagonals ahead are forward steps, behind side steps.
        play.update(Vec2::new(0.6, 0.8), 1. / 60.);
        assert_eq!(play.step_side(), None);
        play.update(Vec2::new(-0.8, -0.6), 1. / 60.);
        assert_eq!(play.step_side(), Some(StepSide::Left));
        play.update(Vec2::new(0.6, -0.8), 1. / 60.);
        assert_eq!(play.step_side(), Some(StepSide::Back));
        play.update(Vec2::ZERO, 1. / 60.);
        // Released, the same input turns round and runs.
        play.orbit_horizontal(0.);
        assert_eq!(play.locked_npc(), None);
        for _ in 0..20 {
            play.update(Vec2::new(0., -1.), 1. / 60.);
        }
        assert_eq!(play.facing_lock, Some(false));
        assert!(!play.back_stepping());
        assert!(facing(&play) < -0.99);
    }
    /// re895: Tab framing a target and clearing it turn the drawn view
    /// from where it was without a step, settle on the exact lock framing
    /// in about 0.2 s, and do so alike at 30, 60, 144 and 240 fps.
    /// The lock holds while the target is in reach and lets go once it is not:
    /// walking away from a locked actor releases it at the Target range, and
    /// the selected target stays selected until it is cleared.
    #[test]
    fn walking_out_of_reach_releases_the_lock_but_keeps_the_target() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        play.target_system = targeting::TargetSystem::Classic;
        let scout = play.npcs.iter().find(|n| n.id == SCOUT).unwrap().position;
        walk_to(&mut play, scout, 3.);
        play.key(KeyCode::Tab, false);
        assert_eq!(play.selected_target, Some(SCOUT));
        assert_eq!(play.locked_npc(), Some(SCOUT));
        // Backing off inside the reach keeps the lock ...
        let reach = play.target_range;
        back_away(&mut play, scout, reach - 2.);
        assert!(scout.distance(play.player.position) < reach);
        assert_eq!(play.locked_npc(), Some(SCOUT), "the lock holds in reach");
        // ... and walking past it lets the lock go.
        back_away(&mut play, scout, reach + 3.);
        assert!(scout.distance(play.player.position) > reach);
        assert_eq!(play.locked_npc(), None, "the lock releases past the reach");
        assert_eq!(
            play.selected_target,
            Some(SCOUT),
            "the target stays selected until it is cleared"
        );
        // Clearing it is still Backspace's job.
        play.key(KeyCode::Backspace, false);
        assert_eq!(play.selected_target, None);
    }

    /// Where the lock lets go is the Target range setting: standing at the
    /// same spot, Standard holds the target and Close has already released it.
    #[test]
    fn the_lock_release_follows_the_target_range_setting() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        play.target_system = targeting::TargetSystem::Classic;
        let scout = play.npcs.iter().find(|n| n.id == SCOUT).unwrap().position;
        walk_to(&mut play, scout, 3.);
        play.key(KeyCode::Tab, false);
        assert_eq!(play.locked_npc(), Some(SCOUT));
        // Stand 20 units off: inside Standard (25), outside Close (12).
        play.target_range = viewer::settings::TargetRange::Standard.units();
        back_away(&mut play, scout, 20.);
        assert_eq!(play.locked_npc(), Some(SCOUT), "Standard holds at 20 units");
        play.target_range = viewer::settings::TargetRange::Close.units();
        play.update(Vec2::ZERO, 1. / 60.);
        assert_eq!(play.locked_npc(), None, "Close lets go at 20 units");
    }

    /// Settings > Controls: with Tab's lock off, Tab still selects but the
    /// camera stays free, and a lock held from before lets go.
    #[test]
    fn tab_selects_without_locking_when_the_setting_is_off() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        play.target_system = targeting::TargetSystem::Classic;
        let scout = play.npcs.iter().find(|n| n.id == SCOUT).unwrap().position;
        walk_to(&mut play, scout, 3.);
        play.key(KeyCode::Tab, false);
        assert_eq!(play.locked_npc(), Some(SCOUT));
        play.tab_lock = false;
        play.key(KeyCode::Backspace, false);
        let yaw = play.yaw;
        play.key(KeyCode::Tab, false);
        assert_eq!(play.selected_target, Some(SCOUT));
        assert_eq!(play.locked_npc(), None);
        play.update(Vec2::ZERO, 1. / 60.);
        assert_eq!(play.yaw, yaw, "the camera is not turned onto the target");
        // A lock taken another way (a clicked plate) lets go on the next Tab.
        assert!(play.select_camera_npc(SCOUT));
        assert_eq!(play.locked_npc(), Some(SCOUT));
        play.key(KeyCode::Tab, false);
        assert_eq!(play.locked_npc(), None);
    }

    #[test]
    fn selecting_and_clearing_a_lock_turn_the_drawn_view_without_a_step() {
        let mut settled = Vec::new();
        for hz in [30., 60., 144., 240.] {
            let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
            // The lock itself, not the order that picked it.
            play.target_system = targeting::TargetSystem::Classic;
            let scout = play.npcs.iter().find(|n| n.id == SCOUT).unwrap().position;
            walk_to(&mut play, scout, 3.);
            let dt = 1. / hz;
            let frame = |play: &mut PlayState| {
                play.update(Vec2::ZERO, dt);
                play.camera_tick(dt, follow_camera::Input::default());
                play.camera(16. / 9.).1
            };
            let d = scout - play.player.position;
            play.yaw = (-d.x).atan2(-d.z) + 1.5;
            for _ in 0..(hz as usize / 2) {
                frame(&mut play);
            }
            let mut last = play.camera(16. / 9.).1;
            play.key(KeyCode::Tab, false);
            assert_eq!(play.locked_npc(), Some(SCOUT));
            let mut fastest = 0f32;
            let mut at_quarter = 0.;
            for i in 1..=(hz as usize / 2) {
                let eye = frame(&mut play);
                fastest = fastest.max(eye.distance(last) * hz);
                last = eye;
                if i == (hz / 4.) as usize {
                    at_quarter = play.lock_view.view(play.yaw).0;
                }
            }
            // The old view jumped about 8 units in the Tab frame.
            assert!(fastest < 100., "{hz} fps: eye at {fastest} u/s");
            // The original's cone: a view 1.5 rad off the line turns only
            // to the cone's edge.
            let cone =
                target_view::cone(scout.distance(play.drawn_position()), play.camera_focal());
            assert!(
                (follow_camera::wrap(at_quarter - play.yaw).abs() - cone).abs() < 0.08,
                "{hz} fps: {at_quarter} vs {} and cone {cone}",
                play.yaw
            );
            let (drawn, reach) = play.lock_view.view(play.yaw);
            assert!((follow_camera::wrap(drawn - play.yaw).abs() - cone).abs() < 1e-3);
            assert!(reach > 0.99);
            settled.push(at_quarter);
            // Clearing: the framing eases back out.
            play.clear_target();
            assert_eq!(play.locked_npc(), None);
            let mut fastest = 0f32;
            for _ in 0..hz as usize {
                let eye = frame(&mut play);
                fastest = fastest.max(eye.distance(last) * hz);
                last = eye;
            }
            assert!(fastest < 40., "{hz} fps: release at {fastest} u/s");
            assert_eq!(play.lock_view.view(play.yaw), (play.yaw, 0.));
        }
        for s in &settled {
            assert!(
                follow_camera::wrap(s - settled[1]).abs() < 0.03,
                "{settled:?}"
            );
        }
    }
    /// A streamed actor fades in over `FADE_SECS` inside the draw distance,
    /// stays drawn while it fades out beyond it, and then is not drawn; an
    /// actor that does not stream is always whole.
    #[test]
    fn streamed_actors_fade_in_and_out_at_the_draw_distance() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let guide = play.npcs.iter().find(|n| n.id == GUIDE).unwrap().position;
        let distance = guide.distance(play.player.position);
        assert!(distance > 2.);
        assert_eq!(step_presence(&mut play, GUIDE, 0.1), 1.);
        assert!(actor_drawn(&play, GUIDE));

        play.field_streaming.insert(GUIDE);
        play.streamed_field.insert(GUIDE);
        play.draw_range = distance + 1.;
        assert_eq!(presence(&play, GUIDE), 0.);
        assert!(!resident_far(&play, GUIDE));
        let first = step_presence(&mut play, GUIDE, 0.1);
        assert!((first - 0.1 / FADE_SECS).abs() < 1e-6, "{first}");
        for _ in 0..10 {
            step_presence(&mut play, GUIDE, 0.1);
        }
        assert_eq!(presence(&play, GUIDE), 1.);

        // Beyond the draw distance: drawn while it fades out, then not.
        play.draw_range = distance - 1.;
        assert!(resident_far(&play, GUIDE));
        assert!(actor_drawn(&play, GUIDE));
        let mut frames = 0;
        while presence(&play, GUIDE) > 0. {
            step_presence(&mut play, GUIDE, 0.1);
            frames += 1;
            assert!(frames <= 6, "fades out within FADE_SECS");
        }
        assert!(!actor_drawn(&play, GUIDE));
        // A bad frame time changes nothing.
        assert_eq!(step_presence(&mut play, GUIDE, f32::NAN), 0.);

        // Without a body it is never drawn, in range or not.
        play.streamed_field.remove(&GUIDE);
        play.draw_range = distance + 1.;
        assert!(resident_far(&play, GUIDE));
    }

    /// Tester report: talking to some town residents made every other
    /// resident vanish. Those are the residents whose talk is an owned
    /// event; every event set all residents aside. Now only the residents
    /// the event names (and draws as its own actors) stand aside; the rest
    /// stay drawn (a staged scene hides them itself through op 0x38), and
    /// everyone returns when the event ends.
    #[test]
    fn an_event_sets_aside_only_the_residents_it_names() {
        use std::collections::HashSet;
        const TALKER: u32 = 0x0100_0101;
        const CAST: u32 = 0x0100_0102;
        const BYSTANDER: u32 = 0x0100_0103;
        let residents = [BYSTANDER, TALKER, CAST];
        // A plain talk event of TALKER names TALKER alone: no one else
        // stands aside, and the talker stays in the field.
        assert!(event_cast_set_aside(&residents, Some(TALKER), |id| id == TALKER).is_empty());
        // An event that names CAST too sets only CAST's field body aside.
        assert_eq!(
            event_cast_set_aside(&residents, Some(TALKER), |id| id == TALKER || id == CAST),
            HashSet::from([CAST])
        );
        // A mission cue (no talking resident) sets aside its named cast.
        assert_eq!(
            event_cast_set_aside(&residents, None, |id| id != BYSTANDER),
            HashSet::from([TALKER, CAST])
        );
        // Ids that are not residents never stand aside.
        assert!(event_cast_set_aside(&[], None, |_| true).is_empty());

        // The end (finished, skipped or dropped) returns everyone.
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        // Kupipi's double (the entity that holds her events) plays them in
        // her place, so she makes room, unless the event plays her too.
        let (double, kupipi) = world_core::lsb_npcs::DOUBLES[0];
        set_aside_event_cast(&mut play, |id| id == double, |id| id == kupipi);
        assert!(play.event_set_aside.is_empty());
        set_aside_event_cast(&mut play, |id| id == double, |_| false);
        assert!(play.event_set_aside.contains(&kupipi));
        assert!(resident_far(&play, kupipi) && !actor_drawn(&play, kupipi));
        return_event_cast(&mut play);
        assert!(actor_drawn(&play, kupipi));
        set_aside_event_cast(&mut play, |_| true, |_| false);
        assert!(play.residents_parked, "residents stop streaming");
        play.talking_resident = Some(TALKER);
        play.event_set_aside.insert(CAST);
        return_event_cast(&mut play);
        assert!(!play.residents_parked && play.talking_resident.is_none());
        assert!(play.event_set_aside.is_empty());
    }

    #[test]
    fn the_body_walks_where_the_room_or_a_cutscene_walks_it() {
        let (host, room, event) = ((Vec3::X, false), (Vec3::Y, true), (Vec3::Z, false));
        assert_eq!(body_motion(None, None, host), host);
        // In the Mog House the host stands still; the room walk moves.
        assert_eq!(body_motion(None, Some(room), host), room);
        assert_eq!(body_motion(Some(event), Some(room), host), event);
    }

    #[test]
    fn fade_opacity_takes_a_few_shared_steps() {
        assert_eq!(fade_opacity(0.), 0.);
        assert_eq!(fade_opacity(-1.), 0.);
        assert_eq!(fade_opacity(0.01), 0.125);
        assert_eq!(fade_opacity(0.5), 0.5);
        assert_eq!(fade_opacity(0.51), 0.625);
        assert_eq!(fade_opacity(1.), 1.);
        assert_eq!(fade_opacity(2.), 1.);
    }

    #[test]
    fn camera_lock_rejects_wall_and_range_and_respects_dialogue() {
        let mut play = PlayState::new(&lock_test_floor(true)).unwrap();
        let candidate = |x| Npc {
            id: 99,
            name: "Probe".into(),
            position: play.player.position + Vec3::X * x,
            pages: vec![],
        };
        assert!(play.selectable(&candidate(2.)));
        assert!(!play.selectable(&candidate(10.)));
        // The original client targets within 50 units.
        assert!(!play.selectable(&candidate(51.)));
        let guide = play.npcs.iter().find(|n| n.id == GUIDE).unwrap().position;
        walk_to(&mut play, guide, 1.2);
        assert!(play.interact());
        play.key(KeyCode::Tab, false);
        assert_eq!(play.locked_npc(), None);
        play.close_dialogue();
        let across = Vec3::new(if guide.x < 20. { 25. } else { 15. }, 0., guide.z);
        assert!(across.distance(guide) < 30.);
        play.restore(
            {
                let mut updated = (play.snapshot(1)).clone();
                updated.position = across.to_array();
                updated
            },
            1,
        )
        .unwrap();
        assert!(
            !play.select_camera_npc(GUIDE),
            "explicit selection cannot cross terrain"
        );
    }
    #[test]
    fn explicit_camera_selection_preserves_gameplay_and_panel_gates() {
        let mut play = PlayState::new(&lock_test_floor(false)).unwrap();
        let guide = play.npcs.iter().find(|n| n.id == GUIDE).unwrap().position;
        walk_to(&mut play, guide, 1.2);
        let before = play.snapshot(1);
        assert!(play.select_camera_npc(GUIDE));
        assert_eq!(play.locked_npc(), Some(GUIDE));
        let after = play.snapshot(1);
        assert_eq!(
            {
                let mut updated = (after).clone();
                updated.yaw = before.yaw;
                updated
            },
            before
        );
        assert!(!play.select_camera_npc(u32::MAX));
        for key in [KeyCode::F1, KeyCode::KeyI] {
            play.orbit_horizontal(0.);
            play.key(key, false);
            assert!(!play.select_camera_npc(GUIDE));
            assert_eq!(play.locked_npc(), None);
            play.key(key, false);
        }
        play.chat_key(Some(KeyCode::KeyT), false, None);
        assert!(play.chat_open());
        assert!(!play.select_camera_npc(GUIDE));
        play.chat_key(Some(KeyCode::Escape), false, None);
        assert!(play.interact());
        assert!(!play.select_camera_npc(GUIDE));
        play.close_dialogue();
        assert!(play.select_camera_npc(GUIDE));
        let far = Vec3::new(-40., 0., -40.);
        assert!(far.distance(guide) > 30.);
        play.restore(
            {
                let mut updated = (play.snapshot(1)).clone();
                updated.position = far.to_array();
                updated
            },
            1,
        )
        .unwrap();
        assert!(!play.select_camera_npc(GUIDE));
        assert_eq!(play.locked_npc(), None);
    }

    #[test]
    fn owned_clock_runs_on_fixed_ticks_and_freezes_for_pause_and_dialogue() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let bytes = std::fs::read(std::path::Path::new(&root).join("ROM/0/126.DAT")).unwrap();
        let mesh = asset_cache::zone::terrain_mesh(&bytes).unwrap();
        let mut play = PlayState::new(&mesh).unwrap();
        let start = play.clock.ticks();
        for _ in 0..144 {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        assert_eq!(play.clock.ticks(), start + 144);
        play.toggle_pause();
        let paused = play.clock;
        play.update(Vec2::Y, 0.1);
        assert_eq!(play.clock, paused);
        play.toggle_pause();
        let guide = play.npcs[0].position;
        walk_to(&mut play, guide, 1.2);
        assert!(play.interact());
        let talking = play.clock;
        play.update(Vec2::Y, 0.1);
        assert_eq!(play.clock, talking);
    }

    #[test]
    fn owned_trail_task_completes_by_walking_and_survives_restart() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let bytes = std::fs::read(std::path::Path::new(&root).join("ROM/0/126.DAT")).unwrap();
        let mesh = asset_cache::zone::terrain_mesh(&bytes).unwrap();
        let zone = crate::save::zone_identity(&bytes);
        let mut play = PlayState::new(&mesh).unwrap();
        let guide = play.npcs.iter().find(|n| n.id == GUIDE).unwrap().position;
        let scout = play.npcs.iter().find(|n| n.id == SCOUT).unwrap().position;
        assert_eq!(play.journey, Journey::Available);
        assert!(!play.interact());
        assert_eq!(play.journey, Journey::Available);
        walk_to(&mut play, guide, 1.2);
        assert!(play.interact());
        assert_eq!(play.journey, Journey::VisitScout);
        play.close_dialogue();
        walk_to(&mut play, scout, 1.2);
        assert!(play.interact());
        assert_eq!(play.journey, Journey::ReturnToGuide);
        let root = std::env::temp_dir().join(format!("ffxi-task-proof-{}", std::process::id()));
        let store = crate::save::SaveStore::new(&root, zone);
        store.write(play.snapshot(zone)).unwrap();
        let mut restored = PlayState::new(&mesh).unwrap();
        restored.restore(store.read().unwrap(), zone).unwrap();
        assert_eq!(restored.journey, Journey::ReturnToGuide);
        assert!(restored
            .interaction_lines()
            .iter()
            .any(|line| line.contains("Talk to Guide")));
        walk_to(&mut restored, guide, 1.2);
        assert!(restored.interact());
        assert_eq!(restored.journey, Journey::Complete);
        assert_eq!(restored.journey.tokens(), 1);
        restored.close_dialogue();
        assert!(restored.interact());
        assert_eq!(restored.journey.tokens(), 1);
        store.write(restored.snapshot(zone)).unwrap();
        let mut completed = PlayState::new(&mesh).unwrap();
        completed.restore(store.read().unwrap(), zone).unwrap();
        assert_eq!(completed.journey, Journey::HuntRival);
        assert!(completed
            .interaction_lines()
            .iter()
            .any(|line| line.contains("Defeat Rival")));
        assert!(completed.player.distance_walked > 12.);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn avatar_has_grounded_bounds_and_outward_faces() {
        let mesh = avatar_mesh();
        let bounds: engine::mesh::Bounds = mesh.bounds().unwrap();
        assert_eq!(bounds.min[1], 0.0);
        assert!(bounds.max[1] > 1.7 && bounds.max[1] < 1.9);
        for t in mesh.indices.as_chunks::<3>().0 {
            let v = t.map(|i| mesh.vertices[i as usize]);
            let cross = (Vec3::from(v[1].position) - Vec3::from(v[0].position))
                .cross(Vec3::from(v[2].position) - Vec3::from(v[0].position));
            assert!(cross.dot(Vec3::from(v[0].normal)) > 0.0);
        }
    }

    #[test]
    fn pause_discards_partial_ticks_and_does_not_move() {
        let mut floor = MeshData::new();
        for positions in [
            [[-10.0, 0.0, -10.0], [10.0, 0.0, 10.0], [10.0, 0.0, -10.0]],
            [[-10.0, 0.0, -10.0], [-10.0, 0.0, 10.0], [10.0, 0.0, 10.0]],
        ] {
            floor.push_triangle(
                positions[0],
                positions[1],
                positions[2],
                [0.0, 1.0, 0.0],
                [1.0; 3],
            );
        }
        let mut state = PlayState::new(&floor).unwrap();
        state.update(Vec2::Y, 0.01);
        let before = state.player.position;
        state.toggle_pause();
        state.update(Vec2::Y, 10.0);
        assert_eq!(state.player.position, before);
        state.toggle_pause();
        state.update(Vec2::Y, 0.01);
        assert_eq!(
            state.player.position, before,
            "paused partial tick leaked into resume"
        );
        state.update(Vec2::Y, 0.01);
        assert_ne!(state.player.position, before);
        assert!(state.moving);
        state.update(Vec2::Y, 0.001);
        assert!(state.moving, "motion flickered between simulation ticks");
        state.update(Vec2::ZERO, 1. / 60.);
        assert!(
            !state.moving,
            "stationary simulation tick retained run state"
        );
        state.respawn();
        assert!(!state.moving);
    }

    #[test]
    fn save_load_restores_a_fresh_session_and_rejects_unsafe_positions() {
        let mut floor = MeshData::new();
        for positions in [
            [[-10.0, 0.0, -10.0], [10.0, 0.0, 10.0], [10.0, 0.0, -10.0]],
            [[-10.0, 0.0, -10.0], [-10.0, 0.0, 10.0], [10.0, 0.0, 10.0]],
            [[2.0, 0.0, -10.0], [2.0, 3.0, -10.0], [2.0, 3.0, 10.0]],
        ] {
            floor.push_triangle(
                positions[0],
                positions[1],
                positions[2],
                [0.0, 1.0, 0.0],
                [1.0; 3],
            );
        }
        let zone = 123;
        let root = std::env::temp_dir().join(format!(
            "ffxi-session-save-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = crate::save::SaveStore::new(&root, zone);
        let mut first = PlayState::new(&floor).unwrap();
        for _ in 0..15 {
            first.update(Vec2::Y, 1.0 / 60.0);
        }
        first.yaw = 0.9;
        first.pitch = 0.8;
        first.distance = 10.0;
        let saved = first.snapshot(zone);
        assert_eq!(
            first.save_key_and_wait(KeyCode::F5, true, &store),
            KeyAction::Ignored
        );
        assert!(!store.path.exists());
        assert_eq!(
            first.save_key_and_wait(KeyCode::F5, false, &store),
            KeyAction::Handled
        );
        assert_eq!(store.read().unwrap(), saved);
        assert!(first
            .interaction_lines()
            .iter()
            .any(|s| s.starts_with("Saved character and exploration")));
        let mut restored = PlayState::new(&floor).unwrap();
        for _ in 0..15 {
            restored.update(Vec2::Y, 1.0 / 60.0);
        }
        assert!(restored.interact());
        restored.toggle_pause();
        assert_eq!(
            restored.save_key_and_wait(KeyCode::F9, false, &store),
            KeyAction::Handled
        );
        assert_eq!(restored.snapshot(zone), saved);
        assert!(restored.paused);
        assert!(!restored.conversation.is_open());
        assert!(restored.interact());
        let talking = restored.snapshot(zone);
        assert_eq!(talking.journey, Journey::VisitScout);
        for invalid in [
            {
                let mut updated = (saved).clone();
                updated.zone = zone + 1;
                updated
            },
            {
                let mut updated = (saved).clone();
                updated.position = [0.0, -1.0, 0.0];
                updated
            },
            {
                let mut updated = (saved).clone();
                updated.position = [0.0, 1.0, 0.0];
                updated
            },
            {
                let mut updated = (saved).clone();
                updated.position = [1000.0, 0.0, 0.0];
                updated
            },
            {
                let mut updated = (saved).clone();
                updated.position = [2.0, 0.0, 0.0];
                updated
            },
            {
                let mut updated = (saved).clone();
                updated.position = restored.npcs[0].position.to_array();
                updated
            },
            {
                let mut updated = (saved).clone();
                updated.distance = f32::NAN;
                updated
            },
        ] {
            assert!(
                restored.restore(invalid.clone(), zone).is_err(),
                "unsafe save accepted: {invalid:?}"
            );
            assert_eq!(restored.snapshot(zone), talking);
            assert!(restored.paused && restored.conversation.is_open());
        }
        std::fs::write(&store.path, [1, 2, 3]).unwrap();
        restored.save_key_and_wait(KeyCode::F9, false, &store);
        assert_eq!(restored.snapshot(zone), talking);
        assert!(restored.conversation.is_open());
        assert!(restored
            .interaction_lines()
            .iter()
            .any(|s| s.starts_with("Load failed")));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn real_zone_supports_movement_and_follow_camera() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let bytes = std::fs::read(std::path::Path::new(&root).join("ROM/0/126.DAT")).unwrap();
        let mesh = asset_cache::zone::terrain_mesh(&bytes).unwrap();
        let mut play = PlayState::new(&mesh).unwrap();
        for direction in [Vec2::Y, Vec2::X, Vec2::NEG_Y, Vec2::NEG_X] {
            for _ in 0..120 {
                play.update(direction, 1.0 / 60.0);
                let hit = play
                    .collision
                    .ground(play.player.position.xz(), play.player.position.y + 0.01)
                    .unwrap();
                assert!((hit.height - play.player.position.y).abs() < 0.02);
                assert!(play.collision.can_stand(play.player.position, 0.3));
                let target = play.player.position + Vec3::Y * 1.15;
                let (vp, eye) = play.camera(16. / 9.);
                assert!(vp.is_finite() && eye.is_finite());
                // A clear anchor must yield a clear camera-volume path on owned terrain.
                if play
                    .collision
                    .swept_sphere_hit(target, target, 0.15)
                    .is_none()
                {
                    assert!(play.collision.swept_sphere_hit(target, eye, 0.15).is_none());
                }
            }
        }
        assert!(
            play.player.distance_walked > 2.0,
            "spawn cannot support exploration"
        );
        let save_root = std::env::temp_dir().join(format!(
            "ffxi-ronfaure-save-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let zone = crate::save::zone_identity(&bytes);
        let store = crate::save::SaveStore::new(&save_root, zone);
        let snapshot = play.snapshot(zone);
        store.write(snapshot.clone()).unwrap();
        let mut fresh = PlayState::new(&mesh).unwrap();
        fresh.restore(store.read().unwrap(), zone).unwrap();
        assert_eq!(
            fresh.snapshot(zone),
            snapshot,
            "owned-zone restart did not restore saved exploration state"
        );
        drop(fresh);
        std::fs::remove_dir_all(save_root).unwrap();
        let (vp, eye) = play.camera(16.0 / 9.0);
        assert!(vp.is_finite() && eye.is_finite());
        play.respawn();
        assert_eq!(play.player.position, play.spawn);
        let npc = play.npcs[0].position;
        assert!(!play.interact(), "conversation opened outside range");
        let direction = (npc - play.player.position).xz().normalize();
        let input = Vec2::new(direction.x, -direction.y);
        for _ in 0..15 {
            play.update(input, 1.0 / 60.0);
        }
        assert!(
            play.interact(),
            "reachable guide could not be approached/talked to"
        );
        assert_eq!(play.key(KeyCode::Enter, true), KeyAction::Ignored);
        assert!(play.interaction_lines()[0].contains("Welcome, traveler"));
        assert_eq!(play.key(KeyCode::Escape, false), KeyAction::Handled);
        assert!(!play.conversation.is_open());
        assert_eq!(play.key(KeyCode::Escape, true), KeyAction::Ignored);
        assert_eq!(play.key(KeyCode::Escape, false), KeyAction::Handled);
        assert!(play.pause_menu_open());
        play.key(KeyCode::Escape, false);
        assert_eq!(play.key(KeyCode::KeyE, false), KeyAction::Handled);
        let stopped = play.player.position;
        for _ in 0..120 {
            play.update(input, 1.0 / 60.0);
        }
        assert_eq!(
            play.player.position, stopped,
            "movement leaked into dialogue"
        );
        assert!(play.interaction_lines()[0].contains("Welcome, traveler"));
        play.toggle_pause();
        assert!(
            play.interact(),
            "pause should not disable dialogue controls"
        );
        assert!(play.interaction_lines()[0].contains("Scout"));
        assert!(play.interact());
        assert!(!play.conversation.is_open());
        assert!(play.paused);
        play.toggle_pause();
        for _ in 0..120 {
            play.update(input, 1.0 / 60.0);
        }
        assert!(
            play.player.position.xz().distance(npc.xz()) >= 0.599,
            "player walked through NPC"
        );
        play.respawn();
        if let Some(gpu) = renderer::Headless::new() {
            let mut terrain =
                renderer::mesh::MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
            terrain.upload(&gpu.device, &gpu.queue, &mesh);
            let (vp, eye) = play.camera(16.0 / 9.0);
            let without_npc = terrain.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 1024, 576);
            let mut actor =
                renderer::mesh::MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
            let character =
                asset_cache::character::AnimatedCharacter::load_hume(std::path::Path::new(&root))
                    .unwrap();
            let owned_avatar = character
                .mesh(asset_cache::character::Locomotion::Idle, 0.)
                .unwrap();
            actor.upload_dynamic(&gpu.device, &gpu.queue, &owned_avatar);
            actor
                .attach_surface(
                    &gpu.device,
                    &gpu.queue,
                    &owned_avatar,
                    &character.surface().unwrap(),
                )
                .unwrap();
            actor.set_model(play.actor_model());
            let mut guide =
                renderer::mesh::MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
            let guide_mesh = character
                .mesh(asset_cache::character::Locomotion::Idle, 3.)
                .unwrap();
            guide.upload_dynamic(&gpu.device, &gpu.queue, &guide_mesh);
            guide
                .attach_surface(
                    &gpu.device,
                    &gpu.queue,
                    &guide_mesh,
                    &character.surface().unwrap(),
                )
                .unwrap();
            guide.set_model(npc_model(&play, &play.npcs[0]));
            let (vp, eye) = play.camera(16.0 / 9.0);
            let background = terrain.render_offscreen_with_actor(
                &gpu.device,
                &gpu.queue,
                vp,
                eye,
                (1024, 576),
                &mut guide,
            );
            assert!(
                background
                    .pixels
                    .iter()
                    .zip(&without_npc.pixels)
                    .filter(|(a, b)| a != b)
                    .count()
                    > 50,
                "NPC did not render"
            );
            let combined = terrain.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                (1024, 576),
                &mut [&mut actor, &mut guide],
                None,
            );
            let reversed = terrain.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                (1024, 576),
                &mut [&mut guide, &mut actor],
                None,
            );
            assert_eq!(
                combined.pixels, reversed.pixels,
                "actor order changed depth occlusion"
            );
            let changed = background
                .pixels
                .iter()
                .zip(&combined.pixels)
                .filter(|(a, b)| a != b)
                .count();
            assert!(changed > 300, "player did not appear in the follow camera");
            combined
                .write_png(&crate::test_capture("ffxi-exploration.png"))
                .unwrap();
            let mut hud = crate::load_hud().expect("installed font for HUD QA");
            hud.set_interaction(play.interaction_lines(), play.conversation.is_open());
            let panel = hud
                .update(
                    play.player.position.to_array(),
                    play.player.distance_walked,
                    false,
                    (1024, 576),
                    1.0,
                )
                .unwrap();
            let mut overlay = renderer::overlay::OverlayRenderer::new(
                &gpu.device,
                wgpu::TextureFormat::Rgba8UnormSrgb,
            );
            overlay
                .upload(
                    &gpu.device,
                    &gpu.queue,
                    (panel.width, panel.height),
                    &panel.pixels,
                )
                .unwrap();
            let frame = terrain.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                (1024, 576),
                &mut [&mut actor, &mut guide],
                Some(&overlay),
            );
            let row_bytes = 1024 * 4;
            for row in panel.height as usize..576 {
                assert_eq!(
                    &frame.pixels[row * row_bytes..(row + 1) * row_bytes],
                    &combined.pixels[row * row_bytes..(row + 1) * row_bytes]
                );
            }
            frame
                .write_png(&crate::test_capture("ffxi-exploration-hud.png"))
                .unwrap();
            for _ in 0..15 {
                play.update(input, 1.0 / 60.0);
            }
            assert!(play.interact());
            actor.set_model(play.actor_model());
            hud.set_interaction(play.interaction_lines(), play.conversation.is_open());
            let panel = hud
                .update(
                    play.player.position.to_array(),
                    play.player.distance_walked,
                    false,
                    (1024, 576),
                    1.0,
                )
                .unwrap();
            overlay
                .upload(
                    &gpu.device,
                    &gpu.queue,
                    (panel.width, panel.height),
                    &panel.pixels,
                )
                .unwrap();
            let dialogue = terrain.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                play.camera(16.0 / 9.0),
                (1024, 576),
                &mut [&mut actor, &mut guide],
                Some(&overlay),
            );
            dialogue
                .write_png(&crate::test_capture("ffxi-npc-dialogue.png"))
                .unwrap();
        }
    }
    #[test]
    fn job_trait_panel_shows_earned_tiers_gates_state_and_reasons() {
        use ui::game::Modal;
        use world_core::campaign::Campaign;
        use world_core::jobs::{Career, Job};
        let play_at = |level: u8, adopted: bool| {
            let area = std::sync::Arc::new(
                world_core::area::Definition::new_with_spawn(
                    world_core::area::Binding {
                        scene: 42,
                        area_ordinal: 100,
                        entity_slot: 6820,
                        entity_source: 91,
                        area_source: 92,
                    },
                    vec![],
                    Vec3::ZERO,
                )
                .unwrap(),
            );
            let authority = Authority::new_area(
                CollisionWorld::new([
                    [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                    [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
                ]),
                glam::Vec2::ZERO,
                42,
                area,
            )
            .unwrap()
            .with_attribute_content(true)
            .unwrap()
            .with_physical_content(true)
            .unwrap()
            .with_control_content(true)
            .unwrap()
            .with_party_ability_content(true)
            .unwrap();
            let mut cp = authority.checkpoint();
            cp.career =
                Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
            {
                let cp = cp.data_mut();
                cp.career.award(
                    world_core::campaign::progression()
                        .unwrap()
                        .threshold(level)
                        .unwrap(),
                    world_core::job_content::rules_for(cp.career).unwrap(),
                )
            }
            .unwrap();
            if adopted {
                {
                    let cp = cp.data_mut();

                    cp.party_battle.traits.adopt(cp.career, true)
                }
                .unwrap();
            }
            let caps = world_core::resources::caps(cp.career);
            cp.magic.mana = 0;
            cp.health.hp = caps.hp;
            let mut authority = authority;
            authority.restore(cp.clone()).unwrap();
            let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
            play.skills_open = true;
            play.skills_page = 4;
            play
        };
        // Level 20: every Warrior family is below its first gate.
        let locked = play_at(20, false);
        let Some(Modal::Skills {
            page,
            rows,
            summary,
            traits_enabled,
            ..
        }) = locked.game_modal()
        else {
            panic!("trait page missing");
        };
        assert_eq!(page, 4);
        assert!(!traits_enabled);
        assert!(
            rows.iter()
                .any(|r| r == "Defense Bonus  rank 1  Warrior 10  inactive: adopt the trait pack"),
            "missing earned-but-inactive Defense Bonus row: {rows:?}"
        );
        assert!(
            rows.iter()
                .any(|r| r.contains("Attack Bonus") && r.contains("locked: reach level 30")),
            "missing locked Attack Bonus row: {rows:?}"
        );
        assert!(
            rows.iter()
                .all(|r| r.contains("rank") || r.contains("next rank")),
            "rows must name a tier: {rows:?}"
        );
        assert!(summary.contains("not adopted"), "{summary}");
        assert!(
            locked
                .trait_details()
                .iter()
                .any(|d| d.contains("not") || d.contains("Trait pack")),
            "details must state adoption"
        );
        // Level 45 with the pack adopted: earned tiers are active.
        let active = play_at(45, true);
        let Some(Modal::Skills {
            rows,
            summary,
            traits_enabled,
            trait_blocker,
            ..
        }) = active.game_modal()
        else {
            panic!("trait page missing");
        };
        assert!(traits_enabled);
        assert!(
            trait_blocker.is_none(),
            "adopted pack must not block: {trait_blocker:?}"
        );
        for expected in [
            "Defense Bonus  rank 2  Warrior 45  active +20%",
            "Attack Bonus  rank 1  Warrior 30  active +10%",
            "Max HP Boost  rank 1  Warrior 30  active +10%",
            "Double Attack  rank 1  Warrior 25  active 10% chance",
        ] {
            assert!(
                rows.iter().any(|r| r == expected),
                "missing row {expected}: {rows:?}"
            );
        }
        assert!(summary.contains("authored approximation"), "{summary}");
        // Pagination reaches the trait page from the ranged page.
        let mut paged = play_at(45, true);
        paged.skills_page = 3;
        assert!(matches!(
            paged.key(KeyCode::PageDown, false),
            KeyAction::Handled
        ));
        let Some(Modal::Skills { page, .. }) = paged.game_modal() else {
            panic!("trait page missing after paging");
        };
        assert_eq!(page, 4, "paging must reach the trait page");
    }

    #[test]
    fn job_trait_panel_shows_the_whm_divine_veil_gate_state_and_scope() {
        use ui::game::Modal;
        use world_core::campaign::Campaign;
        use world_core::jobs::{Career, Job};
        let play_at = |level: u8, adopted: bool| {
            let area = std::sync::Arc::new(
                world_core::area::Definition::new_with_spawn(
                    world_core::area::Binding {
                        scene: 42,
                        area_ordinal: 100,
                        entity_slot: 6820,
                        entity_source: 91,
                        area_source: 92,
                    },
                    vec![],
                    Vec3::ZERO,
                )
                .unwrap(),
            );
            let authority = Authority::new_area(
                CollisionWorld::new([
                    [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                    [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
                ]),
                glam::Vec2::ZERO,
                42,
                area,
            )
            .unwrap()
            .with_attribute_content(true)
            .unwrap()
            .with_physical_content(true)
            .unwrap()
            .with_control_content(true)
            .unwrap()
            .with_party_ability_content(true)
            .unwrap();
            let mut cp = authority.checkpoint();
            cp.career =
                Career::start_campaign_encounters(Job::WhiteMage, Campaign::SanDoria).unwrap();
            {
                let cp = cp.data_mut();
                cp.career.award(
                    world_core::campaign::progression()
                        .unwrap()
                        .threshold(level)
                        .unwrap(),
                    world_core::job_content::rules_for(cp.career).unwrap(),
                )
            }
            .unwrap();
            {
                let cp = cp.data_mut();

                cp.party_battle.traits_extra.adopt(cp.career, true)
            }
            .unwrap();
            if adopted {
                cp.career
                    .recruit_companion(world_core::party::Member::SanDoriaHealer)
                    .unwrap();
                cp.party_battle = world_core::party_battle::State::adopt(cp.career).unwrap();
                cp.party_battle.adopt_tiered_magic().unwrap();
                cp.tactical = world_core::tactical::Tactical::start(cp.career).unwrap();
                {
                    let cp = cp.data_mut();

                    cp.tactical.adopt_melee(cp.career, [0; 4])
                }
                .unwrap();
                world_core::melee_skills::project_studies(&mut cp);
                {
                    let cp = cp.data_mut();

                    cp.real_magic.adopt(cp.career)
                }
                .unwrap();
                {
                    let cp = cp.data_mut();

                    cp.real_magic.adopt_party(cp.career)
                }
                .unwrap();
                {
                    let cp = cp.data_mut();

                    cp.real_magic.adopt_support(cp.career)
                }
                .unwrap();
                {
                    let cp = cp.data_mut();

                    cp.tactical.abilities.adopt(cp.career, true)
                }
                .unwrap();
            }
            let caps = world_core::resources::caps(cp.career);
            cp.magic.mana = 0;
            cp.health.hp = caps.hp;
            let mut authority = authority;
            authority.restore(cp.clone()).unwrap();
            let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
            play.skills_open = true;
            play.skills_page = 4;
            play
        };
        let row = |rows: &[String], prefix: &str| {
            rows.iter()
                .find(|r| r.starts_with(prefix))
                .unwrap_or_else(|| panic!("missing {prefix}: {rows:?}"))
                .clone()
        };
        let active = play_at(50, true);
        let Some(Modal::Skills { rows, .. }) = active.game_modal() else {
            panic!("trait page missing");
        };
        assert_eq!(
            row(&rows, "Divine Veil"),
            "Divine Veil  WHM 50  active  Divine Seal + an implemented recovery spell expands the four implemented status cures to a 10 m LOS party area; other historical status spells are absent"
        );
        let inactive = play_at(50, false);
        let Some(Modal::Skills { rows, .. }) = inactive.game_modal() else {
            panic!("trait page missing");
        };
        assert_eq!(
            row(&rows, "Divine Veil"),
            "Divine Veil  WHM 50  inactive: adopt the job ability pack  Divine Seal + an implemented recovery spell expands the four implemented status cures to a 10 m LOS party area; other historical status spells are absent"
        );
        let locked = play_at(49, true);
        let Some(Modal::Skills { rows, .. }) = locked.game_modal() else {
            panic!("trait page missing");
        };
        assert_eq!(
            row(&rows, "Divine Veil"),
            "Divine Veil  WHM 50  locked: reach level 50"
        );
    }

    #[test]
    fn job_trait_panel_lists_the_extension_for_another_job_and_its_statuses() {
        use ui::game::Modal;
        use world_core::campaign::Campaign;
        use world_core::jobs::{Career, Job};
        let area = std::sync::Arc::new(
            world_core::area::Definition::new_with_spawn(
                world_core::area::Binding {
                    scene: 42,
                    area_ordinal: 100,
                    entity_slot: 6820,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let mut authority = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            glam::Vec2::ZERO,
            42,
            area,
        )
        .unwrap()
        .with_attribute_content(true)
        .unwrap()
        .with_physical_content(true)
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_party_ability_content(true)
        .unwrap();
        let mut cp = authority.checkpoint();
        cp.career = Career::start_campaign_encounters(Job::RedMage, Campaign::SanDoria).unwrap();
        {
            let cp = cp.data_mut();
            cp.career.award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(45)
                    .unwrap(),
                world_core::job_content::rules_for(cp.career).unwrap(),
            )
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.party_battle.traits_extra.adopt(cp.career, true)
        }
        .unwrap();
        let caps = world_core::resources::caps(cp.career);
        cp.magic.mana = 0;
        cp.health.hp = caps.hp;
        authority.restore(cp.clone()).unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        play.skills_open = true;
        play.skills_page = 4;
        let Some(Modal::Skills {
            rows,
            traits_enabled,
            trait_blocker,
            summary,
            ..
        }) = play.game_modal()
        else {
            panic!("trait page missing");
        };
        assert!(traits_enabled, "extension pack must read adopted");
        assert!(trait_blocker.is_none(), "{trait_blocker:?}");
        for expected in [
            "Magic Attack Bonus  rank 2  Red Mage 40  active +15%",
            "Magic Defense Bonus  rank 2  Red Mage 45  active +15%",
            "Fast Cast  rank 2  Red Mage 35  active +15%",
            "Resist Petrify  rank 2  Red Mage 30  active +50%",
        ] {
            assert!(
                rows.iter().any(|r| r == expected),
                "missing extension row {expected}: {rows:?}"
            );
        }
        assert!(summary.contains("Petrify and Gravity"), "{summary}");
    }

    #[test]
    fn job_trait_extension_statuses_reach_the_hud() {
        use world_core::campaign::Campaign;
        use world_core::jobs::{Career, Job};
        let make = |petrify: bool, gravity: bool| {
            let area = std::sync::Arc::new(
                world_core::area::Definition::new_with_spawn(
                    world_core::area::Binding {
                        scene: 42,
                        area_ordinal: 100,
                        entity_slot: 6820,
                        entity_source: 91,
                        area_source: 92,
                    },
                    vec![],
                    Vec3::ZERO,
                )
                .unwrap(),
            );
            let authority = Authority::new_area(
                CollisionWorld::new([
                    [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                    [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
                ]),
                glam::Vec2::ZERO,
                42,
                area,
            )
            .unwrap()
            .with_attribute_content(true)
            .unwrap()
            .with_physical_content(true)
            .unwrap()
            .with_control_content(true)
            .unwrap()
            .with_party_ability_content(true)
            .unwrap();
            let mut cp = authority.checkpoint();
            cp.career =
                Career::start_campaign_encounters(Job::RedMage, Campaign::SanDoria).unwrap();
            {
                let cp = cp.data_mut();
                cp.career.award(
                    world_core::campaign::progression()
                        .unwrap()
                        .threshold(20)
                        .unwrap(),
                    world_core::job_content::rules_for(cp.career).unwrap(),
                )
            }
            .unwrap();
            {
                let cp = cp.data_mut();

                cp.party_battle.traits_extra.adopt(cp.career, true)
            }
            .unwrap();
            if petrify {
                cp.party_battle.traits_extra.apply_petrify(0, 300);
            }
            if gravity {
                cp.party_battle.traits_extra.apply_gravity(0, 300);
            }
            let caps = world_core::resources::caps(cp.career);
            cp.magic.mana = 0;
            cp.health.hp = caps.hp;
            let mut authority = authority;
            authority.restore(cp.clone()).unwrap();
            PlayState::from_client(Client::diagnostic(authority).unwrap(), None)
        };
        let petrified = make(true, false);
        assert!(
            petrified
                .game_ui_model("Petrify")
                .status
                .contains("Petrified"),
            "HUD status missing Petrify: {}",
            petrified.game_ui_model("Petrify").status
        );
        let slowed = make(false, true);
        assert!(
            slowed.game_ui_model("Gravity").status.contains("Gravity"),
            "HUD status missing Gravity: {}",
            slowed.game_ui_model("Gravity").status
        );
    }

    #[test]
    fn thf_toolkit_abilities_list_positional_and_hidden_details() {
        use ui::game::Modal;
        use world_core::campaign::Campaign;
        use world_core::jobs::{Career, Job};
        let area = std::sync::Arc::new(
            world_core::area::Definition::new_with_spawn(
                world_core::area::Binding {
                    scene: 42,
                    area_ordinal: 100,
                    entity_slot: 6820,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let mut authority = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            glam::Vec2::ZERO,
            42,
            area,
        )
        .unwrap()
        .with_attribute_content(true)
        .unwrap()
        .with_physical_content(true)
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_party_ability_content(true)
        .unwrap();
        let mut cp = authority.checkpoint();
        cp.career = Career::start_campaign_encounters(Job::Thief, Campaign::SanDoria).unwrap();
        {
            let cp = cp.data_mut();
            cp.career.award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(45)
                    .unwrap(),
                world_core::job_content::rules_for(cp.career).unwrap(),
            )
        }
        .unwrap();
        assert!({
            let cp = cp.data_mut();

            cp.thf.adopt(cp.career, true)
        }
        .unwrap());
        let caps = world_core::resources::caps(cp.career);
        cp.magic.mana = 0;
        cp.health.hp = caps.hp;
        authority.restore(cp.clone()).unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        play.open_abilities();
        let Some(Modal::Abilities { rows, .. }) = play.game_modal() else {
            panic!("abilities modal missing");
        };
        for label in ["Sneak Attack", "Trick Attack", "Mug", "Hide", "Flee"] {
            assert!(
                rows.iter().any(|r| r.label == label),
                "missing {label}: {:?}",
                rows.iter().map(|r| r.label.clone()).collect::<Vec<_>>()
            );
        }
        let sneak = rows.iter().find(|r| r.label == "Sneak Attack").unwrap();
        assert!(sneak
            .details
            .iter()
            .any(|d| d.contains("Must be behind the target")));
        assert!(sneak.details.iter().any(|d| d.contains("THF 15")));
        let hide = rows.iter().find(|r| r.label == "Hide").unwrap();
        assert!(hide.details.iter().any(|d| d.contains("acting breaks it")));
        let mug = rows.iter().find(|r| r.label == "Mug").unwrap();
        assert!(mug.details.iter().any(|d| d.contains("never a free item")));
        // The F8 Job Traits page lists the three toolkit traits too.
        play.ability_choice = None;
        play.skills_open = true;
        play.skills_page = 4;
        let Some(Modal::Skills { rows, .. }) = play.game_modal() else {
            panic!("trait page missing");
        };
        for expected in [
            "Radar  THF 1  active",
            "Assassin  THF 60  locked: reach level 60",
            "Ambush  THF 75  locked: reach level 75",
        ] {
            assert!(
                rows.iter().any(|r| r == expected),
                "missing toolkit trait row {expected}: {rows:?}"
            );
        }
    }

    #[test]
    fn thf_toolkit_has_an_ordinary_adoption_row() {
        use ui::game::Modal;
        use world_core::campaign::Campaign;
        use world_core::jobs::{Career, Job};
        let area = std::sync::Arc::new(
            world_core::area::Definition::new_with_spawn(
                world_core::area::Binding {
                    scene: 42,
                    area_ordinal: 100,
                    entity_slot: 6820,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let mut authority = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            glam::Vec2::ZERO,
            42,
            area,
        )
        .unwrap();
        let mut cp = authority.checkpoint();
        cp.career = Career::start_campaign_encounters(Job::Thief, Campaign::SanDoria).unwrap();
        {
            let cp = cp.data_mut();
            cp.career.award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(45)
                    .unwrap(),
                world_core::job_content::rules_for(cp.career).unwrap(),
            )
        }
        .unwrap();
        let caps = world_core::resources::caps(cp.career);
        cp.magic.mana = 0;
        cp.health.hp = caps.hp;
        authority.restore(cp.clone()).unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        play.open_abilities();
        let Some(Modal::Abilities { rows, .. }) = play.game_modal() else {
            panic!("abilities modal missing");
        };
        assert!(
            rows.iter().any(|r| r.label == "Adopt THF toolkit"),
            "missing adoption row: {:?}",
            rows.iter().map(|r| r.label.clone()).collect::<Vec<_>>()
        );
        assert!(
            !rows.iter().any(|r| r.label == "Sneak Attack"),
            "an unadopted toolkit must not list its abilities"
        );
    }

    /// A campaign authority whose main job reached `level` under the earned cap.
    #[test]
    fn puppetmaster_gear_effects_ordinary_equipment_menu_exposes_owned_animators_and_oils() {
        use ui::game::Modal;
        use world_core::{inventory::Item, loadout::Slot};
        let ids = [17859, 17858, 17857, 18731, 18732, 18733];
        let mut play = campaign_play(world_core::jobs::Job::Puppetmaster, |cp| {
            {
                let cp = cp.data_mut();
                cp.inventory.enable_loadout(cp.career, cp.journey)
            }
            .unwrap();
            // Analytical carried copies isolate the ordinary menu; host tests
            // separately prove actual earned purchases/reports and equip costs.
            for id in ids {
                assert!(cp.inventory.add(Item::decode(id).unwrap(), 1));
            }
        });
        for (slot, expected) in [(Slot::Range, &ids[..3]), (Slot::Ammo, &ids[3..])] {
            play.gear_slot = slot;
            for id in expected {
                play.equipment_choice = Some(Item::decode(*id).unwrap());
                let Modal::Equipment {
                    choices,
                    selected,
                    details,
                    status,
                    ..
                } = play.gear_modal()
                else {
                    panic!("equipment modal absent")
                };
                assert_eq!(selected, Some(*id));
                for wanted in expected {
                    assert!(choices.iter().any(|c| c.id == Some(*wanted)));
                }
                assert_ne!(status, "Equipment for this slot is not available yet");
                assert!(!details.join(" ").contains("Training weapon"));
                assert!(details.join(" ").contains(if slot == Slot::Range {
                    "Animator"
                } else {
                    "Repair"
                }));
                assert!(
                    choices.iter().any(|c| c.id.is_none()),
                    "ordinary unequip remains reachable"
                );
            }
        }
    }

    pub(super) fn campaign_play(
        job: world_core::jobs::Job,
        adopt: impl Fn(&mut world_core::authority::Checkpoint),
    ) -> PlayState {
        campaign_play_in(121, job, adopt)
    }

    /// re878: [`campaign_play`] in another zone ordinal.
    pub(super) fn campaign_play_in(
        ordinal: u16,
        job: world_core::jobs::Job,
        adopt: impl Fn(&mut world_core::authority::Checkpoint),
    ) -> PlayState {
        let authority = campaign_authority(ordinal, job, adopt);
        PlayState::from_client(Client::diagnostic(authority).unwrap(), None)
    }

    pub(super) fn campaign_authority(
        ordinal: u16,
        job: world_core::jobs::Job,
        adopt: impl Fn(&mut world_core::authority::Checkpoint),
    ) -> Authority {
        use world_core::{campaign::Campaign, jobs::Career};
        let area = std::sync::Arc::new(
            world_core::area::Definition::new_with_spawn(
                world_core::area::Binding {
                    scene: 42,
                    area_ordinal: ordinal,
                    entity_slot: 6820,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let mut authority = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            glam::Vec2::ZERO,
            42,
            area,
        )
        .unwrap()
        .with_attribute_content(true)
        .unwrap()
        .with_physical_content(true)
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_progression_gear_content(true)
        .unwrap()
        .with_combat_family_content(true)
        .unwrap()
        .with_party_ability_content(true)
        .unwrap()
        .with_weapon_skill_content(true)
        .unwrap();
        let mut cp = authority.checkpoint();
        let mut career = Career::start_campaign_encounters(job, Campaign::SanDoria).unwrap();
        career
            .award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(50)
                    .unwrap(),
                world_core::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        assert_eq!(world_core::melee_skills::career_level(career), 50);
        cp.career = career;
        adopt(&mut cp);
        let caps = world_core::resources::caps(cp.career);
        cp.magic.mana = 0;
        cp.health.hp = caps.hp;
        authority.restore(cp.clone()).unwrap();
        authority
    }

    fn ranger_ui_fixture() -> (PlayState, u64, u32) {
        martial_ui_fixture(world_core::jobs::Job::Ranger)
    }

    fn samurai_ui_fixture() -> (PlayState, u64, u32) {
        martial_ui_fixture(world_core::jobs::Job::Samurai)
    }

    fn samurai_75_ui_fixture() -> (PlayState, u64, u32) {
        use world_core::{
            inventory::Item, jobs::Career, limit_break as lb, samurai_rewards::Merit,
        };
        let (mut play, scene, enemy) = samurai_ui_fixture();
        let mut cp = play.snapshot(scene);
        // Decode the earned cap70 career prefix using the public codec, then
        // restore the separately encoded roster XP and recruited party exactly.
        let roster = cp.career.encode_roster_xp();
        let party = cp.career.saved_party();
        let mut career_bytes = {
            let cp = cp.data_mut();
            cp.career
                .encode(world_core::job_content::rules_for(cp.career).unwrap())
        }
        .unwrap();
        let rules = world_core::campaign::level_seventy_rules().unwrap();
        career_bytes[8..16].copy_from_slice(&rules.identity().to_le_bytes());
        cp.career = Career::decode(&career_bytes, rules).unwrap();
        cp.career.restore_roster_xp(&roster).unwrap();
        cp.career.restore_party(party).unwrap();
        {
            let cp = cp.data_mut();
            cp.career.award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(70)
                    .unwrap()
                    - cp.career.xp_of(world_core::jobs::Job::Samurai),
                rules,
            )
        }
        .unwrap();
        // Import the canonical completed first-four quest evidence through its
        // public codec, matching world-core's completed_fixture_progress record.
        // The fifth limit break below uses actual invitation/admission/report.
        let mut bytes = [0; lb::RECORD_SIZE];
        bytes[..8].copy_from_slice(b"FFXILIMT");
        bytes[8..12].copy_from_slice(&4u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&(lb::QUEST_ID | (2 << 8) | (15 << 10)).to_le_bytes());
        bytes[16..24].copy_from_slice(
            &(lb::identity()
                ^ lb::mountains::identity()
                ^ lb::crests::identity()
                ^ lb::clouds::identity())
            .to_le_bytes(),
        );
        bytes[24] = 2;
        bytes[25] = 2 | (7 << 2);
        bytes[26] = 2 | (7 << 2) | (5 << 5);
        bytes[27] = 15;
        cp.limit_break = lb::Progress::decode(&bytes, cp.career).unwrap();
        cp.royal_mission.adopt(true, true).unwrap();
        {
            let cp = cp.data_mut();

            cp.stars.adopt(cp.career, true, true)
        }
        .unwrap();
        assert!({
            let cp = cp.data_mut();

            cp.stars.accept(cp.career, true)
        }
        .unwrap());
        assert!(cp.inventory.add(Item::SamuraiTestimony, 1));
        assert!({
            let cp = cp.data_mut();
            cp.stars.invite(cp.career, cp.inventory)
        });
        assert!({
            let cp = cp.data_mut();
            cp.stars.admit(
                &mut cp.career,
                lb::stars::SAMURAI_TRIAL.ordinal,
                &mut cp.inventory,
            )
        });
        assert!(cp.stars.engage());
        assert!(cp
            .stars
            .damage_resolved(true, lb::stars::SAMURAI_TRIAL.hp / 5));
        assert!({
            let cp = cp.data_mut();
            cp.stars.leave(&mut cp.career)
        }
        .unwrap());
        assert!({
            let cp = cp.data_mut();
            cp.stars.report(&mut cp.career)
        }
        .unwrap());
        {
            let cp = cp.data_mut();
            cp.career.award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(75)
                    .unwrap()
                    - cp.career.xp_of(world_core::jobs::Job::Samurai),
                world_core::job_content::rules_for(cp.career).unwrap(),
            )
        }
        .unwrap();
        {
            let cp = cp.data_mut();
            cp.party_battle.reconcile_level(cp.career)
        };
        cp.health.hp = world_core::resources::caps(cp.career).hp;
        // TPC1 supplies the fixture's already-earned TP without exposing a
        // production mutation API or losing its adopted numeric skill/ability records.
        let skills = cp.tactical.skills;
        let abilities = cp.tactical.abilities;
        let mut tp = cp.tactical.encode_prefix();
        tp[4..6].copy_from_slice(&2400u16.to_le_bytes());
        cp.tactical = world_core::tactical::Tactical::decode(&tp).unwrap();
        cp.tactical.skills = skills;
        cp.tactical.abilities = abilities;
        assert_eq!(cp.merits.earn(world_core::merits::POINTS_PER_EXCESS), 1);
        assert!({
            let cp = cp.data_mut();
            cp.samurai_rewards
                .spend(cp.career, &mut cp.merits, Merit::Shikikoyo)
        }
        .unwrap());
        play.restore(cp.clone(), scene).unwrap();
        assert!(play.command(Command::SelectTarget(Some(enemy))));
        (play, scene, enemy)
    }

    pub(super) fn martial_ui_fixture(job: world_core::jobs::Job) -> (PlayState, u64, u32) {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            campaign::Campaign,
            inventory::Item,
            jobs::{Career, Job},
            loadout::Slot,
        };
        let scene = world_core::nation_mission::magicite::BEADEAUX;
        let enemy = 0x01093199;
        let area = Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: 147,
                    entity_slot: 6867,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id: enemy,
                    source_row: 409,
                    name: "Platinum Quadav".into(),
                    home: Vec3::new(5., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                }],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let authority = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            scene,
            area,
        )
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_attribute_content(true)
        .unwrap()
        .with_physical_content(true)
        .unwrap()
        .with_progression_gear_content(true)
        .unwrap()
        .with_combat_family_content(true)
        .unwrap()
        .with_defense_content(true)
        .unwrap()
        .with_ranged_content(true)
        .unwrap()
        .with_weapon_skill_content(true)
        .unwrap();
        let authority = if job == Job::Samurai {
            authority
                .with_clouds_content(true)
                .unwrap()
                .with_royal_content(true)
                .unwrap()
                .with_stars_content(true)
                .unwrap()
                .with_party_ability_content(true)
                .unwrap()
        } else {
            authority
        };
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        let mut cp = play.snapshot(scene);
        cp.career = Career::start_campaign_encounters(job, Campaign::SanDoria).unwrap();
        {
            let cp = cp.data_mut();
            cp.career.award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(50)
                    .unwrap(),
                world_core::job_content::rules_for(cp.career).unwrap(),
            )
        }
        .unwrap();
        cp.career
            .recruit_companion(world_core::party::Member::SanDoriaHealer)
            .unwrap();
        if job == Job::Samurai {
            cp.career
                .invite_companion(world_core::party::Member::SanDoriaHealer)
                .unwrap();
        }
        cp.party_battle = world_core::party_battle::State::adopt(cp.career).unwrap();
        cp.party_battle.adopt_tiered_magic().unwrap();
        {
            let cp = cp.data_mut();
            cp.inventory.enable_loadout(cp.career, cp.journey)
        }
        .unwrap();
        if job == Job::Samurai {
            assert!(cp.inventory.add(Item::InitiateGreatKatana, 1));
            assert!({
                let cp = cp.data_mut();
                cp.inventory
                    .equip_slot(Slot::Main, Some(Item::InitiateGreatKatana), cp.career)
            });
        } else {
            assert!(cp.inventory.add(Item::Shortbow, 1));
            assert!(cp.inventory.add(Item::StoneArrow, 3));
            assert!({
                let cp = cp.data_mut();
                cp.inventory
                    .equip_slot(Slot::Range, Some(Item::Shortbow), cp.career)
            });
            assert!({
                let cp = cp.data_mut();
                cp.inventory
                    .equip_slot(Slot::Ammo, Some(Item::StoneArrow), cp.career)
            });
        }
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt(cp.career)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt_party(cp.career)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt_support(cp.career)
        }
        .unwrap();
        {
            let cp = cp.data_mut();
            cp.party_battle
                .attributes
                .adopt(cp.career, cp.inventory, true)
        }
        .unwrap();
        cp.tactical = world_core::tactical::Tactical::start(cp.career).unwrap();
        {
            let cp = cp.data_mut();

            cp.tactical.adopt_melee(cp.career, [0; 4])
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.tactical.abilities.adopt(cp.career, true)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt_control(cp.career, true)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.afflictions.adopt(cp.career, true)
        }
        .unwrap();
        {
            let cp = cp.data_mut();
            cp.tactical.skills.adopt_extension(cp.career, true)
        }
        .unwrap();
        {
            let cp = cp.data_mut();
            cp.party_battle.physical.adopt(
                cp.career,
                cp.party_battle.attributes,
                cp.tactical.skills,
                true,
            )
        }
        .unwrap();
        {
            let cp = cp.data_mut();
            cp.tactical.skills.adopt_defense(cp.career, true)
        }
        .unwrap();
        {
            let cp = cp.data_mut();
            cp.tactical.skills.adopt_ranged(cp.career, true)
        }
        .unwrap();
        if job == Job::Samurai {
            {
                let cp = cp.data_mut();
                cp.tactical.skills.adopt_blades(cp.career, true)
            }
            .unwrap();
        }
        cp.sword_study = world_core::sword_study::Study::from_skill_projection(
            cp.tactical
                .skills
                .raw(world_core::melee_skills::Skill::Sword)
                / 10,
        );
        cp.staff_study = world_core::staff_study::Study::from_skill_projection(
            cp.tactical
                .skills
                .raw(world_core::melee_skills::Skill::Staff)
                / 10,
        );
        cp.dagger_study = world_core::dagger_study::Study::from_skill_projection(
            cp.tactical
                .skills
                .raw(world_core::melee_skills::Skill::Dagger)
                / 10,
        );
        cp.hand_study = world_core::hand_study::Study::from_skill_projection(
            cp.tactical
                .skills
                .raw(world_core::melee_skills::Skill::HandToHand)
                / 10,
        );
        cp.health.hp = world_core::resources::caps(cp.career).hp;
        cp.magic.mana = 0;
        cp.position = Vec3::new(-8., 0., 0.).to_array();
        play.restore(cp.clone(), scene).unwrap();
        if play.paused {
            play.toggle_pause();
        }
        play.debug_tools = false;
        assert!(play.command(Command::SelectTarget(Some(enemy))));
        (play, scene, enemy)
    }

    #[test]
    fn samurai_normal_ability_ids_use_owned_two_handed_stances_and_refuse_unearned_merits() {
        use ui::game::{Hit, Modal};
        use world_core::samurai::Ability;
        let (mut play, scene, _) = samurai_ui_fixture();
        play.open_abilities();
        let shown = play.game_modal().unwrap();
        let Modal::Abilities { rows, .. } = &shown else {
            panic!("Samurai abilities missing")
        };
        let ids = rows
            .iter()
            .map(|row| row.id)
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(ids.len(), rows.len());
        for a in Ability::EVERY {
            assert!(ids.contains(&a.menu_id()));
        }
        let before = play.snapshot(scene);
        for id in [350 + 256, 360 + 256, u16::MAX] {
            assert!(!play.modal_input(&shown, Hit::ChooseAbility(id)));
            assert!(!play.modal_input(&shown, Hit::UseAbility(id)));
            assert_eq!(play.snapshot(scene), before);
        }
        for id in 360..=363 {
            assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(id)));
            assert!(!play.modal_input(&play.game_modal().unwrap(), Hit::UseAbility(id)));
            assert_eq!(play.snapshot(scene), before);
        }
        let ally = 370 + world_core::party::Member::SanDoriaHealer as u16;
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(ally)));
        assert!(!play.modal_input(&play.game_modal().unwrap(), Hit::UseAbility(ally)));
        assert_eq!(play.snapshot(scene), before);
        let hasso = Ability::Hasso.menu_id();
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(hasso)));
        let ready = play.game_modal().unwrap();
        assert!(play.modal_input(&ready, Hit::UseAbility(hasso)));
        assert!(play.samurai.active(Ability::Hasso));
        assert!(play.samurai.recast(Ability::Hasso) > 0);
        assert!(!play.modal_input(&ready, Hit::UseAbility(hasso)));
        let seigan = Ability::Seigan.menu_id();
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(seigan)));
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::UseAbility(seigan)));
        assert!(play.samurai.active(Ability::Seigan));
        assert!(!play.samurai.active(Ability::Hasso));
    }

    #[test]
    fn samurai_meditate_ui_pays_before_actual_tp_pulses_and_survives_continue() {
        use ui::game::Hit;
        use world_core::samurai::Ability;
        let (mut play, scene, _) = samurai_ui_fixture();
        play.open_abilities();
        let id = Ability::Meditate.menu_id();
        let tp = play.tactical.amount();
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(id)));
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::UseAbility(id)));
        assert_eq!(
            play.tactical.amount(),
            tp,
            "admission cannot grant the first pulse early"
        );
        assert!(play.samurai.recast(Ability::Meditate) > 0);
        for _ in 0..60 {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        assert_eq!(play.tactical.amount(), tp, "first pulse waits180ticks");
        let paid = play.snapshot(scene);
        let (mut resumed, _, _) = samurai_ui_fixture();
        resumed.restore(paid.clone(), scene).unwrap();
        for _ in 0..180 {
            play.update(Vec2::ZERO, 1. / 60.);
            resumed.update(Vec2::ZERO, 1. / 60.);
        }
        assert_eq!(play.tactical.amount(), tp + 200);
        assert_eq!(play.samurai, resumed.samurai);
        assert_eq!(play.tactical, resumed.tactical);
    }

    #[test]
    fn samurai_native_weapon_skill_panel_has_all_three_rows_and_no_free_quest_unlock() {
        use ui::game::{Hit, Modal};
        use world_core::weapon_skills::Id;
        let (mut play, scene, _) = samurai_ui_fixture();
        play.open_weapon_skills();
        let shown = play.game_modal().unwrap();
        let Modal::WeaponSkills { rows, .. } = &shown else {
            panic!("weapon skill panel missing")
        };
        // re784: the retail Great Katana rows replace the three authored ones.
        for id in [Id::TachiGekko, Id::TachiYukikaze, Id::TachiKasha] {
            let row = rows
                .iter()
                .find(|row| row.id == id.id())
                .expect("retail great katana row");
            assert!(
                row.blocker.is_some(),
                "zero trained GK cannot use later rows"
            );
            assert!(row.details.iter().any(|s| s.starts_with("Great Katana |")));
        }
        assert!(!rows
            .iter()
            .any(|row| world_core::samurai_weapon_skills::EVERY
                .iter()
                .any(|id| id.id() == row.id)));
        let kasha = rows.iter().find(|r| r.id == Id::TachiKasha.id()).unwrap();
        assert!(kasha
            .details
            .iter()
            .any(|s| s.contains("The Potential Within") && s.contains("not done")));
        assert!(!play.samurai_rewards.quested_weapon_skill());
        let before = play.snapshot(scene);
        play.weapon_skill_choice = Some(Id::TachiKasha);
        let selected = play.game_modal().unwrap();
        assert!(!play.modal_input(&shown, Hit::ChooseWeaponSkill(Id::TachiKasha.id())));
        assert!(!play.modal_input(&selected, Hit::UseWeaponSkill(Id::TachiKasha.id())));
        assert_eq!(play.snapshot(scene), before);
        assert!(!play.samurai_rewards.quested_weapon_skill());
        assert!(!play.modal_input(&selected, Hit::ChooseWeaponSkill(42077)));
    }

    #[test]
    fn samurai_native_traits_artifact_and_real_ally_picker_keep_enemy_target_separate() {
        use ui::game::Hit;
        use world_core::{party::Member, samurai::Ability};
        let (mut play, scene, enemy) = samurai_75_ui_fixture();
        play.update(Vec2::ZERO, 1. / 60.);
        assert!(play.trait_pack_enabled());
        assert!(play.trait_summary().contains("Samurai traits"));
        let traits = play.trait_rows().join(" ");
        for name in ["Store TP", "Zanshin", "Demon Killer", "Resist Blind"] {
            assert!(traits.contains(name));
        }
        let guidance = play.artifact_line().unwrap();
        assert!(guidance.contains("Magoroku") && guidance.contains("Great Katana"));
        assert_eq!(play.samurai_rewards.count(), 0);
        play.open_abilities();
        let ally = Member::SanDoriaHealer;
        let id = 370 + ally as u16;
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(id)));
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::UseAbility(id)));
        assert_eq!(play.samurai.ally(), Some(ally));
        assert_eq!(play.selected_target, Some(enemy));
        let player_tp = play.tactical.amount();
        let ally_tp = play.party_battle.actor(ally).tp;
        assert_eq!(player_tp, 2400);
        let use_id = Ability::Shikikoyo.menu_id();
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(use_id)));
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::UseAbility(use_id)));
        assert_eq!(play.tactical.amount(), 1000);
        assert_eq!(play.party_battle.actor(ally).tp, ally_tp + player_tp - 1000);
        assert!(play.samurai.recast(Ability::Shikikoyo) > 0);
        let paid = play.snapshot(scene);
        assert!(!play.modal_input(&play.game_modal().unwrap(), Hit::UseAbility(use_id)));
        assert_eq!(play.snapshot(scene), paid);
        play.restore(paid.clone(), scene).unwrap();
        assert_eq!(play.samurai.ally(), Some(ally));
    }

    #[test]
    fn ranger_normal_abilities_use_wide_typed_ids_and_refuse_unearned_merits_and_free_scavenge() {
        use ui::game::{Hit, Modal};
        use world_core::{ranger::Ability, ranger_rewards::Merit};
        let (mut play, scene, _) = ranger_ui_fixture();
        play.open_abilities();
        let shown = play.game_modal().unwrap();
        let Modal::Abilities { rows, .. } = &shown else {
            panic!("Ranger abilities missing");
        };
        let ids = rows
            .iter()
            .map(|r| r.id)
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(ids.len(), rows.len());
        for a in Ability::EVERY {
            assert!((330..=339).contains(&a.menu_id()));
            assert!(rows
                .iter()
                .any(|r| r.id == a.menu_id() && r.label == a.label()));
        }
        for merit in Merit::EVERY {
            let id = 339 + merit as u16;
            assert!(rows.iter().any(|r| r.id == id && r.blocker.is_some()));
            assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(id)));
            let before = play.snapshot(scene);
            assert!(!play.modal_input(&play.game_modal().unwrap(), Hit::UseAbility(id)));
            assert_eq!(play.snapshot(scene), before);
        }
        let before = play.snapshot(scene);
        for forged in [330 + 256, 340 + 256, u16::MAX] {
            let shown = play.game_modal().unwrap();
            assert!(!play.modal_input(&shown, Hit::ChooseAbility(forged)));
            assert!(!play.modal_input(&shown, Hit::UseAbility(forged)));
            assert_eq!(play.snapshot(scene), before);
        }
        let scavenge = Ability::Scavenge.menu_id();
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(scavenge)));
        let empty_search = play.game_modal().unwrap();
        assert!(play.modal_input(&empty_search, Hit::UseAbility(scavenge)));
        assert_eq!(
            play.inventory, before.inventory,
            "no ammunition recovery source exists"
        );
        assert!(play.ranger.recast(Ability::Scavenge) > 0);
        assert!(!play.modal_input(&empty_search, Hit::UseAbility(scavenge)));
        let velocity = Ability::VelocityShot.menu_id();
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(velocity)));
        let ready = play.game_modal().unwrap();
        assert!(play.modal_input(&ready, Hit::UseAbility(velocity)));
        assert_eq!(
            play.ranger.remaining(Ability::VelocityShot),
            2 * 60 * 60 * 60
        );
        assert!(
            !play.modal_input(&ready, Hit::UseAbility(velocity)),
            "paid timer rejects stale ready panel"
        );
        let active = play.game_modal().unwrap();
        assert!(
            matches!(active, Modal::Abilities { rows, .. } if rows.iter().any(|r| r.id == velocity && r.details.join(" ").contains("7200s")))
        );
    }

    #[test]
    fn ranger_existing_native_ranged_panel_pays_real_ammo_and_preserves_original_target_on_continue(
    ) {
        use ui::game::{Hit, Modal};
        use world_core::{inventory::Item, ranged_combat::Phase};
        let (mut play, scene, enemy) = ranger_ui_fixture();
        play.skills_open = true;
        play.skills_page = 3;
        let shown = play.game_modal().unwrap();
        assert!(matches!(
            &shown,
            Modal::Skills {
                page: 3,
                fire_blocker: None,
                ..
            }
        ));
        let arrows = play.inventory.count(Item::StoneArrow);
        assert!(play.modal_input(&shown, Hit::FireRanged));
        assert!(!play.modal_input(&shown, Hit::FireRanged));
        assert_eq!(play.inventory.count(Item::StoneArrow), arrows - 1);
        assert_eq!(play.projectile.phase(), Phase::Windup);
        assert_eq!(play.projectile.pending().unwrap().target, enemy);
        assert_eq!(play.projectile.pending().unwrap().scene, scene);
        let paid = play.snapshot(scene);
        play.restore(paid.clone(), scene).unwrap();
        assert_eq!(play.inventory, paid.inventory);
        assert_eq!(play.projectile, paid.projectile);
        assert!(
            play.ranged_weapon_skill.pending().is_none(),
            "ordinary shot stays an ordinary shot"
        );
    }

    #[test]
    fn ranger_shadowbind_ui_requires_a_real_target_and_keeps_its_original_actor_binding() {
        use ui::game::Hit;
        use world_core::ranger::Ability;
        let (mut play, scene, enemy) = ranger_ui_fixture();
        assert!(play.command(Command::SelectTarget(None)));
        play.open_abilities();
        let id = Ability::Shadowbind.menu_id();
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(id)));
        let before = play.snapshot(scene);
        assert!(!play.modal_input(&play.game_modal().unwrap(), Hit::UseAbility(id)));
        assert_eq!(play.snapshot(scene), before);
        assert!(play.command(Command::SelectTarget(Some(enemy))));
        let ready = play.game_modal().unwrap();
        assert!(play.modal_input(&ready, Hit::UseAbility(id)));
        assert!(play.ranger.bound(enemy));
        assert_eq!(play.ranger.bind_target(), Some(enemy));
        assert!(play.command(Command::SelectTarget(None)));
        assert_eq!(play.ranger.bind_target(), Some(enemy));
        assert!(!play.ranger.bound(enemy + 1));
        assert!(!play.modal_input(&ready, Hit::UseAbility(id)));
    }

    #[test]
    fn ranger_native_trait_scan_and_artifact_guidance_use_live_sources_and_the_range_slot() {
        let (play, _, enemy) = ranger_ui_fixture();
        assert!(play.trait_pack_enabled());
        assert!(play.trait_pack_blocker().unwrap().contains("no adoption"));
        let targets = play.ranger_scan_targets();
        assert!(targets.iter().any(|(id, _)| *id == enemy));
        let rows = play.trait_rows().join(" ");
        for label in [
            "Accuracy Bonus",
            "Rapid Shot",
            "Resist Poison",
            "Wide Scan",
            "Platinum Quadav",
        ] {
            assert!(rows.contains(label), "missing Ranger trait/source: {label}");
        }
        let guidance = play.artifact_line().unwrap();
        assert!(guidance.contains("Sniping Bow") && guidance.contains("RANGE bow"));
        assert_eq!(
            play.inventory
                .count(world_core::inventory::Item::SnipingBow),
            0,
            "guidance grants no bow"
        );
        assert_eq!(play.ranger_rewards.count(), 0);
    }

    #[test]
    fn dark_magic_normal_panel_mouse_learning_paid_cast_and_continue() {
        use ui::game::{Hit, Modal};
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            campaign::Campaign,
            dark_magic::Spell,
            jobs::{Career, Job},
        };
        // Use the registered Beadeaux encounter, including its real actor row.
        const SCENE: u64 = world_core::nation_mission::magicite::BEADEAUX;
        const ENEMY: u32 = 0x01093199;
        let area = Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: SCENE,
                    area_ordinal: 147,
                    entity_slot: 6867,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id: ENEMY,
                    source_row: 409,
                    name: "Platinum Quadav".into(),
                    home: Vec3::new(5., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                }],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let authority = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            SCENE,
            area,
        )
        .unwrap()
        .with_control_content(true)
        .unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        let mut cp = play.snapshot(SCENE);
        cp.career = Career::start_campaign_encounters(Job::DarkKnight, Campaign::SanDoria).unwrap();
        {
            let cp = cp.data_mut();
            cp.career.award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(35)
                    .unwrap(),
                world_core::job_content::rules_for(cp.career).unwrap(),
            )
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt(cp.career)
        }
        .unwrap();
        cp.inventory.add(Spell::AbsorbMnd.scroll_item(), 1);
        cp.health.hp = world_core::resources::caps(cp.career).hp;
        cp.magic.mana = world_core::resources::caps(cp.career).mp;
        play.restore(cp.clone(), SCENE).unwrap();
        if play.paused {
            play.toggle_pause();
        }
        assert!(play.command(Command::SelectTarget(Some(ENEMY))));
        play.debug_tools = false;
        play.key(KeyCode::KeyK, false);
        let shown = play.game_modal().unwrap();
        let id = 1000 + Spell::AbsorbMnd as u16;
        assert!(
            matches!(&shown, Modal::Career { spells, .. } if spells.iter().filter(|s| s.id >= 1000).count() == 11)
        );
        assert!(!play.modal_input(&shown, Hit::ChooseSpell(1257)));
        assert!(play.modal_input(&shown, Hit::ChooseSpell(id)));
        let selected = play.game_modal().unwrap();
        assert!(play.modal_input(&selected, Hit::LearnSpell(id)));
        assert_eq!(play.inventory.count(Spell::AbsorbMnd.scroll_item()), 0);
        assert!(play.dark_magic.learned(Spell::AbsorbMnd));
        assert!(!play.modal_input(&selected, Hit::LearnSpell(id)));
        let learned = play.game_modal().unwrap();
        let mp = play.magic.mana;
        assert!(play.modal_input(&learned, Hit::CastSpell(id)));
        assert_eq!(play.magic.mana, mp - Spell::AbsorbMnd.definition().mp);
        assert_eq!(play.dark_magic.recast(Spell::AbsorbMnd), 3600);
        assert_eq!(play.dark_magic.cast().unwrap().target, Some(ENEMY));
        assert!(play.magic_line().contains("Absorb-MND"));
        let paid = play.snapshot(SCENE);
        play.restore(paid.clone(), SCENE).unwrap();
        assert_eq!(play.dark_magic, paid.dark_magic);
        assert_eq!(play.magic.mana, paid.magic.mana);
    }

    #[test]
    fn dark_knight_wide_ability_ids_reject_forged_aliases_and_pay_once() {
        use ui::game::{Hit, Modal};
        use world_core::{dark_knight::Ability, jobs::Job};
        let mut play = campaign_play(Job::DarkKnight, |_| {});
        if play.paused {
            play.toggle_pause();
        }
        play.debug_tools = false;
        play.open_abilities();
        let shown = play.game_modal().unwrap();
        let Modal::Abilities { rows, .. } = &shown else {
            panic!("abilities missing");
        };
        let ids = rows
            .iter()
            .map(|r| r.id)
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(ids.len(), rows.len());
        let id = Ability::LastResort.menu_id();
        assert!(id > u16::from(u8::MAX));
        assert!(rows.iter().any(|r| r.id == id));
        let before = play.snapshot(42);
        for forged in [257, id + 256, u16::MAX] {
            assert!(!play.modal_input(&shown, Hit::ChooseAbility(forged)));
            assert!(!play.modal_input(&shown, Hit::UseAbility(forged)));
            assert_eq!(play.snapshot(42), before);
        }
        assert!(play.modal_input(&shown, Hit::ChooseAbility(id)));
        let ready = play.game_modal().unwrap();
        assert!(play.modal_input(&ready, Hit::UseAbility(id)));
        assert!(play.dark_knight.recast(Ability::LastResort) > 0);
        assert!(!play.modal_input(&play.game_modal().unwrap(), Hit::UseAbility(id)));
    }

    #[test]
    fn paladin_abilities_and_merits_have_distinct_ordinary_ui_actions() {
        use ui::game::{Hit, Modal};
        use world_core::{jobs::Job, paladin::Ability, paladin_rewards::Merit};
        let mut play = campaign_play(Job::Paladin, |_| {});
        play.open_abilities();
        let shown = play.game_modal().unwrap();
        let Modal::Abilities { rows, .. } = &shown else {
            panic!("abilities missing")
        };
        let ids: std::collections::BTreeSet<_> = rows.iter().map(|row| row.id).collect();
        assert_eq!(
            ids.len(),
            rows.len(),
            "every visible action has a unique id"
        );
        for ability in Ability::EVERY {
            assert!(rows
                .iter()
                .any(|row| row.id == u16::from(ability.menu_id()) && row.label == ability.label()));
        }
        for row in Merit::EVERY {
            let id = 227 + row as u16 - 1;
            assert!(
                rows.iter().any(|entry| entry.id == id
                    && entry.label.contains(row.label())
                    && entry.blocker.is_some()),
                "level50 does not spend level75 merits"
            );
            assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(id)));
            let selected = play.game_modal().unwrap();
            assert!(!play.modal_input(&selected, Hit::UseAbility(id)));
        }
        let invincible = u16::from(Ability::Invincible.menu_id());
        assert!(play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(invincible)));
        let ready = play.game_modal().unwrap();
        assert!(play.modal_input(&ready, Hit::UseAbility(invincible)));
        assert!(play.paladin.recast(Ability::Invincible) > 0);
        assert!(!play.modal_input(&play.game_modal().unwrap(), Hit::UseAbility(invincible)));
        assert!(!play.modal_input(&play.game_modal().unwrap(), Hit::ChooseAbility(195)));
        let mut other = campaign_play(Job::Warrior, |_| {});
        other.open_abilities();
        let Modal::Abilities { rows, .. } = other.game_modal().unwrap() else {
            panic!("abilities missing")
        };
        assert!(!rows
            .iter()
            .any(|row| (216..=223).contains(&row.id) || (227..=234).contains(&row.id)));
        play.ability_choice = None;
        play.skills_open = true;
        play.skills_page = 4;
        let Some(Modal::Skills {
            rows,
            traits_enabled,
            attributes,
            ..
        }) = play.game_modal()
        else {
            panic!("Paladin traits missing")
        };
        assert!(
            traits_enabled,
            "Paladin level traits require no base-pack adoption"
        );
        assert_eq!(rows.len(), 6);
        assert!(rows.iter().any(|row| row.contains("Defense Bonus  rank 3")));
        assert!(attributes
            .iter()
            .any(|detail| detail.contains("Paladin toolkit")));
        assert!(play
            .artifact_line()
            .is_some_and(|line| line.contains("Gallant Sword") && line.contains("Endracion")));
    }

    #[test]
    fn jab7_support_and_mnk_abilities_have_ordinary_rows() {
        use ui::game::Modal;
        use world_core::jobs::Job;
        let mut play = campaign_play(Job::Warrior, |_| {});
        play.open_abilities();
        let Some(Modal::Abilities { rows, .. }) = play.game_modal() else {
            panic!("abilities modal missing");
        };
        assert!(
            rows.iter().any(|r| r.label == "Adopt support abilities"),
            "missing support adoption row: {:?}",
            rows.iter().map(|r| r.label.clone()).collect::<Vec<_>>()
        );
        assert!(
            !rows.iter().any(|r| r.label == "Retaliation"),
            "an unadopted pack must not list its abilities"
        );
        let mut play = campaign_play(Job::Warrior, |cp| {
            assert!({
                let cp = cp.data_mut();

                cp.support_abilities.adopt(cp.career, true)
            }
            .unwrap());
        });
        play.open_abilities();
        let Some(Modal::Abilities { rows, .. }) = play.game_modal() else {
            panic!("abilities modal missing");
        };
        let retaliation = rows
            .iter()
            .find(|r| r.label == "Retaliation")
            .expect("adopted support abilities list Retaliation");
        assert!(retaliation.details.iter().any(|d| d.contains("Warrior 60")));
        assert!(retaliation
            .details
            .iter()
            .any(|d| d.contains("Answers every received melee hit")));
        assert!(rows.iter().all(|r| r.label != "Adopt support abilities"));
        let mut play = campaign_play(Job::Monk, |cp| {
            assert!({
                let cp = cp.data_mut();

                cp.mnk_toolkit.adopt(cp.career, true)
            }
            .unwrap());
        });
        play.open_abilities();
        let Some(Modal::Abilities { rows, .. }) = play.game_modal() else {
            panic!("abilities modal missing");
        };
        let footwork = rows
            .iter()
            .find(|r| r.label == "Footwork")
            .expect("adopted MNK toolkit lists Footwork");
        assert!(footwork.details.iter().any(|d| d.contains("MNK 65")));
        assert!(footwork
            .details
            .iter()
            .any(|d| d.contains("Hand-to-hand interval")));
        assert!(rows.iter().all(|r| r.label != "Adopt MNK toolkit"));
        assert!(
            rows.iter().any(|r| r.label == "Adopt support abilities"),
            "the support pack is still unadopted here"
        );
    }

    #[test]
    fn jab9_warcry_has_an_ordinary_abilities_row_with_gate_and_command() {
        use ui::game::{Hit, Modal};
        use world_core::jobs::Job;
        use world_core::party_abilities::Ability as PartyAbility;
        // Unadopted: the row is listed with its real first refusal and pays nothing.
        let mut play = campaign_play(Job::Warrior, |_| {});
        play.open_abilities();
        let Some(Modal::Abilities { rows, .. }) = play.game_modal() else {
            panic!("abilities modal missing");
        };
        let unadopted = rows
            .iter()
            .find(|r| r.label == "Warcry")
            .expect("the ordinary abilities page lists Warcry");
        assert_eq!(
            unadopted.blocker.as_deref(),
            Some("Adopt party abilities at your home job station first")
        );
        for expected in [
            "WAR 35 | Main or earned support",
            "Duration 30s | Recast 300s",
            "Active 0s | Cast WAR level 50",
        ] {
            assert!(
                unadopted.details.iter().any(|d| d == expected),
                "missing {expected}: {:?}",
                unadopted.details
            );
        }
        let warcry = unadopted.id;
        play.ability_choice = Some(u16::from(world_core::steal::MENU_ID));
        play.key(KeyCode::ArrowDown, false);
        assert_eq!(play.ability_choice, Some(warcry));
        play.key(KeyCode::ArrowUp, false);
        assert_eq!(
            play.ability_choice,
            Some(u16::from(world_core::steal::MENU_ID))
        );
        let before = play.snapshot(42);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ChooseAbility(warcry)));
        assert_eq!(play.ability_choice, Some(warcry));
        // A painted row that names a real refusal cannot pay the shared timer.
        let refused = play.game_modal().unwrap();
        assert!(!play.modal_input(&refused, Hit::UseAbility(warcry)));
        assert_eq!(play.party_abilities.cooldown(PartyAbility::Warcry), 0);
        assert_eq!(play.snapshot(42), before);
        // Adopted: the row clears its blocker and Enter dispatches the real command.
        let mut play = campaign_play(Job::Warrior, |cp| {
            {
                let cp = cp.data_mut();
                cp.inventory.enable_loadout(cp.career, cp.journey)
            }
            .unwrap();
            {
                let cp = cp.data_mut();
                cp.party_battle
                    .attributes
                    .adopt(cp.career, cp.inventory, true)
            }
            .unwrap();
            cp.tactical = world_core::tactical::Tactical::start(cp.career).unwrap();
            {
                let cp = cp.data_mut();

                cp.tactical.adopt_melee(cp.career, [0; 4])
            }
            .unwrap();
            {
                let cp = cp.data_mut();

                cp.real_magic.adopt(cp.career)
            }
            .unwrap();
            {
                let cp = cp.data_mut();

                cp.real_magic.adopt_party(cp.career)
            }
            .unwrap();
            {
                let cp = cp.data_mut();

                cp.real_magic.adopt_support(cp.career)
            }
            .unwrap();
            {
                let cp = cp.data_mut();

                cp.real_magic.adopt_control(cp.career, true)
            }
            .unwrap();
            cp.party_battle.adopt_tiered_magic().unwrap();
            {
                let cp = cp.data_mut();

                cp.tactical.abilities.adopt(cp.career, true)
            }
            .unwrap();
            cp.sword_study = world_core::sword_study::Study::from_skill_projection(
                cp.tactical
                    .skills
                    .raw(world_core::melee_skills::Skill::Sword)
                    / 10,
            );
            cp.staff_study = world_core::staff_study::Study::from_skill_projection(
                cp.tactical
                    .skills
                    .raw(world_core::melee_skills::Skill::Staff)
                    / 10,
            );
            cp.dagger_study = world_core::dagger_study::Study::from_skill_projection(
                cp.tactical
                    .skills
                    .raw(world_core::melee_skills::Skill::Dagger)
                    / 10,
            );
            cp.hand_study = world_core::hand_study::Study::from_skill_projection(
                cp.tactical
                    .skills
                    .raw(world_core::melee_skills::Skill::HandToHand)
                    / 10,
            );
            {
                let cp = cp.data_mut();
                cp.party_battle.physical.adopt(
                    cp.career,
                    cp.party_battle.attributes,
                    cp.tactical.skills,
                    true,
                )
            }
            .unwrap();
            {
                let cp = cp.data_mut();

                cp.afflictions.adopt(cp.career, true)
            }
            .unwrap();
            {
                let cp = cp.data_mut();
                cp.party_abilities.adopt(
                    cp.career,
                    cp.party_battle.physical,
                    cp.tactical.abilities,
                    true,
                )
            }
            .unwrap();
        });
        play.open_abilities();
        let Some(Modal::Abilities { rows, .. }) = play.game_modal() else {
            panic!("abilities modal missing");
        };
        let adopted = rows
            .iter()
            .find(|r| r.label == "Warcry")
            .expect("the adopted page still lists Warcry");
        assert_eq!(adopted.blocker, None);
        let warcry = adopted.id;
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ChooseAbility(warcry)));
        let chosen = play.game_modal().unwrap();
        assert!(play.modal_input(&chosen, Hit::UseAbility(warcry)));
        assert_eq!(play.party_abilities.cooldown(PartyAbility::Warcry), 18000);
        assert_eq!(play.party_abilities.remaining(0), 1800);
        assert_eq!(play.party_abilities.source_level(0), 50);
        let paid = play.game_modal().unwrap();
        let row = match &paid {
            Modal::Abilities { rows, .. } => rows
                .iter()
                .find(|r| r.id == warcry)
                .expect("Warcry row")
                .clone(),
            _ => panic!("abilities modal missing"),
        };
        assert!(
            row.details
                .iter()
                .any(|d| d == "Active 30s | Cast WAR level 50"),
            "paid Warcry rows repaint the active time: {:?}",
            row.details
        );
        assert!(
            row.details.iter().any(|d| d == "Ready in 300s"),
            "the shared clock is painted: {:?}",
            row.details
        );
        // The host now refuses the second use; the row carries that refusal.
        assert!(!play.modal_input(&paid, Hit::UseAbility(warcry)));
        assert_eq!(play.party_abilities.cooldown(PartyAbility::Warcry), 18000);
    }

    #[test]
    fn jab7_mnk_kick_and_martial_arts_traits_have_ordinary_rows() {
        use ui::game::Modal;
        use world_core::jobs::Job;
        // Level 50: both kick tiers are still gated, but the F8 page must show
        // them with their real gates and must not claim they are outstanding.
        let mut play = campaign_play(Job::Monk, |_| {});
        play.skills_open = true;
        play.skills_page = 4;
        let Some(Modal::Skills {
            rows, attributes, ..
        }) = play.game_modal()
        else {
            panic!("trait page missing");
        };
        assert!(
            rows.iter()
                .any(|r| r.contains("Kick Attacks") && r.contains("locked: reach level 51")),
            "missing locked Kick Attacks row: {rows:?}"
        );
        assert!(
            rows.iter().any(
                |r| r.contains("Martial Arts") && r.contains("inactive: adopt the MNK toolkit")
            ),
            "missing earned-but-inactive Martial Arts row: {rows:?}"
        );
        assert!(
            attributes
                .iter()
                .all(|d| !d.contains("Delay/kick traits and merit group-2")
                    && !d.contains("Charge, Feint and AuraSteal")),
            "stale outstanding copy still shown: {attributes:?}"
        );
        // Level 50 with the toolkit adopted: MartialArts is active and both
        // kick tiers are listed with their authored gates, still locked.
        let mut play = campaign_play(Job::Monk, |cp| {
            assert!({
                let cp = cp.data_mut();

                cp.mnk_toolkit.adopt(cp.career, true)
            }
            .unwrap());
        });
        play.skills_open = true;
        play.skills_page = 4;
        let Some(Modal::Skills { rows, .. }) = play.game_modal() else {
            panic!("trait page missing");
        };
        assert!(
            rows.iter().any(|r| r.contains("Kick Attacks")
                && r.contains("rank 1")
                && r.contains("Monk 51")
                && r.contains("locked: reach level 51")),
            "missing Kick Attacks I row: {rows:?}"
        );
        assert!(
            rows.iter().any(|r| r.contains("Kick Attacks")
                && r.contains("rank 2")
                && r.contains("Monk 71")
                && r.contains("locked: reach level 71")),
            "missing Kick Attacks II row: {rows:?}"
        );
        assert!(
            rows.iter().any(|r| r.contains("Martial Arts")
                && r.contains("rank 4")
                && r.contains("active")),
            "missing active Martial Arts row: {rows:?}"
        );
    }

    /// The earned level-cap career as a plain value, built through the public
    /// strict save codec exactly as the weapon-skill page fixture does. It is
    /// used only to spend a merit book; the restored checkpoint keeps the
    /// natural cap, because the earned limit-break chain is authority-private.
    fn maxed_career(job: world_core::jobs::Job) -> world_core::jobs::Career {
        use world_core::jobs::Career;
        let initial =
            Career::start_campaign_encounters(job, world_core::campaign::Campaign::SanDoria)
                .unwrap();
        let mut saved = initial
            .encode(world_core::job_content::rules_for(initial).unwrap())
            .unwrap();
        let rules = world_core::campaign::level_seventy_five_rules().unwrap();
        saved[8..16].copy_from_slice(&rules.identity().to_le_bytes());
        let mut career = Career::decode(&saved, rules).unwrap();
        career
            .award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(75)
                    .unwrap(),
                rules,
            )
            .unwrap();
        career
    }

    #[test]
    fn jab7_merit_panel_reports_points_spend_and_respec() {
        use ui::game::Modal;
        use world_core::jobs::Job;
        use world_core::merits::{self, Group2};
        let maxed = maxed_career(Job::Warrior);
        assert_eq!(world_core::melee_skills::career_level(maxed), 75);
        let mut book = merits::Book::default();
        book.earn(merits::POINTS_PER_EXCESS * 7);
        assert!(book.spend(maxed, Group2::WarriorsCharge).unwrap());
        let mut general = merits::GeneralBook::default();
        assert!(general.spend_strength(&mut book).unwrap());
        let mut group1 = merits::Group1Book::default();
        assert!(group1.spend_enhancing(&mut book).unwrap());
        assert!(group1.spend_enfeebling(&mut book).unwrap());
        assert!(group1.spend_elemental(&mut book).unwrap());
        assert!(group1.spend_healing(&mut book).unwrap());
        assert!(group1.spend_divine(&mut book).unwrap());
        let mut play = campaign_play(Job::Warrior, |cp| {
            cp.merits = book;
            cp.general_merits = general;
            cp.group1_merits = group1;
        });
        play.open_abilities();
        let Some(Modal::Abilities { rows, .. }) = play.game_modal() else {
            panic!("abilities modal missing");
        };
        let enhancing = rows
            .iter()
            .find(|r| r.label == "Group-1 Enhancing Magic merit: 1/8")
            .expect("ordinary abilities panel exposes saved Enhancing merit ranks");
        assert!(enhancing
            .details
            .iter()
            .any(|line| line.contains("player Stoneskin Enhancing skill bonus +3")));
        let enfeebling = rows
            .iter()
            .find(|r| r.label == "Group-1 Enfeebling Magic merit: 1/8")
            .expect("ordinary abilities panel exposes saved Enfeebling merit ranks");
        assert!(enfeebling
            .details
            .iter()
            .any(|line| line.contains("player enfeebling spell resist chance +2%")));
        let elemental = rows
            .iter()
            .find(|r| r.label == "Group-1 Elemental Magic merit: 1/8")
            .expect("ordinary abilities panel exposes saved Elemental merit ranks");
        assert!(elemental
            .details
            .iter()
            .any(|line| line.contains("player elemental magic attack bonus +2%")));
        let healing = rows
            .iter()
            .find(|r| r.label == "Group-1 Healing Magic merit: 1/8")
            .expect("ordinary abilities panel exposes saved Healing merit ranks");
        assert!(healing
            .details
            .iter()
            .any(|line| line.contains("direct player healing potency +2%")));
        let divine = rows
            .iter()
            .find(|r| r.label == "Group-1 Divine Magic merit: 1/8")
            .expect("ordinary abilities panel exposes saved Divine merit ranks");
        assert!(divine
            .details
            .iter()
            .any(|line| line.contains("player Banish/Holy magic attack bonus +2%")));
        let allocated = rows
            .iter()
            .find(|r| r.label == "Merit: Warrior's Charge")
            .expect("an allocated row offers its own action");
        assert!(allocated
            .details
            .iter()
            .any(|d| d.contains("Earned 7 | spent 1 | available 0")));
        assert!(
            allocated
                .details
                .iter()
                .any(|d| d.contains("Warrior group 2")),
            "the row names its job and kind: {allocated:?}"
        );
        let spend = rows
            .iter()
            .find(|r| r.label == "Spend merit: Tomahawk")
            .expect("an unallocated group-2 row is a spend row");
        assert_eq!(
            spend.blocker.as_deref(),
            Some("Visit the San d'Oria home job station"),
            "the spend row names its first real gate: {spend:?}"
        );
        assert!(spend
            .details
            .iter()
            .any(|d| d.contains("Earned 7 | spent 1 | available 0")));
        assert!(
            !rows.iter().any(|r| r.label.contains("Mantra")),
            "another job's rows are not listed"
        );
        let respec = rows
            .iter()
            .find(|r| r.label == "Respec merits")
            .expect("an allocation offers respec");
        assert!(respec
            .details
            .iter()
            .any(|d| d.contains("Earned 7 | available 0 | respecs 0")));
        assert_eq!(
            respec.blocker.as_deref(),
            Some("Visit the San d'Oria home job station"),
            "the respec row names its own gate"
        );
        let general = rows
            .iter()
            .find(|r| r.label == "General STR merit: 1/8")
            .expect("general attribute category is visible in the ordinary abilities panel");
        assert!(general.details.iter().any(|d| d.contains("STR bonus +1")));
        assert!(general
            .details
            .iter()
            .any(|d| d.contains("Earned 7 | available 0")));
        let vitality = rows
            .iter()
            .find(|r| r.label == "General VIT merit: 0/8")
            .expect("Vitality merits are visible in the ordinary abilities panel");
        assert!(vitality
            .details
            .iter()
            .any(|d| d.contains("VIT bonus +0 | Chakra +0 HP")));
        let group1 = rows
            .iter()
            .find(|r| r.label == "Group-1 Evasion merit: 0/4")
            .expect("Group-1 Evasion is visible in the ordinary abilities panel");
        assert!(group1
            .details
            .iter()
            .any(|d| d.contains("Evasion skill bonus +0")));
        assert!(group1
            .details
            .iter()
            .any(|d| d.contains("Earned 7 | available 0")));
        assert!(rows.iter().any(|r| r.label == "Respec general merits"));
        let group1_respec = rows
            .iter()
            .find(|r| r.label == "Respec Group-1 merits")
            .expect("saved Group-1 allocation exposes its respec action");
        assert!(group1_respec
            .details
            .iter()
            .any(|d| d.contains("Refunds 5 Group-1 allocations")));
    }

    #[test]
    fn jab7_weapon_skill_page_lists_the_twenty_unlock_rows() {
        // re784: the page lists the retail rows a Warrior may use; the old
        // authored unlock rows are retired from it.
        use ui::game::Modal;
        use world_core::jobs::Job;
        use world_core::weapon_skills::Id;
        let mut play = campaign_play(Job::Warrior, |_| {});
        play.open_weapon_skills();
        let Some(Modal::WeaponSkills { rows, .. }) = play.game_modal() else {
            panic!("weapon-skill modal missing");
        };
        let warrior = world_core::retail_weapon_skills::rows()
            .iter()
            .filter(|r| r.permits(Job::Warrior))
            .count();
        assert!(rows.len() >= warrior, "{} {warrior}", rows.len());
        assert!(!rows.iter().any(|r| r.id >= 42_000));
        for expected in ["Fast Blade", "Savage Blade", "Raging Axe", "Steel Cyclone"] {
            assert!(
                rows.iter().any(|r| r.label == expected),
                "missing row {expected}: {:?}",
                rows.iter().map(|r| r.label.clone()).collect::<Vec<_>>()
            );
        }
        let savage = rows
            .iter()
            .find(|r| r.id == Id::SavageBlade.id())
            .expect("Savage Blade is listed");
        assert!(savage
            .details
            .iter()
            .any(|d| d.contains("Quest \"Old Wounds\"") && d.contains("not done")));
        assert!(savage
            .details
            .iter()
            .any(|d| d.contains("Skillchain: Fragmentation, Scission")));
        assert_eq!(
            savage.blocker.as_deref(),
            Some("Adopt weapon skills at your home job station first"),
            "an unadopted catalogue names the first real gate"
        );
        let fast = rows.iter().find(|r| r.label == "Fast Blade").unwrap();
        assert!(
            fast.details.iter().any(|d| d == "Sword | 2 hits"),
            "{:?}",
            fast.details
        );
        assert!(
            fast.details.iter().any(|d| d.contains("fTP 1/1.50/2")),
            "{:?}",
            fast.details
        );
    }

    #[test]
    fn mws1_weapon_skill_page_lists_the_six_merit_rows_with_state_and_readiness() {
        use ui::game::Modal;
        use world_core::jobs::Job;
        use world_core::merit_weapon_skills;
        use world_core::weapon_skills::Id;
        let mut merits = world_core::merits::Book::default();
        merits.earn(world_core::merits::POINTS_PER_EXCESS * 2);
        let mut play = campaign_play(Job::Warrior, |cp| {
            cp.merits = merits;
        });
        // The pack's own adoption is an ordinary ability row while unadopted.
        play.open_abilities();
        let Some(Modal::Abilities { rows, .. }) = play.game_modal() else {
            panic!("abilities modal missing");
        };
        let adopt = rows
            .iter()
            .find(|r| r.label == "Adopt merit weapon skills")
            .expect("the merit weapon-skill pack offers its adoption row");
        assert!(adopt
            .details
            .iter()
            .any(|line| line.contains("One earned merit per row")));
        assert_eq!(
            adopt.blocker.as_deref(),
            Some("Adopt weapon skills at your home job station first"),
            "the adoption row names its first real gate: {adopt:?}"
        );
        // re784: the authored merit rows are retired from the F8 page (no
        // level-75-era merit weapon skill exists); a save naming one still
        // decodes it.
        play.open_weapon_skills();
        let Some(Modal::WeaponSkills { rows, .. }) = play.game_modal() else {
            panic!("weapon-skill modal missing");
        };
        for id in merit_weapon_skills::EVERY {
            assert!(!rows.iter().any(|r| r.id == id.id()), "{}", id.name());
            assert_eq!(Id::from_id(id.id()).unwrap(), id);
        }
        assert!(Id::from_id(42_036).is_err());
        play.weapon_skill_choice = Some(Id::RagingAxe);
        let mut hud = crate::load_hud().unwrap();
        hud.update_game(play.game_ui_model("MWS1"), (720, 480), 1.)
            .unwrap();
        let text = hud.visible_lines().join(" ");
        assert!(text.contains("Raging Axe"), "{text}");
    }

    #[test]
    fn jab7_artifact_route_reports_readiness_and_earns_the_quest_piece() {
        use world_core::area::{Actor, Binding, Definition, Role};
        use world_core::artifact_chains::{self, Chain, Piece};
        use world_core::campaign::Campaign;
        use world_core::jobs::{Career, Job};
        const SOURCE: u32 = 0x01064007;
        // The authored quest source is Endracion in Southern San d'Oria, so the
        // fixture carries that owned area ordinal and its verified scene.
        let scene = world_core::landscapes::VERIFIED
            .iter()
            .find(|landscape| landscape.area == 230)
            .expect("verified Southern San d'Oria")
            .scene;
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: 230,
                    entity_slot: 6820,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id: SOURCE,
                    source_row: 1,
                    name: "Endracion".into(),
                    home: Vec3::new(1., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                }],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let mut authority = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            glam::Vec2::ZERO,
            scene,
            area.clone(),
        )
        .unwrap();
        let mut cp = authority.checkpoint();
        cp.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        {
            let cp = cp.data_mut();
            cp.career.award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(50)
                    .unwrap(),
                world_core::job_content::rules_for(cp.career).unwrap(),
            )
        }
        .unwrap();
        {
            let cp = cp.data_mut();
            cp.inventory.enable_loadout(cp.career, cp.journey)
        }
        .unwrap();
        let caps = world_core::resources::caps(cp.career);
        cp.magic.mana = 0;
        cp.health.hp = caps.hp;
        authority.restore(cp.clone()).unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        let step = artifact_chains::step(Chain::Warrior, Piece::Weapon);
        let line = play
            .artifact_line()
            .expect("the HUD names the next artifact piece");
        assert!(line.contains(&step.reward), "readiness line: {line}");
        assert!(
            line.contains("E at the source"),
            "the route names its own step: {line}"
        );
        assert!(!play.artifacts.claimed(Chain::Warrior, Piece::Weapon));
        // The authored quest source is the live evidence: the ordinary E
        // interaction earns the piece once, and never a second time.
        assert!(play.command(Command::Interact));
        assert!(play.artifacts.claimed(Chain::Warrior, Piece::Weapon));
        assert_eq!(play.inventory.count(step.item), 1);
        play.battle_view = true;
        let battle = play.chat_lines().join(" ");
        assert!(
            battle.contains("Earned"),
            "the earned piece is reported: {battle}"
        );
        assert!(
            play.artifact_line()
                .is_some_and(|line| !line.contains(&step.reward)),
            "the next piece replaces the earned one"
        );
        assert!(!play.command(Command::Interact));
        assert_eq!(play.inventory.count(step.item), 1);
        assert_eq!(
            artifact_chains::blocker(
                play.career,
                play.inventory,
                play.artifacts,
                Chain::Warrior,
                Piece::Weapon,
            ),
            Some("This artifact piece is already earned")
        );
    }
    /// Front end S4f: a synthetic owned HUD whose menus chain their entries
    /// downward, standing in for the private cache.
    pub(super) fn field_art() -> Arc<ui::field::FieldArt> {
        use ui::layout::{Element, Image, LayoutArt, Menu, SpriteRef};
        let el = |y: i16, nav: [u8; 12]| Element {
            x: 16,
            y,
            w: 88,
            h: 16,
            c: 0,
            d: 0,
            nav,
            refs: vec![SpriteRef {
                slot: 0,
                sheet: "s".into(),
                sprite: 0,
            }],
        };
        let menu = |name: &str, n: u8| Menu {
            name: name.into(),
            space: (512, 448),
            elements: std::iter::once(el(0, [0; 12]))
                .chain((1..=n).map(|i| {
                    let up = if i == 1 { 1 } else { i - 1 };
                    let down = if i == n { n } else { i + 1 };
                    el(
                        16 * i16::from(i),
                        [0, up, down, up, down, i, i, 1, 0, 2, 2, 0],
                    )
                }))
                .collect(),
        };
        let mut corners = std::collections::HashMap::new();
        let menus: Vec<_> = [
            ("menuwind", 12),
            ("normalmo", 6),
            ("battlemo", 6),
            ("attackmo", 7),
            ("socialme", 12),
            ("mgcmenu", 8),
            ("abimenu", 6),
            ("magic", 12),
            ("ability", 12),
        ]
        .into_iter()
        .map(|(name, n)| {
            corners.insert(name.to_string(), 1);
            menu(name, n)
        })
        .collect();
        let q = ui::field::quad(0, (0, 0, 4, 8), (1, 1, 0, 0), [0x80; 4]);
        let layout = LayoutArt {
            menus,
            sheets: std::collections::HashMap::from([("s".to_string(), vec![vec![q]])]),
            images: vec![Image {
                width: 1,
                height: 1,
                rgba: vec![255; 4],
            }],
        };
        Arc::new(ui::field::FieldArt::new(layout, corners, "s", Default::default(), 32).unwrap())
    }
    #[test]
    fn owned_hud_menus_follow_nav_replay_existing_keys_and_sound() {
        use asset_cache::ui_sounds::UiSound;
        use ui::field::MenuKind;
        let mut play = menu_play(world_core::jobs::Job::Warrior);
        // Without the cache Numpad - does nothing new.
        assert_eq!(play.key(KeyCode::NumpadSubtract, false), KeyAction::Ignored);
        assert!(play.hud_menu().is_none());
        assert_eq!(play.field_hud("Tester"), ui::field::FieldState::default());
        play.set_field_art(Some(field_art()));
        assert_eq!(play.key(KeyCode::NumpadSubtract, false), KeyAction::Handled);
        assert_eq!(play.hud_menu(), Some((MenuKind::Main, 1)));
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::ArrowUp, false);
        play.key(KeyCode::ArrowUp, false);
        assert_eq!(play.hud_menu(), Some((MenuKind::Main, 1)), "edge stays");
        // The main menu opens with 0014.
        assert_eq!(
            play.take_ui_sounds(),
            [UiSound::MenuOpen, UiSound::Cursor, UiSound::Cursor]
        );
        // Gate S4g: Right turns to the social page and Left back, keeping the row.
        play.key(KeyCode::ArrowRight, false);
        assert_eq!(play.hud_menu(), Some((MenuKind::Social, 1)));
        let social = play.field_hud("Tester").menu.unwrap();
        assert_eq!(
            social.disabled,
            [4, 5, 11, 12],
            "Macros (6) opens the macro window"
        );
        assert!(social.frame < 6 && !social.pressed);
        play.key(KeyCode::ArrowLeft, false);
        assert_eq!(play.hud_menu(), Some((MenuKind::Main, 1)));
        assert_eq!(play.take_ui_sounds(), [UiSound::Cursor, UiSound::Cursor]);
        let state = play.field_hud("Tester");
        assert_eq!(state.party[0].name, "Tester");
        let menu = state.menu.unwrap();
        assert_eq!((menu.kind, menu.focus), (MenuKind::Main, 1));
        // Party, Trade and Synthesis need a campaign career; there is no
        // linkshell.
        assert_eq!(menu.disabled, [6, 7, 9, 10]);
        // Trade has no engine action: error, stays open.
        for _ in 0..6 {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        assert_eq!(play.hud_menu(), Some((MenuKind::Main, 7)));
        assert_eq!(play.take_ui_sounds().last(), Some(&UiSound::Error));
        // Items replays I then O; the menu closes.
        for _ in 0..3 {
            play.key(KeyCode::ArrowUp, false);
        }
        play.key(KeyCode::Enter, false);
        assert!(play.hud_menu().is_none());
        assert_eq!(play.take_hud_replay(), [KeyCode::KeyI, KeyCode::KeyO]);
        assert_eq!(play.take_ui_sounds().last(), Some(&UiSound::Confirm));
        // The confirmed entry shows pressed for a few ticks, not as open.
        let pressed = play.field_hud("Tester").menu.unwrap();
        assert!(pressed.pressed && pressed.focus == 4);
        assert!(!play.hud_menu_open());
        // Map (the last row) opens the large map.
        play.key(KeyCode::NumpadSubtract, false);
        for _ in 0..11 {
            play.key(KeyCode::ArrowDown, false);
        }
        assert_eq!(play.hud_menu(), Some((MenuKind::Main, 12)));
        play.key(KeyCode::Enter, false);
        assert!(play.area_map_open && play.hud_menu().is_none());
        assert!(play.take_hud_replay().is_empty());
        play.area_map_open = false;
        // Escape cancels.
        play.key(KeyCode::NumpadSubtract, false);
        play.key(KeyCode::Escape, false);
        assert!(play.hud_menu().is_none() && play.pause_menu.is_none());
        assert_eq!(play.take_ui_sounds().last(), Some(&UiSound::Cancel));
        // Enter in the field with nothing to talk to opens the command menu.
        let talking = play.conversation.is_open();
        play.key(KeyCode::Enter, false);
        if !talking && !play.conversation.is_open() {
            assert_eq!(play.hud_menu(), Some((MenuKind::Normal, 1)));
            play.key(KeyCode::Enter, false);
            assert_eq!(play.take_hud_replay(), [KeyCode::KeyT], "Chat");
        } else {
            play.close_dialogue();
        }
        // Numpad + focuses the log (0013); Enter opens the full log; Escape closes.
        play.take_ui_sounds();
        play.key(KeyCode::NumpadAdd, false);
        assert_eq!(play.take_ui_sounds(), [UiSound::FocusCycle]);
        play.key(KeyCode::Enter, false);
        assert!(play.field_hud("Tester").full_log);
        play.key(KeyCode::Escape, false);
        assert!(!play.field_hud("Tester").full_log && play.pause_menu.is_none());
    }
    /// re879: the v126 report ("Modern interface saved" each time a
    /// dialogue closed): Insert's notice was the field's lasting notice, so
    /// the Modern toast drew it again after every dialogue. It now passes
    /// (time, or a dialogue opening ends it), and the keys that close a
    /// dialogue (Escape, Enter, E; the pad's A and B press Enter and
    /// Escape there) are consumed: no settings change, no field action.
    /// re885: every notice passes the same way; a game notice set since has
    /// its own time and a dialogue opening after it ends it too.
    #[test]
    fn a_shown_notice_passes_and_never_returns_after_a_dialogue_closes() {
        use world_core::jobs::Job;
        let life = notices::NOTICE_LIFE;
        let now = std::time::Instant::now();
        // Time ends it; a game notice set since has its own time.
        let mut play = menu_play(Job::Warrior);
        play.show_notice("Interface style: Modern. Saved.".into());
        play.settle_notice(now, false);
        play.settle_notice(now + life / 2, false);
        assert!(play.notice.is_some());
        play.settle_notice(now + life, false);
        assert_eq!(play.notice, None);
        play.show_notice("Interface style: Classic. Saved.".into());
        play.settle_notice(now, false);
        play.set_notice(Some("Target no longer available".into()));
        play.settle_notice(now + life / 2, false);
        play.settle_notice(now + life, false);
        assert_eq!(play.notice.as_deref(), Some("Target no longer available"));
        // A dialogue opening ends it.
        play.settle_notice(now + life, true);
        assert_eq!(play.notice, None);
        // A dialogue ends it, and closing the dialogue by each key brings
        // nothing back.
        for close in [KeyCode::Escape, KeyCode::Enter, KeyCode::KeyE] {
            // The training field's Guide.
            let authority = Authority::new(
                CollisionWorld::new([
                    [[-60., 0., -60.], [60., 0., 60.], [60., 0., -60.]],
                    [[-60., 0., -60.], [-60., 0., 60.], [60., 0., 60.]],
                ]),
                Vec2::ZERO,
            )
            .unwrap();
            let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
            if play.paused {
                play.toggle_pause();
            }
            play.show_notice("Interface style: Modern. Saved.".into());
            play.settle_notice(now, play.dialogue_open());
            assert!(play.notice.is_some());
            let actor = play.npcs[0].position;
            let direction = (actor - play.player.position).xz().normalize();
            let input = Vec2::new(direction.x, -direction.y);
            let mut talking = false;
            for _ in 0..240 {
                if play.interact() {
                    talking = true;
                    break;
                }
                play.update(input, 1. / 60.);
            }
            assert!(talking, "the fixture answers");
            play.update(Vec2::ZERO, 1. / 60.);
            assert!(play.dialogue_open());
            play.settle_notice(now, play.dialogue_open());
            assert_eq!(play.notice, None, "{close:?}");
            let before = (play.player.position, play.selected_target);
            for _ in 0..8 {
                if !play.conversation.is_open() {
                    break;
                }
                assert_eq!(play.key(close, false), KeyAction::Handled, "{close:?}");
            }
            assert!(!play.conversation.is_open(), "{close:?} closes it");
            play.settle_notice(now, play.dialogue_open());
            assert_eq!(play.notice, None, "{close:?}");
            assert_eq!(play.game_ui_model("Tester").message, None, "{close:?}");
            assert_eq!(play.take_settings_change(), None, "{close:?}");
            assert!(
                !play.pause_menu_open() && !play.preferences.open(),
                "{close:?}"
            );
            assert!(play.take_hud_replay().is_empty(), "{close:?}");
            assert_eq!((play.player.position, play.selected_target), before);
            assert!(!play
                .interaction_lines()
                .iter()
                .any(|l| l.contains("Interface style")));
        }
    }
    #[test]
    fn owned_hud_magic_categories_return_to_their_parent_and_only_list_known_spells() {
        use ui::field::MenuKind;
        use world_core::{jobs::Job, spellbook::Scroll};
        let mut play = menu_play(Job::WhiteMage);
        assert!(play.command(Command::LearnRealScroll(Scroll::Cure)));
        play.set_field_art(Some(field_art()));
        play.key(KeyCode::NumpadSubtract, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.hud_menu(), Some((MenuKind::Magic, 1)));
        assert!(play.take_hud_replay().is_empty());
        play.key(KeyCode::Enter, false);
        let list = play.field_hud("Tester").actions.unwrap();
        assert_eq!(list.title, "White Magic");
        assert_eq!(list.rows.iter().map(|r| r.id).collect::<Vec<_>>(), [1]);
        assert!(play.field_hud("Tester").menu.is_none());
        let before = play.snapshot(42);
        play.key(KeyCode::Escape, false);
        assert_eq!(play.hud_menu(), Some((MenuKind::Magic, 1)));
        assert_eq!(play.snapshot(42), before, "back spends no resources");
        play.key(KeyCode::Escape, false);
        assert_eq!(play.hud_menu(), Some((MenuKind::Main, 3)));
        play.key(KeyCode::Escape, false);
        assert!(play.hud_menu().is_none());
    }
    #[test]
    fn owned_hud_cure_target_cancel_then_casts_once_through_host() {
        use world_core::{
            jobs::Job,
            spellbook::{Scroll, Spell},
        };
        let mut play = menu_play(Job::WhiteMage);
        assert!(play.command(Command::LearnRealScroll(Scroll::Cure)));
        let mut saved = play.snapshot(42);
        saved.health.hp = 1;
        play.restore(saved, 42).unwrap();
        play.set_field_art(Some(field_art()));
        play.key(KeyCode::NumpadSubtract, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Enter, false);
        play.key(KeyCode::Enter, false);
        let before = play.snapshot(42);
        play.key(KeyCode::Enter, false);
        assert!(play.sub_target().is_some());
        assert!(play.hud_menu().is_none());
        assert!(
            play.field_hud("Tester").menu.is_none(),
            "replaced category press must not reappear during target choice"
        );
        play.sub_target_key(KeyCode::Escape, false, false);
        assert_eq!(play.snapshot(42), before);
        assert!(play.field_hud("Tester").actions.is_some());
        play.key(KeyCode::Enter, false);
        play.sub_target_key(KeyCode::Enter, false, false);
        assert_eq!(play.real_magic.cast().unwrap().spell, Spell::Cure);
        assert!(
            play.field_hud("Tester").menu.is_none(),
            "a paid cast must not show an old category press"
        );
        for _ in 0..240 {
            play.update(Vec2::ZERO, 1. / 60.);
        }
        let after = play.snapshot(42);
        assert!(after.health.hp > before.health.hp);
        assert!(after.magic.mana < before.magic.mana);
        assert!(play.real_magic.cast().is_none());
        let receipt = play
            .battle
            .entries()
            .iter()
            .find(|e| {
                matches!(
                    e.kind,
                    world_core::battle::Kind::Healed {
                        source: world_core::battle::Source::Real(Spell::Cure),
                        ..
                    }
                )
            })
            .unwrap();
        assert_eq!(
            receipt.presentation,
            Some(world_core::battle::ResultPresentation::unknown(
                world_core::battle::ResultTarget::Player
            )),
            "actual host receipt carries stable target with unknown effectB"
        );
    }
    #[test]
    fn owned_hud_ability_and_weapon_skill_lists_use_stable_modal_ids_and_back() {
        use ui::field::MenuKind;
        let mut play = campaign_play(world_core::jobs::Job::Warrior, |_| {});
        play.debug_tools = false;
        play.set_field_art(Some(field_art()));
        play.key(KeyCode::NumpadSubtract, false);
        for _ in 0..4 {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        assert_eq!(play.hud_menu(), Some((MenuKind::Abilities, 1)));
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Enter, false);
        let first = play.field_hud("Tester").actions.unwrap();
        assert_eq!(first.title, "Job Abilities");
        assert!(!first.rows.is_empty());
        play.key(KeyCode::ArrowDown, false);
        let next = play.field_hud("Tester").actions.unwrap();
        assert_eq!(next.selected, 1);
        assert_eq!(play.ability_choice, Some(next.rows[1].id));
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, ui::game::Hit::FieldMenuBack));
        assert_eq!(play.hud_menu(), Some((MenuKind::Abilities, 2)));
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Enter, false);
        let ws = play.field_hud("Tester").actions.unwrap();
        assert_eq!(ws.title, "Weapon Skills");
        assert!(ws.rows.iter().all(|r| {
            world_core::weapon_skills::Id::from_id(r.id)
                .unwrap()
                .family()
                == world_core::melee_skills::weapon(play.inventory)
        }));
        play.key(KeyCode::Escape, false);
        assert_eq!(play.hud_menu(), Some((MenuKind::Abilities, 3)));
    }
    #[test]
    fn owned_hud_v2_art_keeps_original_magic_shortcut_when_category_records_are_absent() {
        let mut old = (*field_art()).clone();
        old.layout
            .menus
            .retain(|m| !["mgcmenu", "abimenu", "magic", "ability"].contains(&m.name.as_str()));
        let mut play = menu_play(world_core::jobs::Job::WhiteMage);
        play.set_field_art(Some(Arc::new(old)));
        play.key(KeyCode::NumpadSubtract, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Enter, false);
        assert!(play.hud_menu().is_none());
        assert_eq!(play.take_hud_replay(), [KeyCode::KeyK]);
        assert!(play.field_hud("Tester").actions.is_none());
    }
    #[test]
    fn owned_hud_storage_opens_the_carried_bags_away_from_home() {
        use ui::{
            field::MenuKind,
            game::{Hit, Modal},
        };
        let mut play = campaign_play(world_core::jobs::Job::Warrior, |_| {});
        play.debug_tools = false;
        play.set_field_art(Some(field_art()));
        play.key(KeyCode::NumpadSubtract, false);
        play.key(KeyCode::ArrowRight, false);
        for _ in 0..3 {
            play.key(KeyCode::ArrowDown, false);
        }
        assert_eq!(play.hud_menu(), Some((MenuKind::Social, 4)));
        assert!(!play.field_hud("Tester").menu.unwrap().disabled.contains(&4));
        play.key(KeyCode::Enter, false);
        let shown = play.game_modal().unwrap();
        let Modal::Storage { title, others, .. } = &shown else {
            panic!("{shown:?}");
        };
        // The Mog Safe stays in the Mog House.
        assert_eq!(title, "Mog Satchel");
        assert!(others);
        assert!(play.modal_input(&shown, Hit::StorageNext(true)));
        assert!(matches!(
            play.game_modal(),
            Some(Modal::Storage { title, .. }) if title == "Mog Sack"
        ));
        // The game sends Tab here.
        play.cycle_target(false, false);
        assert!(matches!(
            play.game_modal(),
            Some(Modal::Storage { title, .. }) if title == "Mog Case"
        ));
        play.cycle_target(true, false);
        // Opened from the field, Esc goes back to it.
        play.key(KeyCode::Escape, false);
        play.key(KeyCode::Escape, false);
        play.open_mog_bag(3);
        play.key(KeyCode::Escape, false);
        assert!(play.game_modal().is_none(), "{:?}", play.game_modal());
    }
    /// The cursor stays where it was in a list once its item is gone: on the
    /// next one, not back at the top.
    #[test]
    fn the_cursor_goes_to_the_next_item_when_one_is_stored() {
        use world_core::inventory::Item;
        let mut play = campaign_play(world_core::jobs::Job::Warrior, |cp| {
            let cp = cp.data_mut();
            cp.inventory.enable_loadout(cp.career, cp.journey).unwrap();
            for item in [
                Item::BronzeHarness,
                Item::LeatherVest,
                Item::Robe,
                Item::BronzeCap,
                Item::BronzeMittens,
            ] {
                assert!(cp.inventory.add(item, 1));
            }
        });
        let selected = |play: &PlayState| match play.game_modal() {
            Some(ui::game::Modal::Storage {
                choices, selected, ..
            }) => (
                choices.iter().position(|c| Some(c.id) == selected).unwrap(),
                choices.iter().map(|c| c.id).collect::<Vec<_>>(),
            ),
            other => panic!("{other:?}"),
        };
        play.open_mog_bag(0);
        let (at, ids) = selected(&play);
        assert!(ids.len() >= 4, "{ids:?}");
        let second = 1;
        for _ in at..second {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::End, false);
        play.key(KeyCode::Enter, false);
        let (now, left) = selected(&play);
        assert_eq!(left.len(), ids.len() - 1);
        assert_eq!((now, left[now]), (second, ids[second + 1]));
        // The wheel steps the list.
        assert!(play.list_wheel(1.));
        assert_eq!(selected(&play).0, second - 1);
        assert!(play.list_wheel(-1.));
        // The last one stored leaves the cursor on the new last one.
        for _ in 0..left.len() {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::End, false);
        play.key(KeyCode::Enter, false);
        let (now, left) = selected(&play);
        assert_eq!(now, left.len() - 1);
        // The item list, when one is dropped, sold or used up.
        play.key(KeyCode::Escape, false);
        play.key(KeyCode::Escape, false);
        if play.paused {
            play.toggle_pause();
        }
        play.open_items();
        let rows = play.item_choices();
        play.items.as_mut().unwrap().selected = Some(rows[1]);
        assert_eq!(play.selected_entry(), Some(rows[1]));
        let Some(item) = Item::decode(rows[1].item_id()).ok() else {
            panic!("a bag item");
        };
        let count = play.inventory.count(item);
        assert_eq!(play.item_discard_blocker(item, count, count), None);
        assert!(play.command(Command::DiscardItem {
            item,
            count,
            expected: count,
        }));
        assert_eq!(play.selected_entry(), Some(rows[2]));
    }

    /// What has no place in the bag is found in the crafting satchel, which
    /// opens like the other bags and says what it is.
    #[test]
    fn the_crafting_satchel_opens_from_the_field() {
        use ui::game::Modal;
        const SHANK: u16 = 2832;
        let mut play = campaign_play(world_core::jobs::Job::Warrior, |cp| {
            let satchel = cp.data_mut().crafts.satchel_for_mut(SHANK);
            assert!(satchel.add(SHANK, 2));
        });
        play.open_crafting_satchel();
        let Some(Modal::Storage {
            title,
            choices,
            blocker,
            others,
            ..
        }) = play.game_modal()
        else {
            panic!("no satchel");
        };
        assert_eq!(title, "Crafting Satchel");
        assert!(others, "Tab goes on to the other bags");
        assert_eq!((choices.len(), choices[0].count), (1, 2));
        assert_eq!(choices[0].label, world_core::crafting::item_name(SHANK));
        assert_eq!(blocker.as_deref(), Some(storage::SATCHEL_HELP));
        play.key(KeyCode::Enter, false);
        assert_eq!(play.crafts.satchel_for(SHANK).count(SHANK), 2);
        play.key(KeyCode::Escape, false);
        assert!(play.game_modal().is_none());
    }
    #[test]
    fn mp_merit_selection_never_aliases_thief_adoption_when_keyboard_confirms_a_blocked_row() {
        use ui::game::{Hit, Modal};
        use world_core::{
            area::{Binding, Definition},
            campaign::{Campaign, INITIAL_HOME, SOUTHERN_SAN_DORIA},
            jobs::{Career, Job},
        };
        let area = Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: SOUTHERN_SAN_DORIA,
                    area_ordinal: 230,
                    entity_slot: 6950,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![],
                INITIAL_HOME.into(),
            )
            .unwrap(),
        );
        let authority = Authority::new_area(
            CollisionWorld::new([
                [[-130., 0., -70.], [-90., 0., -30.], [-90., 0., -70.]],
                [[-130., 0., -70.], [-130., 0., -30.], [-90., 0., -30.]],
            ]),
            Vec2::new(-110., -49.),
            SOUTHERN_SAN_DORIA,
            area,
        )
        .unwrap()
        .with_attribute_content(true)
        .unwrap()
        .with_physical_content(true)
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_party_ability_content(true)
        .unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        let mut cp = play.snapshot(SOUTHERN_SAN_DORIA);
        let mut career = Career::start_campaign_encounters(Job::Thief, Campaign::SanDoria).unwrap();
        career
            .award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(50)
                    .unwrap(),
                world_core::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        career
            .recruit_companion(world_core::party::Member::SanDoriaHealer)
            .unwrap();
        {
            let cp = cp.data_mut();
            cp.career = career;
            cp.party_battle = world_core::party_battle::State::adopt(career).unwrap();
            cp.party_battle.adopt_tiered_magic().unwrap();
            cp.tactical = world_core::tactical::Tactical::start(career).unwrap();
            cp.tactical.adopt_melee(career, [0; 4]).unwrap();
            cp.sword_study = world_core::sword_study::Study::from_skill_projection(0);
            cp.staff_study = world_core::staff_study::Study::from_skill_projection(0);
            cp.dagger_study = world_core::dagger_study::Study::from_skill_projection(0);
            cp.hand_study = world_core::hand_study::Study::from_skill_projection(0);
            let journey = cp.journey;
            cp.inventory.enable_loadout(career, journey).unwrap();
            let bag = cp.inventory;
            cp.party_battle.attributes.adopt(career, bag, true).unwrap();
            cp.tactical.abilities.adopt(career, true).unwrap();
            cp.real_magic.adopt(career).unwrap();
            cp.real_magic.adopt_party(career).unwrap();
            cp.real_magic.adopt_support(career).unwrap();
            cp.real_magic.adopt_control(career, true).unwrap();
            cp.afflictions.adopt(career, true).unwrap();
            let attrs = cp.party_battle.attributes;
            let skills = cp.tactical.skills;
            cp.party_battle
                .physical
                .adopt(career, attrs, skills, true)
                .unwrap();
        }
        cp.health.hp = world_core::resources::caps(career).hp;
        cp.magic.mana = world_core::resources::caps(career).mp;
        cp.merits.earn(world_core::merits::POINTS_PER_EXCESS);
        play.restore(cp, SOUTHERN_SAN_DORIA).unwrap();
        play.debug_tools = false;
        assert_eq!(
            play.thf_adoption_blocker(),
            None,
            "fixture can adopt THF at home"
        );
        play.open_abilities();
        let Modal::Abilities { rows, .. } = play.game_modal().unwrap() else {
            panic!("abilities");
        };
        let mp = rows
            .iter()
            .find(|r| r.label.starts_with("Group-1 MP merit:"))
            .unwrap()
            .id;
        let adopt = rows
            .iter()
            .find(|r| r.label == "Adopt THF toolkit")
            .unwrap()
            .id;
        assert_ne!(mp, adopt);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ChooseAbility(mp)));
        let before = play.snapshot(SOUTHERN_SAN_DORIA);
        play.key(KeyCode::Enter, false);
        assert_eq!(
            play.snapshot(SOUTHERN_SAN_DORIA),
            before,
            "blocked MP allocation must not adopt THF or spend a point"
        );
        let shown = play.game_modal().unwrap();
        assert!(!play.modal_input(&shown, Hit::UseAbility(mp)));
        assert!(!play.thf.enabled());
        assert!(play.modal_input(&shown, Hit::ChooseAbility(adopt)));
        play.key(KeyCode::Enter, false);
        assert!(
            play.thf.enabled(),
            "the distinct THF row still performs its own action"
        );
    }
    #[test]
    fn native_battle_lists_keep_allocated_active_merits_and_real_samurai_ally_choices() {
        use ui::game::Modal;
        use world_core::{
            jobs::Job,
            merits::{self, Group2},
        };
        let earned = maxed_career(Job::Warrior);
        let mut book = merits::Book::default();
        book.earn(merits::POINTS_PER_EXCESS * 3);
        assert!(book.spend(earned, Group2::WarriorsCharge).unwrap());
        assert!(book.spend(earned, Group2::Savagery).unwrap());
        let mut play = campaign_play(Job::Warrior, |cp| cp.merits = book);
        play.open_abilities();
        let Modal::Abilities { rows, .. } = play.game_modal().unwrap() else {
            panic!("abilities");
        };
        let charge = rows
            .iter()
            .find(|r| r.label == "Merit: Warrior's Charge")
            .unwrap();
        assert!(play.field_battle_ability_visible(charge.id));
        let passive = rows.iter().find(|r| r.label == "Merit: Savagery").unwrap();
        assert!(!play.field_battle_ability_visible(passive.id));
        let unallocated = rows
            .iter()
            .find(|r| r.label == "Spend merit: Tomahawk")
            .unwrap();
        assert!(!play.field_battle_ability_visible(unallocated.id));
        let (mut sam, _, _) = samurai_ui_fixture();
        sam.open_abilities();
        let Modal::Abilities { rows, .. } = sam.game_modal().unwrap() else {
            panic!("abilities");
        };
        let ally = rows
            .iter()
            .find(|r| r.label.starts_with("Shikikoyo ally:"))
            .unwrap();
        assert!(sam.field_battle_ability_visible(ally.id));
    }
    #[test]
    fn native_thief_transfer_hands_input_to_party_chooser_without_swallowing_escape() {
        use world_core::{jobs::Job, party_abilities::Ability};
        let mut play = campaign_play(Job::Thief, |_| {});
        play.debug_tools = false;
        play.set_field_art(Some(field_art()));
        play.key(KeyCode::NumpadSubtract, false);
        for _ in 0..4 {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Enter, false);
        assert!(play.hud_menu_open());
        // This is the same UI transition the ordinary THF transfer row uses;
        // no transfer or enemy/ally state is granted by opening the chooser.
        play.open_party_abilities_with(Ability::Collaborator);
        assert!(!play.hud_menu_open());
        assert_eq!(play.party_ability_choice, Some(Ability::Collaborator));
        play.key(KeyCode::Escape, false);
        assert!(
            play.party_ability_choice.is_none(),
            "the first Escape reaches the real chooser"
        );
    }
}
