//! Bounded embedded request/reply transport. A worker owns host/entry/storage;
//! clients hold independent immutable snapshots. This is not socket transport.
pub(crate) mod presentation;
use crate::{
    identity::{Appearance, CharacterEntry, EntryView, Look},
    save::{Camera, SaveStore},
    Host,
};
use glam::Vec2;
use presentation::SaveBarrier;
pub use presentation::{PendingPresentationSave, SaveTicket};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender, SyncSender},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use world_core::appearance::{AppearanceReceipt, PresentationCapabilities};
use world_core::authority::{Authority, Checkpoint, Command, Request, State};
use world_core::race_attributes::Readiness;
use world_core::WorldSelection;
/// A decoded destination and its immutable, profile-bound presentation proof.
pub struct PreparedWorld {
    authority: Box<Authority>,
    caps: PresentationCapabilities,
    receipt: AppearanceReceipt,
    race: Option<Readiness>,
    selection: WorldSelection,
}
impl PreparedWorld {
    pub fn new(
        authority: Authority,
        caps: PresentationCapabilities,
        receipt: AppearanceReceipt,
    ) -> Result<Self, String> {
        Self::new_admitted(authority, caps, receipt, None)
    }
    pub fn new_admitted(
        authority: Authority,
        caps: PresentationCapabilities,
        receipt: AppearanceReceipt,
        race: Option<Readiness>,
    ) -> Result<Self, String> {
        let selection = WorldSelection::ordinary(caps.scene());
        Self::new_selected(authority, caps, receipt, race, selection)
    }
    pub fn new_selected(
        authority: Authority,
        caps: PresentationCapabilities,
        receipt: AppearanceReceipt,
        race: Option<Readiness>,
        selection: WorldSelection,
    ) -> Result<Self, String> {
        crate::validate_world_selection(&authority, selection)?;
        if selection.scene != caps.scene() {
            return Err("Prepared selection differs from presentation terrain".into());
        }
        authority.state().validate_area_scene(caps.scene())?;
        if receipt.appearance().stat_race() != world_core::attributes::Race::Hume {
            race.ok_or("This appearance requires validated race policy readiness")?
                .require(caps.scene(), receipt.appearance().stat_race())?;
            if !authority.state().attributes_available
                || !authority.state().race_attributes_available
                || authority.state().race_attribute_revision.max(1)
                    < world_core::race_attributes::revision_for(receipt.appearance().stat_race())
            {
                return Err("This world lacks the character race attribute policy".into());
            }
        }
        if receipt.scene() != caps.scene() || receipt.capabilities_identity() != caps.identity() {
            return Err("Prepared appearance receipt has a different world".into());
        }
        Ok(Self {
            authority: Box::new(authority),
            caps,
            receipt,
            race,
            selection,
        })
    }
}
enum PresentedTransition {
    Travel,
    CrossWorld(crate::connections::Exit),
    ReturnHome,
    ServiceTravel,
    Restore,
}

#[derive(Clone)]
pub struct Snapshot {
    pub world: Option<Arc<State>>,
    pub entry: EntryView,
    pub next_sequence: u64,
    pub chat: Arc<crate::chat::Log>,
    pub storage: Option<SaveStore>,
    pub save_path: Option<PathBuf>,
    pub pending_exit: Option<crate::connections::Exit>,
    pub pending_home: Option<u64>,
    pub pending_service: Option<u64>,
    pub world_selection: Option<WorldSelection>,
    pub pending_world_selection: Option<WorldSelection>,
    pub presentation: Option<PresentationCapabilities>,
    pub race_readiness: Option<Readiness>,
    pub presentation_epoch: u64,
    pub restored_presentation: Option<crate::presentation::Capsule>,
    /// A presenter that opted in before entry must acknowledge this epoch
    /// after restoring or explicitly discarding its optional presentation.
    /// The worker holds gameplay at the delivered tick in the meantime.
    pub pending_presentation_restore: Option<u64>,
}
struct Reply {
    snapshot: Snapshot,
    outcome: Result<bool, String>,
    camera: Option<Camera>,
    saved: Option<crate::save::Snapshot>,
    prepared: Option<Box<Authority>>,
    save_ticket: Option<SaveTicket>,
}
/// The nation a new profile records: the explicit creation choice, else the
/// host's configured campaign (FFXI_CAMPAIGN), else San d'Oria. Once saved,
/// the profile's nation (not FFXI_CAMPAIGN) chooses the character's campaign.
fn creation_nation(
    chosen: Option<world_core::campaign::Campaign>,
    configured: Option<world_core::campaign::Campaign>,
) -> world_core::campaign::Campaign {
    chosen
        .or(configured)
        .unwrap_or(world_core::campaign::Campaign::SanDoria)
}
enum Operation {
    Intent([u8; 32]),
    Active(bool),
    /// re754: the player's gameplay rates (session configuration).
    SessionRules(world_core::session_rules::Rules),
    RequirePresentationRestoreAck,
    FinishPresentationRestore(u64),
    Inspect,
    Step {
        packet: [u8; 32],
        elapsed: f32,
    },
    /// The last field is the creation nation; `None` takes the host's
    /// configured campaign (FFXI_CAMPAIGN) or San d'Oria.
    Enter(
        String,
        Appearance,
        Look,
        Option<world_core::jobs::Job>,
        Option<world_core::campaign::Campaign>,
    ),
    CreateCharacter(
        String,
        Appearance,
        Look,
        Option<world_core::jobs::Job>,
        Option<world_core::campaign::Campaign>,
    ),
    SelectCharacter(usize),
    Continue,
    Chat(Vec<u8>),
    ClearError,
    SetPresentation(Option<PresentationCapabilities>),
    Presented {
        destination: PreparedWorld,
        store: SaveStore,
        camera: Option<Camera>,
        kind: PresentedTransition,
    },
    Save(SaveStore, Camera),
    PreparePresentationSave(SaveStore, Camera),
    CommitPresentationSave(SaveTicket, Option<Vec<u8>>),
    AbortPresentationSave(SaveTicket),
    Load(SaveStore),
    Saved(SaveStore),
    Prepared,
    Travel {
        authority: Box<Authority>,
        store: SaveStore,
        camera: Camera,
    },
    CrossWorld {
        exit: crate::connections::Exit,
        authority: Box<Authority>,
        store: SaveStore,
        camera: Camera,
    },
    ReturnHome {
        authority: Box<Authority>,
        store: SaveStore,
        camera: Camera,
    },
    ServiceTravel {
        authority: Box<Authority>,
        store: SaveStore,
        camera: Camera,
        selection: WorldSelection,
    },
    CancelExit,
    RestoreWorld {
        authority: Box<Authority>,
        store: SaveStore,
        selection: WorldSelection,
    },
    DiagnosticRestore(Box<Checkpoint>),
    #[cfg(test)]
    DelayedIntent([u8; 32], Duration),
    #[cfg(test)]
    GatedSave(SaveStore, Camera, Receiver<()>),
    #[cfg(test)]
    GatedTravel(Box<Authority>, SaveStore, Camera, Receiver<()>),
    #[cfg(test)]
    GatedSelection(usize, Receiver<()>),
    #[cfg(test)]
    Gated(Box<Operation>, Receiver<()>),
    Stop,
}
struct Envelope {
    operation: Operation,
    reply: Sender<Reply>,
}
/// Why a host's thread stopped: its panic's words and place.
type Stopped = Arc<Mutex<Option<String>>>;
thread_local! {
    /// On a host's thread: where its connection looks for the reason.
    static STOPPED: std::cell::RefCell<Option<Stopped>> = const { std::cell::RefCell::new(None) };
}
/// Has the panics of this thread, a host's, noted in `stopped` (and logged),
/// beside what the process does with a panic anyway: a player's report then
/// says what stopped the world, not only that it stopped.
fn note_stops(stopped: Stopped) {
    static HOOK: std::sync::Once = std::sync::Once::new();
    HOOK.call_once(|| {
        let ordinary = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            let _ = STOPPED.try_with(|s| {
                let Ok(Some(stopped)) = s.try_borrow().map(|s| s.clone()) else {
                    return;
                };
                let words = panic.payload();
                let words = words
                    .downcast_ref::<&str>()
                    .map(|w| w.to_string())
                    .or_else(|| words.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "unknown".into());
                let place = panic
                    .location()
                    .map(|l| format!(" ({}:{})", l.file().replace('\\', "/"), l.line()))
                    .unwrap_or_default();
                let reason = format!("{words}{place}");
                log::error!("the world stopped: {reason}");
                let note = stopped.lock();
                if let Ok(mut note) = note {
                    note.get_or_insert(reason);
                }
            });
            ordinary(panic);
        }));
    });
    STOPPED.with(|s| *s.borrow_mut() = Some(stopped));
}
struct Connection {
    /// What stopped the host's thread, when something did.
    stopped: Stopped,
    sender: SyncSender<Envelope>,
    worker: Mutex<Option<JoinHandle<()>>>,
    serial: Mutex<()>,
    failed: Arc<AtomicBool>,
    alive: Arc<AtomicBool>,
    /// The gameplay reply deadline in microseconds (`GAMEPLAY_REPLY_TIMEOUT`
    /// in the product). Atomic only so tests can shorten it for the phase
    /// that proves storage outlives it, then lengthen it again for ordinary
    /// calls while peers share the connection.
    reply_timeout_us: AtomicU64,
    pending_storage: AtomicBool,
}
impl Connection {
    /// `error`, with what stopped the host when that is known.
    fn lost(&self, error: String) -> String {
        match self.stopped.lock().ok().and_then(|s| s.clone()) {
            Some(reason) => format!("{error}. The world stopped: {reason}"),
            None => error,
        }
    }
    fn reply_timeout(&self) -> Duration {
        Duration::from_micros(self.reply_timeout_us.load(Ordering::Acquire))
    }
    #[cfg(test)]
    fn set_reply_timeout(&self, timeout: Duration) {
        self.reply_timeout_us
            .store(timeout.as_micros() as u64, Ordering::Release);
    }
}
/// How long a gameplay call waits for the host's reply before it disables
/// the connection (outcome unknown). A disabled connection is the end of the
/// session, so this is long: a slow machine's busy moment is a pause, and
/// only a host that has really stopped ends the game. Storage replies use
/// `STORAGE_REPLY_TIMEOUT` instead and survive this deadline.
const GAMEPLAY_REPLY_TIMEOUT: Duration = Duration::from_secs(30);
/// The deadline a new connection starts with. re881: unit tests start at the
/// harness wait, because their ordinary calls prove nothing about deadlines
/// and a loaded machine can take over 2 s to schedule the worker; tests that
/// prove a deadline set it explicitly.
#[cfg(not(test))]
const INITIAL_REPLY_TIMEOUT: Duration = GAMEPLAY_REPLY_TIMEOUT;
#[cfg(test)]
const INITIAL_REPLY_TIMEOUT: Duration = tests::HARNESS_REPLY_TIMEOUT;
/// How long a launch waits for the worker's first snapshot (same re881
/// split as `INITIAL_REPLY_TIMEOUT`).
const STARTUP_TIMEOUT: Duration = Duration::from_secs(2);
#[cfg(not(test))]
const INITIAL_STARTUP_TIMEOUT: Duration = STARTUP_TIMEOUT;
#[cfg(test)]
const INITIAL_STARTUP_TIMEOUT: Duration = tests::HARNESS_REPLY_TIMEOUT;
impl Drop for Connection {
    fn drop(&mut self) {
        let (reply, _) = mpsc::channel();
        let _ = self.sender.send(Envelope {
            operation: Operation::Stop,
            reply,
        });
        if let Some(worker) = self.worker.get_mut().unwrap().take() {
            let _ = worker.join();
        }
    }
}
/// Clones share the connection, but keep independent last-delivered snapshots.
#[derive(Clone)]
pub struct Client {
    connection: Arc<Connection>,
    snapshot: Snapshot,
}
/// A single storage mutation, retained until its confirmed host receipt.
/// Abandonment or a lost receipt disables the shared connection: it may commit.
struct PendingReply {
    connection: Arc<Connection>,
    replies: Receiver<Reply>,
    started: Instant,
    finished: bool,
    label: &'static str,
}
const STORAGE_REPLY_TIMEOUT: Duration = Duration::from_secs(30);
impl PendingReply {
    fn poll(&mut self, client: &mut Client) -> Option<Result<Reply, String>> {
        if !Arc::ptr_eq(&self.connection, &client.connection) {
            return Some(Err(format!(
                "{} belongs to a different host connection.",
                self.label
            )));
        }
        if self.finished {
            return Some(Err(format!("{} reply already consumed.", self.label)));
        }
        let result = match self.replies.try_recv() {
            Ok(reply) => {
                client.snapshot = reply.snapshot.clone();
                Ok(reply)
            }
            Err(mpsc::TryRecvError::Empty) if self.started.elapsed() < STORAGE_REPLY_TIMEOUT => {
                return None;
            }
            Err(error) => {
                self.connection.failed.store(true, Ordering::Release);
                Err(format!(
                    "{} reply unavailable ({error}); connection disabled, outcome unknown",
                    self.label
                ))
            }
        };
        self.finished = true;
        self.connection
            .pending_storage
            .store(false, Ordering::Release);
        Some(result)
    }
}
impl Drop for PendingReply {
    fn drop(&mut self) {
        if !self.finished {
            self.connection.failed.store(true, Ordering::Release);
            self.connection
                .pending_storage
                .store(false, Ordering::Release);
        }
    }
}
/// One submitted save. Poll without blocking the event loop.
pub struct PendingSave(PendingReply);
impl PendingSave {
    /// `None` means still pending, never a failed save.
    pub fn poll(&mut self, client: &mut Client) -> Option<Result<(), String>> {
        self.0
            .poll(client)
            .map(|result| result.and_then(|reply| reply.outcome.map(|_| ())))
    }
}
/// One profile creation or world-entry operation, retained until confirmation.
pub struct PendingEntry(PendingReply);
impl PendingEntry {
    pub fn poll(&mut self, client: &mut Client) -> Option<Result<(), String>> {
        self.0
            .poll(client)
            .map(|result| result.and_then(|reply| reply.outcome.map(|_| ())))
    }
    fn wait(mut self, client: &mut Client) -> Result<(), String> {
        loop {
            if let Some(result) = self.poll(client) {
                return result;
            }
            thread::sleep(Duration::from_millis(1));
        }
    }
}
/// A load or entry Continue. Its receipt contains the matching state and camera.
pub struct PendingLoad(PendingReply);
impl PendingLoad {
    pub fn poll(&mut self, client: &mut Client) -> Option<Result<Camera, String>> {
        self.0.poll(client).map(|result| {
            result.and_then(|reply| {
                reply.outcome?;
                reply.camera.ok_or("Host returned no loaded camera.".into())
            })
        })
    }
    fn wait(mut self, client: &mut Client) -> Result<Camera, String> {
        loop {
            if let Some(result) = self.poll(client) {
                return result;
            }
            thread::sleep(Duration::from_millis(1));
        }
    }
}
/// A roster selection retained until its durable host receipt.
pub struct PendingSelection(PendingReply);
impl PendingSelection {
    pub fn poll(&mut self, client: &mut Client) -> Option<Result<(), String>> {
        self.0
            .poll(client)
            .map(|result| result.and_then(|reply| reply.outcome.map(|_| ())))
    }
    fn wait(mut self, client: &mut Client) -> Result<(), String> {
        loop {
            if let Some(result) = self.poll(client) {
                return result;
            }
            thread::sleep(Duration::from_millis(1));
        }
    }
}
/// A submitted travel, crossing or saved-world restore. Publish the destination
/// only after this receipt confirms the arrival camera and updated snapshot.
pub struct PendingTravel(PendingReply);
impl PendingTravel {
    pub fn poll(&mut self, client: &mut Client) -> Option<Result<Camera, String>> {
        self.0.poll(client).map(|result| {
            result.and_then(|reply| {
                reply.outcome?;
                reply
                    .camera
                    .ok_or("Host returned no arrival camera.".into())
            })
        })
    }
    fn wait(mut self, client: &mut Client) -> Result<Camera, String> {
        loop {
            if let Some(result) = self.poll(client) {
                return result;
            }
            thread::sleep(Duration::from_millis(1));
        }
    }
}
impl Client {
    pub fn spawn(authority: Authority, root: PathBuf, store: SaveStore) -> Result<Self, String> {
        Self::launch(Some(authority), Some(root), Some(store), true, false)
    }
    pub fn spawn_shared(
        authority: Authority,
        root: PathBuf,
        store: SaveStore,
    ) -> Result<Self, String> {
        Self::launch(Some(authority), Some(root), Some(store), true, true)
    }
    /// Trusted startup configuration is pinned for the entire host session.
    pub fn shared_with_connections(
        authority: Authority,
        root: PathBuf,
        store: SaveStore,
        connections: Arc<crate::connections::Graph>,
        realtime: bool,
    ) -> Result<Self, String> {
        Self::shared_with_campaign(authority, root, store, connections, realtime, None)
    }
    pub fn shared_with_campaign(
        authority: Authority,
        root: PathBuf,
        store: SaveStore,
        connections: Arc<crate::connections::Graph>,
        realtime: bool,
        campaign: Option<world_core::campaign::Campaign>,
    ) -> Result<Self, String> {
        Self::shared_with_campaign_presented(
            authority,
            root,
            store,
            connections,
            realtime,
            campaign,
            None,
        )
    }
    pub fn shared_with_campaign_presented(
        authority: Authority,
        root: PathBuf,
        store: SaveStore,
        connections: Arc<crate::connections::Graph>,
        realtime: bool,
        campaign: Option<world_core::campaign::Campaign>,
        caps: Option<PresentationCapabilities>,
    ) -> Result<Self, String> {
        Self::shared_with_campaign_admitted(
            authority,
            root,
            store,
            connections,
            realtime,
            campaign,
            caps,
            None,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn shared_with_campaign_admitted(
        authority: Authority,
        root: PathBuf,
        store: SaveStore,
        connections: Arc<crate::connections::Graph>,
        realtime: bool,
        campaign: Option<world_core::campaign::Campaign>,
        caps: Option<PresentationCapabilities>,
        race: Option<Readiness>,
    ) -> Result<Self, String> {
        Self::launch_configured(
            Some(authority),
            Some(root),
            Some(store),
            realtime,
            true,
            connections,
            campaign,
            caps,
            race,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn shared_with_campaign_admitted_selected(
        authority: Authority,
        root: PathBuf,
        store: SaveStore,
        connections: Arc<crate::connections::Graph>,
        realtime: bool,
        campaign: Option<world_core::campaign::Campaign>,
        caps: Option<PresentationCapabilities>,
        race: Option<Readiness>,
        selection: WorldSelection,
    ) -> Result<Self, String> {
        Self::launch_configured_selected(
            Some(authority),
            Some(root),
            Some(store),
            realtime,
            true,
            connections,
            campaign,
            caps,
            race,
            Some(selection),
        )
    }
    pub fn fixture_shared(
        authority: Authority,
        root: PathBuf,
        store: SaveStore,
    ) -> Result<Self, String> {
        Self::launch(Some(authority), Some(root), Some(store), false, true)
    }
    /// Trusted deterministic fixtures only; runtime uses independently scheduled `spawn`.
    pub fn fixture(authority: Authority, root: PathBuf, store: SaveStore) -> Result<Self, String> {
        Self::launch(Some(authority), Some(root), Some(store), false, false)
    }
    pub fn profile(root: PathBuf) -> Result<Self, String> {
        Self::launch(None, Some(root), None, false, false)
    }
    /// Explicit simulation tools only; runtime always uses a character-gated host.
    pub fn diagnostic(authority: Authority) -> Result<Self, String> {
        Self::launch(Some(authority), None, None, false, false)
    }
    fn launch(
        authority: Option<Authority>,
        root: Option<PathBuf>,
        store: Option<SaveStore>,
        realtime: bool,
        shared: bool,
    ) -> Result<Self, String> {
        Self::launch_configured(
            authority,
            root,
            store,
            realtime,
            shared,
            Arc::new(crate::connections::Graph::default()),
            None,
            None,
            None,
        )
    }
    #[allow(clippy::too_many_arguments)] // Pinned startup configuration, including decoded presentation.
    fn launch_configured(
        authority: Option<Authority>,
        root: Option<PathBuf>,
        store: Option<SaveStore>,
        realtime: bool,
        shared: bool,
        connections: Arc<crate::connections::Graph>,
        campaign: Option<world_core::campaign::Campaign>,
        caps: Option<PresentationCapabilities>,
        race: Option<Readiness>,
    ) -> Result<Self, String> {
        Self::launch_configured_selected(
            authority,
            root,
            store,
            realtime,
            shared,
            connections,
            campaign,
            caps,
            race,
            None,
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn launch_configured_selected(
        authority: Option<Authority>,
        root: Option<PathBuf>,
        store: Option<SaveStore>,
        realtime: bool,
        shared: bool,
        connections: Arc<crate::connections::Graph>,
        campaign: Option<world_core::campaign::Campaign>,
        caps: Option<PresentationCapabilities>,
        race: Option<Readiness>,
        selection: Option<WorldSelection>,
    ) -> Result<Self, String> {
        if let Some(selection) = selection {
            let authority = authority
                .as_ref()
                .ok_or("Selected startup requires a prepared world")?;
            crate::validate_world_selection(authority, selection)?;
            if store.as_ref().is_none_or(|s| s.zone != selection.scene) {
                return Err("Selected startup differs from pinned storage".into());
            }
        }
        if let Some(race) = race {
            let scene = store
                .as_ref()
                .ok_or("Race readiness requires an actual world")?
                .zone;
            race.require(scene, world_core::attributes::Race::Elvaan)?;
            let state = authority
                .as_ref()
                .ok_or("Race readiness requires an actual authority")?
                .state();
            if !state.attributes_available || !state.race_attributes_available {
                return Err("This world lacks the character race attribute policy".into());
            }
        }
        if let Some(caps) = &caps {
            if let Some(authority) = &authority {
                authority.state().validate_area_scene(caps.scene())?;
            }
            if store.as_ref().is_some_and(|s| s.zone != caps.scene()) {
                return Err("Presentation world differs from storage".into());
            }
        }
        let (sender, requests) = mpsc::sync_channel::<Envelope>(8);
        let (started, startup) = mpsc::channel();
        let alive = Arc::new(AtomicBool::new(true));
        let worker_alive = alive.clone();
        let failed = Arc::new(AtomicBool::new(false));
        let worker_failed = failed.clone();
        let stopped = Stopped::default();
        let worker_stopped = stopped.clone();
        let worker = thread::Builder::new()
            .name("world-host".into())
            .spawn(move || {
                struct Live(Arc<AtomicBool>);
                impl Drop for Live {
                    fn drop(&mut self) {
                        self.0.store(false, Ordering::Release);
                    }
                }
                let _live = Live(worker_alive);
                note_stops(worker_stopped);
                let mut entry = root.map(|root| CharacterEntry::load(&root));
                if let Some(entry)=&mut entry {entry.set_presentation_capabilities(caps);entry.set_race_readiness(race);}

                let diagnostic = entry.is_none();
                let mut host = authority.map(|authority| match &entry {
                    Some(entry) => Host::with_connections(
                        authority,
                        entry.gate(),
                        store.expect("world runtime store"),
                        connections.clone(),
                    ),
                    None => Host::diagnostic(authority),
                });
                if let Some(selection) = selection {
                    host = host.map(|host| host.with_world_selection(selection).expect("startup selection prevalidated"));
                }
                let mut staged_initial: Option<crate::PreparedInitial> = None;
                let mut chat = Arc::new(crate::chat::Log::default());
                let snapshot =
                    |chat: &Arc<crate::chat::Log>,
                     host: &Option<Host>,
                     entry: &Option<CharacterEntry>,
                     pending_presentation_restore: Option<u64>| Snapshot {
                        pending_presentation_restore,
                        presentation_epoch:host.as_ref().map_or(0,Host::presentation_epoch),
                        restored_presentation:host.as_ref().and_then(|h|h.restored_presentation().cloned()),
                        presentation:entry.as_ref().and_then(|e|e.presentation_capabilities().cloned()),
                        race_readiness:entry.as_ref().and_then(|e|e.race_readiness().copied()),
                        world: host.as_ref().map(|host| Arc::new(host.state().clone())),
                        entry: entry.as_ref().map_or(
                            EntryView {
                                playing: true,
                                profile: None,
                                profiles: Vec::new(),
                                error: None,
                            },
                            |entry| entry.view().clone(),
                        ),
                        next_sequence: host.as_ref().map_or(0, Host::next_sequence),
                        chat: chat.clone(),
                        storage: host.as_ref().and_then(|h| h.storage.clone()),
                        pending_exit: host.as_ref().and_then(Host::pending_exit),
                        pending_home: host.as_ref().and_then(Host::pending_home),
                        pending_service: host.as_ref().and_then(Host::pending_service),
                        world_selection: host.as_ref().and_then(Host::world_selection),
                        pending_world_selection: host.as_ref().and_then(Host::pending_world_selection),
                        save_path: host.as_ref().and_then(|h| {
                            h.character_save_path()
                                .map(PathBuf::from)
                                .or_else(|| h.storage.as_ref().map(|s| s.path.clone()))
                        }),
                    };
                if started.send(snapshot(&chat, &host, &entry, None)).is_err() {
                    return;
                }
                log::info!("embedded world-host worker ready");
                let mut scheduler = Scheduler::new();
                let mut input_until = None;
                let mut save_barrier: Option<SaveBarrier> = None;
                let mut require_restore_ack = false;
                let mut restore_barrier = None;
                loop {
                    let now = Instant::now();
                    if save_barrier.as_ref().is_some_and(|barrier|now>=barrier.expires) {
                        save_barrier=None; scheduler.reset(now);
                        if let Some(host) = host.as_mut() { host.recall_after_save(); }
                    }
                    let entered = entry.as_ref().is_some_and(|e| e.view().playing);
                    let running = realtime && entered && !worker_failed.load(Ordering::Acquire);
                    if save_barrier.is_some() || restore_barrier.is_some() { scheduler.reset(now); }
                    if let Some(host) = host.as_mut().filter(|_|save_barrier.is_none() && restore_barrier.is_none()) {
                        if realtime {
                            if !running {
                                host.suspend();
                                input_until = None;
                            } else if !scheduler.active {
                                // Behind another window: the fight waits.
                                host.hold();
                                input_until = None;
                            } else if input_until.is_some_and(|until| now >= until) {
                                host.expire_movement();
                                input_until = None;
                            }
                        }
                        scheduler.advance(now, running, host);
                    }
                    let ticking = host
                        .as_ref()
                        .is_some_and(|h| !h.state().paused && !h.state().conversation.is_open());
                    let envelope = if save_barrier.is_some() || restore_barrier.is_some() {
                        match requests.recv_timeout(Duration::from_millis(25)) {
                            Ok(envelope)=>envelope,
                            Err(mpsc::RecvTimeoutError::Timeout)=>continue,
                            Err(mpsc::RecvTimeoutError::Disconnected)=>break,
                        }
                    } else if realtime && scheduler.active && running && ticking {
                        match requests.recv_timeout(scheduler.wait()) {
                            Ok(envelope) => envelope,
                            Err(mpsc::RecvTimeoutError::Timeout) => continue,
                            Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        }
                    } else {
                        match requests.recv() {
                            Ok(envelope) => envelope,
                            Err(_) => break,
                        }
                    };
                    if let Some(host) = host.as_mut().filter(|_|save_barrier.is_none() && restore_barrier.is_none()) {
                        scheduler.advance(Instant::now(), running, host);
                    }
                    let operation = envelope.operation;
                    #[cfg(test)]
                    let operation = match operation {
                        Operation::Gated(operation, release) => {
                            release.recv().unwrap();
                            *operation
                        }
                        operation => operation,
                    };
                    let input = match &operation {
                        Operation::Intent(bytes) | Operation::Step { packet: bytes, .. } => {
                            Request::decode(bytes)
                                .is_ok_and(|r| matches!(r.command, Command::Input { .. }))
                        }
                        _ => false,
                    };
                    let mut camera = None;
                    let mut saved = None;
                    let mut prepared = None;
                    let mut save_ticket = None;
                    let prior_epoch = host.as_ref().map_or(0, Host::presentation_epoch);
                    let outcome = match operation {
                        Operation::Stop => break,
                        operation if restore_barrier.is_some() && !matches!(&operation,
                            Operation::Inspect|Operation::Active(_)|Operation::SessionRules(_)|Operation::FinishPresentationRestore(_)) => {
                            Err("Restored world is waiting for presentation; gameplay is frozen".into())
                        },
                        operation if save_barrier.is_some() && !matches!(&operation,
                            Operation::Inspect|Operation::SessionRules(_)|Operation::CommitPresentationSave(..)|Operation::AbortPresentationSave(..)) => {
                            Err("Prepared Save is waiting for presentation capture; gameplay is frozen".into())
                        },
                        Operation::PreparePresentationSave(store,preferences)=>(|| {
                            let host=host.as_mut().ok_or("No active world")?;
                            let barrier=SaveBarrier::new(host,store,preferences,presentation::next_nonce()?)?;
                            save_ticket=Some(barrier.ticket.clone());save_barrier=Some(barrier);
                            scheduler.reset(Instant::now());Ok(true)
                        })(),
                        Operation::CommitPresentationSave(ticket,payload)=>(|| {
                            if save_barrier.as_ref().is_none_or(|barrier|barrier.ticket!=ticket) {
                                return Err("Prepared Save ticket expired, mismatched or already consumed".into());
                            }
                            let barrier=save_barrier.take().unwrap();
                            let host=host.as_mut().ok_or("No active world")?;
                            let result=barrier.commit(host,ticket,payload);
                            host.recall_after_save();
                            scheduler.reset(Instant::now());result.map(|_|true)
                        })(),
                        Operation::AbortPresentationSave(ticket)=>(|| {
                            if save_barrier.as_ref().is_none_or(|b|b.ticket!=ticket) {return Err("Save ticket is stale or mismatched".into());}
                            save_barrier=None;scheduler.reset(Instant::now());
                            if let Some(host)=host.as_mut() {host.recall_after_save();}
                            Ok(true)
                        })(),
                        Operation::Inspect => Ok(true),
                        Operation::RequirePresentationRestoreAck => {
                            if host.is_none() || entry.as_ref().is_none_or(|entry|entry.view().playing) {
                                Err("Presentation restore acknowledgement must be required before world entry".into())
                            } else {
                                require_restore_ack=true;
                                Ok(true)
                            }
                        },
                        Operation::FinishPresentationRestore(epoch) => {
                            if restore_barrier!=Some(epoch) {
                                Err("Presentation restore epoch is stale, mismatched or already acknowledged".into())
                            } else {
                                restore_barrier=None;
                                scheduler.reset(Instant::now());
                                input_until=None;
                                Ok(true)
                            }
                        },
                        Operation::SetPresentation(caps)=> (|| {
                            if let Some(caps)=&caps {
                                if let Some(host)=&host {host.state().validate_area_scene(caps.scene())?;if host.storage.as_ref().is_some_and(|s|s.zone!=caps.scene()){return Err("Presentation world differs from storage".into());}}
                                if let Some(profile)=entry.as_ref().and_then(|e|e.view().profile.as_ref()) {caps.require(profile.identity(),profile.appearance)?;}
                            } else if entry.as_ref().is_some_and(|e|e.view().playing && e.view().profile.as_ref().is_some_and(|p|!p.appearance.is_legacy())) {return Err("Cannot remove active character presentation".into());}
                            entry.as_mut().ok_or("No character entry")?.set_presentation_capabilities(caps);Ok(true)
                        })(),
                        Operation::Presented{destination,store,camera:preferences,kind}=>(|| {
                            let profile=entry.as_ref().and_then(|e|e.view().profile.as_ref()).ok_or("No selected character")?;
                            destination.receipt.validate(&destination.caps,profile.identity(),profile.appearance)?;
                            if store.zone!=destination.caps.scene() {return Err("Prepared presentation differs from destination storage".into());}
                            destination.authority.state().validate_area_scene(store.zone)?;
                            if profile.appearance.stat_race() != world_core::attributes::Race::Hume {
                                destination.race.ok_or("This appearance requires validated race policy readiness")?.require(store.zone, profile.appearance.stat_race())?;
                                let state=destination.authority.state();
                                if !state.attributes_available || !state.race_attributes_available {return Err("This world lacks the character race attribute policy".into());}
                            }
                            let admission=crate::identity::ProfileAdmission::new(profile,store.zone);
                            let host=host.as_mut().ok_or("No active world")?;
                            let result=match kind {
                                PresentedTransition::Travel=>host.travel(*destination.authority,store,preferences.ok_or("Missing travel camera")?),
                                PresentedTransition::CrossWorld(exit)=>host.cross_world(exit,*destination.authority,store,preferences.ok_or("Missing crossing camera")?),
                                PresentedTransition::ReturnHome=>host.return_home(*destination.authority,store,preferences.ok_or("Missing home camera")?),
                                PresentedTransition::ServiceTravel=>host.service_travel_selected(*destination.authority,store,preferences.ok_or("Missing service camera")?,destination.selection),
                                PresentedTransition::Restore=>host.restore_world_selected(*destination.authority,store,destination.selection),
                            }?;
                            entry.as_mut().unwrap().set_presentation_capabilities(Some(destination.caps));
                            entry.as_mut().unwrap().set_race_readiness(destination.race);
                            entry.as_mut().unwrap().set_admission(admission);
                            camera=Some(result);scheduler.reset(Instant::now());input_until=None;Ok(true)
                        })(),

                        Operation::SessionRules(rules) => {
                            if let Some(host) = host.as_mut() {
                                host.set_session_rules(rules);
                            }
                            Ok(true)
                        }
                        Operation::Active(active) => {
                            scheduler.active = active;
                            scheduler.reset(Instant::now());
                            if let Some(host) = host.as_mut().filter(|_|restore_barrier.is_none()) {
                                host.hold();
                            }
                            input_until = None;
                            Ok(true)
                        }
                        Operation::Chat(bytes) => match (&entry, &host) {
                            (Some(entry), Some(_)) if entry.view().playing => {
                                Arc::make_mut(&mut chat)
                                    .receive(&bytes, entry.name().expect("entered character name"))
                                    .map(|_| true)
                            }
                            _ => Err("Enter a character before chat.".into()),
                        },
                        Operation::Enter(name, appearance, look, job, nation) => (|| {
                            let entry=entry.as_mut().ok_or("diagnostic host has no character entry")?;
                            if job.is_some() && host.is_some() && !shared { return Err("Starting jobs require shared character storage.".into()); }
                            let nation=creation_nation(nation,campaign);
                            let profile=match entry.view().profile.as_ref() { Some(p)=>p.clone(),None=>crate::identity::Profile::with_look(name.clone(),appearance,look,job)?.with_nation(nation) };
                            if let Some(h)=host.as_ref() {h.initial_content_preflight(&profile)?;}
                            let non_hume=profile.appearance.stat_race()!=world_core::attributes::Race::Hume;
                            let candidate=if non_hume {
                                if !shared {return Err("This appearance requires a staged shared world".into());}
                                let h=host.as_mut().ok_or("This appearance requires an actual world")?;
                                let candidate=match staged_initial.take() {
                                    Some(candidate) if candidate.matches(&profile)=>candidate,
                                    _=>h.prepare_initial_character(&profile,campaign,entry.race_readiness().copied())?,
                                };
                                entry.set_admission(candidate.admission());
                                entry.admit_profile(&profile)?;
                                Some(candidate)
                            } else {None};
                            entry.enter_with_nation(name,appearance,look,job,nation)?;
                            if shared {
                                let h=host.as_mut().ok_or("Shared character has no world")?;
                                let result=match candidate {Some(candidate)=>h.publish_initial_character(entry,candidate),None=>h.begin_campaign_character(entry,campaign)};
                                if let Err(error)=result {entry.reject_entry(error.clone());return Err(error);}
                            }
                            scheduler.reset(Instant::now());input_until=None;Ok(true)
                        })(),
                        Operation::CreateCharacter(name, appearance, look, job, nation) => (|| {
                            if !shared && host.is_some() {return Err("Character rosters require shared character storage.".into());}
                            let entry=entry.as_mut().ok_or("No character entry")?;
                            let nation=creation_nation(nation,campaign);
                            let profile=crate::identity::Profile::with_look(name.clone(),appearance,look,job)?.with_nation(nation);
                            if let Some(h)=host.as_ref() {h.initial_content_preflight(&profile)?;}
                            let candidate=if profile.appearance.stat_race()!=world_core::attributes::Race::Hume {
                                if !shared {return Err("This appearance requires a staged shared world".into());}
                                let candidate=host.as_mut().ok_or("This appearance requires an actual world")?.prepare_initial_character(&profile,campaign,entry.race_readiness().copied())?;
                                entry.set_admission(candidate.admission());Some(candidate)
                            } else {None};
                            entry.create_with_nation(name,appearance,look,job,nation)?;staged_initial=candidate;Ok(true)
                        })(),
                        #[cfg(test)]
                        Operation::GatedSelection(index, release) => {
                            release.recv().unwrap();
                            entry
                                .as_mut()
                                .ok_or("No character entry".into())
                                .and_then(|entry| entry.select(index).map(|_| true))
                        }
                        Operation::SelectCharacter(index) => match &mut entry {
                            Some(entry) if shared || host.is_none() => {
                                (|| {
                                    let profile=entry.view().profiles.get(index).ok_or("Character selection is out of range")?;
                                    if profile.appearance.stat_race()!=world_core::attributes::Race::Hume {
                                        let admission=host.as_ref().ok_or("This appearance requires an actual world")?.admit_profile_world(profile,entry.race_readiness().copied())?;
                                        entry.set_admission(admission);
                                    }
                                    entry.select(index).map(|_| true)
                                })()
                            }
                            _ => Err("Character rosters require shared character storage.".into()),
                        },
                        Operation::Prepared => {
                            if host.as_ref().is_some_and(Host::is_prepared) {
                                prepared = Some(Box::new(host.take().unwrap().into_prepared()));
                                scheduler.reset(Instant::now());
                                input_until = None;
                                Ok(true)
                            } else {
                                Err(
                                    "Only an unentered prepared world can release its authority."
                                        .into(),
                                )
                            }
                        }
                        Operation::Continue => {
                            let result = match (&mut host, &mut entry) {
                                (Some(host), Some(entry)) => {
                                    let admission=(|| {
                                        let profile=entry.view().profile.as_ref().ok_or("No selected character")?;
                                        if profile.appearance.stat_race()!=world_core::attributes::Race::Hume {
                                            entry.set_admission(host.admit_profile_world(profile,entry.race_readiness().copied())?);
                                        }
                                        entry.admit_selected()
                                    })();
                                    if let Err(error)=admission{Err(error)} else if shared {
                                        host.continue_character(entry)
                                    } else {
                                        host.continue_saved(entry)
                                    }
                                }
                                _ => Err("Host has no saved journey.".into()),
                            };
                            match result {
                                Ok(loaded) => {
                                    camera = Some(loaded);
                                    scheduler.reset(Instant::now());
                                    input_until = None;
                                    Ok(true)
                                }
                                Err(error) => {
                                    if let Some(entry) = &mut entry {
                                        entry.report_error(format!("Continue failed: {error}"));
                                    }
                                    Err(error)
                                }
                            }
                        }
                        Operation::ClearError => {
                            if let Some(entry) = &mut entry {
                                entry.clear_error();
                            }
                            Ok(true)
                        }
                        operation if matches!(&operation,Operation::Travel{..}|Operation::CrossWorld{..}|Operation::ReturnHome{..}|Operation::ServiceTravel{..}|Operation::RestoreWorld{..})
                            && entry.as_ref().and_then(|e|e.view().profile.as_ref()).is_some_and(|p|!p.appearance.is_legacy()) => Err("This character requires a checked destination presentation receipt".into()),
                        operation => match host.as_mut() {
                            None => Err("profile-only host has no world".into()),
                            Some(host) => match operation {
                                Operation::Intent(bytes) => host.receive(&bytes),
                                #[cfg(test)]
                                Operation::DelayedIntent(bytes, delay) => {
                                    thread::sleep(delay);
                                    host.receive(&bytes)
                                }
                                Operation::Step { packet, elapsed } => {
                                    if realtime {
                                        Err("Runtime time is owned by the host scheduler.".into())
                                    } else if !elapsed.is_finite() || elapsed < 0. {
                                        Err("invalid host elapsed time".into())
                                    } else {
                                        host.receive(&packet).and_then(|handled| {
                                            host.advance(elapsed).map(|_| handled)
                                        })
                                    }
                                }
                                Operation::Save(store, preferences) => {
                                    host.save(&store, preferences).map(|_| true)
                                }
                                #[cfg(test)]
                                Operation::GatedSave(store, preferences, release) => {
                                    release.recv().unwrap();
                                    host.save(&store, preferences).map(|_| true)
                                }
                                Operation::Load(store) => {
                                    let result = entry.as_ref().map_or(Ok(()),CharacterEntry::admit_selected).and_then(|_| {
                                        if let Some(profile)=entry.as_ref().and_then(|entry|entry.view().profile.as_ref()) {
                                            host.saved_record(&store)?.validate_profile(profile)?;
                                        }
                                        host.load(&store)
                                    });
                                    // Storage wait is not simulation time, including confirmed failure.
                                    scheduler.reset(Instant::now());
                                    result.map(|loaded| {
                                        camera = Some(loaded);
                                        input_until = None;
                                        true
                                    })
                                }
                                Operation::Saved(store) => {
                                    host.saved_record(&store).map(|record| {
                                        saved = Some(record);
                                        true
                                    })
                                }
                                #[cfg(test)]
                                Operation::GatedTravel(authority, store, preferences, release) => {
                                    release.recv().unwrap();
                                    host.travel(*authority, store, preferences).map(|loaded| {
                                        camera = Some(loaded);
                                        scheduler.reset(Instant::now());
                                        input_until = None;
                                        true
                                    })
                                }
                                Operation::Travel {
                                    authority,
                                    store,
                                    camera: preferences,
                                } => host.travel(*authority, store, preferences).map(|loaded| {
                                    camera = Some(loaded);
                                    scheduler.reset(Instant::now());
                                    input_until = None;
                                    true
                                }),
                                Operation::CrossWorld {
                                    exit,
                                    authority,
                                    store,
                                    camera: preferences,
                                } => host.cross_world(exit, *authority, store, preferences).map(
                                    |loaded| {
                                        camera = Some(loaded);
                                        scheduler.reset(Instant::now());
                                        input_until = None;
                                        true
                                    },
                                ),
                                Operation::ReturnHome {
                                    authority,
                                    store,
                                    camera: preferences,
                                } => {
                                    host.return_home(*authority, store, preferences)
                                        .map(|loaded| {
                                            camera = Some(loaded);
                                            scheduler.reset(Instant::now());
                                            input_until = None;
                                            true
                                        })
                                }
                                Operation::ServiceTravel {
                                    authority,
                                    store,
                                    camera: preferences,
                                    selection,
                                } => host.service_travel_selected(*authority, store, preferences, selection).map(
                                    |loaded| {
                                        camera = Some(loaded);
                                        scheduler.reset(Instant::now());
                                        input_until = None;
                                        true
                                    },
                                ),
                                Operation::CancelExit => {
                                    host.cancel_exit();
                                    input_until = None;
                                    scheduler.reset(Instant::now());
                                    Ok(true)
                                }
                                Operation::RestoreWorld { authority, store, selection } => {
                                    host.restore_world_selected(*authority, store, selection).map(|loaded| {
                                        camera = Some(loaded);
                                        scheduler.reset(Instant::now());
                                        input_until = None;
                                        true
                                    })
                                }
                                Operation::DiagnosticRestore(checkpoint) if diagnostic => {
                                    host.restore(*checkpoint).map(|_| true)
                                }
                                Operation::DiagnosticRestore(_) => {
                                    Err("runtime clients cannot restore authored world values"
                                        .into())
                                }
                                _ => unreachable!(),
                            },
                        },
                    };
                    let epoch = host.as_ref().map_or(0, Host::presentation_epoch);
                    if require_restore_ack && outcome.is_ok() && epoch!=prior_epoch {
                        restore_barrier=Some(epoch);
                        scheduler.reset(Instant::now());
                        input_until=None;
                    }
                    if input && outcome.is_ok() && realtime {
                        input_until = Some(Instant::now() + Duration::from_millis(250));
                    }
                    let _ = envelope.reply.send(Reply {
                        snapshot: snapshot(&chat, &host, &entry, restore_barrier),
                        outcome,
                        camera,
                        saved,
                        prepared,
                        save_ticket,
                    });
                }
                // Entry's drop revokes its gate; host and storage are released here.
                log::info!("embedded world-host worker stopped");
            })
            .map_err(|e| e.to_string())?;
        match startup.recv_timeout(INITIAL_STARTUP_TIMEOUT) {
            Ok(snapshot) => Ok(Self {
                connection: Arc::new(Connection {
                    stopped,
                    sender,
                    worker: Mutex::new(Some(worker)),
                    serial: Mutex::new(()),
                    failed,
                    alive,
                    reply_timeout_us: AtomicU64::new(INITIAL_REPLY_TIMEOUT.as_micros() as u64),
                    pending_storage: AtomicBool::new(false),
                }),
                snapshot,
            }),
            Err(error) => {
                drop(sender);
                let _ = worker.join();
                Err(format!("host startup failed: {error}"))
            }
        }
    }
    pub fn active(&mut self, active: bool) -> Result<(), String> {
        self.call(Operation::Active(active))?.outcome.map(|_| ())
    }
    /// re754: hand the host the player's gameplay rates. The host clamps
    /// them and applies them from its next tick; they are never saved.
    pub fn set_session_rules(
        &mut self,
        rules: world_core::session_rules::Rules,
    ) -> Result<(), String> {
        self.call(Operation::SessionRules(rules))?
            .outcome
            .map(|_| ())
    }
    /// Enroll the presenter before entry. Every subsequent world publication
    /// is held until its delivered epoch is acknowledged, including restores
    /// without a capsule that still require retiring previous effects/audio.
    /// Headless clients that do not enroll retain their existing behavior.
    pub fn require_presentation_restore_ack(&mut self) -> Result<(), String> {
        self.call(Operation::RequirePresentationRestoreAck)?
            .outcome
            .map(|_| ())
    }
    /// Release only the current restored epoch. There is deliberately no
    /// timeout: time spent preparing a scene is never gameplay catch-up time.
    /// Call after the first restored frame is submitted. An explicit omission
    /// must also retire previous owners and submit its replacement frame first.
    pub fn finish_presentation_restore(&mut self, epoch: u64) -> Result<(), String> {
        self.call(Operation::FinishPresentationRestore(epoch))?
            .outcome
            .map(|_| ())
    }
    pub fn refresh(&mut self) -> Result<(), String> {
        self.call(Operation::Inspect)?.outcome.map(|_| ())
    }
    pub fn frame(&mut self, movement: Vec2, yaw: f32) -> Result<bool, String> {
        self.command(Command::Input { movement, yaw })
    }
    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }
    pub fn state(&self) -> Option<&State> {
        self.snapshot.world.as_deref()
    }
    pub fn entry(&self) -> &EntryView {
        &self.snapshot.entry
    }
    pub fn next_sequence(&self) -> u64 {
        self.snapshot.next_sequence
    }
    pub fn online(&self) -> bool {
        !self.connection.failed.load(Ordering::Acquire)
            && self.connection.alive.load(Ordering::Acquire)
    }
    fn call(&mut self, operation: Operation) -> Result<Reply, String> {
        let _serial = self
            .connection
            .serial
            .lock()
            .map_err(|_| "host connection lock poisoned")?;
        if !self.online() {
            return Err(self.connection.lost("host connection unavailable".into()));
        }
        if self.connection.pending_storage.load(Ordering::Acquire) {
            return Err("Storage request still pending; wait for its confirmed outcome.".into());
        }
        let (reply, replies) = mpsc::channel();
        if self
            .connection
            .sender
            .send(Envelope { operation, reply })
            .is_err()
        {
            self.connection.failed.store(true, Ordering::Release);
            return Err("host connection closed".into());
        }
        match replies.recv_timeout(self.connection.reply_timeout()) {
            Ok(reply) => {
                self.snapshot = reply.snapshot.clone();
                Ok(reply)
            }
            Err(error) => {
                // A timed-out mutation may already have executed. Disable this
                // connection; never automatically retry an ambiguous operation.
                self.connection.failed.store(true, Ordering::Release);
                Err(self.connection.lost(format!(
                    "host reply unavailable ({error}); connection disabled, outcome unknown"
                )))
            }
        }
    }
    pub fn receive(&mut self, bytes: &[u8]) -> Result<bool, String> {
        let packet = bytes
            .try_into()
            .map_err(|_| "intent must be exactly 32 bytes")?;
        self.call(Operation::Intent(packet))?.outcome
    }
    pub fn command(&mut self, command: Command) -> Result<bool, String> {
        let bytes = Request {
            sequence: self.next_sequence(),
            command,
        }
        .encode()?;
        self.receive(&bytes)
    }
    /// Trusted deterministic fixture stepping; independently scheduled runtime rejects this.
    pub fn step(&mut self, movement: Vec2, yaw: f32, elapsed: f32) -> Result<bool, String> {
        let packet = Request {
            sequence: self.next_sequence(),
            command: Command::Input { movement, yaw },
        }
        .encode()?;
        self.call(Operation::Step { packet, elapsed })?.outcome
    }
    pub fn presentation_capabilities(&self) -> Option<&PresentationCapabilities> {
        self.snapshot.presentation.as_ref()
    }
    pub fn race_readiness(&self) -> Option<&Readiness> {
        self.snapshot.race_readiness.as_ref()
    }
    pub fn set_presentation_capabilities(
        &mut self,
        caps: Option<PresentationCapabilities>,
    ) -> Result<(), String> {
        self.call(Operation::SetPresentation(caps))?
            .outcome
            .map(|_| ())
    }
    pub fn profile_presented(
        root: PathBuf,
        caps: PresentationCapabilities,
    ) -> Result<Self, String> {
        Self::launch_configured(
            None,
            Some(root),
            None,
            false,
            false,
            Arc::new(crate::connections::Graph::default()),
            None,
            Some(caps),
            None,
        )
    }
    fn begin_presented(
        &mut self,
        destination: PreparedWorld,
        store: SaveStore,
        camera: Option<Camera>,
        kind: PresentedTransition,
    ) -> Result<PendingTravel, String> {
        self.submit_storage(
            Operation::Presented {
                destination,
                store,
                camera,
                kind,
            },
            "Presented world transition",
        )
        .map(PendingTravel)
    }
    pub fn begin_travel_presented(
        &mut self,
        destination: PreparedWorld,
        store: SaveStore,
        camera: Camera,
    ) -> Result<PendingTravel, String> {
        self.begin_presented(
            destination,
            store,
            Some(camera),
            PresentedTransition::Travel,
        )
    }
    pub fn begin_cross_world_presented(
        &mut self,
        exit: crate::connections::Exit,
        destination: PreparedWorld,
        store: SaveStore,
        camera: Camera,
    ) -> Result<PendingTravel, String> {
        self.begin_presented(
            destination,
            store,
            Some(camera),
            PresentedTransition::CrossWorld(exit),
        )
    }
    pub fn begin_return_home_presented(
        &mut self,
        destination: PreparedWorld,
        store: SaveStore,
        camera: Camera,
    ) -> Result<PendingTravel, String> {
        self.begin_presented(
            destination,
            store,
            Some(camera),
            PresentedTransition::ReturnHome,
        )
    }
    pub fn begin_service_travel_presented(
        &mut self,
        destination: PreparedWorld,
        store: SaveStore,
        camera: Camera,
    ) -> Result<PendingTravel, String> {
        self.begin_presented(
            destination,
            store,
            Some(camera),
            PresentedTransition::ServiceTravel,
        )
    }
    pub fn begin_restore_world_presented(
        &mut self,
        destination: PreparedWorld,
        store: SaveStore,
    ) -> Result<PendingTravel, String> {
        self.begin_presented(destination, store, None, PresentedTransition::Restore)
    }
    pub fn enter(&mut self, name: String) -> Result<(), String> {
        self.enter_with_appearance(name, Appearance::Default)
    }
    pub fn enter_with_appearance(
        &mut self,
        name: String,
        appearance: Appearance,
    ) -> Result<(), String> {
        self.enter_with_starting_job(name, appearance, None)
    }
    pub fn enter_with_starting_job(
        &mut self,
        name: String,
        appearance: Appearance,
        job: Option<world_core::jobs::Job>,
    ) -> Result<(), String> {
        if name.len() > 24 {
            return Err("Choose a name using 1 to 24 letters.".into());
        }
        self.begin_enter(name, appearance, job)?.wait(self)
    }
    pub fn begin_enter(
        &mut self,
        name: String,
        appearance: Appearance,
        job: Option<world_core::jobs::Job>,
    ) -> Result<PendingEntry, String> {
        self.begin_enter_with_look(name, appearance, appearance.implied_look(), job)
    }
    pub fn begin_enter_with_look(
        &mut self,
        name: String,
        appearance: Appearance,
        look: Look,
        job: Option<world_core::jobs::Job>,
    ) -> Result<PendingEntry, String> {
        if name.len() > 24 {
            return Err("Choose a name using 1 to 24 letters.".into());
        }
        self.begin_enter_with_nation(name, appearance, look, job, None)
    }
    /// First entry with an explicit creation nation (the front end's choice).
    pub fn begin_enter_with_nation(
        &mut self,
        name: String,
        appearance: Appearance,
        look: Look,
        job: Option<world_core::jobs::Job>,
        nation: Option<world_core::campaign::Campaign>,
    ) -> Result<PendingEntry, String> {
        if name.len() > 24 {
            return Err("Choose a name using 1 to 24 letters.".into());
        }
        self.submit_storage(
            Operation::Enter(name, appearance, look, job, nation),
            "World entry",
        )
        .map(PendingEntry)
    }
    pub fn create_character(&mut self, name: String) -> Result<(), String> {
        self.create_character_with_appearance(name, Appearance::Default)
    }
    pub fn create_character_with_appearance(
        &mut self,
        name: String,
        appearance: Appearance,
    ) -> Result<(), String> {
        self.create_character_with_starting_job(name, appearance, None)
    }
    pub fn create_character_with_starting_job(
        &mut self,
        name: String,
        appearance: Appearance,
        job: Option<world_core::jobs::Job>,
    ) -> Result<(), String> {
        if name.len() > 24 {
            return Err("Choose a name using 1 to 24 letters.".into());
        }
        self.begin_create_character(name, appearance, job)?
            .wait(self)
    }
    pub fn begin_create_character(
        &mut self,
        name: String,
        appearance: Appearance,
        job: Option<world_core::jobs::Job>,
    ) -> Result<PendingEntry, String> {
        self.begin_create_character_with_look(name, appearance, appearance.implied_look(), job)
    }
    pub fn begin_create_character_with_look(
        &mut self,
        name: String,
        appearance: Appearance,
        look: Look,
        job: Option<world_core::jobs::Job>,
    ) -> Result<PendingEntry, String> {
        if name.len() > 24 {
            return Err("Choose a name using 1 to 24 letters.".into());
        }
        self.begin_create_character_with_nation(name, appearance, look, job, None)
    }
    /// Roster creation with an explicit creation nation (the front end's choice).
    pub fn begin_create_character_with_nation(
        &mut self,
        name: String,
        appearance: Appearance,
        look: Look,
        job: Option<world_core::jobs::Job>,
        nation: Option<world_core::campaign::Campaign>,
    ) -> Result<PendingEntry, String> {
        if name.len() > 24 {
            return Err("Choose a name using 1 to 24 letters.".into());
        }
        self.submit_storage(
            Operation::CreateCharacter(name, appearance, look, job, nation),
            "Character creation",
        )
        .map(PendingEntry)
    }
    pub fn select_character(&mut self, index: usize) -> Result<(), String> {
        self.begin_select_character(index)?.wait(self)
    }
    pub fn begin_select_character(&mut self, index: usize) -> Result<PendingSelection, String> {
        self.submit_storage(Operation::SelectCharacter(index), "Character selection")
            .map(PendingSelection)
    }
    pub fn clear_error(&mut self) -> Result<(), String> {
        self.call(Operation::ClearError)?.outcome.map(|_| ())
    }
    pub fn continue_saved(&mut self) -> Result<Camera, String> {
        self.begin_continue()?.wait(self)
    }
    pub fn begin_continue(&mut self) -> Result<PendingLoad, String> {
        self.submit_storage(Operation::Continue, "Continue")
            .map(PendingLoad)
    }
    /// Deliver an already confirmed snapshot between clients on this connection.
    /// No host operation is needed to synchronize the viewer's entry/world adapters.
    pub fn adopt_snapshot(&mut self, delivered: &Client) -> Result<(), String> {
        if !Arc::ptr_eq(&self.connection, &delivered.connection) {
            return Err("Snapshot belongs to a different host connection.".into());
        }
        self.snapshot = delivered.snapshot.clone();
        Ok(())
    }
    pub fn save(&mut self, store: &SaveStore, camera: Camera) -> Result<(), String> {
        // Synchronous tools retain their existing API. Interactive viewers use
        // begin_save/poll and continue presenting while disk sync is pending.
        let mut pending = self.begin_save(store, camera)?;
        loop {
            if let Some(result) = pending.poll(self) {
                return result;
            }
            thread::sleep(Duration::from_millis(1));
        }
    }
    pub fn begin_save(&mut self, store: &SaveStore, camera: Camera) -> Result<PendingSave, String> {
        self.submit_save(Operation::Save(store.clone(), camera))
    }
    fn submit_save(&mut self, operation: Operation) -> Result<PendingSave, String> {
        self.submit_storage(operation, "Save").map(PendingSave)
    }
    fn submit_storage(
        &mut self,
        operation: Operation,
        label: &'static str,
    ) -> Result<PendingReply, String> {
        let _serial =
            self.connection.serial.try_lock().map_err(|error| {
                format!("{label} was not submitted: host request busy ({error})")
            })?;
        if !self.online() {
            return Err(self.connection.lost("host connection unavailable".into()));
        }
        if self.connection.pending_storage.load(Ordering::Acquire) {
            return Err("Storage request still pending; wait for its confirmed outcome.".into());
        }
        let (reply, replies) = mpsc::channel();
        // A single connection-wide outstanding request keeps submission bounded
        // and prevents cloned clients from overtaking an unresolved storage request.
        self.connection
            .sender
            .try_send(Envelope { operation, reply })
            .map_err(|error| {
                if matches!(error, mpsc::TrySendError::Disconnected(_)) {
                    self.connection.failed.store(true, Ordering::Release);
                }
                format!("{label} was not submitted: {error}")
            })?;
        self.connection
            .pending_storage
            .store(true, Ordering::Release);
        Ok(PendingReply {
            label,
            connection: self.connection.clone(),
            replies,
            started: Instant::now(),
            finished: false,
        })
    }
    pub fn load(&mut self, store: &SaveStore) -> Result<Camera, String> {
        self.begin_load(store)?.wait(self)
    }
    pub fn begin_load(&mut self, store: &SaveStore) -> Result<PendingLoad, String> {
        self.submit_storage(Operation::Load(store.clone()), "Load")
            .map(PendingLoad)
    }
    pub fn saved_record(&mut self, store: &SaveStore) -> Result<crate::save::Snapshot, String> {
        let reply = self.call(Operation::Saved(store.clone()))?;
        reply.outcome?;
        reply.saved.ok_or("Host returned no saved record.".into())
    }
    pub fn take_prepared(&mut self) -> Result<Authority, String> {
        let reply = self.call(Operation::Prepared)?;
        reply.outcome?;
        reply
            .prepared
            .map(|a| *a)
            .ok_or("Host returned no prepared authority.".into())
    }
    pub fn travel(
        &mut self,
        authority: Authority,
        store: SaveStore,
        camera: Camera,
    ) -> Result<Camera, String> {
        self.begin_travel(authority, store, camera)?.wait(self)
    }
    pub fn begin_travel(
        &mut self,
        authority: Authority,
        store: SaveStore,
        camera: Camera,
    ) -> Result<PendingTravel, String> {
        self.submit_storage(
            Operation::Travel {
                authority: Box::new(authority),
                store,
                camera,
            },
            "Travel",
        )
        .map(PendingTravel)
    }
    pub fn restore_world(
        &mut self,
        authority: Authority,
        store: SaveStore,
    ) -> Result<Camera, String> {
        self.begin_restore_world(authority, store)?.wait(self)
    }
    pub fn begin_restore_world(
        &mut self,
        authority: Authority,
        store: SaveStore,
    ) -> Result<PendingTravel, String> {
        self.begin_restore_world_selected(
            authority,
            store.clone(),
            WorldSelection::ordinary(store.zone),
        )
    }
    pub fn begin_restore_world_selected(
        &mut self,
        authority: Authority,
        store: SaveStore,
        selection: WorldSelection,
    ) -> Result<PendingTravel, String> {
        self.submit_storage(
            Operation::RestoreWorld {
                authority: Box::new(authority),
                store,
                selection,
            },
            "Restore world",
        )
        .map(PendingTravel)
    }
    pub fn cross_world(
        &mut self,
        exit: crate::connections::Exit,
        authority: Authority,
        store: SaveStore,
        camera: Camera,
    ) -> Result<Camera, String> {
        self.begin_cross_world(exit, authority, store, camera)?
            .wait(self)
    }
    pub fn begin_cross_world(
        &mut self,
        exit: crate::connections::Exit,
        authority: Authority,
        store: SaveStore,
        camera: Camera,
    ) -> Result<PendingTravel, String> {
        self.submit_storage(
            Operation::CrossWorld {
                exit,
                authority: Box::new(authority),
                store,
                camera,
            },
            "Crossing",
        )
        .map(PendingTravel)
    }
    pub fn begin_return_home(
        &mut self,
        authority: Authority,
        store: SaveStore,
        camera: Camera,
    ) -> Result<PendingTravel, String> {
        self.submit_storage(
            Operation::ReturnHome {
                authority: Box::new(authority),
                store,
                camera,
            },
            "Return to home point",
        )
        .map(PendingTravel)
    }
    pub fn cancel_exit(&mut self) -> Result<(), String> {
        self.call(Operation::CancelExit)?.outcome.map(|_| ())
    }
    pub fn begin_service_travel(
        &mut self,
        authority: Authority,
        store: SaveStore,
        camera: Camera,
    ) -> Result<PendingTravel, String> {
        self.begin_service_travel_selected(
            authority,
            store.clone(),
            camera,
            WorldSelection::ordinary(store.zone),
        )
    }
    pub fn begin_service_travel_selected(
        &mut self,
        authority: Authority,
        store: SaveStore,
        camera: Camera,
        selection: WorldSelection,
    ) -> Result<PendingTravel, String> {
        self.submit_storage(
            Operation::ServiceTravel {
                authority: Box::new(authority),
                store,
                camera,
                selection,
            },
            "NPC passage",
        )
        .map(PendingTravel)
    }
    pub fn chat(&mut self, text: String) -> Result<(), String> {
        let bytes = crate::chat::Request {
            sequence: self.snapshot.chat.next_sequence,
            text,
        }
        .encode()?;
        self.receive_chat(&bytes)
    }
    pub fn receive_chat(&mut self, bytes: &[u8]) -> Result<(), String> {
        if bytes.len() > 20 + crate::chat::MAX_TEXT {
            return Err("Chat packet too large.".into());
        }
        self.call(Operation::Chat(bytes.to_vec()))?
            .outcome
            .map(|_| ())
    }
    pub fn restore_diagnostic(&mut self, checkpoint: Checkpoint) -> Result<(), String> {
        self.call(Operation::DiagnosticRestore(Box::new(checkpoint)))?
            .outcome
            .map(|_| ())
    }
}

const TICK: Duration = Duration::from_nanos(16_666_667);
/// The longest one request waits while the world catches up with the clock.
/// Unit tests count ticks on machines of any speed and load.
const CATCH_UP: Duration = Duration::from_millis(if cfg!(test) { 60_000 } else { 100 });
/// Monotonic wall time is owned here. Catch-up is bounded to 15 ticks per wake.
struct Scheduler {
    last: Instant,
    pending: Duration,
    active: bool,
    pace: Pace,
}
/// What the world's ticks cost, for the log: the mean and the longest of
/// each ten seconds of play, a warning where the longest is over
/// [`SLOW_TICK`].
#[derive(Default)]
struct Pace {
    ticks: u32,
    total: Duration,
    longest: Duration,
}
const SLOW_TICK: Duration = Duration::from_millis(50);
impl Pace {
    fn note(&mut self, took: Duration) {
        self.ticks += 1;
        self.total += took;
        self.longest = self.longest.max(took);
        if self.ticks < 600 {
            return;
        }
        let (mean, longest) = (
            self.total.as_secs_f64() * 1e3 / f64::from(self.ticks),
            self.longest.as_secs_f64() * 1e3,
        );
        let level = if self.longest > SLOW_TICK {
            log::Level::Warn
        } else {
            log::Level::Debug
        };
        log::log!(
            level,
            "world ticks: {mean:.2} ms each, the longest {longest:.1} ms"
        );
        *self = Self::default();
    }
}
impl Scheduler {
    fn new() -> Self {
        Self {
            last: Instant::now(),
            pending: Duration::ZERO,
            active: false,
            pace: Pace::default(),
        }
    }
    fn reset(&mut self, now: Instant) {
        self.last = now;
        self.pending = Duration::ZERO;
    }
    fn wait(&self) -> Duration {
        TICK.saturating_sub(self.pending)
            .max(Duration::from_micros(100))
    }
    fn advance(&mut self, now: Instant, running: bool, host: &mut Host) {
        let elapsed = now.saturating_duration_since(self.last);
        self.last = now;
        if !running || !self.active || host.state().paused || host.state().conversation.is_open() {
            self.pending = Duration::ZERO;
            if running && self.active {
                host.advance(0.).expect("finite paused scheduler advance");
            }
            return;
        }
        self.pending += elapsed.min(TICK * 15);
        let from = Instant::now();
        for _ in 0..15 {
            if self.pending < TICK {
                break;
            }
            // Ticks this machine cannot keep up with are let go: the world
            // runs slower instead of every request waiting for all of them.
            if from.elapsed() > CATCH_UP {
                self.pending = Duration::ZERO;
                break;
            }
            // Exactly one authority tick, irrespective of renderer/request cadence.
            let began = Instant::now();
            host.advance(1. / 60.)
                .expect("constant finite scheduler tick");
            self.pace.note(began.elapsed());
            self.pending -= TICK;
        }
    }
}

#[cfg(test)]
mod tests {
    fn area_authority(scene: u64, source: u64) -> Authority {
        use world_core::area::{Actor, Binding, Definition, Role};
        let definition = Arc::new(
            Definition::new(
                Binding {
                    scene,
                    area_ordinal: 110,
                    entity_slot: 6830,
                    entity_source: source,
                    area_source: 92,
                },
                vec![Actor {
                    id: 0x106e001,
                    source_row: 1,
                    name: "Fixture actor".into(),
                    home: glam::Vec3::new(4., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                }],
            )
            .unwrap(),
        );
        Authority::new_area(
            world_core::collision::CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            scene,
            definition,
        )
        .unwrap()
    }
    fn campaign_area_authority(scene: u64, source: u64) -> Authority {
        let old = area_authority(scene, source);
        let area = old.state().area.as_ref().unwrap();
        let mut actors = area.actors().to_vec();
        actors[0].id = 0x01064006;
        let mut binding = area.binding();
        binding.area_ordinal = 100;
        Authority::new_area(
            world_core::collision::CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            scene,
            Arc::new(world_core::area::Definition::new(binding, actors).unwrap()),
        )
        .unwrap()
    }
    fn objective_authority(scene: u64, reward: u32) -> Authority {
        use world_core::area::{Actor, Definition, Role};
        let base = area_authority(scene, 91);
        let area = base.state().area.as_ref().unwrap();
        let mut actors = area.actors().to_vec();
        actors.push(Actor {
            id: 0x106e25a,
            source_row: 592,
            name: "Fixture manual".into(),
            home: glam::Vec3::new(-4., 0., 0.),
            radius: 0.3,
            height: 1.0,
            role: Role::Interactable,
        });
        let area = Arc::new(Definition::new(area.binding(), actors).unwrap());
        let plan = Arc::new(
            world_core::area_objective::Definition::new(
                &area,
                0x106e25a,
                vec![0x106e001],
                1,
                reward,
            )
            .unwrap(),
        );
        Authority::new_area_with_objective(
            world_core::collision::CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            scene,
            area,
            plan,
        )
        .unwrap()
    }
    fn rabbit_economy_authority(scene: u64, serviced: bool) -> Authority {
        use world_core::{
            area::{Actor, Definition, Role},
            area_loot::{Drop, Material},
            area_shop::Offer,
            inventory::Item,
        };
        let base = campaign_area_authority(scene, 91);
        let mut actors = base.state().area.as_ref().unwrap().actors().to_vec();
        let rabbit = actors[0].id;
        let spawn = actors[0].home + glam::Vec3::Z * 1.2;
        actors.push(Actor {
            id: 0x010642fd,
            source_row: 753,
            name: "Fixture supplier".into(),
            home: spawn + glam::Vec3::Z * 1.2,
            radius: 0.3,
            height: 1.2,
            role: Role::Interactable,
        });
        let area = Arc::new(
            Definition::new_with_spawn(
                base.state().area.as_ref().unwrap().binding(),
                actors,
                spawn,
            )
            .unwrap(),
        );
        let authority = Authority::new_area(
            world_core::collision::CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            scene,
            area.clone(),
        )
        .unwrap()
        .with_character_storage()
        .unwrap();
        if !serviced {
            return authority;
        }
        authority
            .with_area_loot(Arc::new(
                world_core::area_loot::Definition::new(
                    &area,
                    vec![Drop {
                        actor: rabbit,
                        material: Material::RabbitHide,
                        count: 2,
                    }],
                )
                .unwrap(),
            ))
            .unwrap()
            .with_area_shop(Arc::new(
                world_core::area_shop::Definition::new(
                    &area,
                    0x010642fd,
                    vec![
                        Offer {
                            item: Item::RabbitHide,
                            buy: 0,
                            sell: 20,
                        },
                        Offer {
                            item: Item::AshStaff,
                            buy: 40,
                            sell: 0,
                        },
                    ],
                )
                .unwrap(),
            ))
            .unwrap()
    }
    #[test]
    fn campaign_earned_rabbit_trade_caster_upgrade_continue_and_two_way_travel() {
        use world_core::{campaign::Campaign, inventory::Item, jobs::Job, practice::Outcome};
        let root = root();
        let source = SaveStore::new(&root, 71);
        let other = SaveStore::new(&root, 99);
        let mut game = Client::shared_with_campaign(
            rabbit_economy_authority(71, true),
            root.clone(),
            source.clone(),
            Arc::new(crate::connections::Graph::default()),
            false,
            Some(Campaign::SanDoria),
        )
        .unwrap();
        game.enter_with_starting_job(
            "RabbitMage".into(),
            Appearance::Default,
            Some(Job::WhiteMage),
        )
        .unwrap();
        let initial = game.state().unwrap();
        assert_eq!(initial.inventory.weapon, Some(Item::OnionRod));
        assert_eq!(
            world_core::weapon_timing::cycle(initial.career, initial.inventory),
            288
        );
        assert!(game
            .command(Command::SelectTarget(Some(0x01064006)))
            .unwrap());
        assert!(game.command(Command::Engage).unwrap());
        // Allow several normal attack rounds, including saved accuracy misses.
        for _ in 0..400 {
            if game.state().unwrap().practice.is_some_and(|r| !r.active()) {
                break;
            }
            game.step(Vec2::ZERO, 0., 0.1).unwrap();
        }
        assert_eq!(
            game.state().unwrap().practice.unwrap().outcome,
            Outcome::Won
        );
        assert_eq!(game.state().unwrap().inventory.count(Item::RabbitHide), 2);
        assert_eq!(game.state().unwrap().progression.wins, 1);
        let career = game.state().unwrap().career;
        assert_eq!(
            career
                .progress(
                    Job::WhiteMage,
                    world_core::job_content::rules_for(career).unwrap()
                )
                .unwrap()
                .total_xp,
            600
        );
        assert!(game
            .command(Command::SelectTarget(Some(0x010642fd)))
            .unwrap());
        assert!(game.command(Command::Interact).unwrap());
        assert!(game.command(Command::OpenShop(0x010642fd)).unwrap());
        assert!(!game
            .command(Command::BuyShop {
                actor: 0x010642fd,
                item: Item::AshStaff,
                count: 1
            })
            .unwrap());
        assert!(!game.state().unwrap().career.upgrades_enabled());
        assert!(game
            .command(Command::SellShop {
                actor: 0x010642fd,
                item: Item::RabbitHide,
                count: 2
            })
            .unwrap());
        assert!(!game
            .command(Command::SellShop {
                actor: 0x010642fd,
                item: Item::RabbitHide,
                count: 2
            })
            .unwrap());
        assert!(game
            .command(Command::BuyShop {
                actor: 0x010642fd,
                item: Item::AshStaff,
                count: 1
            })
            .unwrap());
        assert!(game.command(Command::CloseShop).unwrap());
        assert!(game
            .command(Command::EquipWeapon(Some(Item::AshStaff)))
            .unwrap());
        let health = game.state().unwrap().health;
        game.save(&source, camera()).unwrap();
        let saved = game.saved_record(&source).unwrap();
        let path = game.snapshot().save_path.clone().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[8..12], &52u32.to_le_bytes());
        drop(game);
        let mut game = Client::fixture_shared(
            rabbit_economy_authority(71, true),
            root.clone(),
            source.clone(),
        )
        .unwrap();
        game.continue_saved().unwrap();
        assert_eq!(game.state().unwrap().inventory, saved.inventory);
        assert_eq!(game.state().unwrap().career, saved.career);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        game.travel(campaign_area_authority(99, 93), other, camera())
            .unwrap();
        game.travel(rabbit_economy_authority(71, true), source.clone(), camera())
            .unwrap();
        assert_eq!(game.state().unwrap().inventory, saved.inventory);
        assert_eq!(game.state().unwrap().loot, saved.loot);
        assert_eq!(game.state().unwrap().career, saved.career);
        assert_eq!(game.state().unwrap().health, health);
        assert_eq!(game.state().unwrap().wallet.gil(), 0);
        assert_eq!(game.state().unwrap().progression.wins, 1);
        assert!(!game.command(Command::Attack).unwrap());
        drop(game);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn earned_field_loot_can_fund_a_town_upgrade_without_an_objective_or_loot_table() {
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_shop::Offer,
            campaign::Campaign,
            inventory::Item,
            jobs::Job,
            practice::Outcome,
        };
        let town = || {
            let area = Arc::new(
                Definition::new_with_spawn(
                    Binding {
                        scene: 99,
                        area_ordinal: 230,
                        entity_slot: 6950,
                        entity_source: 91,
                        area_source: 92,
                    },
                    vec![Actor {
                        id: 0x010e6080,
                        source_row: 128,
                        name: "Valeriano".into(),
                        home: glam::Vec3::new(0., 0., 1.2),
                        radius: 0.3,
                        height: 1.8,
                        role: Role::Interactable,
                    }],
                    glam::Vec3::ZERO,
                )
                .unwrap(),
            );
            Authority::new_area(
                world_core::collision::CollisionWorld::new([
                    [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                    [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
                ]),
                Vec2::ZERO,
                99,
                area.clone(),
            )
            .unwrap()
            .with_character_storage()
            .unwrap()
            .with_area_shop(Arc::new(
                world_core::area_shop::Definition::new(
                    &area,
                    0x010e6080,
                    vec![
                        Offer {
                            item: Item::RabbitHide,
                            buy: 0,
                            sell: 20,
                        },
                        Offer {
                            item: Item::AshStaff,
                            buy: 40,
                            sell: 0,
                        },
                    ],
                )
                .unwrap(),
            ))
            .unwrap()
        };
        let root = root();
        let field_store = SaveStore::new(&root, 71);
        let town_store = SaveStore::new(&root, 99);
        let mut game = Client::shared_with_campaign(
            rabbit_economy_authority(71, true),
            root.clone(),
            field_store.clone(),
            Arc::new(crate::connections::Graph::default()),
            false,
            Some(Campaign::SanDoria),
        )
        .unwrap();
        game.enter_with_starting_job("TownMage".into(), Appearance::Default, Some(Job::WhiteMage))
            .unwrap();
        assert!(game
            .command(Command::SelectTarget(Some(0x01064006)))
            .unwrap());
        assert!(game.command(Command::Engage).unwrap());
        // Allow several normal attack rounds, including saved accuracy misses.
        for _ in 0..400 {
            if game.state().unwrap().practice.is_some_and(|r| !r.active()) {
                break;
            }
            game.step(Vec2::ZERO, 0., 0.1).unwrap();
        }
        assert_eq!(
            game.state().unwrap().practice.unwrap().outcome,
            Outcome::Won
        );
        assert_eq!(game.state().unwrap().inventory.count(Item::RabbitHide), 2);
        let earned = game.state().unwrap().career;
        game.travel(town(), town_store.clone(), camera()).unwrap();
        assert!(!game.state().unwrap().area_objective.enabled());
        assert!(!game.state().unwrap().area_loot.enabled());
        assert_eq!(game.state().unwrap().career, earned);
        for command in [
            Command::SelectTarget(Some(0x010e6080)),
            Command::Interact,
            Command::OpenShop(0x010e6080),
            Command::SellShop {
                actor: 0x010e6080,
                item: Item::RabbitHide,
                count: 2,
            },
            Command::BuyShop {
                actor: 0x010e6080,
                item: Item::AshStaff,
                count: 1,
            },
            Command::CloseShop,
            Command::EquipWeapon(Some(Item::AshStaff)),
        ] {
            assert!(game.command(command).unwrap());
        }
        game.save(&town_store, camera()).unwrap();
        let saved = game.saved_record(&town_store).unwrap();
        let path = game.snapshot().save_path.clone().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(saved.wallet.gil(), 0);
        assert_eq!(saved.inventory.count(Item::RabbitHide), 0);
        assert_eq!(saved.inventory.count(Item::AshStaff), 1);
        drop(game);
        let mut game = Client::fixture_shared(town(), root.clone(), town_store.clone()).unwrap();
        game.continue_saved().unwrap();
        assert_eq!(game.state().unwrap().inventory, saved.inventory);
        assert_eq!(game.state().unwrap().career, saved.career);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        game.travel(rabbit_economy_authority(71, true), field_store, camera())
            .unwrap();
        game.travel(town(), town_store, camera()).unwrap();
        assert_eq!(game.state().unwrap().inventory, saved.inventory);
        assert_eq!(game.state().unwrap().career, saved.career);
        assert_eq!(game.state().unwrap().health, saved.health);
        assert_eq!(game.state().unwrap().wallet, saved.wallet);
        assert_eq!(game.state().unwrap().progression.wins, 1);
        drop(game);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn campaign_defeat_returns_home_atomically_after_restart_without_free_warp_or_lost_rewards() {
        use world_core::{
            area::{Binding, Definition},
            campaign::Campaign,
            inventory::Item,
            jobs::Job,
            practice::Outcome,
        };
        let home = crate::home_point::SOUTHERN_SAN_DORIA;
        let town = || {
            Authority::new_area(
                world_core::collision::CollisionWorld::new([
                    [[-130., 0., -70.], [-90., 0., -30.], [-90., 0., -70.]],
                    [[-130., 0., -70.], [-130., 0., -30.], [-90., 0., -30.]],
                ]),
                Vec2::new(-110., -49.),
                home,
                Arc::new(
                    Definition::new_with_spawn(
                        Binding {
                            scene: home,
                            area_ordinal: 230,
                            entity_slot: 6950,
                            entity_source: 91,
                            area_source: 92,
                        },
                        vec![],
                        crate::home_point::POSITION.into(),
                    )
                    .unwrap(),
                ),
            )
            .unwrap()
        };
        let root = root();
        let field_store = SaveStore::new(&root, 71);
        let town_store = SaveStore::new(&root, home);
        let mut game = Client::shared_with_campaign(
            rabbit_economy_authority(71, true),
            root.clone(),
            field_store.clone(),
            Arc::new(crate::connections::Graph::default()),
            false,
            Some(Campaign::SanDoria),
        )
        .unwrap();
        game.enter_with_starting_job("HomeMage".into(), Appearance::Default, Some(Job::WhiteMage))
            .unwrap();
        let start = crate::snapshot(game.state().unwrap(), 71, camera());
        assert!(!game.command(Command::Respawn).unwrap());
        assert_eq!(
            crate::snapshot(game.state().unwrap(), 71, camera()),
            start.clone()
        );
        assert!(game.snapshot().pending_home.is_none());
        assert!(game
            .begin_return_home(town(), town_store.clone(), camera())
            .unwrap()
            .wait(&mut game)
            .is_err());
        assert!(game
            .command(Command::SelectTarget(Some(0x01064006)))
            .unwrap());
        assert!(game.command(Command::Engage).unwrap());
        // Allow several normal attack rounds, including saved accuracy misses.
        for _ in 0..400 {
            if game.state().unwrap().practice.is_some_and(|r| !r.active()) {
                break;
            }
            game.step(Vec2::ZERO, 0., 0.1).unwrap();
        }
        assert_eq!(
            game.state().unwrap().practice.unwrap().outcome,
            Outcome::Won
        );
        assert_eq!(game.state().unwrap().inventory.count(Item::RabbitHide), 2);
        assert!(game
            .command(Command::LearnRealScroll(
                world_core::spellbook::Scroll::Cure
            ))
            .unwrap());
        assert!(game
            .command(Command::CastReal(world_core::spellbook::Spell::Cure))
            .unwrap());
        for _ in 0..160 {
            game.step(Vec2::ZERO, 0., 0.1).unwrap();
        }
        assert!(game
            .command(Command::SelectTarget(Some(0x01064006)))
            .unwrap());
        assert!(game.command(Command::Engage).unwrap());
        assert!(game.command(Command::SetAutoAttack(false)).unwrap());
        for _ in 0..1000 {
            if game.state().unwrap().health.hp == 0 {
                break;
            }
            game.step(Vec2::ZERO, 0., 0.1).unwrap();
        }
        assert_eq!(game.state().unwrap().health.hp, 0);
        assert_eq!(
            game.state().unwrap().practice.unwrap().outcome,
            Outcome::Lost
        );
        game.save(&field_store, camera()).unwrap();
        let saved = game.saved_record(&field_store).unwrap();
        assert!(saved.magic.mana < world_core::resources::caps(saved.career).mp);
        let path = game.snapshot().save_path.clone().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        drop(game);
        let mut game = Client::fixture_shared(
            rabbit_economy_authority(71, true),
            root.clone(),
            field_store.clone(),
        )
        .unwrap();
        game.continue_saved().unwrap();
        assert_eq!(game.state().unwrap().health.hp, 0);
        assert!(game.command(Command::Respawn).unwrap());
        assert_eq!(game.snapshot().pending_home, Some(home));
        let dead = crate::snapshot(game.state().unwrap(), 71, camera());
        game.step(Vec2::X, 0., 0.1).unwrap();
        assert_eq!(
            crate::snapshot(game.state().unwrap(), 71, camera()),
            dead.clone()
        );
        assert!(game
            .begin_return_home(
                rabbit_economy_authority(71, true),
                field_store.clone(),
                camera()
            )
            .unwrap()
            .wait(&mut game)
            .is_err());
        assert_eq!(
            crate::snapshot(game.state().unwrap(), 71, camera()),
            dead.clone()
        );
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        let backup = path.with_extension("preserved");
        std::fs::rename(&path, &backup).unwrap();
        std::fs::create_dir(&path).unwrap();
        assert!(game
            .begin_return_home(town(), town_store.clone(), camera())
            .unwrap()
            .wait(&mut game)
            .is_err());
        assert!(game.online());
        assert_eq!(
            crate::snapshot(game.state().unwrap(), 71, camera()),
            dead.clone()
        );
        assert_eq!(std::fs::read(&backup).unwrap(), bytes);
        std::fs::remove_dir(&path).unwrap();
        std::fs::rename(&backup, &path).unwrap();
        game.begin_return_home(town(), town_store.clone(), camera())
            .unwrap()
            .wait(&mut game)
            .unwrap();
        let state = game.state().unwrap();
        assert_eq!(
            state.player.position.to_array(),
            crate::home_point::POSITION
        );
        assert_eq!(state.health.hp, state.resource_caps().hp);
        assert_eq!(state.magic.mana, state.resource_caps().mp);
        assert_eq!(state.inventory, saved.inventory);
        assert_eq!(state.wallet, saved.wallet);
        assert_eq!(state.career, saved.career);
        assert_eq!(state.progression, saved.progression);
        assert!(state.practice.is_none());
        assert!(game.snapshot().pending_home.is_none());
        let recovered = game.saved_record(&town_store).unwrap();
        let committed = std::fs::read(&path).unwrap();
        assert!(game
            .begin_return_home(town(), town_store.clone(), camera())
            .unwrap()
            .wait(&mut game)
            .is_err());
        assert_eq!(std::fs::read(&path).unwrap(), committed);
        drop(game);
        let mut game = Client::fixture_shared(town(), root.clone(), town_store).unwrap();
        game.continue_saved().unwrap();
        assert_eq!(game.state().unwrap().inventory, recovered.inventory);
        assert_eq!(game.state().unwrap().health, recovered.health);
        assert_eq!(std::fs::read(&path).unwrap(), committed);
        // The same earned character can develop all six jobs at the town home.
        // Changing jobs never grants another kit or replenishes resources.
        let rules = world_core::job_content::rules_for(saved.career).unwrap();
        for job in Job::ALL.into_iter().filter(|job| *job != Job::WhiteMage) {
            let before = game.state().unwrap().clone();
            assert!(game.command(Command::SelectJob(job)).unwrap());
            let now = game.state().unwrap();
            assert_eq!(now.inventory.stacks, before.inventory.stacks);
            assert_eq!(now.wallet, before.wallet);
            assert_eq!(now.health.hp, before.health.hp.min(now.resource_caps().hp));
            assert_eq!(
                now.magic.mana,
                before.magic.mana.min(now.resource_caps().mp)
            );
            for tracked in Job::ALL {
                assert_eq!(
                    now.career.progress(tracked, rules).unwrap(),
                    saved.career.progress(tracked, rules).unwrap()
                );
            }
            let unchanged = crate::snapshot(now, home, camera());
            assert!(!game.command(Command::SelectJob(job)).unwrap());
            assert_eq!(
                crate::snapshot(game.state().unwrap(), home, camera()),
                unchanged.clone()
            );
        }
        assert!(game.command(Command::SelectJob(Job::WhiteMage)).unwrap());
        assert!(game
            .state()
            .unwrap()
            .career
            .knows(world_core::jobs::SpellId::new(1).unwrap()));
        if saved.inventory.weapon.is_some() {
            assert!(game
                .command(Command::EquipWeapon(saved.inventory.weapon))
                .unwrap());
        }
        let store = SaveStore::new(&root, home);
        let original = std::fs::read(&path).unwrap();
        let revision = u64::from_le_bytes(original[24..32].try_into().unwrap());
        let predecessor = path.with_extension(format!(
            "journeys.before-migration-r{revision}-{:016x}.bak",
            crate::save::fingerprint(&original)
        ));
        let deposit = Command::StorageTransfer {
            item: Item::RabbitHide,
            count: 1,
            expected: 2,
            deposit: true,
        };
        assert!(game.command(deposit).unwrap());
        assert!(!game.command(deposit).unwrap());
        let banked = crate::snapshot(game.state().unwrap(), home, camera());
        assert_eq!(banked.storage.count(Item::RabbitHide), 1);
        assert_eq!(banked.inventory.count(Item::RabbitHide), 1);
        std::fs::write(&predecessor, b"conflicting backup").unwrap();
        assert!(game.save(&store, camera()).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert_eq!(
            crate::snapshot(game.state().unwrap(), home, camera()),
            banked.clone()
        );
        std::fs::remove_file(&predecessor).unwrap();
        game.save(&store, camera()).unwrap();
        assert_eq!(std::fs::read(&predecessor).unwrap(), original);
        assert_eq!(&std::fs::read(&path).unwrap()[8..12], &52u32.to_le_bytes());
        let changed = game.saved_record(&store).unwrap();
        drop(game);
        let mut game = Client::fixture_shared(town(), root.clone(), store.clone()).unwrap();
        game.continue_saved().unwrap();
        assert_eq!(
            crate::snapshot(game.state().unwrap(), home, camera()),
            changed
        );
        game.travel(rabbit_economy_authority(71, true), field_store, camera())
            .unwrap();
        let field = crate::snapshot(game.state().unwrap(), 71, camera());
        assert!(!game.command(Command::SelectJob(Job::Warrior)).unwrap());
        assert_eq!(
            crate::snapshot(game.state().unwrap(), 71, camera()),
            field.clone()
        );
        assert_eq!(game.state().unwrap().inventory, changed.inventory);
        assert_eq!(game.state().unwrap().storage, changed.storage);
        let withdraw = Command::StorageTransfer {
            item: Item::RabbitHide,
            count: 1,
            expected: 1,
            deposit: false,
        };
        assert!(
            !game.command(withdraw).unwrap(),
            "storage unavailable in the field"
        );
        game.travel(town(), store.clone(), camera()).unwrap();
        assert_eq!(game.state().unwrap().storage.count(Item::RabbitHide), 1);
        assert!(game.command(withdraw).unwrap());
        assert!(!game.command(withdraw).unwrap());
        assert_eq!(game.state().unwrap().inventory, saved.inventory);
        assert!(game.state().unwrap().storage.enabled());
        assert_eq!(game.state().unwrap().storage.count(Item::RabbitHide), 0);
        assert_eq!(game.state().unwrap().progression, saved.progression);
        game.save(&store, camera()).unwrap();
        drop(game);
        let mut game = Client::fixture_shared(town(), root.clone(), store).unwrap();
        game.continue_saved().unwrap();
        assert!(game.state().unwrap().storage.enabled());
        assert_eq!(game.state().unwrap().storage.count(Item::RabbitHide), 0);
        assert_eq!(game.state().unwrap().inventory, saved.inventory);
        drop(game);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn campaign_rabbit_service_adoption_backs_up_exact_journal_and_grants_nothing() {
        use world_core::{campaign::Campaign, inventory::Item, jobs::Job};
        let root = root();
        let source = SaveStore::new(&root, 71);
        let mut game = Client::shared_with_campaign(
            rabbit_economy_authority(71, false),
            root.clone(),
            source.clone(),
            Arc::new(crate::connections::Graph::default()),
            false,
            Some(Campaign::SanDoria),
        )
        .unwrap();
        game.enter_with_starting_job(
            "RabbitMigrate".into(),
            Appearance::Default,
            Some(Job::Warrior),
        )
        .unwrap();
        game.save(&source, camera()).unwrap();
        let saved = game.saved_record(&source).unwrap();
        let path = game.snapshot().save_path.clone().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[8..12], &52u32.to_le_bytes());
        drop(game);
        let mut game = Client::fixture_shared(
            rabbit_economy_authority(71, true),
            root.clone(),
            source.clone(),
        )
        .unwrap();
        game.continue_saved().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        let state = game.state().unwrap();
        assert_eq!(state.inventory, saved.inventory);
        assert_eq!(state.career, saved.career);
        assert_eq!(state.progression, saved.progression);
        assert_eq!(state.inventory.count(Item::RabbitHide), 0);
        assert_eq!(state.loot.pending(), 0);
        assert_eq!(state.wallet.gil(), 0);
        assert!(state.loot.rabbit_enabled());
        game.save(&source, camera()).unwrap();
        let migrated = std::fs::read(&path).unwrap();
        assert_eq!(&migrated[8..12], &52u32.to_le_bytes());
        let backups: Vec<_> = std::fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| {
                p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .contains("before-migration")
            })
            .collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(std::fs::read(&backups[0]).unwrap(), bytes);
        drop(game);
        let mut game = Client::fixture_shared(
            rabbit_economy_authority(71, true),
            root.clone(),
            source.clone(),
        )
        .unwrap();
        game.continue_saved().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), migrated);
        assert_eq!(game.state().unwrap().inventory, saved.inventory);
        drop(game);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn older_field_profile_adopts_empty_wallet_without_writing_or_regranting() {
        let root = root();
        let store = SaveStore::new(&root, 71);
        let mut old =
            Client::fixture_shared(objective_authority(71, 75), root.clone(), store.clone())
                .unwrap();
        old.enter_with_starting_job(
            "OlderSupplies".into(),
            Appearance::Default,
            Some(world_core::jobs::Job::Warrior),
        )
        .unwrap();
        old.save(&store, camera()).unwrap();
        let before = old.saved_record(&store).unwrap();
        let path = old.snapshot().save_path.clone().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        drop(old);
        let mut game =
            Client::fixture_shared(shop_authority(71, 5), root.clone(), store.clone()).unwrap();
        game.continue_saved().unwrap();
        let after = game.state().unwrap();
        assert!(after.wallet.enabled());
        assert_eq!(after.wallet.gil(), 0);
        assert!(after.area_shop.enabled());
        assert_eq!(after.inventory, before.inventory);
        assert_eq!(after.health, before.health);
        assert_eq!(after.career, before.career);
        assert_eq!(after.progression, before.progression);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        game.save(&store, camera()).unwrap();
        assert_eq!(&std::fs::read(&path).unwrap()[8..12], &23u32.to_le_bytes());
        drop(game);
        std::fs::remove_dir_all(root).unwrap();
    }
    fn shop_authority(scene: u64, price: u32) -> Authority {
        let host = objective_authority(scene, 75);
        let def = Arc::new(
            world_core::area_shop::Definition::new(
                host.state().area.as_ref().unwrap(),
                0x106e25a,
                vec![
                    world_core::area_shop::Offer {
                        item: world_core::inventory::Item::BatWing,
                        buy: 0,
                        sell: 10,
                    },
                    world_core::area_shop::Offer {
                        item: world_core::inventory::Item::TrainingSalve,
                        buy: price,
                        sell: 0,
                    },
                ],
            )
            .unwrap(),
        );
        host.with_area_shop(def).unwrap()
    }
    #[test]
    fn supplies_worker_save_continue_two_way_travel_and_definition_failure() {
        use world_core::inventory::Item;
        let root = root();
        let source = SaveStore::new(&root, 71);
        let other = SaveStore::new(&root, 99);
        let mut authority = shop_authority(71, 5);
        let mut cp = authority.checkpoint();
        cp.position = glam::Vec3::new(-4., 0., 1.2);
        cp.loot = cp.loot.prepare_materials(0).unwrap();
        assert!(cp.inventory.add(Item::BatWing, 1));
        authority.restore(cp.clone()).unwrap();
        let mut game = Client::fixture_shared(authority, root.clone(), source.clone()).unwrap();
        game.enter_with_starting_job(
            "Supplies".into(),
            Appearance::Default,
            Some(world_core::jobs::Job::Warrior),
        )
        .unwrap();
        assert!(game.command(Command::Interact).unwrap());
        assert!(game.command(Command::OpenShop(0x106e25a)).unwrap());
        assert!(game
            .command(Command::SellShop {
                actor: 0x106e25a,
                item: Item::BatWing,
                count: 1
            })
            .unwrap());
        assert_eq!(game.state().unwrap().wallet.gil(), 10);
        assert!(game
            .travel(area_authority(99, 93), other.clone(), camera())
            .is_err());
        game.save(&source, camera()).unwrap();
        let saved = game.saved_record(&source).unwrap();
        let path = game.snapshot().save_path.clone().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[8..12], &23u32.to_le_bytes());
        assert_eq!(bytes.len(), 6056);
        drop(game);
        let mut game =
            Client::fixture_shared(shop_authority(71, 5), root.clone(), source.clone()).unwrap();
        game.continue_saved().unwrap();
        assert!(game.state().unwrap().shop.is_none());
        assert_eq!(game.state().unwrap().wallet, saved.wallet);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        game.travel(area_authority(99, 93), other.clone(), camera())
            .unwrap();
        assert_eq!(game.state().unwrap().wallet, saved.wallet);
        assert!(!game.state().unwrap().area_shop.enabled());
        let before = std::fs::read(&path).unwrap();
        assert!(game
            .travel(shop_authority(71, 6), source.clone(), camera())
            .is_err());
        assert!(game
            .travel(objective_authority(71, 75), source.clone(), camera())
            .is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        game.travel(shop_authority(71, 5), source.clone(), camera())
            .unwrap();
        assert_eq!(game.state().unwrap().wallet.gil(), 10);
        assert!(game.command(Command::Interact).unwrap());
        assert!(game.command(Command::OpenShop(0x106e25a)).unwrap());
        assert!(game
            .command(Command::BuyShop {
                actor: 0x106e25a,
                item: Item::TrainingSalve,
                count: 2
            })
            .unwrap());
        assert_eq!(game.state().unwrap().wallet.gil(), 0);
        assert_eq!(
            game.state().unwrap().inventory.count(Item::TrainingSalve),
            5
        );
        game.save(&source, camera()).unwrap();
        drop(game);
        let before = std::fs::read(&path).unwrap();
        let mut bad =
            Client::fixture_shared(shop_authority(71, 6), root.clone(), source.clone()).unwrap();
        assert!(bad.continue_saved().is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        drop(bad);
        let mut game = Client::fixture_shared(shop_authority(71, 5), root.clone(), source).unwrap();
        game.continue_saved().unwrap();
        assert_eq!(game.state().unwrap().wallet.gil(), 0);
        assert_eq!(
            game.state().unwrap().inventory.count(Item::TrainingSalve),
            5
        );
        assert_eq!(std::fs::read(&path).unwrap(), before);
        drop(game);
        std::fs::remove_dir_all(root).unwrap();
    }
    fn loot_authority(scene: u64, count: u16) -> Authority {
        let host = area_authority(scene, 91);
        let def = Arc::new(
            world_core::area_loot::Definition::new(
                host.state().area.as_ref().unwrap(),
                vec![world_core::area_loot::Drop {
                    actor: 0x106e001,
                    material: world_core::area_loot::Material::BatWing,
                    count,
                }],
            )
            .unwrap(),
        );
        host.with_area_loot(def).unwrap()
    }
    #[test]
    fn old_area_continue_adopts_loot_without_disk_write_resources_reset_or_past_drops() {
        use world_core::{inventory::Item, jobs::Job, practice::Outcome};
        let root = root();
        let store = SaveStore::new(&root, 71);
        let mut initial = area_authority(71, 91);
        let id = initial.state().npcs[0].id;
        let mut cp = initial.checkpoint();
        cp.position = initial.state().npcs[0].position + glam::Vec3::Z * 1.2;
        initial.restore(cp.clone()).unwrap();
        let mut old = Client::fixture_shared(initial, root.clone(), store.clone()).unwrap();
        old.enter_with_starting_job(
            "OldMaterialWorld".into(),
            Appearance::Default,
            Some(Job::Warrior),
        )
        .unwrap();
        assert!(old.command(Command::SelectTarget(Some(id))).unwrap());
        assert!(old.command(Command::Engage).unwrap());
        for _ in 0..120 {
            if old.state().unwrap().practice.is_some_and(|r| !r.active()) {
                break;
            }
            old.step(Vec2::ZERO, 0., 0.1).unwrap();
        }
        assert_eq!(old.state().unwrap().practice.unwrap().outcome, Outcome::Won);
        old.save(&store, camera()).unwrap();
        let saved = old.saved_record(&store).unwrap();
        let path = old.snapshot().save_path.clone().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[8..12], &21u32.to_le_bytes());
        drop(old);
        let mut fresh =
            Client::fixture_shared(loot_authority(71, 1), root.clone(), store.clone()).unwrap();
        assert_eq!(fresh.continue_saved().unwrap(), camera());
        let state = fresh.state().unwrap();
        assert_eq!(state.inventory, saved.inventory);
        assert_eq!(state.career, saved.career);
        assert_eq!(state.health, saved.health);
        assert_eq!(state.progression, saved.progression);
        assert_eq!(state.practice, saved.practice);
        assert_eq!(state.area_combat, saved.area_combat);
        assert_eq!(state.area_motion, saved.area_motion);
        assert_eq!(
            state.area_loot.identity(),
            state.area_loot_def.as_ref().unwrap().identity()
        );
        assert_eq!(
            state.loot,
            saved
                .loot
                .prepare_materials(saved.progression.wins)
                .unwrap()
        );
        assert_eq!(state.inventory.count(Item::BatWing), 0);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert!(!fresh.command(Command::Attack).unwrap());
        fresh.save(&store, camera()).unwrap();
        let upgraded = std::fs::read(&path).unwrap();
        assert_eq!(&upgraded[8..12], &22u32.to_le_bytes());
        assert_eq!(upgraded.len(), 6008);
        drop(fresh);
        let mut restarted =
            Client::fixture_shared(loot_authority(71, 1), root.clone(), store).unwrap();
        restarted.continue_saved().unwrap();
        assert_eq!(restarted.state().unwrap().inventory, saved.inventory);
        assert_eq!(restarted.state().unwrap().progression, saved.progression);
        drop(restarted);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn item_discard_worker_save_continue_and_visits_preserve_collected_materials_and_resources() {
        use world_core::{inventory::Item, jobs::Job, practice::Outcome};
        let root = root();
        let source = SaveStore::new(&root, 71);
        let other = SaveStore::new(&root, 99);
        let mut authority = loot_authority(71, 2);
        let id = authority.state().npcs[0].id;
        let mut cp = authority.checkpoint();
        cp.position = authority.state().npcs[0].position + glam::Vec3::Z * 1.2;
        assert!(cp.inventory.add(Item::BatWing, 99));
        authority.restore(cp.clone()).unwrap();
        let mut game = Client::fixture_shared(authority, root.clone(), source.clone()).unwrap();
        game.enter_with_starting_job(
            "ItemManager".into(),
            Appearance::Default,
            Some(Job::Warrior),
        )
        .unwrap();
        assert!(game.command(Command::SelectTarget(Some(id))).unwrap());
        assert!(game.command(Command::Engage).unwrap());
        for _ in 0..120 {
            if game.state().unwrap().practice.is_some_and(|r| !r.active()) {
                break;
            }
            game.step(Vec2::ZERO, 0., 0.1).unwrap();
        }
        assert_eq!(
            game.state().unwrap().practice.unwrap().outcome,
            Outcome::Won
        );
        assert_eq!(game.state().unwrap().loot.pending(), 2);
        let career = game.state().unwrap().career;
        let health = game.state().unwrap().health;
        let progress = game.state().unwrap().progression;
        assert!(game
            .command(Command::DiscardItem {
                item: Item::BatWing,
                count: 2,
                expected: 99
            })
            .unwrap());
        assert!(!game
            .command(Command::DiscardItem {
                item: Item::BatWing,
                count: 2,
                expected: 99
            })
            .unwrap());
        assert!(game.command(Command::CollectLoot).unwrap());
        assert!(game
            .command(Command::DiscardItem {
                item: Item::BatWing,
                count: 1,
                expected: 99
            })
            .unwrap());
        assert_eq!(game.state().unwrap().inventory.count(Item::BatWing), 98);
        assert_eq!(game.state().unwrap().loot.pending(), 0);
        assert_eq!(game.state().unwrap().career, career);
        assert_eq!(game.state().unwrap().health, health);
        assert_eq!(game.state().unwrap().progression, progress);
        game.save(&source, camera()).unwrap();
        let saved = game.saved_record(&source).unwrap();
        let path = game.snapshot().save_path.clone().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        drop(game);
        let mut game =
            Client::fixture_shared(loot_authority(71, 2), root.clone(), source.clone()).unwrap();
        game.continue_saved().unwrap();
        assert_eq!(game.state().unwrap().inventory, saved.inventory);
        assert_eq!(game.state().unwrap().loot, saved.loot);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        game.travel(area_authority(99, 93), other, camera())
            .unwrap();
        game.travel(loot_authority(71, 2), source, camera())
            .unwrap();
        assert_eq!(game.state().unwrap().inventory, saved.inventory);
        assert_eq!(game.state().unwrap().loot, saved.loot);
        assert_eq!(game.state().unwrap().career, career);
        assert_eq!(game.state().unwrap().health, health);
        assert_eq!(game.state().unwrap().progression, progress);
        drop(game);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn area_loot_worker_pending_save_continue_two_way_visits_and_changed_rules_are_atomic() {
        use world_core::{inventory::Item, jobs::Job, practice::Outcome};
        let root = root();
        let source = SaveStore::new(&root, 71);
        let other = SaveStore::new(&root, 99);
        let mut authority = loot_authority(71, 2);
        let id = authority.state().npcs[0].id;
        let mut cp = authority.checkpoint();
        cp.position = authority.state().npcs[0].position + glam::Vec3::Z * 1.2;
        assert!(cp.inventory.add(Item::BatWing, 99));
        authority.restore(cp.clone()).unwrap();
        let mut game = Client::fixture_shared(authority, root.clone(), source.clone()).unwrap();
        game.enter_with_starting_job(
            "MaterialCollector".into(),
            Appearance::Default,
            Some(Job::Warrior),
        )
        .unwrap();
        assert!(game.command(Command::SelectTarget(Some(id))).unwrap());
        assert!(game.command(Command::Engage).unwrap());
        for _ in 0..120 {
            if game.state().unwrap().practice.is_some_and(|r| !r.active()) {
                break;
            }
            game.step(Vec2::ZERO, 0., 0.1).unwrap();
        }
        assert_eq!(
            game.state().unwrap().practice.unwrap().outcome,
            Outcome::Won
        );
        assert_eq!(game.state().unwrap().loot.pending(), 2);
        assert_eq!(game.state().unwrap().inventory.count(Item::BatWing), 99);
        game.save(&source, camera()).unwrap();
        let saved = game.saved_record(&source).unwrap();
        let path = game.snapshot().save_path.clone().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[8..12], &22u32.to_le_bytes());
        assert_eq!(bytes.len(), 6008);
        drop(game);
        let mut game =
            Client::fixture_shared(loot_authority(71, 2), root.clone(), source.clone()).unwrap();
        game.continue_saved().unwrap();
        assert_eq!(game.state().unwrap().loot, saved.loot);
        assert_eq!(game.state().unwrap().inventory, saved.inventory);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert!(!game.command(Command::Attack).unwrap());
        assert!(!game.command(Command::CollectLoot).unwrap());
        let career = game.state().unwrap().career;
        game.travel(area_authority(99, 93), other.clone(), camera())
            .unwrap();
        assert!(!game.state().unwrap().area_loot.enabled());
        assert!(game.state().unwrap().loot.materials_enabled());
        assert_eq!(game.state().unwrap().loot, saved.loot);
        assert_eq!(game.state().unwrap().career, career);
        let before = std::fs::read(&path).unwrap();
        assert!(game
            .travel(loot_authority(71, 3), source.clone(), camera())
            .is_err());
        assert!(game
            .travel(area_authority(71, 91), source.clone(), camera())
            .is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!(game.state().unwrap().inventory, saved.inventory);
        game.travel(loot_authority(71, 2), source.clone(), camera())
            .unwrap();
        assert_eq!(game.state().unwrap().area_loot, saved.area_loot);
        assert_eq!(game.state().unwrap().loot, saved.loot);
        game.save(&source, camera()).unwrap();
        drop(game);
        let mut changed =
            Client::fixture_shared(loot_authority(71, 3), root.clone(), source.clone()).unwrap();
        let before = std::fs::read(&path).unwrap();
        assert!(changed.continue_saved().is_err());
        assert!(!changed.entry().playing);
        assert_eq!(std::fs::read(&path).unwrap(), before);
        drop(changed);
        let mut fresh =
            Client::fixture_shared(loot_authority(71, 2), root.clone(), source).unwrap();
        fresh.continue_saved().unwrap();
        assert_eq!(fresh.state().unwrap().loot, saved.loot);
        assert_eq!(fresh.state().unwrap().inventory, saved.inventory);
        drop(fresh);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn objective_worker_disk_continue_two_way_travel_and_once_only_report() {
        use world_core::{area_objective::Phase, jobs::Job};
        let root = root();
        let store = SaveStore::new(&root, 71);
        let other = SaveStore::new(&root, 99);
        let mut initial = objective_authority(71, 75);
        let mut cp = initial.checkpoint();
        cp.position = glam::Vec3::new(-4., 0., 1.2);
        initial.restore(cp.clone()).unwrap();
        let mut game = Client::fixture_shared(initial, root.clone(), store.clone()).unwrap();
        game.enter_with_starting_job(
            "FieldStudent".into(),
            Appearance::Default,
            Some(Job::Warrior),
        )
        .unwrap();
        assert!(game.command(Command::Interact).unwrap());
        assert_eq!(game.state().unwrap().area_objective.phase(), Phase::Active);
        assert!(game.command(Command::Interact).unwrap());
        game.save(&store, camera()).unwrap();
        let active = game.state().unwrap().area_objective;
        let path = game.snapshot().save_path.clone().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[8..12], &21u32.to_le_bytes());
        game.travel(area_authority(99, 93), other.clone(), camera())
            .unwrap();
        assert!(!game.state().unwrap().area_objective.enabled());
        let before = std::fs::read(&path).unwrap();
        assert!(game
            .travel(objective_authority(71, 76), store.clone(), camera())
            .is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert!(!game.state().unwrap().area_objective.enabled());
        game.travel(objective_authority(71, 75), store.clone(), camera())
            .unwrap();
        assert_eq!(game.state().unwrap().area_objective, active);
        for _ in 0..25 {
            if game.state().unwrap().player.position.x > 2.2 {
                break;
            }
            game.step(Vec2::X, 0., 0.1).unwrap();
        }
        game.step(Vec2::ZERO, 0., 0.1).unwrap();
        assert!(game
            .command(Command::SelectTarget(Some(0x106e001)))
            .unwrap());
        assert!(game.command(Command::Engage).unwrap());
        for _ in 0..120 {
            if game.state().unwrap().practice.is_some_and(|r| !r.active()) {
                break;
            }
            game.step(Vec2::ZERO, 0., 0.1).unwrap();
        }
        assert_eq!(game.state().unwrap().area_objective.phase(), Phase::Ready);
        game.save(&store, camera()).unwrap();
        let saved = game.state().unwrap().area_objective;
        drop(game);
        let mut game =
            Client::fixture_shared(objective_authority(71, 75), root.clone(), store.clone())
                .unwrap();
        game.continue_saved().unwrap();
        assert_eq!(game.state().unwrap().area_objective, saved);
        for _ in 0..25 {
            if game.state().unwrap().player.position.x < -2.5 {
                break;
            }
            game.step(Vec2::NEG_X, 0., 0.1).unwrap();
        }
        game.step(Vec2::ZERO, 0., 0.1).unwrap();
        let before = game.state().unwrap().career;
        assert!(game.command(Command::Interact).unwrap());
        assert_eq!(game.state().unwrap().area_objective.phase(), Phase::Claimed);
        let rewarded = game.state().unwrap().career;
        let rules = world_core::job_content::rules_for(rewarded).unwrap();
        assert_eq!(
            rewarded.progress(Job::Warrior, rules).unwrap().total_xp,
            before.progress(Job::Warrior, rules).unwrap().total_xp + 75
        );
        assert!(game.command(Command::Interact).unwrap());
        game.save(&store, camera()).unwrap();
        game.travel(area_authority(99, 93), other, camera())
            .unwrap();
        game.travel(objective_authority(71, 75), store.clone(), camera())
            .unwrap();
        assert_eq!(game.state().unwrap().area_objective.phase(), Phase::Claimed);
        assert!(game.command(Command::Interact).unwrap());
        assert_eq!(game.state().unwrap().career, rewarded);
        game.save(&store, camera()).unwrap();
        drop(game);
        let mut fresh =
            Client::fixture_shared(objective_authority(71, 75), root.clone(), store).unwrap();
        fresh.continue_saved().unwrap();
        assert_eq!(
            fresh.state().unwrap().area_objective.phase(),
            Phase::Claimed
        );
        assert!(fresh.command(Command::Interact).unwrap());
        assert_eq!(fresh.state().unwrap().career, rewarded);
        drop(fresh);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn area_worker_save_restart_travel_and_changed_population_keep_exact_context() {
        let root = root();
        let source = SaveStore::new(&root, 71);
        let other = SaveStore::new(&root, 99);
        let identity = area_authority(71, 91).checkpoint().area_identity;
        let other_identity = area_authority(99, 93).checkpoint().area_identity;
        let mut initial = area_authority(71, 91);
        let mut cp = initial.checkpoint();
        cp.position = glam::Vec3::new(-2., 0., 2.);
        cp.health.hp = 83;
        initial.restore(cp.clone()).unwrap();
        let mut game = Client::fixture_shared(initial, root.clone(), source.clone()).unwrap();
        game.enter("AreaExplorer".into()).unwrap();
        assert_eq!(
            game.state().unwrap().area.as_ref().unwrap().identity(),
            identity.clone()
        );
        assert_eq!(game.state().unwrap().npcs[0].id, 0x106e001);
        assert_eq!(game.state().unwrap().health.hp, 83);
        game.save(&source, camera()).unwrap();
        let old = game.state().unwrap().clone();
        let bytes = std::fs::read(game.snapshot().save_path.as_ref().unwrap()).unwrap();
        let sequence = game.next_sequence();
        assert!(game
            .travel(area_authority(99, 93), SaveStore::new(&root, 100), camera())
            .is_err());
        assert_eq!(game.next_sequence(), sequence);
        assert_eq!(game.state().unwrap().player.position, old.player.position);
        assert_eq!(
            std::fs::read(game.snapshot().save_path.as_ref().unwrap()).unwrap(),
            bytes
        );
        game.travel(area_authority(99, 93), other.clone(), camera())
            .unwrap();
        assert_eq!(
            game.state().unwrap().area.as_ref().unwrap().identity(),
            other_identity.clone()
        );
        assert_eq!(game.state().unwrap().health.hp, 83);
        assert!(game
            .travel(area_authority(71, 92), source.clone(), camera())
            .is_err());
        assert_eq!(
            game.state().unwrap().area.as_ref().unwrap().identity(),
            other_identity.clone()
        );
        game.travel(area_authority(71, 91), source.clone(), camera())
            .unwrap();
        assert_eq!(game.state().unwrap().player.position, cp.position);
        drop(game);
        let mut restarted =
            Client::fixture_shared(area_authority(71, 91), root.clone(), source.clone()).unwrap();
        assert_eq!(restarted.continue_saved().unwrap(), camera());
        assert_eq!(restarted.state().unwrap().health.hp, 83);
        assert_eq!(restarted.state().unwrap().player.position, cp.position);
        assert_eq!(
            restarted.state().unwrap().area.as_ref().unwrap().identity(),
            identity.clone()
        );
        drop(restarted);
        let mut changed =
            Client::fixture_shared(area_authority(71, 92), root.clone(), source).unwrap();
        assert!(changed.continue_saved().is_err());
        assert!(!changed.entry().playing);
        drop(changed);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn a_tail_save_from_before_rest_kept_tp_loads_and_upgrades() {
        // Tester (0.142.0-rc2): every character written by 0.141 failed with
        // "noncanonical tail save"; its TP record carries the earlier rules
        // identity.
        let root = root();
        let source = SaveStore::new(&root, 71);
        let mut game =
            Client::fixture_shared(area_authority(71, 91), root.clone(), source.clone()).unwrap();
        game.enter_with_starting_job(
            "Restless".into(),
            Appearance::Default,
            Some(world_core::jobs::Job::Monk),
        )
        .unwrap();
        game.save(&source, camera()).unwrap();
        drop(game);
        let journal = crate::journal::Store::new(
            &root,
            &crate::identity::Profile::new("Restless".into()).unwrap(),
        )
        .unwrap();
        let mut snapshot = journal.load().unwrap().unwrap().active();
        assert!(snapshot.tactical.enabled());
        snapshot.mixed = crate::mixed_native_record_tests::bound_history(&snapshot);
        let current = snapshot.encode_mixed_save().unwrap();
        let at = current.windows(4).position(|w| w == b"TPC1").unwrap();
        let v2 = b"own-starter-tp-v2:normal-melee-100:incoming-50:ws-return-landed-normal-hit-per-weapon-delay:cap3000:miss-magic-heal0:clear-rest-equip-job-death:travel-save-retain"
            .iter()
            .fold(0xcbf29ce484222325u64, |h, b| {
                (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
            });
        let mut old = current.clone();
        old[at + 8..at + 16].copy_from_slice(&v2.to_le_bytes());
        let end = old.len() - 8;
        let seal = crate::save::fingerprint(&old[..end]);
        old[end..].copy_from_slice(&seal.to_le_bytes());
        let loaded = crate::save::Snapshot::decode(&old).unwrap();
        assert_eq!(loaded, snapshot);
        // The next write carries the current rules.
        assert_eq!(loaded.encode_mixed_save().unwrap(), current);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn a_tail_save_from_before_body_size_stops_loads_and_upgrades() {
        // Pursuers stopped at 1.7 for every monster before body sizes; a
        // save written then carries that area motion rules identity.
        let root = root();
        let source = SaveStore::new(&root, 71);
        let mut game =
            Client::fixture_shared(area_authority(71, 91), root.clone(), source.clone()).unwrap();
        game.enter_with_starting_job(
            "Stopper".into(),
            Appearance::Default,
            Some(world_core::jobs::Job::Warrior),
        )
        .unwrap();
        game.save(&source, camera()).unwrap();
        drop(game);
        let journal = crate::journal::Store::new(
            &root,
            &crate::identity::Profile::new("Stopper".into()).unwrap(),
        )
        .unwrap();
        let mut snapshot = journal.load().unwrap().unwrap().active();
        snapshot.mixed = crate::mixed_native_record_tests::bound_history(&snapshot);
        let current = snapshot.encode_mixed_save().unwrap();
        let at = current.windows(4).position(|w| w == b"AMO1").unwrap();
        assert_eq!(
            current[at + 8..at + 16],
            world_core::area_motion::identity().to_le_bytes()
        );
        let v1 = world_core::area::fingerprint(b"own-area-motion-v1:explicit-engagement:no-aggro:grounded-collision:bounded-navigator17x17:2.8mps:stop1.7:home16:return-stop0.0005:home-xz-eps0.001:y0.02:return-no-teleport:recovery-waits-home:respawn-occupied-home-deferred:exact-pose-walked:no-drops");
        let mut old = current.clone();
        old[at + 8..at + 16].copy_from_slice(&v1.to_le_bytes());
        let end = old.len() - 8;
        let seal = crate::save::fingerprint(&old[..end]);
        old[end..].copy_from_slice(&seal.to_le_bytes());
        let loaded = crate::save::Snapshot::decode(&old).unwrap();
        assert_eq!(loaded, snapshot);
        // The next write carries the current rules.
        assert_eq!(loaded.encode_mixed_save().unwrap(), current);
        // An unknown identity is still refused.
        let mut forged = current.clone();
        forged[at + 8] ^= 1;
        let seal = crate::save::fingerprint(&forged[..end]);
        forged[end..].copy_from_slice(&seal.to_le_bytes());
        assert!(crate::save::Snapshot::decode(&forged).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn pursuit_worker_save_continue_and_world_visits_keep_exact_actor_motion() {
        use world_core::area_motion::Phase;
        let root = root();
        let source = SaveStore::new(&root, 71);
        let other = SaveStore::new(&root, 99);
        let mut initial = area_authority(71, 91);
        let id = initial.state().npcs[0].id;
        let mut cp = initial.checkpoint();
        cp.position = initial.state().npcs[0].position + glam::Vec3::Z * 5.;
        initial.restore(cp.clone()).unwrap();
        let mut game = Client::fixture_shared(initial, root.clone(), source.clone()).unwrap();
        game.enter_with_starting_job(
            "Pursuer".into(),
            Appearance::Default,
            Some(world_core::jobs::Job::Warrior),
        )
        .unwrap();
        if game.state().unwrap().paused {
            assert!(game.command(Command::TogglePause).unwrap());
        }
        assert!(game.command(Command::SelectTarget(Some(id))).unwrap());
        assert!(game.command(Command::Engage).unwrap());
        // The engaged monster is held until the player reaches it; then the
        // player backs off and it pursues.
        for _ in 0..40 {
            if game.state().unwrap().practice.is_some_and(|r| r.active()) {
                break;
            }
            game.step(Vec2::Y, 0., 0.1).unwrap();
        }
        assert!(game.state().unwrap().practice.is_some_and(|r| r.active()));
        for _ in 0..5 {
            game.step(Vec2::NEG_Y, 0., 0.1).unwrap();
        }
        assert!(game.command(Command::Disengage).unwrap());
        assert!(game.command(Command::TogglePause).unwrap());
        game.save(&source, camera()).unwrap();
        let saved = game.saved_record(&source).unwrap();
        assert_eq!(saved.area_motion.pose(id).unwrap().phase, Phase::Engaged);
        assert!(saved.area_motion.pose(id).unwrap().walked > 0.);
        let path = game.snapshot().save_path.clone().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[8..12], &21u32.to_le_bytes());
        drop(game);
        let mut fresh =
            Client::fixture_shared(area_authority(71, 91), root.clone(), source.clone()).unwrap();
        fresh.continue_saved().unwrap();
        assert_eq!(fresh.saved_record(&source).unwrap(), saved);
        assert_eq!(fresh.state().unwrap().area_motion, saved.area_motion);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(
            fresh.state().unwrap().npcs[0].position,
            saved.area_motion.pose(id).unwrap().position
        );
        // A completed fight is safe to travel; world-local poses/timers never become shared character state.
        for _ in 0..120 {
            if fresh.state().unwrap().practice.is_some_and(|r| !r.active()) {
                break;
            }
            fresh.command(Command::SelectTarget(Some(id))).unwrap();
            fresh.command(Command::Engage).unwrap();
            fresh.step(Vec2::ZERO, 0., 0.1).unwrap();
        }
        let local = fresh.state().unwrap().area_motion;
        fresh
            .travel(area_authority(99, 93), other, camera())
            .unwrap();
        fresh
            .travel(area_authority(71, 91), source.clone(), camera())
            .unwrap();
        assert_eq!(fresh.state().unwrap().area_motion, local);
        fresh.save(&source, camera()).unwrap();
        drop(fresh);
        let mut again =
            Client::fixture_shared(area_authority(71, 91), root.clone(), source).unwrap();
        again.continue_saved().unwrap();
        assert_eq!(again.state().unwrap().area_motion, local);
        drop(again);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn campaign_caster_combat_rewards_and_continue_travel_keep_campaign_rules() {
        use world_core::{
            campaign::Campaign,
            jobs::Job,
            practice::Outcome,
            spellbook::{Scroll, Spell},
        };
        let root = root();
        let source = SaveStore::new(&root, 71);
        let other = SaveStore::new(&root, 99);
        let mut initial = campaign_area_authority(71, 91);
        let id = initial.state().npcs[0].id;
        let mut checkpoint = initial.checkpoint();
        checkpoint.position = initial.state().npcs[0].position + glam::Vec3::Z * 1.2;
        initial.restore(checkpoint.clone()).unwrap();
        let mut game = Client::shared_with_campaign(
            initial,
            root.clone(),
            source.clone(),
            Arc::new(crate::connections::Graph::default()),
            false,
            Some(Campaign::SanDoria),
        )
        .unwrap();
        game.enter_with_starting_job(
            "CampaignMage".into(),
            Appearance::Default,
            Some(Job::BlackMage),
        )
        .unwrap();
        assert!(game
            .command(Command::LearnRealScroll(Scroll::Stone))
            .unwrap());
        assert!(game.command(Command::SelectTarget(Some(id))).unwrap());
        assert!(game.command(Command::CastReal(Spell::Stone)).unwrap());
        game.step(Vec2::ZERO, 0., 0.1).unwrap();
        assert!(game.command(Command::TogglePause).unwrap());
        game.save(&source, camera()).unwrap();
        let saved = game.saved_record(&source).unwrap();
        let path = game.snapshot().save_path.clone().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        drop(game);
        // No creation campaign flag: saved campaign is authoritative on Continue.
        let mut game = Client::fixture_shared(
            campaign_area_authority(71, 91),
            root.clone(),
            source.clone(),
        )
        .unwrap();
        game.continue_saved().unwrap();
        assert_eq!(game.state().unwrap().career, saved.career);
        assert_eq!(game.state().unwrap().real_magic, saved.real_magic);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        for _ in 0..20 {
            game.step(Vec2::ZERO, 0., 0.1).unwrap();
        }
        assert!(game.command(Command::SelectTarget(Some(id))).unwrap());
        assert!(game.command(Command::Engage).unwrap());
        // Allow several normal attack rounds, including saved accuracy misses.
        for _ in 0..400 {
            if game.state().unwrap().practice.is_some_and(|r| !r.active()) {
                break;
            }
            game.step(Vec2::ZERO, 0., 0.1).unwrap();
        }
        assert_eq!(
            game.state().unwrap().practice.unwrap().outcome,
            Outcome::Won
        );
        let career = game.state().unwrap().career;
        assert_eq!(career.campaign(), Some(Campaign::SanDoria));
        let progress = career
            .progress(
                Job::BlackMage,
                world_core::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        assert_eq!(
            (progress.level, progress.total_xp, progress.next_level_xp),
            (2, 600, Some(750)) // (The first defeat completes the first objective: 500 more.)
        );
        game.travel(campaign_area_authority(99, 93), other, camera())
            .unwrap();
        game.travel(campaign_area_authority(71, 91), source.clone(), camera())
            .unwrap();
        assert_eq!(game.state().unwrap().career, career);
        game.save(&source, camera()).unwrap();
        drop(game);
        let mut final_game = Client::fixture_shared(
            campaign_area_authority(71, 91),
            root.clone(),
            source.clone(),
        )
        .unwrap();
        final_game.continue_saved().unwrap();
        assert_eq!(final_game.state().unwrap().career, career);
        assert_eq!(
            final_game
                .state()
                .unwrap()
                .inventory
                .count(Scroll::Stone.item()),
            0
        );
        drop(final_game);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn actual_actor_stone_and_melee_worker_continue_rewards_and_world_local_respawn() {
        use world_core::{
            jobs::Job,
            practice::{Opponent, Outcome},
            spellbook::{Scroll, Spell},
        };
        let root = root();
        let source = SaveStore::new(&root, 71);
        let other = SaveStore::new(&root, 99);
        let mut initial = area_authority(71, 91);
        let mut checkpoint = initial.checkpoint();
        let id = initial.state().npcs[0].id;
        checkpoint.position = initial.state().npcs[0].position + glam::Vec3::Z * 1.2;
        initial.restore(checkpoint.clone()).unwrap();
        let mut game = Client::fixture_shared(initial, root.clone(), source.clone()).unwrap();
        game.enter_with_starting_job(
            "AreaCaster".into(),
            Appearance::Default,
            Some(Job::BlackMage),
        )
        .unwrap();
        assert!(game
            .command(Command::LearnRealScroll(Scroll::Stone))
            .unwrap());
        assert!(game.command(Command::SelectTarget(Some(id))).unwrap());
        assert!(game.command(Command::CastReal(Spell::Stone)).unwrap());
        for _ in 0..2 {
            game.step(Vec2::ZERO, 0., 0.1).unwrap();
        }
        assert!(game.command(Command::TogglePause).unwrap());
        game.save(&source, camera()).unwrap();
        let saved = game.saved_record(&source).unwrap();
        assert_eq!(saved.practice.unwrap().opponent, Opponent::Area(id));
        assert_eq!(saved.real_magic.target(), Some(Opponent::Area(id)));
        assert!(saved.real_magic.cast().is_some());
        let path = game.snapshot().save_path.clone().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[8..12], &21u32.to_le_bytes());
        drop(game);
        let mut resumed =
            Client::fixture_shared(area_authority(71, 91), root.clone(), source.clone()).unwrap();
        resumed.continue_saved().unwrap();
        assert_eq!(resumed.state().unwrap().practice, saved.practice);
        assert_eq!(resumed.state().unwrap().real_magic, saved.real_magic);
        assert_eq!(resumed.state().unwrap().auto_attack, None);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        for _ in 0..4 {
            resumed.step(Vec2::ZERO, 0., 0.1).unwrap();
        }
        assert_eq!(
            resumed.state().unwrap().practice.unwrap().enemy_hp,
            world_core::area_combat::HP - 15
        );
        assert!(resumed.command(Command::SelectTarget(Some(id))).unwrap());
        assert!(resumed.command(Command::Engage).unwrap());
        for _ in 0..120 {
            if resumed
                .state()
                .unwrap()
                .practice
                .is_some_and(|r| !r.active())
            {
                break;
            }
            resumed.step(Vec2::ZERO, 0., 0.1).unwrap();
        }
        assert_eq!(
            resumed.state().unwrap().practice.unwrap().outcome,
            Outcome::Won
        );
        assert_eq!(resumed.state().unwrap().progression.wins, 1);
        let career = resumed.state().unwrap().career;
        let recovery = resumed.state().unwrap().area_combat;
        assert!(recovery.remaining(id).unwrap() > 0);
        resumed
            .travel(area_authority(99, 93), other, camera())
            .unwrap();
        assert!(resumed.state().unwrap().area_combat.available(id));
        resumed
            .travel(area_authority(71, 91), source.clone(), camera())
            .unwrap();
        assert_eq!(resumed.state().unwrap().area_combat, recovery);
        assert_eq!(resumed.state().unwrap().career, career);
        resumed.save(&source, camera()).unwrap();
        drop(resumed);
        let mut fresh =
            Client::fixture_shared(area_authority(71, 91), root.clone(), source).unwrap();
        fresh.continue_saved().unwrap();
        assert_eq!(fresh.state().unwrap().area_combat, recovery);
        assert_eq!(fresh.state().unwrap().career, career);
        assert_eq!(fresh.state().unwrap().progression.wins, 1);
        for _ in 0..110 {
            fresh.step(Vec2::ZERO, 0., 0.1).unwrap();
        }
        assert!(fresh.state().unwrap().area_combat.available(id));
        assert_eq!(fresh.state().unwrap().progression.wins, 1);
        assert_eq!(fresh.state().unwrap().career, career);
        drop(fresh);
        std::fs::remove_dir_all(root).unwrap();
    }

    use super::*;
    use std::sync::atomic::AtomicU64;
    use world_core::{collision::CollisionWorld, journey::Journey};
    static ID: AtomicU64 = AtomicU64::new(0);
    fn root() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "ffxi-transport-{}-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&path).unwrap();
        path
    }
    fn authority() -> Authority {
        Authority::new(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
        )
        .unwrap()
    }
    fn camera() -> Camera {
        Camera {
            yaw: 0.3,
            pitch: 0.35,
            distance: 6.,
        }
    }
    fn authority_at(x: f32) -> Authority {
        Authority::new(
            CollisionWorld::new([
                [[x - 30., 0., -30.], [x + 30., 0., 30.], [x + 30., 0., -30.]],
                [[x - 30., 0., -30.], [x - 30., 0., 30.], [x + 30., 0., 30.]],
            ]),
            Vec2::new(x, 0.),
        )
        .unwrap()
    }
    #[test]
    fn new_named_profile_cannot_import_an_unbound_legacy_training_record() {
        use world_core::jobs::Job;
        let root = root();
        let store = SaveStore::new(&root, 42);
        let authored = authority();
        store
            .write(crate::snapshot(authored.state(), store.zone, camera()))
            .unwrap();
        let old = std::fs::read(&store.path).unwrap();
        let mut profile = Client::profile(root.clone()).unwrap();
        profile
            .enter_with_starting_job("Explorer".into(), Appearance::Default, Some(Job::WhiteMage))
            .unwrap();
        drop(profile);
        let mut client = Client::fixture_shared(authority(), root.clone(), store.clone()).unwrap();
        assert!(client.continue_saved().is_err());
        assert!(!client.entry().playing);
        assert_eq!(client.state().unwrap().career.main(), None);
        assert_eq!(std::fs::read(&store.path).unwrap(), old);
        client.enter(String::new()).unwrap();
        assert_eq!(client.state().unwrap().career.main(), Some(Job::WhiteMage));
        client.save(&store, camera()).unwrap();
        assert_eq!(std::fs::read(&store.path).unwrap(), old);
        drop(client);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn worker_starts_named_jobs_and_keeps_saved_career_without_regranting_scrolls() {
        use world_core::{inventory::Item, jobs::Job, spellbook::Scroll};
        for job in Job::ALL {
            let root = root();
            let store = SaveStore::new(&root, 42);
            let mut client =
                Client::fixture_shared(authority(), root.clone(), store.clone()).unwrap();
            client
                .enter_with_starting_job("Explorer".into(), Appearance::Default, Some(job))
                .unwrap();
            assert_eq!(client.state().unwrap().career.main(), Some(job));
            assert!(!client.state().unwrap().career.training_actions_allowed());
            let before = client.state().unwrap().career;
            assert!(client
                .command(Command::ChangeRole)
                .is_ok_and(|changed| !changed));
            assert_eq!(client.state().unwrap().career, before);
            if matches!(job, Job::WhiteMage | Job::BlackMage) {
                let scroll = if job == Job::WhiteMage {
                    Scroll::Cure
                } else {
                    Scroll::Stone
                };
                assert!(client.command(Command::LearnRealScroll(scroll)).unwrap());
                assert_eq!(client.state().unwrap().inventory.count(scroll.item()), 0);
                assert!(client
                    .state()
                    .unwrap()
                    .career
                    .knows(world_core::jobs::SpellId::new(scroll.spell() as u16).unwrap()));
            }
            client.save(&store, camera()).unwrap();
            let saved = client.state().unwrap().career;
            let bag = client.state().unwrap().inventory;
            let path = client.snapshot().save_path.clone().unwrap();
            let bytes = std::fs::read(&path).unwrap();
            drop(client);
            let mut client = Client::fixture_shared(authority(), root.clone(), store).unwrap();
            client.continue_saved().unwrap();
            assert_eq!(client.state().unwrap().career, saved);
            assert_eq!(client.state().unwrap().inventory, bag);
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            assert_eq!(
                client.state().unwrap().inventory.count(Item::TrainingSalve),
                3
            );
            drop(client);
            std::fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn roster_characters_keep_independent_progress_and_new_names_cannot_import_legacy() {
        use world_core::inventory::Item;
        let root = root();
        let source = SaveStore::new(&root, 42);
        let target = SaveStore::new(&root, 43);
        let mut authored = authority();
        let mut progress = authored.checkpoint();
        progress.progression.wins = 2;
        assert!(progress.inventory.remove(Item::TrainingSalve, 1));
        authored.restore(progress.clone()).unwrap();
        let mut legacy = Client::fixture(authored, root.clone(), source.clone()).unwrap();
        legacy.enter("Explorer".into()).unwrap();
        legacy.save(&source, camera()).unwrap();
        let legacy_bytes = std::fs::read(&source.path).unwrap();
        let profile_bytes = std::fs::read(root.join("character.profile")).unwrap();
        drop(legacy);
        let mut original =
            Client::fixture_shared(authority(), root.clone(), source.clone()).unwrap();
        original.continue_saved().unwrap();
        assert_eq!(original.state().unwrap().progression.wins, 2);
        original.save(&source, camera()).unwrap();
        let original_path = original.snapshot().save_path.clone().unwrap();
        let original_bytes = std::fs::read(&original_path).unwrap();
        drop(original);
        let mut second = Client::fixture_shared(authority(), root.clone(), source.clone()).unwrap();
        second
            .create_character_with_appearance("Adventurer".into(), Appearance::Alternate)
            .unwrap();
        assert!(!second.entry().playing);
        assert_eq!(second.entry().profiles.len(), 2);
        assert_eq!(second.entry().profile.as_ref().unwrap().name, "Adventurer");
        assert!(second.command(Command::TogglePause).is_err());
        assert!(second.save(&source, camera()).is_err());
        assert!(second.continue_saved().is_err());
        assert!(!second.entry().playing);
        assert_eq!(second.state().unwrap().progression.wins, 0);
        second.enter(String::new()).unwrap();
        assert_eq!(
            second.entry().profile.as_ref().unwrap().appearance,
            Appearance::Alternate
        );
        assert_eq!(
            second.state().unwrap().inventory.count(Item::TrainingSalve),
            3
        );
        assert!(second.select_character(0).is_err());
        assert!(second.create_character("Forbidden".into()).is_err());
        assert_eq!(second.entry().profile.as_ref().unwrap().name, "Adventurer");
        second.step(Vec2::X, 0., 0.1).unwrap();
        second
            .travel(authority_at(100.), target.clone(), camera())
            .unwrap();
        assert_eq!(
            second.entry().profile.as_ref().unwrap().appearance,
            Appearance::Alternate
        );
        let second_saved = second.saved_record(&target).unwrap();
        let second_path = second.snapshot().save_path.clone().unwrap();
        assert_ne!(second_path, original_path);
        assert_eq!(second_saved.progression.wins, 0);
        assert_eq!(second_saved.inventory.count(Item::TrainingSalve), 3);
        drop(second);
        let mut wrong_world =
            Client::fixture_shared(authority(), root.clone(), source.clone()).unwrap();
        assert_eq!(
            wrong_world.entry().profile.as_ref().unwrap().name,
            "Adventurer"
        );
        assert!(wrong_world.continue_saved().is_err());
        assert!(!wrong_world.entry().playing);
        drop(wrong_world);
        let mut resumed =
            Client::fixture_shared(authority_at(100.), root.clone(), target.clone()).unwrap();
        resumed.continue_saved().unwrap();
        assert_eq!(
            resumed.entry().profile.as_ref().unwrap().appearance,
            Appearance::Alternate
        );
        assert_eq!(resumed.saved_record(&target).unwrap(), second_saved);
        assert_eq!(resumed.state().unwrap().progression.wins, 0);
        drop(resumed);
        let mut chooser =
            Client::fixture_shared(authority(), root.clone(), source.clone()).unwrap();
        chooser.select_character(0).unwrap();
        chooser.continue_saved().unwrap();
        assert_eq!(
            chooser.entry().profile.as_ref().unwrap().appearance,
            Appearance::Default
        );
        assert_eq!(chooser.state().unwrap().progression.wins, 2);
        assert_eq!(
            chooser
                .state()
                .unwrap()
                .inventory
                .count(Item::TrainingSalve),
            2
        );
        assert_eq!(std::fs::read(original_path).unwrap(), original_bytes);
        assert_eq!(std::fs::read(source.path).unwrap(), legacy_bytes);
        assert_eq!(
            std::fs::read(root.join("character.profile")).unwrap(),
            profile_bytes
        );
        drop(chooser);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn shared_worker_real_combat_spending_prepared_travel_and_restart() {
        let root = root();
        let source = SaveStore::new(&root, 42);
        let target = SaveStore::new(&root, 43);
        let mut game = Client::fixture_shared(authority(), root.clone(), source.clone()).unwrap();
        game.enter("Explorer".into()).unwrap();
        assert!(game.entry().playing);
        let world = game.state().unwrap();
        let scout = world
            .npcs
            .iter()
            .find(|n| n.id == world_core::journey::SCOUT)
            .unwrap()
            .position;
        let goal = scout + glam::Vec3::X * 1.8;
        let mut navigation = world_core::navigation::Navigator::new(
            world.collision.clone(),
            world.spawn,
            world
                .npcs
                .iter()
                .filter(|n| n.id != world_core::rival::ID)
                .map(|n| world_core::collision::BodyObstacle {
                    feet: n.position,
                    radius: 0.3,
                    height: 1.8,
                })
                .collect(),
        );
        // Steering emits ordinary movement; authority still owns ground, bodies and time.
        for _ in 0..500 {
            let feet = game.state().unwrap().player.position;
            if feet.distance(goal) < 0.3 {
                break;
            }
            let point = navigation.waypoint(feet, goal).unwrap();
            let delta = point - feet;
            game.step(Vec2::Y, (-delta.x).atan2(-delta.z), 0.05)
                .unwrap();
        }
        assert!(game.state().unwrap().player.position.distance(scout) < 2.5);
        game.step(Vec2::ZERO, 0., 0.).unwrap();
        assert!(game.command(Command::Practice).unwrap());
        for _ in 0..240 {
            if !game.state().unwrap().practice.unwrap().active() {
                break;
            }
            if game.state().unwrap().practice.unwrap().cooldown == 0 {
                assert!(game.command(Command::Attack).unwrap());
            }
            game.step(Vec2::ZERO, 0., 1. / 60.).unwrap();
        }
        assert_eq!(game.state().unwrap().progression.wins, 1);
        assert!(game.state().unwrap().health.hp < 100);
        assert!(game.command(Command::UseSalve).unwrap());
        assert_eq!(
            game.state()
                .unwrap()
                .inventory
                .count(world_core::inventory::Item::TrainingSalve),
            2
        );
        game.save(&source, camera()).unwrap();
        let saved = game.saved_record(&source).unwrap();
        assert!(!source.path.exists());
        assert_ne!(game.snapshot().save_path.as_ref().unwrap(), &source.path);
        assert!(game.take_prepared().is_err());
        assert!(game.state().is_some());
        let mut prepared =
            Client::fixture_shared(authority_at(100.), root.clone(), target.clone()).unwrap();
        let destination = prepared.take_prepared().unwrap();
        assert!(prepared.state().is_none());
        assert!(prepared.take_prepared().is_err());
        let arrived = game.travel(destination, target.clone(), camera()).unwrap();
        assert!(game.entry().playing);
        assert_eq!(game.entry().profile.as_ref().unwrap().name, "Explorer");
        assert_eq!(game.state().unwrap().inventory, saved.inventory);
        assert_eq!(game.state().unwrap().progression, saved.progression);
        assert_eq!(game.state().unwrap().health, saved.health);
        assert_eq!(game.snapshot().storage.as_ref().unwrap().zone, 43);
        assert!(game.save(&source, camera()).is_err());
        game.save(&target, arrived).unwrap();
        let stored = game.saved_record(&target).unwrap();
        drop(game);
        drop(prepared);
        let mut wrong = Client::fixture_shared(authority(), root.clone(), source.clone()).unwrap();
        assert!(wrong.continue_saved().is_err());
        assert!(!wrong.entry().playing);
        let mut resumed =
            Client::fixture_shared(authority_at(100.), root.clone(), target.clone()).unwrap();
        assert_eq!(resumed.continue_saved().unwrap(), arrived);
        assert_eq!(resumed.state().unwrap().inventory, stored.inventory);
        assert_eq!(resumed.state().unwrap().progression, stored.progression);
        let path = resumed.snapshot().save_path.clone().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        wrong.enter(String::new()).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        // F9 from an explicit fresh session must read the old active world, not autosave over it.
        wrong.command(Command::TogglePause).unwrap();
        let live = wrong.state().unwrap().clone();
        assert!(wrong
            .restore_world(authority_at(200.), target.clone())
            .is_err());
        assert_eq!(wrong.state().unwrap().player.position, live.player.position);
        assert_eq!(wrong.state().unwrap().inventory, live.inventory);
        assert_eq!(wrong.snapshot().storage.as_ref().unwrap().zone, source.zone);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(
            wrong
                .restore_world(authority_at(100.), target.clone())
                .unwrap(),
            arrived
        );
        assert!(wrong.entry().playing);
        assert!(wrong.state().unwrap().paused);
        assert_eq!(wrong.state().unwrap().inventory, stored.inventory);
        assert_eq!(wrong.state().unwrap().progression, stored.progression);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        drop(wrong);
        let mut wrong = Client::fixture_shared(authority(), root.clone(), source.clone()).unwrap();
        wrong.enter(String::new()).unwrap();
        wrong.save(&source, camera()).unwrap();
        assert_eq!(
            wrong.state().unwrap().inventory,
            world_core::inventory::Bag::default()
        );
        assert_eq!(wrong.saved_record(&source).unwrap().progression.wins, 0);
        drop(wrong);
        drop(resumed);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn shared_realtime_travel_discards_old_input_lease_and_keeps_host_time() {
        let root = root();
        let source = SaveStore::new(&root, 42);
        let target = SaveStore::new(&root, 43);
        let mut game = Client::spawn_shared(authority(), root.clone(), source).unwrap();
        game.enter("Explorer".into()).unwrap();
        game.active(true).unwrap();
        let start = game.state().unwrap().player.position;
        game.command(Command::Input {
            movement: Vec2::X,
            yaw: 0.,
        })
        .unwrap();
        std::thread::sleep(Duration::from_millis(40));
        game.refresh().unwrap();
        assert!(game.state().unwrap().player.position.distance(start) > 0.);
        game.travel(authority_at(100.), target, camera()).unwrap();
        let arrived = game.state().unwrap().player.position;
        let clock = game.state().unwrap().clock.ticks();
        std::thread::sleep(Duration::from_millis(40));
        game.refresh().unwrap();
        assert_eq!(game.state().unwrap().player.position, arrived);
        assert!(!game.state().unwrap().moving);
        assert!(game.state().unwrap().clock.ticks() > clock);
        drop(game);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn shared_entry_storage_failure_revokes_gate_and_allows_retry() {
        let root = root();
        let world = SaveStore::new(&root, 42);
        let journal = crate::journal::Store::new(
            &root,
            &crate::identity::Profile::new("Explorer".into()).unwrap(),
        )
        .unwrap();
        std::fs::create_dir(journal.path()).unwrap();
        let mut client = Client::fixture_shared(authority(), root.clone(), world.clone()).unwrap();
        let before = client.state().unwrap().clock;
        assert!(client.enter("Explorer".into()).is_err());
        assert!(!client.entry().playing);
        assert!(client.entry().profile.is_some());
        assert!(client.step(Vec2::Y, 0., 1.).is_err());
        assert_eq!(client.state().unwrap().clock, before);
        assert!(client.online());
        std::fs::remove_dir(journal.path()).unwrap();
        client.enter(String::new()).unwrap();
        client.save(&world, camera()).unwrap();
        assert_eq!(journal.load().unwrap().unwrap().active().zone, 42);
        drop(client);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn job_selection_worker_gates_entry_and_persists_through_shared_restart() {
        use world_core::jobs::Job;
        let root = root();
        let store = SaveStore::new(&root, 42);
        let mut game = Client::fixture_shared(authority(), root.clone(), store.clone()).unwrap();
        let command = Command::SelectJob(Job::BlackMage);
        assert!(game.command(command).is_err());
        assert_eq!(game.next_sequence(), 0);
        game.enter("Explorer".into()).unwrap();
        assert!(!game.command(command).unwrap());
        let guide = game
            .state()
            .unwrap()
            .npcs
            .iter()
            .find(|npc| npc.id == 1) // Own Guide actor identity.
            .unwrap()
            .position;
        for _ in 0..20 {
            let feet = game.state().unwrap().player.position;
            if feet.distance(guide) < 2. {
                break;
            }
            let delta = guide - feet;
            game.step(Vec2::Y, (-delta.x).atan2(-delta.z), 0.05)
                .unwrap();
        }
        game.step(Vec2::ZERO, 0., 0.05).unwrap();
        assert!(game.state().unwrap().job_selection_blocker().is_none());
        // Mutating a client snapshot cannot grant another job or EXP.
        let mut forged = game.snapshot().clone();
        Arc::make_mut(forged.world.as_mut().unwrap()).career = world_core::jobs::Career::start(
            Job::Warrior,
            world_core::job_content::prototype().unwrap(),
        );
        assert!(game.command(command).unwrap());
        assert_eq!(game.state().unwrap().career.main(), Some(Job::BlackMage));
        let scroll = world_core::job_content::StarterScroll::Elemental;
        assert!(game.command(Command::LearnScroll(scroll)).unwrap());
        assert_eq!(game.state().unwrap().inventory.count(scroll.item()), 0);
        let selected = game.state().unwrap().career;
        let bag = game.state().unwrap().inventory;
        assert!(!game.command(Command::LearnScroll(scroll)).unwrap());
        assert_eq!(game.state().unwrap().inventory, bag);
        assert!(!game.command(command).unwrap());
        assert_eq!(game.state().unwrap().career, selected);
        game.save(&store, camera()).unwrap();
        let saved = game.saved_record(&store).unwrap();
        assert_eq!(saved.career, selected);
        let path = game.snapshot().save_path.as_ref().unwrap().clone();
        let bytes = std::fs::read(&path).unwrap();
        drop(game);
        let mut restarted =
            Client::fixture_shared(authority(), root.clone(), store.clone()).unwrap();
        assert!(!restarted.entry().playing);
        restarted.continue_saved().unwrap();
        assert_eq!(restarted.state().unwrap().career, selected);
        assert_eq!(restarted.state().unwrap().inventory, bag);
        assert!(selected.knows(scroll.spell()));
        assert!(!restarted.command(Command::LearnScroll(scroll)).unwrap());
        assert_eq!(restarted.state().unwrap().inventory, bag);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert!(restarted
            .command(Command::SelectJob(Job::WhiteMage))
            .unwrap());
        assert_eq!(
            restarted.state().unwrap().career.main(),
            Some(Job::WhiteMage)
        );
        drop(restarted);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn selected_stone_opener_survives_saved_worker_continue_without_melee_input() {
        use world_core::{
            jobs::Job,
            journey::SCOUT,
            real_magic::Event,
            spellbook::{Scroll, Spell},
        };
        let root = root();
        let store = SaveStore::new(&root, 42);
        let mut game = Client::fixture_shared(authority(), root.clone(), store.clone()).unwrap();
        game.enter_with_starting_job("Caster".into(), Appearance::Default, Some(Job::BlackMage))
            .unwrap();
        assert!(game
            .command(Command::LearnRealScroll(Scroll::Stone))
            .unwrap());
        let scout = game
            .state()
            .unwrap()
            .npcs
            .iter()
            .find(|npc| npc.id == SCOUT)
            .unwrap()
            .position;
        for _ in 0..100 {
            let delta = scout - game.state().unwrap().player.position;
            if delta.length() <= 3.5 {
                break;
            }
            game.step(Vec2::Y, (-delta.x).atan2(-delta.z), 0.1).unwrap();
        }
        game.step(Vec2::ZERO, 0., 0.1).unwrap();
        assert!(game.command(Command::SelectTarget(Some(SCOUT))).unwrap());
        assert!(game.state().unwrap().practice.is_none());
        let observer = game.clone();
        assert!(game.command(Command::CastReal(Spell::Stone)).unwrap());
        assert!(
            observer.state().unwrap().practice.is_none()
                && observer.state().unwrap().battle.entries().is_empty(),
            "snapshot cannot inherit opener or battle feedback"
        );
        assert_eq!(game.state().unwrap().auto_attack, None);
        assert_eq!(game.state().unwrap().magic.mana, 36);
        for _ in 0..2 {
            game.step(Vec2::ZERO, 0., 0.1).unwrap();
        }
        assert!(game.command(Command::TogglePause).unwrap());
        game.save(&store, camera()).unwrap();
        let saved = game.saved_record(&store).unwrap();
        assert!(saved.real_magic.cast().is_some());
        assert_eq!(saved.practice.unwrap().enemy_hp, 60);
        let path = game.snapshot().save_path.clone().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        drop(game);
        drop(observer);
        let mut resumed = Client::fixture_shared(authority(), root.clone(), store.clone()).unwrap();
        resumed.continue_saved().unwrap();
        assert_eq!(resumed.state().unwrap().selected_target, None);
        assert_eq!(resumed.state().unwrap().auto_attack, None);
        assert!(resumed.state().unwrap().battle.entries().is_empty());
        assert_eq!(resumed.state().unwrap().real_magic, saved.real_magic);
        assert_eq!(resumed.state().unwrap().practice, saved.practice);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert!(
            !resumed.state().unwrap().paused,
            "fresh Continue starts unpaused"
        );
        // Continue restores the fixed-tick cast, not the caller's fractional accumulator.
        for _ in 0..4 {
            if resumed.state().unwrap().real_magic.cast().is_none() {
                break;
            }
            resumed.step(Vec2::ZERO, 0., 0.1).unwrap();
        }
        assert_eq!(resumed.state().unwrap().real_magic.event(), Event::Hit);
        assert_eq!(resumed.state().unwrap().practice.unwrap().enemy_hp, 45);
        assert_eq!(
            resumed
                .state()
                .unwrap()
                .battle
                .entries()
                .iter()
                .filter(|entry| matches!(
                    entry.kind,
                    world_core::battle::Kind::Hit {
                        source: world_core::battle::Source::Real(Spell::Stone),
                        amount: 15,
                        ..
                    }
                ))
                .count(),
            1
        );
        assert!(!resumed
            .state()
            .unwrap()
            .battle
            .entries()
            .iter()
            .any(|entry| matches!(entry.kind, world_core::battle::Kind::Casting(_))));
        assert_eq!(resumed.state().unwrap().magic.mana, 36);
        assert_eq!(resumed.state().unwrap().progression.wins, 0);
        assert_eq!(resumed.state().unwrap().auto_attack, None);
        assert!(resumed
            .state()
            .unwrap()
            .practice
            .unwrap()
            .player_swing
            .is_none());
        drop(resumed);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn auto_attack_worker_snapshots_load_continue_and_travel_clear_session_input() {
        let root = root();
        let store = SaveStore::new(&root, 42);
        let mut game = Client::fixture_shared(authority(), root.clone(), store.clone()).unwrap();
        game.enter("AutoPilot".into()).unwrap();
        let scout = game
            .state()
            .unwrap()
            .npcs
            .iter()
            .find(|npc| npc.id == world_core::journey::SCOUT)
            .unwrap()
            .position;
        for _ in 0..100 {
            let delta = scout - game.state().unwrap().player.position;
            if delta.length() <= 1.5 {
                break;
            }
            game.step(Vec2::Y, (-delta.x).atan2(-delta.z), 0.1).unwrap();
        }
        game.step(Vec2::ZERO, 0., 0.).unwrap();
        assert!(game
            .command(Command::SelectTarget(Some(world_core::journey::SCOUT)))
            .unwrap());
        assert!(game.state().unwrap().practice.is_none());
        assert!(game.command(Command::Engage).unwrap());
        let observer = game.clone();
        for _ in 0..3 {
            game.step(Vec2::ZERO, 0., 0.1).unwrap();
        }
        assert_eq!(game.state().unwrap().practice.unwrap().enemy_hp, 40);
        assert_eq!(
            observer.state().unwrap().practice.unwrap().enemy_hp,
            60,
            "client snapshots must remain independent"
        );
        assert!(observer.state().unwrap().auto_attack.is_some());
        game.save(&store, camera()).unwrap();
        let saved = game.saved_record(&store).unwrap();
        game.load(&store).unwrap();
        assert_eq!(game.state().unwrap().auto_attack, None);
        assert_eq!(game.state().unwrap().selected_target, None);
        assert_eq!(game.state().unwrap().practice, saved.practice);
        assert!(game.command(Command::SetAutoAttack(true)).unwrap());
        // A window behind another keeps the fight engaged.
        game.active(false).unwrap();
        assert!(game.state().unwrap().auto_attack.is_some());
        game.active(true).unwrap();
        assert!(game.state().unwrap().auto_attack.is_some());
        let target = SaveStore::new(&root, 43);
        assert!(game
            .travel(authority_at(100.), target.clone(), camera())
            .is_err());
        assert!(
            game.state().unwrap().auto_attack.is_some(),
            "rejected travel must preserve live source input"
        );
        assert!(game.command(Command::Practice).unwrap());
        game.travel(authority_at(100.), target.clone(), camera())
            .unwrap();
        assert_eq!(game.state().unwrap().auto_attack, None);
        assert!(game.state().unwrap().practice.is_none());
        drop(game);
        let mut restarted =
            Client::fixture_shared(authority_at(100.), root.clone(), target).unwrap();
        restarted.continue_saved().unwrap();
        assert_eq!(restarted.state().unwrap().auto_attack, None);
        assert_eq!(restarted.state().unwrap().selected_target, None);
        drop(restarted);
        drop(observer);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn worker_entry_frame_save_restart_and_snapshot_isolation() {
        let root = root();
        let store = SaveStore::new(&root, 42);
        let mut game = Client::fixture(authority(), root.clone(), store.clone()).unwrap();
        let mut menu = game.clone();
        let before = game.state().unwrap().player.position;
        assert!(game.step(Vec2::X, 0., 0.1).is_err());
        assert_eq!(game.next_sequence(), 0);
        assert!(!store.path.exists());
        assert!(game.save(&store, camera()).is_err());
        menu.enter("Explorer".into()).unwrap();
        assert!(menu.entry().playing);
        let collision = game.state().unwrap().collision.clone();
        game.step(Vec2::X, 0., 0.1).unwrap();
        assert!(game.state().unwrap().player.position.distance(before) > 0.3);
        assert!(Arc::ptr_eq(&collision, &game.state().unwrap().collision));
        let mut forged = game.snapshot().clone();
        Arc::make_mut(forged.world.as_mut().unwrap()).journey = Journey::Complete;
        game.command(Command::CloseDialogue).unwrap();
        assert_eq!(game.state().unwrap().journey, Journey::Available);
        assert!(game
            .restore_diagnostic(Checkpoint::new(world_core::authority::CheckpointData {
                mixed: game.state().unwrap().mixed.clone(),
                thf: Default::default(),
                support_abilities: Default::default(),
                mnk_toolkit: Default::default(),
                skillchains: Default::default(),
                merit_weapon_skills: Default::default(),
                merit_weapon_skill_book: Default::default(),
                merits: Default::default(),
                general_merits: Default::default(),
                group1_merits: Default::default(),
                artifacts: Default::default(),
                weapon_skill_unlocks: Default::default(),
                area_identity: 0,
                area_combat: Default::default(),
                area_motion: Default::default(),
                area_loot: Default::default(),
                area_shop: Default::default(),
                storage: Default::default(),
                wallet: Default::default(),
                area_objective: Default::default(),
                nation_mission: Default::default(),
                other_nations: Default::default(),
                windurst_experiment: Default::default(),
                windurst_charge: Default::default(),
                warp_book: Default::default(),
                wotg: Default::default(),
                abyssea: Default::default(),
                soa: Default::default(),
                titles: Default::default(),
                claimed: Default::default(),
                crafts: Default::default(),
                fishing: Default::default(),
                angling: Default::default(),
                meal: Default::default(),
                conquest: Default::default(),
                roe: Default::default(),
                mog_room: Default::default(),
                side: Default::default(),
                acp: Default::default(),
                post75_abilities: Default::default(),
                job_kit: Default::default(),
                item_uses: Default::default(),
                dynamis: Default::default(),
                amk: Default::default(),
                asa: Default::default(),
                rov: Default::default(),
                assault: Default::default(),
                nyzul: Default::default(),
                weapon_points: Default::default(),
                magic_skills: Default::default(),
                quest_log: Default::default(),
                trust: Default::default(),
                mog_house: Default::default(),
                fire_witness: game.state().unwrap().fire_witness.clone(),
                paladin: Default::default(),
                paladin_rewards: Default::default(),
                dark_knight: Default::default(),
                dark_magic: Default::default(),
                dark_knight_rewards: Default::default(),
                ranger: Default::default(),
                ranger_rewards: Default::default(),
                samurai: Default::default(),
                samurai_rewards: Default::default(),
                pets: Default::default(),
                beastmaster: Default::default(),
                beastmaster_rewards: Default::default(),
                dragoon: Default::default(),
                dragoon_rewards: Default::default(),
                summoner: Default::default(),
                summoner_rewards: Default::default(),
                bard_rewards: Default::default(),
                ninja_shadows: Default::default(),
                ninja_runtime: Default::default(),
                blue_book: Default::default(),
                corsair_roll: Default::default(),
                dancer_state: Default::default(),
                key_items: Default::default(),
                zilart: Default::default(),
                battlefields: Default::default(),
                cop: Default::default(),
                cop_battlefields: Default::default(),
                aht: Default::default(),
                aht_battlefields: Default::default(),
                scholar_state: Default::default(),
                summoner_wards: Default::default(),
                puppetmaster: Default::default(),
                puppetmaster_rewards: Default::default(),
                puppetmaster_effects: Default::default(),
                puppetmaster_triggers: Default::default(),
                puppetmaster_feedback: Default::default(),
                puppetmaster_circuits: Default::default(),
                puppetmaster_damage: Default::default(),
                puppetmaster_toolkit: Default::default(),
                puppetmaster_trial: Default::default(),
                puppetmaster_witness: Default::default(),
                puppetmaster_instance: Default::default(),
                puppetmaster_trial_effects: Default::default(),
                puppetmaster_trial_runtime: Default::default(),
                puppetmaster_stringing: Default::default(),
                puppetmaster_auxiliary: Default::default(),
                puppetmaster_gear_effects: Default::default(),
                bard_knowledge: Default::default(),
                bard_runtime: Default::default(),
                bard_effects: Default::default(),
                bard_tempo: Default::default(),
                ambient: Default::default(),
                pet_effects: Default::default(),
                royal_mission: Default::default(),
                stars: Default::default(),
                qubia_challenge: Default::default(),
                horlais_challenge: Default::default(),
                castle_zvahl_challenge: Default::default(),
                steal: Default::default(),
                steal_claims: Default::default(),
                special: Default::default(),
                maat: Default::default(),
                item_use: Default::default(),
                medicine: Default::default(),
                projectile: Default::default(),
                ranged_weapon_skill: Default::default(),
                party_abilities: Default::default(),
                enmity: Default::default(),
                weapon_skills: Default::default(),
                weapon_skill_effects: Default::default(),
                kazham: Default::default(),
                rank_seven: Default::default(),
                marauder: Default::default(),
                secret_weapon: Default::default(),
                afflictions: Default::default(),
                field_magic: Default::default(),
                finale: Default::default(),
                fountain: Default::default(),
                lightbringer: Default::default(),
                quests: Default::default(),
                limit_break: Default::default(),
                battle_group: Default::default(),
                battle_magic: Default::default(),
                party_battle: Default::default(),
                position: before,
                motion: Default::default(),
                heading: 0.,
                walked: 0.,
                journey: Journey::Complete,
                clock: game.state().unwrap().clock,
                inventory: game.state().unwrap().inventory,
                progression: game.state().unwrap().progression,
                career: game.state().unwrap().career,
                magic: game.state().unwrap().magic,
                real_magic: game.state().unwrap().real_magic,
                tactical: game.state().unwrap().tactical,
                sword_study: game.state().unwrap().sword_study,
                staff_study: game.state().unwrap().staff_study,
                dagger_study: game.state().unwrap().dagger_study,
                hand_study: game.state().unwrap().hand_study,
                poison: game.state().unwrap().poison,
                loot: game.state().unwrap().loot,
                role: game.state().unwrap().role,
                health: game.state().unwrap().health,
                brace: game.state().unwrap().brace,
                rival: game.state().unwrap().rival.map(|r| r.record),
                practice: None,
            }))
            .is_err());
        let sequence = game.next_sequence();
        let time = game.state().unwrap().clock;
        assert!(game.step(Vec2::X, 0., f32::NAN).is_err());
        assert_eq!(game.next_sequence(), sequence);
        assert_eq!(game.state().unwrap().clock, time);
        game.save(&store, camera()).unwrap();
        let saved = store.read().unwrap();
        let alive = game.connection.alive.clone();
        drop(game);
        assert!(alive.load(Ordering::Acquire));
        drop(menu);
        assert!(
            !alive.load(Ordering::Acquire),
            "last endpoint did not join worker"
        );
        let mut restarted = Client::fixture(authority(), root.clone(), store.clone()).unwrap();
        assert_eq!(restarted.entry().profile.as_ref().unwrap().name, "Explorer");
        assert!(!restarted.entry().playing);
        assert!(restarted.load(&store).is_err());
        assert_eq!(restarted.continue_saved().unwrap(), camera());
        assert!(restarted.entry().playing);
        assert_eq!(
            restarted.state().unwrap().player.position.to_array(),
            saved.position
        );
        assert_eq!(restarted.state().unwrap().clock, saved.clock);
        assert_eq!(restarted.state().unwrap().health, saved.health);
        assert_eq!(restarted.state().unwrap().inventory, saved.inventory);
        assert_eq!(
            restarted.state().unwrap().rival.map(|r| r.record),
            saved.rival
        );
        assert_eq!(restarted.state().unwrap().practice, saved.practice);
        assert!(restarted.continue_saved().is_err());
        assert_eq!(store.read().unwrap(), saved);
        drop(restarted);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn continue_failure_keeps_menu_gate_world_and_records_then_accepts_dead_save() {
        let root = root();
        let store = SaveStore::new(&root, 42);
        let mut initial = Client::fixture(authority(), root.clone(), store.clone()).unwrap();
        assert!(initial.continue_saved().is_err());
        assert!(!initial.entry().playing);
        assert!(!root.join("character.profile").exists());
        initial.enter("Explorer".into()).unwrap();
        initial.step(Vec2::X, 0., 0.1).unwrap();
        initial.save(&store, camera()).unwrap();
        let good = store.read().unwrap();
        let profile = std::fs::read(root.join("character.profile")).unwrap();
        drop(initial);
        let mut menu = Client::fixture(authority(), root.clone(), store.clone()).unwrap();
        let start = menu.state().unwrap().player.position;
        let clock = menu.state().unwrap().clock;
        std::fs::remove_file(&store.path).unwrap();
        assert!(menu.continue_saved().is_err());
        assert!(!menu.entry().playing && menu.online());
        std::fs::write(&store.path, b"broken journey").unwrap();
        assert!(menu.continue_saved().is_err());
        assert_eq!(std::fs::read(&store.path).unwrap(), b"broken journey");
        assert!(menu
            .entry()
            .error
            .as_ref()
            .unwrap()
            .contains("Continue failed"));
        let mut bad = good.clone();
        bad.position[1] += 3.;
        store.write(bad.clone()).unwrap();
        assert!(
            menu.continue_saved().is_err(),
            "geometry invalid despite valid checksum"
        );
        assert_eq!(store.read().unwrap(), bad);
        assert!(!menu.entry().playing);
        assert_eq!(menu.state().unwrap().player.position, start);
        assert_eq!(menu.state().unwrap().clock, clock);
        assert_eq!(menu.next_sequence(), 0);
        assert!(
            menu.command(Command::Respawn).is_err(),
            "failed continuation opened gate"
        );
        assert_eq!(
            std::fs::read(root.join("character.profile")).unwrap(),
            profile
        );
        let mut dead = good;
        dead.health.hp = 0;
        store.write(dead.clone()).unwrap();
        assert_eq!(menu.continue_saved().unwrap(), camera());
        assert!(menu.entry().playing);
        assert!(menu.entry().error.is_none());
        assert_eq!(menu.state().unwrap().health.hp, 0);
        assert_eq!(menu.state().unwrap().clock, dead.clock);
        assert_eq!(
            menu.state().unwrap().player.position.to_array(),
            dead.position
        );
        assert_eq!(store.read().unwrap(), dead);
        menu.command(Command::Respawn).unwrap();
        assert_eq!(menu.state().unwrap().health.hp, 100);
        drop(menu);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn replay_failure_and_profile_write_error_preserve_state_and_connection() {
        let root = root();
        let mut game =
            Client::fixture(authority(), root.clone(), SaveStore::new(&root, 42)).unwrap();
        game.enter("Explorer".into()).unwrap();
        let packet = Request {
            sequence: 0,
            command: Command::TogglePause,
        }
        .encode()
        .unwrap();
        game.receive(&packet).unwrap();
        assert!(game.state().unwrap().paused);
        assert!(game.receive(&packet).is_err());
        assert!(game.state().unwrap().paused);
        assert!(game.online());
        let mut bad = packet;
        bad[9] = 99;
        assert!(game.receive(&bad).is_err());
        assert_eq!(game.next_sequence(), 1);
        assert!(game.state().unwrap().paused);
        drop(game);
        let blocker = root.join("blocker");
        std::fs::write(&blocker, b"preserve").unwrap();
        let mut profile = Client::profile(blocker.clone()).unwrap();
        assert!(profile.enter("Explorer".into()).is_err());
        assert!(!profile.entry().playing);
        assert!(profile.entry().profile.is_none());
        assert!(profile.entry().error.is_some());
        assert!(profile.online());
        assert_eq!(std::fs::read(&blocker).unwrap(), b"preserve");
        drop(profile);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn scheduler_owns_time_caps_backlog_and_resets_inactive_gaps() {
        let mut host = Host::diagnostic(authority());
        let mut scheduler = Scheduler::new();
        let start = scheduler.last;
        scheduler.active = true;
        let ticks = host.state().clock.ticks();
        scheduler.advance(start + TICK * 3, true, &mut host);
        assert_eq!(host.state().clock.ticks(), ticks + 3);
        scheduler.advance(start + Duration::from_secs(100), true, &mut host);
        assert_eq!(host.state().clock.ticks(), ticks + 18);
        scheduler.advance(start + Duration::from_secs(200), false, &mut host);
        assert_eq!(host.state().clock.ticks(), ticks + 18);
        scheduler.advance(start + Duration::from_secs(200) + TICK, true, &mut host);
        assert_eq!(host.state().clock.ticks(), ticks + 19);
        host.receive(
            &Request {
                sequence: host.next_sequence(),
                command: Command::Input {
                    movement: Vec2::X,
                    yaw: 0.,
                },
            }
            .encode()
            .unwrap(),
        )
        .unwrap();
        scheduler.advance(start + Duration::from_secs(200) + TICK * 2, true, &mut host);
        assert!(host.state().moving);
        host.receive(
            &Request {
                sequence: host.next_sequence(),
                command: Command::TogglePause,
            }
            .encode()
            .unwrap(),
        )
        .unwrap();
        scheduler.advance(start + Duration::from_secs(200) + TICK * 3, true, &mut host);
        assert!(!host.state().moving);
        assert_eq!(host.state().clock.ticks(), ticks + 20);
    }
    /// A host that stops says why: the player's report carries it.
    #[test]
    fn a_host_that_stops_says_why() {
        let root = root();
        let store = SaveStore::new(&root, 42);
        let mut client = Client::spawn(authority(), root.clone(), store).unwrap();
        let (release, gate) = mpsc::channel::<()>();
        drop(release);
        let error = client
            .call(Operation::Gated(Box::new(Operation::Inspect), gate))
            .err()
            .unwrap();
        assert!(error.contains("The world stopped: "), "{error}");
        assert!(error.contains("RecvError"), "{error}");
        assert!(error.contains("transport.rs:"), "{error}");
        let after = client.refresh().unwrap_err();
        assert!(after.contains("host connection unavailable"), "{after}");
        assert!(after.contains("RecvError"), "{after}");
        drop(client);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn movement_lease_expiry_and_an_inactive_window_preserve_explicit_auto_attack() {
        let root = root();
        let store = SaveStore::new(&root, 42);
        let mut authored = authority();
        let mut checkpoint = authored.checkpoint();
        let scout = authored
            .state()
            .npcs
            .iter()
            .find(|npc| npc.id == world_core::journey::SCOUT)
            .unwrap()
            .position;
        checkpoint.position = scout + glam::Vec3::Z;
        authored.restore(checkpoint.clone()).unwrap();
        let mut client = Client::spawn(authored, root.clone(), store).unwrap();
        client.enter("AutoPilot".into()).unwrap();
        client.active(true).unwrap();
        client.frame(Vec2::ZERO, 0.).unwrap();
        client
            .command(Command::SelectTarget(Some(world_core::journey::SCOUT)))
            .unwrap();
        assert!(client.command(Command::Engage).unwrap());
        let start = client.state().unwrap().clock.ticks();
        // No frame refreshes: simulate a client rendering/capture stall while
        // the independent host continues its fight beyond the movement lease.
        thread::sleep(Duration::from_millis(350));
        client.refresh().unwrap();
        let state = client.state().unwrap();
        assert!(state.clock.ticks() >= start + 16);
        assert_eq!(
            state.auto_attack,
            Some(world_core::practice::Opponent::Scout)
        );
        assert!(state.practice.unwrap().enemy_hp < 60);
        assert!(!state.moving);
        client.active(false).unwrap();
        assert!(client.state().unwrap().auto_attack.is_some());
        let frozen = client.state().unwrap().clock;
        thread::sleep(Duration::from_millis(60));
        client.refresh().unwrap();
        assert_eq!(client.state().unwrap().clock, frozen);
        // Back in front, the fight is still engaged.
        client.active(true).unwrap();
        assert!(client.state().unwrap().auto_attack.is_some());
        drop(client);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn runtime_advances_without_frames_expires_input_and_freezes_when_inactive() {
        let root = root();
        let store = SaveStore::new(&root, 42);
        let mut client = Client::spawn(authority(), root.clone(), store).unwrap();
        client.active(true).unwrap();
        let start = client.state().unwrap().clock;
        thread::sleep(Duration::from_millis(40));
        client.refresh().unwrap();
        assert_eq!(client.state().unwrap().clock, start, "entry gate advanced");
        client.enter("Explorer".into()).unwrap();
        assert!(client.step(Vec2::X, 0., 100.).is_err());
        assert_eq!(client.next_sequence(), 0);
        let position = client.state().unwrap().player.position;
        client.frame(Vec2::X, 0.).unwrap();
        thread::sleep(Duration::from_millis(100));
        client.refresh().unwrap();
        assert!(client.state().unwrap().clock.ticks() >= start.ticks() + 3);
        assert!(client.state().unwrap().player.position.distance(position) > 0.1);
        thread::sleep(Duration::from_millis(250));
        client.refresh().unwrap();
        let stopped = client.state().unwrap().player.position;
        let clock = client.state().unwrap().clock;
        thread::sleep(Duration::from_millis(60));
        client.refresh().unwrap();
        assert_eq!(client.state().unwrap().player.position, stopped);
        assert!(client.state().unwrap().clock.ticks() > clock.ticks());
        client.active(false).unwrap();
        let frozen = client.state().unwrap().clock;
        thread::sleep(Duration::from_millis(60));
        client.refresh().unwrap();
        assert_eq!(client.state().unwrap().clock, frozen);
        client.active(true).unwrap();
        let resumed = client.state().unwrap().clock;
        assert_eq!(resumed, frozen, "activation caught up inactive time");
        thread::sleep(Duration::from_millis(60));
        client.refresh().unwrap();
        assert!(client.state().unwrap().clock.ticks() > resumed.ticks());
        assert_eq!(
            client.state().unwrap().player.position,
            stopped,
            "stale movement resumed"
        );
        client.command(Command::TogglePause).unwrap();
        let paused = client.state().unwrap().clock;
        thread::sleep(Duration::from_millis(60));
        client.refresh().unwrap();
        assert_eq!(client.state().unwrap().clock, paused);
        drop(client);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn chat_requires_entry_uses_host_name_rejects_replay_and_is_ephemeral() {
        let root = root();
        let store = SaveStore::new(&root, 42);
        let mut client = Client::fixture(authority(), root.clone(), store.clone()).unwrap();
        assert!(client.chat("Before entry".into()).is_err());
        assert_eq!(client.snapshot().chat.next_sequence, 0);
        client.enter("Explorer".into()).unwrap();
        let peer = client.clone();
        let packet = crate::chat::Request {
            sequence: 0,
            text: "Hello, 世界!".into(),
        }
        .encode()
        .unwrap();
        let before = client.state().unwrap().player.position;
        let time = client.state().unwrap().clock;
        client.receive_chat(&packet).unwrap();
        assert!(client.receive_chat(&packet).is_err());
        assert_eq!(client.snapshot().chat.messages.len(), 1);
        assert_eq!(client.snapshot().chat.messages[0].author, "Explorer");
        assert!(peer.snapshot().chat.messages.is_empty());
        assert_eq!(client.state().unwrap().player.position, before);
        assert_eq!(client.state().unwrap().clock, time);
        assert_eq!(client.next_sequence(), 0);
        let log = client.snapshot().chat.clone();
        client.step(Vec2::ZERO, 0., 0.).unwrap();
        assert!(Arc::ptr_eq(&log, &client.snapshot().chat));
        let mut forged = log.clone();
        Arc::make_mut(&mut forged).messages[0].author = "Spoof".into();
        client.chat("Still Explorer".into()).unwrap();
        assert_eq!(client.snapshot().chat.messages[1].author, "Explorer");
        drop(peer);
        drop(client);
        let restarted = Client::fixture(authority(), root.clone(), store).unwrap();
        assert!(restarted.snapshot().chat.messages.is_empty());
        assert!(!restarted.entry().playing);
        drop(restarted);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn session_rules_reach_the_host_clamped_and_never_reach_a_save() {
        // re754: the client hands the host gameplay rates; the host clamps
        // them, and they never reach a save or a checkpoint.
        let root = root();
        let store = SaveStore::new(&root, 42);
        let mut client = Client::diagnostic(authority()).unwrap();
        assert!(client.state().unwrap().session_rules.is_default());
        client.save(&store, camera()).unwrap();
        let plain = std::fs::read(&store.path).unwrap();
        client
            .set_session_rules(
                world_core::session_rules::Rules::new(5000, 200, 300, 150, 9999, 50, 9999)
                    .with_hp(9999, 0),
            )
            .unwrap();
        let rules = client.state().unwrap().session_rules;
        assert_eq!(
            (
                rules.experience_percent(),
                rules.movement_percent(),
                rules.respawn_percent(),
                rules.skill_up_percent()
            ),
            (1000, 200, 50, 1000)
        );
        // re809: the HP rates clamp to 0.25x..5x.
        assert_eq!((rules.enemy_hp_percent(), rules.nm_hp_percent()), (500, 25));
        client.save(&store, camera()).unwrap();
        assert_eq!(std::fs::read(&store.path).unwrap(), plain);
        drop(client);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn save_submission_never_waits_for_another_clients_inflight_request() {
        let root = root();
        let store = SaveStore::new(&root, 42);
        let mut client = Client::diagnostic(authority()).unwrap();
        let peer = client.clone();
        let serial = peer.connection.serial.lock().unwrap();
        let error = client.begin_save(&store, camera()).err().unwrap();
        assert!(error.contains("Save was not submitted"));
        assert!(client.online());
        assert!(!store.path.exists());
        drop(serial);
        client.save(&store, camera()).unwrap();
        drop(peer);
        drop(client);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn pending_save_survives_gameplay_deadline_and_confirms_exact_commit_once() {
        let root = root();
        let store = SaveStore::new(&root, 42);
        let mut client = Client::fixture_shared(authority(), root.clone(), store.clone()).unwrap();
        client.enter("Explorer".into()).unwrap();
        client.command(Command::TogglePause).unwrap();
        shorten_gameplay_deadline(&client);
        let before = crate::snapshot(client.state().unwrap(), 42, camera());
        let sequence = client.next_sequence();
        let mut peer = client.clone();
        let (release, gate) = mpsc::channel();
        let mut pending = client
            .submit_save(Operation::GatedSave(store.clone(), camera(), gate))
            .unwrap();
        outlive_gameplay_deadline(&pending.0, &client);
        for _ in 0..8 {
            assert!(pending.poll(&mut client).is_none());
            assert!(pending.0.started.elapsed() > client.connection.reply_timeout());
            assert!(client.online() && peer.online());
            assert_eq!(
                crate::snapshot(client.state().unwrap(), 42, camera()),
                before.clone()
            );
            assert_eq!(client.next_sequence(), sequence);
            assert!(client.begin_save(&store, camera()).is_err());
            assert!(peer.command(Command::TogglePause).is_err());
            assert!(peer.load(&store).is_err());
        }
        assert!(!client.snapshot().save_path.as_ref().unwrap().exists());
        // The deadline is proven outlived; later calls only wait for the worker.
        restore_harness_deadline(&client);
        release.send(()).unwrap();
        settle(|| pending.poll(&mut client)).unwrap();
        assert_eq!(client.saved_record(&store).unwrap(), before.clone());
        assert_eq!(client.next_sequence(), sequence);
        assert!(pending.poll(&mut client).unwrap().is_err());
        peer.refresh().unwrap();
        assert_eq!(peer.state().unwrap().paused, client.state().unwrap().paused);
        drop(pending);
        drop(peer);
        drop(client);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn confirmed_save_failure_can_retry_but_unconfirmed_timeout_cannot() {
        let root = root();
        let mut client = Client::diagnostic(authority()).unwrap();
        let parent = root.join("blocked");
        std::fs::write(&parent, b"preserve").unwrap();
        let store = SaveStore::new(&parent, 42);
        assert!(client.save(&store, camera()).is_err());
        assert!(client.online());
        assert_eq!(std::fs::read(&parent).unwrap(), b"preserve");
        std::fs::remove_file(&parent).unwrap();
        client.save(&store, camera()).unwrap();
        let before = store.read().unwrap();
        let (release, gate) = mpsc::channel();
        let mut pending = client
            .submit_save(Operation::GatedSave(store.clone(), camera(), gate))
            .unwrap();
        pending.0.started = Instant::now() - STORAGE_REPLY_TIMEOUT;
        let error = pending.poll(&mut client).unwrap().unwrap_err();
        assert!(error.contains("outcome unknown"));
        assert!(!client.online());
        assert!(client.save(&store, camera()).is_err());
        release.send(()).unwrap();
        drop(pending);
        drop(client); // joins the original request; never resubmits it
        assert_eq!(store.read().unwrap(), before);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn abandoning_pending_save_disables_shared_connection_even_if_it_commits() {
        let root = root();
        let store = SaveStore::new(&root, 42);
        let mut client = Client::diagnostic(authority()).unwrap();
        let mut peer = client.clone();
        let (release, gate) = mpsc::channel();
        let pending = client
            .submit_save(Operation::GatedSave(store.clone(), camera(), gate))
            .unwrap();
        drop(pending);
        assert!(!client.online() && !peer.online());
        assert!(peer.command(Command::TogglePause).is_err());
        release.send(()).unwrap();
        drop(peer);
        drop(client);
        assert_eq!(store.read().unwrap().zone, 42);
        std::fs::remove_dir_all(root).unwrap();
    }
    /// re881: the gameplay deadline the pending-storage tests outlive. They
    /// shorten the connection's real deadline to this, wait until the pending
    /// reply is provably older than it (a sleep only ever overshoots), and
    /// assert that on every poll. Afterwards they restore
    /// `HARNESS_REPLY_TIMEOUT`, because the ordinary calls that follow
    /// (refresh, saved record, entry) prove nothing about deadlines and only
    /// have to wait for a worker that a loaded machine may schedule late.
    const TEST_GAMEPLAY_DEADLINE: Duration = Duration::from_millis(10);
    pub(super) const HARNESS_REPLY_TIMEOUT: Duration = Duration::from_secs(60);
    fn shorten_gameplay_deadline(client: &Client) {
        client.connection.set_reply_timeout(TEST_GAMEPLAY_DEADLINE);
    }
    fn outlive_gameplay_deadline(pending: &PendingReply, client: &Client) {
        let deadline = client.connection.reply_timeout();
        assert_eq!(deadline, TEST_GAMEPLAY_DEADLINE);
        while pending.started.elapsed() <= deadline * 4 {
            thread::sleep(Duration::from_millis(5));
        }
    }
    fn restore_harness_deadline(client: &Client) {
        client.connection.set_reply_timeout(HARNESS_REPLY_TIMEOUT);
    }
    #[test]
    fn product_deadlines_outlast_a_slow_moment_and_tests_start_at_the_harness_wait() {
        // The product values, asserted logically rather than waited on.
        assert_eq!(GAMEPLAY_REPLY_TIMEOUT, Duration::from_secs(30));
        assert_eq!(STARTUP_TIMEOUT, Duration::from_secs(2));
        assert!(GAMEPLAY_REPLY_TIMEOUT <= STORAGE_REPLY_TIMEOUT);
        let client = Client::diagnostic(authority()).unwrap();
        assert_eq!(client.connection.reply_timeout(), HARNESS_REPLY_TIMEOUT);
        assert!(HARNESS_REPLY_TIMEOUT > STORAGE_REPLY_TIMEOUT);
    }
    /// Polls a pending storage reply until it settles. There is deliberately
    /// no wall-clock bound here: a pending reply settles by itself, as an
    /// "outcome unknown" error, at `STORAGE_REPLY_TIMEOUT`, so a lost or
    /// wrong receipt still fails the caller's assertion, while a loaded
    /// machine that takes over 2 s to write the save no longer does.
    fn settle<T>(mut poll: impl FnMut() -> Option<T>) -> T {
        loop {
            if let Some(result) = poll() {
                return result;
            }
            thread::sleep(Duration::from_millis(1));
        }
    }
    fn await_travel(pending: &mut PendingTravel, client: &mut Client) -> Result<Camera, String> {
        settle(|| pending.poll(client))
    }
    #[test]
    fn pending_travel_retains_source_past_gameplay_deadline_and_confirms_arrival_once() {
        let root = root();
        let source = SaveStore::new(&root, 42);
        let target = SaveStore::new(&root, 43);
        let mut client = Client::fixture_shared(authority(), root.clone(), source.clone()).unwrap();
        client.enter("Explorer".into()).unwrap();
        client.command(Command::TogglePause).unwrap();
        client.save(&source, camera()).unwrap();
        shorten_gameplay_deadline(&client);
        let before = crate::snapshot(client.state().unwrap(), 42, camera());
        let path = client.snapshot().save_path.clone().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let sequence = client.next_sequence();
        let mut peer = client.clone();
        let (release, gate) = mpsc::channel();
        let mut pending = PendingTravel(
            client
                .submit_storage(
                    Operation::GatedTravel(
                        Box::new(authority_at(100.)),
                        target.clone(),
                        camera(),
                        gate,
                    ),
                    "Travel",
                )
                .unwrap(),
        );
        outlive_gameplay_deadline(&pending.0, &client);
        for _ in 0..8 {
            assert!(pending.poll(&mut client).is_none());
            assert!(pending.0.started.elapsed() > client.connection.reply_timeout());
            assert_eq!(
                crate::snapshot(client.state().unwrap(), 42, camera()),
                before.clone()
            );
            assert_eq!(client.snapshot().storage.as_ref().unwrap().zone, 42);
            assert_eq!(client.next_sequence(), sequence);
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            assert!(client.online() && peer.online());
            assert!(peer.begin_save(&source, camera()).is_err());
            assert!(peer
                .begin_travel(authority_at(100.), target.clone(), camera())
                .is_err());
            assert!(peer
                .begin_restore_world(authority_at(100.), target.clone())
                .is_err());
            assert!(peer.cancel_exit().is_err());
            assert!(peer.command(Command::TogglePause).is_err());
        }
        // The deadline is proven outlived; later calls only wait for the worker.
        restore_harness_deadline(&client);
        release.send(()).unwrap();
        let arrival = await_travel(&mut pending, &mut client).unwrap();
        assert_eq!(
            arrival,
            Camera {
                yaw: 0.,
                ..camera()
            }
        );
        assert_eq!(client.snapshot().storage.as_ref().unwrap().zone, 43);
        assert!(client.state().unwrap().player.position.x > 90.);
        assert_eq!(client.state().unwrap().health, before.health);
        assert_eq!(client.state().unwrap().inventory, before.inventory);
        assert!(client.state().unwrap().paused);
        assert!(pending.poll(&mut client).unwrap().is_err());
        let journal =
            crate::journal::Store::new(&root, client.entry().profile.as_ref().unwrap()).unwrap();
        let committed = journal.load().unwrap().unwrap();
        assert_eq!(committed.active().zone, 43);
        let committed_bytes = std::fs::read(&path).unwrap();
        peer.refresh().unwrap();
        assert_eq!(peer.snapshot().storage.as_ref().unwrap().zone, 43);
        assert_eq!(std::fs::read(&path).unwrap(), committed_bytes);
        drop(pending);
        drop(peer);
        drop(client);
        let mut resumed = Client::fixture_shared(authority_at(100.), root.clone(), target).unwrap();
        assert_eq!(resumed.continue_saved().unwrap(), arrival);
        assert_eq!(resumed.state().unwrap().health, before.health);
        drop(resumed);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn confirmed_travel_failure_retains_source_and_allows_fresh_preparation() {
        let root = root();
        let source = SaveStore::new(&root, 42);
        let target = SaveStore::new(&root, 43);
        let mut client = Client::fixture_shared(authority(), root.clone(), source.clone()).unwrap();
        client.enter("Explorer".into()).unwrap();
        client.command(Command::TogglePause).unwrap();
        client.save(&source, camera()).unwrap();
        let before = crate::snapshot(client.state().unwrap(), 42, camera());
        let path = client.snapshot().save_path.clone().unwrap();
        let backup = path.with_extension("preserved");
        let bytes = std::fs::read(&path).unwrap();
        std::fs::rename(&path, &backup).unwrap();
        std::fs::create_dir(&path).unwrap();
        let mut pending = client
            .begin_travel(authority_at(100.), target.clone(), camera())
            .unwrap();
        assert!(await_travel(&mut pending, &mut client).is_err());
        assert!(client.online());
        assert_eq!(
            crate::snapshot(client.state().unwrap(), 42, camera()),
            before.clone()
        );
        assert_eq!(client.snapshot().storage.as_ref().unwrap().zone, 42);
        assert_eq!(std::fs::read(&backup).unwrap(), bytes);
        std::fs::remove_dir(&path).unwrap();
        std::fs::rename(&backup, &path).unwrap();
        let mut retry = client
            .begin_travel(authority_at(100.), target, camera())
            .unwrap();
        assert_eq!(
            await_travel(&mut retry, &mut client).unwrap(),
            Camera {
                yaw: 0.,
                ..camera()
            }
        );
        assert_eq!(client.snapshot().storage.as_ref().unwrap().zone, 43);
        drop(pending);
        drop(retry);
        drop(client);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn unconfirmed_travel_timeout_or_abandonment_disables_every_clone_without_retry() {
        for timeout in [true, false] {
            let root = root();
            let source = SaveStore::new(&root, 42);
            let target = SaveStore::new(&root, 43);
            let mut client = Client::fixture_shared(authority(), root.clone(), source).unwrap();
            client.enter("Explorer".into()).unwrap();
            let mut peer = client.clone();
            let (release, gate) = mpsc::channel();
            let mut pending = PendingTravel(
                client
                    .submit_storage(
                        Operation::GatedTravel(
                            Box::new(authority_at(100.)),
                            target.clone(),
                            camera(),
                            gate,
                        ),
                        "Travel",
                    )
                    .unwrap(),
            );
            if timeout {
                pending.0.started = Instant::now() - STORAGE_REPLY_TIMEOUT;
                assert!(pending
                    .poll(&mut client)
                    .unwrap()
                    .unwrap_err()
                    .contains("outcome unknown"));
            }
            drop(pending);
            assert!(!client.online() && !peer.online());
            assert!(peer
                .begin_travel(authority_at(100.), target.clone(), camera())
                .is_err());
            assert!(peer.command(Command::TogglePause).is_err());
            assert_eq!(client.snapshot().storage.as_ref().unwrap().zone, 42);
            release.send(()).unwrap();
            drop(peer);
            drop(client); // join the original operation, never resubmit
            let journal = crate::journal::Store::new(
                &root,
                &crate::identity::Profile::new("Explorer".into()).unwrap(),
            )
            .unwrap();
            assert_eq!(journal.load().unwrap().unwrap().active().zone, 43);
            std::fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]
    fn pending_selection_keeps_identity_and_roster_until_confirmed_beyond_gameplay_deadline() {
        let root = root();
        let mut client = Client::profile(root.clone()).unwrap();
        client.create_character("Explorer".into()).unwrap();
        client.create_character("Adventurer".into()).unwrap();
        shorten_gameplay_deadline(&client);
        let path = root.join("characters.roster");
        let before = std::fs::read(&path).unwrap();
        let mut peer = client.clone();
        let (release, gate) = mpsc::channel();
        let mut pending = PendingSelection(
            client
                .submit_storage(Operation::GatedSelection(0, gate), "Character selection")
                .unwrap(),
        );
        outlive_gameplay_deadline(&pending.0, &client);
        for _ in 0..8 {
            assert!(pending.poll(&mut client).is_none());
            assert!(pending.0.started.elapsed() > client.connection.reply_timeout());
            assert_eq!(client.entry().profile.as_ref().unwrap().name, "Adventurer");
            assert!(!client.entry().playing);
            assert_eq!(std::fs::read(&path).unwrap(), before);
            assert!(peer.begin_select_character(0).is_err());
            assert!(peer.enter(String::new()).is_err());
            assert!(peer.continue_saved().is_err());
            assert!(client.online() && peer.online());
        }
        // The deadline is proven outlived; later calls only wait for the worker.
        restore_harness_deadline(&client);
        release.send(()).unwrap();
        pending.wait(&mut client).unwrap();
        assert_eq!(client.entry().profile.as_ref().unwrap().name, "Explorer");
        assert!(!client.entry().playing);
        peer.refresh().unwrap();
        assert_eq!(peer.entry().profile, client.entry().profile);
        drop(peer);
        drop(client);
        let restarted = Client::profile(root.clone()).unwrap();
        assert_eq!(restarted.entry().profile.as_ref().unwrap().name, "Explorer");
        drop(restarted);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn pending_creation_and_first_entry_preserve_draft_identity_until_confirmed() {
        use world_core::jobs::Job;
        for create_only in [false, true] {
            let root = root();
            let store = SaveStore::new(&root, 42);
            let mut client = Client::fixture_shared(authority(), root.clone(), store).unwrap();
            shorten_gameplay_deadline(&client);
            let before = crate::snapshot(client.state().unwrap(), 42, camera());
            let mut peer = client.clone();
            let (release, gate) = mpsc::channel();
            let operation = if create_only {
                Operation::CreateCharacter(
                    "Explorer".into(),
                    Appearance::Alternate,
                    Appearance::Alternate.implied_look(),
                    Some(Job::WhiteMage),
                    None,
                )
            } else {
                Operation::Enter(
                    "Explorer".into(),
                    Appearance::Alternate,
                    Appearance::Alternate.implied_look(),
                    Some(Job::WhiteMage),
                    None,
                )
            };
            let mut pending = PendingEntry(
                client
                    .submit_storage(
                        Operation::Gated(Box::new(operation), gate),
                        "Character entry",
                    )
                    .unwrap(),
            );
            outlive_gameplay_deadline(&pending.0, &client);
            for _ in 0..8 {
                assert!(pending.poll(&mut client).is_none());
                assert!(pending.0.started.elapsed() > client.connection.reply_timeout());
                assert!(!client.entry().playing && client.entry().profile.is_none());
                assert_eq!(
                    crate::snapshot(client.state().unwrap(), 42, camera()),
                    before.clone()
                );
                assert!(!root.join("character.profile").exists());
                assert!(!root.join("characters.roster").exists());
                assert!(peer
                    .begin_enter("Duplicate".into(), Appearance::Default, None)
                    .is_err());
                assert!(peer
                    .begin_create_character("Duplicate".into(), Appearance::Default, None)
                    .is_err());
                assert!(peer.begin_continue().is_err());
                assert!(peer.command(Command::TogglePause).is_err());
                assert!(client.online() && peer.online());
            }
            // The deadline is proven outlived; later calls only wait for the worker.
            restore_harness_deadline(&client);
            release.send(()).unwrap();
            pending.wait(&mut client).unwrap();
            assert_eq!(client.entry().profile.as_ref().unwrap().name, "Explorer");
            assert_eq!(
                client.entry().profile.as_ref().unwrap().appearance,
                Appearance::Alternate
            );
            assert_eq!(client.entry().profiles.len(), 1);
            assert_eq!(client.entry().playing, !create_only);
            if create_only {
                assert_eq!(client.state().unwrap().career.main(), None);
                client.enter(String::new()).unwrap();
            }
            assert_eq!(client.state().unwrap().career.main(), Some(Job::WhiteMage));
            drop(peer);
            drop(client);
            let restarted = Client::profile(root.clone()).unwrap();
            assert_eq!(
                restarted.entry().profile.as_ref().unwrap().starting_job,
                Some(Job::WhiteMage)
            );
            assert_eq!(restarted.entry().profiles.len(), 1);
            assert!(!restarted.entry().playing);
            drop(restarted);
            std::fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]
    fn pending_load_and_continue_keep_exact_state_and_disk_until_matching_camera_receipt() {
        for continuing in [false, true] {
            let root = root();
            let store = SaveStore::new(&root, 42);
            let mut client =
                Client::fixture_shared(authority(), root.clone(), store.clone()).unwrap();
            client
                .create_character_with_starting_job(
                    "Explorer".into(),
                    Appearance::Default,
                    Some(world_core::jobs::Job::WhiteMage),
                )
                .unwrap();
            client
                .enter_with_starting_job(
                    "Explorer".into(),
                    Appearance::Default,
                    Some(world_core::jobs::Job::WhiteMage),
                )
                .unwrap();
            client
                .command(Command::LearnRealScroll(
                    world_core::spellbook::Scroll::Cure,
                ))
                .unwrap();
            client.step(Vec2::X, 0., 0.1).unwrap();
            client.save(&store, camera()).unwrap();
            let saved = client.saved_record(&store).unwrap();
            let path = client.snapshot().save_path.clone().unwrap();
            let bytes = std::fs::read(&path).unwrap();
            let roster = std::fs::read(root.join("characters.roster")).unwrap();
            if continuing {
                drop(client);
                client = Client::fixture_shared(authority(), root.clone(), store.clone()).unwrap();
            } else {
                client.step(Vec2::Y, 0., 0.2).unwrap();
            }
            shorten_gameplay_deadline(&client);
            let before = crate::snapshot(client.state().unwrap(), 42, camera());
            assert_ne!(before.clone(), saved);
            let mut peer = client.clone();
            let (release, gate) = mpsc::channel();
            let operation = if continuing {
                Operation::Continue
            } else {
                Operation::Load(store.clone())
            };
            let mut pending = PendingLoad(
                client
                    .submit_storage(
                        Operation::Gated(Box::new(operation), gate),
                        "Load or Continue",
                    )
                    .unwrap(),
            );
            outlive_gameplay_deadline(&pending.0, &client);
            for _ in 0..8 {
                assert!(pending.poll(&mut client).is_none());
                assert!(pending.0.started.elapsed() > client.connection.reply_timeout());
                assert_eq!(
                    crate::snapshot(client.state().unwrap(), 42, camera()),
                    before.clone()
                );
                assert_eq!(client.entry().playing, !continuing);
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                assert_eq!(
                    std::fs::read(root.join("characters.roster")).unwrap(),
                    roster
                );
                assert!(peer.begin_save(&store, camera()).is_err());
                assert!(peer.begin_load(&store).is_err());
                assert!(peer.begin_continue().is_err());
                assert!(peer.command(Command::TogglePause).is_err());
                assert!(peer.active(false).is_err());
                assert!(client.online() && peer.online());
            }
            // The deadline is proven outlived; later calls only wait for the worker.
            restore_harness_deadline(&client);
            release.send(()).unwrap();
            assert_eq!(pending.wait(&mut client).unwrap(), camera());
            assert!(client.entry().playing);
            assert_eq!(
                crate::snapshot(client.state().unwrap(), 42, camera()),
                saved
            );
            // Entry and world adapters receive exactly the same confirmed snapshot,
            // without an extra host call or tick between state and camera delivery.
            peer.adopt_snapshot(&client).unwrap();
            assert!(Arc::ptr_eq(
                peer.snapshot().world.as_ref().unwrap(),
                client.snapshot().world.as_ref().unwrap()
            ));
            assert_eq!(peer.entry().profile, client.entry().profile);
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            assert_eq!(
                std::fs::read(root.join("characters.roster")).unwrap(),
                roster
            );
            drop(peer);
            drop(client);
            let mut restarted = Client::fixture_shared(authority(), root.clone(), store).unwrap();
            assert_eq!(restarted.continue_saved().unwrap(), camera());
            assert_eq!(
                crate::snapshot(restarted.state().unwrap(), 42, camera()),
                saved
            );
            drop(restarted);
            std::fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]
    fn confirmed_pending_entry_and_load_errors_preserve_state_and_allow_deliberate_retry() {
        let root = root();
        let store = SaveStore::new(&root, 42);
        let mut client = Client::fixture_shared(authority(), root.clone(), store.clone()).unwrap();
        let journal = crate::journal::Store::new(
            &root,
            &crate::identity::Profile::new("Explorer".into()).unwrap(),
        )
        .unwrap();
        std::fs::create_dir(journal.path()).unwrap();
        assert!(client
            .begin_enter("Explorer".into(), Appearance::Default, None)
            .unwrap()
            .wait(&mut client)
            .is_err());
        assert!(client.online() && !client.entry().playing);
        assert_eq!(client.entry().profiles.len(), 1);
        let profile = std::fs::read(root.join("character.profile")).unwrap();
        let roster = std::fs::read(root.join("characters.roster")).ok();
        std::fs::remove_dir(journal.path()).unwrap();
        client
            .begin_enter(String::new(), Appearance::Default, None)
            .unwrap()
            .wait(&mut client)
            .unwrap();
        assert_eq!(client.entry().profiles.len(), 1);
        assert_eq!(
            std::fs::read(root.join("character.profile")).unwrap(),
            profile
        );
        assert_eq!(std::fs::read(root.join("characters.roster")).ok(), roster);
        client.save(&store, camera()).unwrap();
        let good = std::fs::read(journal.path()).unwrap();
        std::fs::write(journal.path(), b"damaged journal").unwrap();
        client.step(Vec2::X, 0., 0.1).unwrap();
        let before = crate::snapshot(client.state().unwrap(), 42, camera());
        assert!(client
            .begin_load(&store)
            .unwrap()
            .wait(&mut client)
            .is_err());
        assert!(client.online() && client.entry().playing);
        assert_eq!(
            crate::snapshot(client.state().unwrap(), 42, camera()),
            before.clone()
        );
        assert_eq!(std::fs::read(journal.path()).unwrap(), b"damaged journal");
        drop(client);
        let mut menu = Client::fixture_shared(authority(), root.clone(), store.clone()).unwrap();
        let before = crate::snapshot(menu.state().unwrap(), 42, camera());
        assert!(menu.begin_continue().unwrap().wait(&mut menu).is_err());
        assert!(menu.online() && !menu.entry().playing);
        assert_eq!(
            crate::snapshot(menu.state().unwrap(), 42, camera()),
            before.clone()
        );
        std::fs::write(journal.path(), &good).unwrap();
        assert_eq!(
            menu.begin_continue().unwrap().wait(&mut menu).unwrap(),
            camera()
        );
        assert_eq!(std::fs::read(journal.path()).unwrap(), good);
        drop(menu);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn abandoned_or_expired_entry_and_load_receipts_disable_every_clone_without_retry() {
        for operation_kind in 0..3 {
            for expire in [false, true] {
                let root = root();
                let store = SaveStore::new(&root, 42);
                let mut client =
                    Client::fixture_shared(authority(), root.clone(), store.clone()).unwrap();
                if operation_kind != 0 {
                    client.enter("Explorer".into()).unwrap();
                    client.save(&store, camera()).unwrap();
                    if operation_kind == 2 {
                        drop(client);
                        client = Client::fixture_shared(authority(), root.clone(), store.clone())
                            .unwrap();
                    }
                }
                let mut peer = client.clone();
                let (release, gate) = mpsc::channel();
                let operation = match operation_kind {
                    0 => Operation::Enter(
                        "Explorer".into(),
                        Appearance::Default,
                        Appearance::Default.implied_look(),
                        None,
                        None,
                    ),
                    1 => Operation::Load(store.clone()),
                    _ => Operation::Continue,
                };
                let mut pending = client
                    .submit_storage(
                        Operation::Gated(Box::new(operation), gate),
                        "Storage fixture",
                    )
                    .unwrap();
                if expire {
                    pending.started = Instant::now() - STORAGE_REPLY_TIMEOUT;
                    assert!(pending
                        .poll(&mut client)
                        .unwrap()
                        .err()
                        .unwrap()
                        .contains("outcome unknown"));
                }
                drop(pending);
                assert!(!client.online() && !peer.online());
                assert!(peer
                    .begin_enter("Duplicate".into(), Appearance::Default, None)
                    .is_err());
                assert!(peer.begin_load(&store).is_err());
                assert!(peer.begin_continue().is_err());
                release.send(()).unwrap();
                drop(peer);
                drop(client); // joins the original request, which may still succeed
                let restarted = Client::profile(root.clone()).unwrap();
                assert_eq!(restarted.entry().profiles.len(), 1);
                assert_eq!(restarted.entry().profile.as_ref().unwrap().name, "Explorer");
                drop(restarted);
                std::fs::remove_dir_all(root).unwrap();
            }
        }
    }
    #[test]
    fn delivered_entry_snapshot_cannot_be_adopted_by_another_connection() {
        let root = root();
        let mut first = Client::profile(root.clone()).unwrap();
        let mut other = Client::diagnostic(authority()).unwrap();
        first.enter("Explorer".into()).unwrap();
        assert!(other
            .adopt_snapshot(&first)
            .unwrap_err()
            .contains("different host connection"));
        assert!(other.entry().profile.is_none());
        assert!(other.state().is_some());
        drop(first);
        drop(other);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn slow_load_success_and_failure_do_not_advance_simulation_for_storage_wait() {
        for fail in [false, true] {
            let root = root();
            let store = SaveStore::new(&root, 42);
            let mut client =
                Client::spawn_shared(authority(), root.clone(), store.clone()).unwrap();
            client.enter("Explorer".into()).unwrap();
            client.save(&store, camera()).unwrap();
            if fail {
                std::fs::write(
                    client.snapshot().save_path.as_ref().unwrap(),
                    b"corrupt journey",
                )
                .unwrap();
            }
            client.active(true).unwrap();
            client
                .command(Command::Input {
                    movement: Vec2::Y,
                    yaw: 0.,
                })
                .unwrap();
            let (release, gate) = mpsc::channel();
            let mut pending = PendingLoad(
                client
                    .submit_storage(
                        Operation::Gated(Box::new(Operation::Load(store)), gate),
                        "Load",
                    )
                    .unwrap(),
            );
            thread::sleep(Duration::from_millis(300));
            assert!(pending.poll(&mut client).is_none());
            let released = Instant::now();
            release.send(()).unwrap();
            assert_eq!(pending.wait(&mut client).is_err(), fail);
            let confirmed_ticks = client.state().unwrap().clock.ticks();
            client.refresh().unwrap();
            let elapsed_ticks = (released.elapsed().as_nanos() / TICK.as_nanos()) as u64;
            assert!(
                client.state().unwrap().clock.ticks() <= confirmed_ticks + elapsed_ticks + 2,
                "Storage wait was replayed as simulation catch-up"
            );
            assert!(
                !client.state().unwrap().moving,
                "Load retained an expired input lease"
            );
            client.active(false).unwrap();
            drop(client);
            std::fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]
    fn timed_out_mutation_is_ambiguous_and_disables_all_endpoint_retries() {
        let mut client = Client::diagnostic(authority()).unwrap();
        // The worker sleeps 40 ms before it replies, so this 10 ms deadline
        // always expires first, however loaded the machine is.
        client.connection.set_reply_timeout(TEST_GAMEPLAY_DEADLINE);
        let packet = Request {
            sequence: 0,
            command: Command::TogglePause,
        }
        .encode()
        .unwrap();
        assert!(client
            .call(Operation::DelayedIntent(packet, Duration::from_millis(40)))
            .is_err());
        assert!(!client.online());
        assert!(client.command(Command::TogglePause).is_err());
        // Test-only peer inspection proves the timed-out operation still ran;
        // the public client neither retries nor claims it failed to execute.
        let (reply, replies) = mpsc::channel();
        client
            .connection
            .sender
            .send(Envelope {
                operation: Operation::ClearError,
                reply,
            })
            .unwrap();
        let delivered = replies.recv_timeout(HARNESS_REPLY_TIMEOUT).unwrap();
        assert!(delivered.snapshot.world.as_ref().unwrap().paused);
        assert_eq!(delivered.snapshot.next_sequence, 1);
        assert_eq!(
            client.next_sequence(),
            0,
            "stale response must not be fabricated"
        );
    }
    #[test]
    fn closed_worker_is_terminal_and_never_restarted_or_retried() {
        let mut client = Client::diagnostic(authority()).unwrap();
        let (reply, _) = mpsc::channel();
        client
            .connection
            .sender
            .send(Envelope {
                operation: Operation::Stop,
                reply,
            })
            .unwrap();
        client
            .connection
            .worker
            .lock()
            .unwrap()
            .take()
            .unwrap()
            .join()
            .unwrap();
        assert!(!client.online());
        let sequence = client.next_sequence();
        for _ in 0..3 {
            assert!(client.command(Command::Respawn).is_err());
        }
        assert_eq!(client.next_sequence(), sequence);
    }
    fn body_caps(scene: u64) -> PresentationCapabilities {
        use world_core::appearance::*;
        PresentationCapabilities::new(
            scene,
            vec![AvatarDescriptor::verified(
                Appearance::HumeFemale,
                HUME_FEMALE_ASSEMBLY,
                calibration_identity(Appearance::HumeFemale),
                REQUIRED_FEATURES,
            )
            .unwrap()],
        )
        .unwrap()
    }
    #[test]
    fn body_worker_checked_creation_selection_and_capability_absence_before_writes() {
        let base = root();
        let absent = base.join("absent");
        let mut plain = Client::profile(absent.clone()).unwrap();
        assert!(plain
            .create_character_with_appearance("Explorer".into(), Appearance::HumeFemale)
            .is_err());
        assert!(!absent.exists());
        drop(plain);
        let mut checked = Client::profile_presented(absent.clone(), body_caps(42)).unwrap();
        checked
            .create_character_with_appearance("Explorer".into(), Appearance::HumeFemale)
            .unwrap();
        let original = std::fs::read(absent.join("characters.roster")).unwrap();
        drop(checked);
        let mut plain = Client::profile(absent.clone()).unwrap();
        assert!(plain.select_character(0).is_err());
        assert!(plain.enter("Draft".into()).is_err());
        assert_eq!(
            std::fs::read(absent.join("characters.roster")).unwrap(),
            original
        );
        drop(plain);
        let mut checked = Client::profile_presented(absent.clone(), body_caps(42)).unwrap();
        checked
            .enter_with_appearance("Draft".into(), Appearance::Default)
            .unwrap();
        assert_eq!(
            checked.entry().profile.as_ref().unwrap().appearance,
            Appearance::HumeFemale
        );
        assert_eq!(
            std::fs::read(absent.join("characters.roster")).unwrap(),
            original
        );
        drop(checked);
        std::fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn body_worker_receipts_all_transitions_preserve_resources_and_continue() {
        let root = root();
        let source = SaveStore::new(&root, 42);
        let target = SaveStore::new(&root, 43);
        let mut injured = authority();
        let mut checkpoint = injured.checkpoint();
        checkpoint.health.hp = 1;
        checkpoint.magic.mana = 33;
        injured.restore(checkpoint.clone()).unwrap();
        let mut client = Client::fixture_shared(injured, root.clone(), source.clone()).unwrap();
        client
            .set_presentation_capabilities(Some(body_caps(42)))
            .unwrap();
        client
            .enter_with_appearance("Explorer".into(), Appearance::HumeFemale)
            .unwrap();
        let salves = client
            .state()
            .unwrap()
            .inventory
            .count(world_core::inventory::Item::TrainingSalve);
        assert!(client.command(Command::UseSalve).unwrap());
        assert_eq!(
            client
                .state()
                .unwrap()
                .inventory
                .count(world_core::inventory::Item::TrainingSalve),
            salves - 1
        );
        assert_eq!(client.state().unwrap().health.hp, 31);
        assert_eq!(client.state().unwrap().magic.mana, 33);
        client.save(&source, camera()).unwrap();
        let profile = client.entry().profile.clone().unwrap();
        let path = client.snapshot().save_path.clone().unwrap();
        let original = std::fs::read(&path).unwrap();
        let before = client.state().unwrap().clone();
        let profilebytes = std::fs::read(root.join("character.profile")).unwrap();
        for kind in [
            PresentedTransition::Travel,
            PresentedTransition::CrossWorld(crate::connections::Exit::RolanberryToPashhow),
            PresentedTransition::ReturnHome,
            PresentedTransition::ServiceTravel,
            PresentedTransition::Restore,
        ] {
            let caps = body_caps(43);
            let wrong = caps
                .require(profile.identity() ^ 1, profile.appearance)
                .unwrap();
            let destination = PreparedWorld::new(authority_at(100.), caps, wrong).unwrap();
            let error = client
                .begin_presented(destination, target.clone(), Some(camera()), kind)
                .unwrap()
                .wait(&mut client)
                .unwrap_err();
            assert_eq!(error, "Stale or incompatible appearance receipt");
            let after = client.state().unwrap();
            assert_eq!(after.inventory, before.inventory);
            assert_eq!(after.storage, before.storage);
            assert_eq!(after.health, before.health);
            assert_eq!(after.magic, before.magic);
            assert_eq!(after.tactical, before.tactical);
            assert_eq!(after.projectile, before.projectile);
            assert_eq!(after.player.position, before.player.position);
            assert_eq!(std::fs::read(&path).unwrap(), original);
            assert_eq!(
                std::fs::read(root.join("character.profile")).unwrap(),
                profilebytes
            );
        }
        assert!(client
            .travel(authority_at(100.), target.clone(), camera())
            .is_err());
        assert_eq!(std::fs::read(&path).unwrap(), original);
        let caps = body_caps(43);
        let receipt = caps
            .require(profile.identity(), profile.appearance)
            .unwrap();
        let destination = PreparedWorld::new(authority_at(100.), caps, receipt).unwrap();
        client
            .begin_travel_presented(destination, target.clone(), camera())
            .unwrap()
            .wait(&mut client)
            .unwrap();
        assert_eq!(client.presentation_capabilities().unwrap().scene(), 43);
        assert_eq!(client.state().unwrap().health, before.health);
        assert_eq!(client.state().unwrap().magic, before.magic);
        assert_eq!(client.state().unwrap().inventory, before.inventory);
        assert_eq!(client.entry().profile.as_ref().unwrap(), &profile);
        let saved = std::fs::read(&path).unwrap();
        let bag = client.state().unwrap().inventory;
        drop(client);
        let mut resumed = Client::fixture_shared(authority_at(100.), root.clone(), target).unwrap();
        assert!(resumed.continue_saved().is_err());
        assert_eq!(std::fs::read(&path).unwrap(), saved);
        resumed
            .set_presentation_capabilities(Some(body_caps(43)))
            .unwrap();
        resumed.continue_saved().unwrap();
        assert_eq!(resumed.state().unwrap().inventory, bag);
        assert_eq!(resumed.entry().profile.as_ref().unwrap(), &profile);
        assert_eq!(std::fs::read(&path).unwrap(), saved);
        assert!(resumed.set_presentation_capabilities(None).is_err());
        drop(resumed);
        std::fs::remove_dir_all(root).unwrap();
    }
    fn elvaan_caps(scene: u64) -> PresentationCapabilities {
        use world_core::appearance::*;
        PresentationCapabilities::new(
            scene,
            [Appearance::ElvaanMale, Appearance::ElvaanFemale]
                .into_iter()
                .map(|appearance| {
                    AvatarDescriptor::verified(
                        appearance,
                        assembly_for(appearance).unwrap(),
                        calibration_identity(appearance),
                        REQUIRED_FEATURES,
                    )
                    .unwrap()
                })
                .collect(),
        )
        .unwrap()
    }
    fn elvaan_authority(scene: u64, ready: bool) -> Authority {
        campaign_area_authority(scene, 91)
            .with_attribute_content(true)
            .unwrap()
            .with_race_attribute_content(ready)
            .unwrap()
    }
    fn elvaan_client(root: &std::path::Path, scene: u64, policy: bool, campaign: bool) -> Client {
        Client::shared_with_campaign_admitted(
            elvaan_authority(scene, policy),
            root.to_path_buf(),
            SaveStore::new(root, scene),
            Arc::new(crate::connections::Graph::default()),
            false,
            campaign.then_some(world_core::campaign::Campaign::SanDoria),
            Some(elvaan_caps(scene)),
            policy.then(|| {
                Readiness::from_source(scene, world_core::race_attributes::SOURCE).unwrap()
            }),
        )
        .unwrap()
    }
    #[test]
    fn elvaan_worker_missing_gameplay_or_initialization_proof_preserves_identity_and_state() {
        use world_core::jobs::Job;
        let base = root();
        for (policy, campaign, job) in [
            (false, true, Some(Job::RedMage)),
            (true, false, Some(Job::RedMage)),
            (true, true, None),
        ] {
            let target = base.join(format!("{policy}-{campaign}-{job:?}"));
            let mut client = elvaan_client(&target, 71, policy, campaign);
            let before = client.state().unwrap().clone();
            for create in [false, true] {
                let result = if create {
                    client.create_character_with_starting_job(
                        "Elvaan".into(),
                        Appearance::ElvaanMale,
                        job,
                    )
                } else {
                    client.enter_with_starting_job("Elvaan".into(), Appearance::ElvaanMale, job)
                };
                let error = result.unwrap_err();
                assert!(
                    error.contains(if !policy {
                        "race policy readiness"
                    } else {
                        "campaign and named starting job"
                    }),
                    "{error}"
                );
                assert!(!target.exists());
                assert!(!client.entry().playing);
                assert_eq!(client.state().unwrap().career, before.career);
                assert_eq!(client.state().unwrap().inventory, before.inventory);
                assert_eq!(client.state().unwrap().party_battle, before.party_battle);
            }
        }
        let target = base.join("profile-only");
        let mut client = Client::profile_presented(target.clone(), elvaan_caps(71)).unwrap();
        assert_eq!(
            client
                .create_character_with_starting_job(
                    "Elvaan".into(),
                    Appearance::ElvaanFemale,
                    Some(Job::RedMage)
                )
                .unwrap_err(),
            "This appearance requires a staged shared world"
        );
        assert!(!target.exists());
        drop(client);
        let target = base.join("missing-bank");
        let mut client = Client::shared_with_campaign_admitted(
            elvaan_authority(71, true),
            target.clone(),
            SaveStore::new(&target, 71),
            Arc::new(crate::connections::Graph::default()),
            false,
            Some(world_core::campaign::Campaign::SanDoria),
            Some(body_caps(71)),
            Some(Readiness::from_source(71, world_core::race_attributes::SOURCE).unwrap()),
        )
        .unwrap();
        let before = client.state().unwrap().clone();
        assert!(client
            .enter_with_starting_job("Elvaan".into(), Appearance::ElvaanMale, Some(Job::RedMage))
            .is_err());
        assert!(!target.exists());
        assert_eq!(client.state().unwrap().career, before.career);
        assert_eq!(client.state().unwrap().inventory, before.inventory);
        assert_eq!(client.state().unwrap().party_battle, before.party_battle);
        drop(client);
        // A valid, already initialized authority cannot be reused for fresh
        // creation. Build it through the real pure initializer, without files.
        let target = base.join("initialized-authority");
        let profile = crate::identity::Profile::with_starting_job(
            "Elvaan".into(),
            Appearance::ElvaanMale,
            Some(Job::RedMage),
        )
        .unwrap();
        let mut staged = Host::diagnostic(elvaan_authority(71, true));
        staged.storage = Some(SaveStore::new(&target, 71));
        let cp = staged
            .prepare_initial_character(
                &profile,
                Some(world_core::campaign::Campaign::SanDoria),
                Some(Readiness::from_source(71, world_core::race_attributes::SOURCE).unwrap()),
            )
            .unwrap()
            .checkpoint
            .unwrap();
        assert!(!target.exists());
        let mut authority = elvaan_authority(71, true);
        authority.restore(cp).unwrap();
        let mut client = Client::shared_with_campaign_admitted(
            authority,
            target.clone(),
            SaveStore::new(&target, 71),
            Arc::new(crate::connections::Graph::default()),
            false,
            Some(world_core::campaign::Campaign::SanDoria),
            Some(elvaan_caps(71)),
            Some(Readiness::from_source(71, world_core::race_attributes::SOURCE).unwrap()),
        )
        .unwrap();
        let before = client.state().unwrap().inventory;
        assert_eq!(
            client
                .enter_with_starting_job(
                    "Elvaan".into(),
                    Appearance::ElvaanMale,
                    Some(Job::RedMage)
                )
                .unwrap_err(),
            "Starting job requires a fresh world authority."
        );
        assert!(!target.exists());
        assert_eq!(client.state().unwrap().inventory, before);
        drop(client);
        std::fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn elvaan_worker_creation_paid_continue_and_checked_travel_preserve_race_and_cost() {
        use world_core::{attributes::Race, inventory::Item, jobs::Job};
        for appearance in [Appearance::ElvaanMale, Appearance::ElvaanFemale] {
            let root = root();
            let source = SaveStore::new(&root, 71);
            let target = SaveStore::new(&root, 72);
            let mut client = elvaan_client(&root, 71, true, true);
            client
                .create_character_with_starting_job("Elvaan".into(), appearance, Some(Job::RedMage))
                .unwrap();
            let roster = std::fs::read(root.join("characters.roster")).unwrap();
            client.enter("Ignored".into()).unwrap();
            assert_eq!(
                client.entry().profile.as_ref().unwrap().appearance,
                appearance
            );
            assert_eq!(
                client.state().unwrap().party_battle.race_attributes.race(),
                Some(Race::Elvaan)
            );
            assert_eq!(
                std::fs::read(root.join("characters.roster")).unwrap(),
                roster
            );
            client.save(&source, camera()).unwrap();
            let profile = client.entry().profile.clone().unwrap();
            let store = crate::journal::Store::new(&root, &profile).unwrap();
            let journal = store.load().unwrap().unwrap();
            let mut injured = journal.active();
            injured.health.hp = 1;
            injured.magic.mana = 3;
            store
                .commit(
                    Some(journal.revision()),
                    &journal.checkpoint(injured.clone()).unwrap(),
                )
                .unwrap();
            client.load(&source).unwrap();
            let salves = client.state().unwrap().inventory.count(Item::TrainingSalve);
            assert!(client.command(Command::UseSalve).unwrap());
            assert_eq!(
                client.state().unwrap().inventory.count(Item::TrainingSalve),
                salves - 1
            );
            assert_eq!(client.state().unwrap().health.hp, 31);
            assert_eq!(client.state().unwrap().magic.mana, 3);
            client.save(&source, camera()).unwrap();
            let path = store.path().to_path_buf();
            let exact = std::fs::read(&path).unwrap();
            let before = client.state().unwrap().clone();
            // Direct worker construction deliberately bypasses PreparedWorld's early
            // check, proving every worker arm independently enforces policy proof.
            for kind in [
                PresentedTransition::Travel,
                PresentedTransition::CrossWorld(crate::connections::Exit::RolanberryToPashhow),
                PresentedTransition::ReturnHome,
                PresentedTransition::ServiceTravel,
                PresentedTransition::Restore,
            ] {
                let caps = elvaan_caps(72);
                let receipt = caps.require(profile.identity(), appearance).unwrap();
                let destination = PreparedWorld {
                    authority: Box::new(elvaan_authority(72, true)),
                    caps,
                    receipt,
                    race: None,
                    selection: world_core::WorldSelection::ordinary(72),
                };
                let error = client
                    .begin_presented(destination, target.clone(), Some(camera()), kind)
                    .unwrap()
                    .wait(&mut client)
                    .unwrap_err();
                assert_eq!(
                    error,
                    "This appearance requires validated race policy readiness"
                );
                assert_eq!(std::fs::read(&path).unwrap(), exact);
                assert_eq!(client.state().unwrap().inventory, before.inventory);
                assert_eq!(client.state().unwrap().health, before.health);
                assert_eq!(client.state().unwrap().magic, before.magic);
            }
            let caps = elvaan_caps(72);
            let receipt = caps.require(profile.identity(), appearance).unwrap();
            assert!(
                PreparedWorld::new(elvaan_authority(72, true), caps.clone(), receipt.clone())
                    .is_err()
            );
            let destination = PreparedWorld::new_admitted(
                elvaan_authority(72, true),
                caps,
                receipt,
                Some(Readiness::from_source(72, world_core::race_attributes::SOURCE).unwrap()),
            )
            .unwrap();
            client
                .begin_travel_presented(destination, target.clone(), camera())
                .unwrap()
                .wait(&mut client)
                .unwrap();
            assert_eq!(
                client.state().unwrap().party_battle.race_attributes,
                before.party_battle.race_attributes
            );
            assert_eq!(client.state().unwrap().inventory, before.inventory);
            assert_eq!(client.state().unwrap().health, before.health);
            assert_eq!(client.state().unwrap().magic, before.magic);
            let exact = std::fs::read(&path).unwrap();
            // Re-sign an inactive record with a valid Hume RAS1 context. Checksums
            // and generic decode pass, but this immutable Elvaan profile must not.
            let mut foreign = exact.clone();
            let record_end = 48 + crate::save::RACE_ATTRIBUTES_SIZE;
            foreign[48 + crate::save::RANGED_SIZE - 8 + 24] =
                world_core::attributes::Race::Hume as u8;
            let record_check = crate::save::fingerprint(&foreign[48..record_end - 8]);
            foreign[record_end - 8..record_end].copy_from_slice(&record_check.to_le_bytes());
            let end = foreign.len() - 8;
            let check = crate::save::fingerprint(&foreign[..end]);
            foreign[end..].copy_from_slice(&check.to_le_bytes());
            std::fs::write(&path, &foreign).unwrap();
            assert!(store.load().is_err());
            assert_eq!(std::fs::read(&path).unwrap(), foreign);
            std::fs::write(&path, &exact).unwrap();
            drop(client);
            let mut unavailable = elvaan_client(&root, 72, false, false);
            assert_eq!(
                unavailable.continue_saved().unwrap_err(),
                "This appearance requires validated race policy readiness"
            );
            assert_eq!(std::fs::read(&path).unwrap(), exact);
            drop(unavailable);
            let mut resumed = elvaan_client(&root, 72, true, false);
            resumed.continue_saved().unwrap();
            assert_eq!(resumed.state().unwrap().inventory, before.inventory);
            assert_eq!(resumed.state().unwrap().health, before.health);
            assert_eq!(resumed.state().unwrap().magic, before.magic);
            assert_eq!(resumed.entry().profile.as_ref().unwrap(), &profile);
            assert_eq!(std::fs::read(&path).unwrap(), exact);
            drop(resumed);
            std::fs::remove_dir_all(root).unwrap();
        }
    }
    fn original_caps(scene: u64) -> PresentationCapabilities {
        use world_core::appearance::*;
        PresentationCapabilities::new(
            scene,
            Appearance::ALL
                .into_iter()
                .filter(|a| original_motion(*a).is_some())
                .map(|appearance| {
                    AvatarDescriptor::verified(
                        appearance,
                        assembly_for(appearance).unwrap(),
                        motion_identity(appearance),
                        REQUIRED_FEATURES,
                    )
                    .unwrap()
                })
                .collect(),
        )
        .unwrap()
    }
    fn original_client(root: &std::path::Path, scene: u64, source: &'static str) -> Client {
        Client::shared_with_campaign_admitted(
            campaign_area_authority(scene, 91)
                .with_attribute_content(true)
                .unwrap()
                .with_race_attribute_source(Some(source))
                .unwrap(),
            root.to_path_buf(),
            SaveStore::new(root, scene),
            Arc::new(crate::connections::Graph::default()),
            false,
            Some(world_core::campaign::Campaign::SanDoria),
            Some(original_caps(scene)),
            Some(Readiness::from_source(scene, source).unwrap()),
        )
        .unwrap()
    }
    #[test]
    fn original_clip_bodies_create_save_and_continue_with_their_race() {
        use world_core::{
            jobs::Job,
            race_attributes::{SOURCE, SOURCE_V2},
        };
        for appearance in [
            Appearance::TarutaruMale,
            Appearance::TarutaruFemale,
            Appearance::Mithra,
            Appearance::Galka,
        ] {
            // A revision-one world refuses the body before writing anything.
            let root = root();
            let mut old = original_client(&root, 73, SOURCE);
            assert!(old
                .create_character_with_starting_job("Origin".into(), appearance, Some(Job::Warrior))
                .is_err());
            assert!(!root.join("characters.roster").exists());
            drop(old);
            let store = SaveStore::new(&root, 73);
            let mut client = original_client(&root, 73, SOURCE_V2);
            client
                .create_character_with_starting_job("Origin".into(), appearance, Some(Job::Warrior))
                .unwrap();
            client.enter("Ignored".into()).unwrap();
            let profile = client.entry().profile.clone().unwrap();
            assert_eq!(profile.appearance, appearance);
            assert_eq!(
                client.state().unwrap().party_battle.race_attributes.race(),
                Some(appearance.stat_race())
            );
            client.save(&store, camera()).unwrap();
            let before = client.state().unwrap().clone();
            let path = crate::journal::Store::new(&root, &profile)
                .unwrap()
                .path()
                .to_path_buf();
            let exact = std::fs::read(&path).unwrap();
            drop(client);
            let mut resumed = original_client(&root, 73, SOURCE_V2);
            assert_eq!(resumed.continue_saved().unwrap(), camera());
            assert!(resumed.entry().playing);
            assert_eq!(resumed.entry().profile.as_ref().unwrap(), &profile);
            assert_eq!(resumed.state().unwrap().party_battle, before.party_battle);
            assert_eq!(resumed.state().unwrap().inventory, before.inventory);
            assert_eq!(resumed.state().unwrap().career, before.career);
            assert_eq!(std::fs::read(&path).unwrap(), exact);
            drop(resumed);
            std::fs::remove_dir_all(root).unwrap();
        }
    }
    fn presentation_ticket(client: &mut Client, store: &SaveStore) -> SaveTicket {
        let mut pending = client.begin_presentation_save(store, camera()).unwrap();
        settle(|| pending.poll(client)).unwrap()
    }
    fn presentation_commit(
        client: &mut Client,
        ticket: SaveTicket,
        payload: Option<Vec<u8>>,
    ) -> Result<(), String> {
        let mut pending = client.commit_presentation_save(ticket, payload)?;
        settle(|| pending.poll(client))
    }
    #[test]
    fn weather_presentation_barrier_freezes_and_cold_continue_delivers_matching_capsule() {
        let root = root();
        let store = SaveStore::new(&root, 42);
        let mut client = Client::fixture(authority(), root.clone(), store.clone()).unwrap();
        client.enter("Explorer".into()).unwrap();
        client.step(Vec2::ZERO, 0., 0.05).unwrap();
        let ticket = presentation_ticket(&mut client, &store);
        let frozen = crate::snapshot(client.state().unwrap(), 42, camera());
        assert_eq!(ticket.tick, frozen.clock.ticks());
        assert!(client.command(Command::TogglePause).is_err());
        assert!(client.step(Vec2::ZERO, 0., 0.1).is_err());
        client.refresh().unwrap();
        assert_eq!(
            crate::snapshot(client.state().unwrap(), 42, camera()),
            frozen
        );
        let mut wrong = ticket.clone();
        wrong.nonce += 1;
        assert!(presentation_commit(&mut client, wrong, Some(b"wrong".to_vec())).is_err());
        // A wrong ticket does not consume the actual owner's reservation.
        presentation_commit(
            &mut client,
            ticket.clone(),
            Some(b"retained-weather".to_vec()),
        )
        .unwrap();
        let bundle = store.read_bundle().unwrap();
        assert_eq!(bundle.gameplay, frozen);
        assert_eq!(
            bundle.presentation.as_ref().unwrap().payload(),
            b"retained-weather"
        );
        assert!(presentation_commit(&mut client, ticket, None).is_err());
        drop(client);
        let mut continued = Client::fixture(authority(), root.clone(), store.clone()).unwrap();
        continued.continue_saved().unwrap();
        assert!(continued.snapshot().presentation_epoch > 0);
        let capsule = continued.snapshot().restored_presentation.as_ref().unwrap();
        assert_eq!(capsule.tick(), frozen.clock.ticks());
        assert_eq!(capsule.payload(), b"retained-weather");
        assert_eq!(
            crate::snapshot(continued.state().unwrap(), 42, camera()),
            frozen
        );
        drop(continued);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn weather_presentation_barrier_abort_and_write_failure_preserve_previous_file() {
        let root = root();
        let store = SaveStore::new(&root, 42);
        let mut client = Client::fixture(authority(), root.clone(), store.clone()).unwrap();
        client.enter("Explorer".into()).unwrap();
        client.save(&store, camera()).unwrap();
        let previous = std::fs::read(&store.path).unwrap();
        let ticket = presentation_ticket(&mut client, &store);
        client.abort_presentation_save(ticket.clone()).unwrap();
        assert!(presentation_commit(&mut client, ticket, Some(vec![1])).is_err());
        assert_eq!(std::fs::read(&store.path).unwrap(), previous);
        let ticket = presentation_ticket(&mut client, &store);
        // Empty payload is an explicit codec rejection before publication.
        assert!(presentation_commit(&mut client, ticket, Some(vec![])).is_err());
        assert_eq!(std::fs::read(&store.path).unwrap(), previous);
        // Confirmed rejection released the barrier without mutating gameplay.
        assert!(client.command(Command::TogglePause).unwrap());
        drop(client);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn presentation_restore_ack_holds_realtime_cold_continue_and_f9_until_exact_epoch() {
        let root = root();
        let store = SaveStore::new(&root, 42);
        let mut initial = Client::fixture(authority(), root.clone(), store.clone()).unwrap();
        initial.enter("Explorer".into()).unwrap();
        initial.step(Vec2::ZERO, 0., 0.1).unwrap();
        let ticket = presentation_ticket(&mut initial, &store);
        presentation_commit(&mut initial, ticket, Some(b"saved-effects".to_vec())).unwrap();
        let expected = crate::snapshot(initial.state().unwrap(), 42, camera());
        drop(initial);

        let mut client = Client::spawn(authority(), root.clone(), store.clone()).unwrap();
        client.require_presentation_restore_ack().unwrap();
        client.active(true).unwrap();
        client.continue_saved().unwrap();
        let first_epoch = client.snapshot().pending_presentation_restore.unwrap();
        assert_eq!(first_epoch, client.snapshot().presentation_epoch);
        assert_eq!(
            client
                .snapshot()
                .restored_presentation
                .as_ref()
                .unwrap()
                .payload(),
            b"saved-effects"
        );
        assert_eq!(
            crate::snapshot(client.state().unwrap(), 42, camera()),
            expected
        );
        thread::sleep(Duration::from_millis(90));
        client.refresh().unwrap();
        assert_eq!(
            crate::snapshot(client.state().unwrap(), 42, camera()),
            expected
        );

        // Other clients, ordinary activation and rejected mutations cannot
        // release the hold or change the checkpoint awaiting presentation.
        let mut peer = client.clone();
        peer.active(false).unwrap();
        peer.active(true).unwrap();
        assert!(peer.frame(Vec2::X, 0.).is_err());
        assert!(peer.command(Command::TogglePause).is_err());
        assert!(peer.save(&store, camera()).is_err());
        assert!(peer.load(&store).is_err());
        assert!(peer.finish_presentation_restore(first_epoch + 1).is_err());
        peer.refresh().unwrap();
        assert_eq!(
            crate::snapshot(peer.state().unwrap(), 42, camera()),
            expected
        );
        assert_eq!(
            peer.snapshot().pending_presentation_restore,
            Some(first_epoch)
        );
        client.finish_presentation_restore(first_epoch).unwrap();
        assert_eq!(
            client.state().unwrap().clock,
            expected.clock,
            "ack caught up scene-loading time"
        );
        assert_eq!(client.snapshot().pending_presentation_restore, None);
        assert!(client.finish_presentation_restore(first_epoch).is_err());
        thread::sleep(Duration::from_millis(60));
        client.refresh().unwrap();
        assert!(client.state().unwrap().clock.ticks() > expected.clock.ticks());

        client.load(&store).unwrap();
        let next_epoch = client.snapshot().pending_presentation_restore.unwrap();
        assert_ne!(next_epoch, first_epoch);
        assert!(peer.finish_presentation_restore(first_epoch).is_err());
        client.active(false).unwrap();
        thread::sleep(Duration::from_millis(60));
        client.refresh().unwrap();
        assert_eq!(
            crate::snapshot(client.state().unwrap(), 42, camera()),
            expected
        );
        client.finish_presentation_restore(next_epoch).unwrap();
        thread::sleep(Duration::from_millis(60));
        client.refresh().unwrap();
        assert_eq!(
            client.state().unwrap().clock,
            expected.clock,
            "ack overrode inactive presenter"
        );
        drop(peer);
        drop(client);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn presentation_restore_ack_covers_empty_capsule_and_manual_steps_without_changing_legacy() {
        let root = root();
        let store = SaveStore::new(&root, 42);
        let mut initial = Client::fixture_shared(authority(), root.clone(), store.clone()).unwrap();
        initial.enter("Explorer".into()).unwrap();
        assert!(
            initial.require_presentation_restore_ack().is_err(),
            "late enrollment must not miss an epoch"
        );
        initial.step(Vec2::ZERO, 0., 0.1).unwrap();
        initial.save(&store, camera()).unwrap();
        let expected = crate::snapshot(initial.state().unwrap(), 42, camera());
        drop(initial);

        let mut client = Client::fixture_shared(authority(), root.clone(), store.clone()).unwrap();
        client.require_presentation_restore_ack().unwrap();
        client.continue_saved().unwrap();
        let epoch = client.snapshot().pending_presentation_restore.unwrap();
        assert!(client.snapshot().restored_presentation.is_none());
        assert!(client.step(Vec2::ZERO, 0., 0.1).is_err());
        assert_eq!(
            crate::snapshot(client.state().unwrap(), 42, camera()),
            expected
        );
        client.finish_presentation_restore(epoch).unwrap();
        client.step(Vec2::ZERO, 0., 0.1).unwrap();
        assert!(client.state().unwrap().clock.ticks() > expected.clock.ticks());
        drop(client);

        let mut legacy = Client::fixture_shared(authority(), root.clone(), store).unwrap();
        legacy.continue_saved().unwrap();
        assert!(legacy.snapshot().pending_presentation_restore.is_none());
        legacy.step(Vec2::ZERO, 0., 0.1).unwrap();
        assert!(legacy.state().unwrap().clock.ticks() > expected.clock.ticks());
        drop(legacy);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn presentation_restore_ack_refused_load_does_not_create_a_hold() {
        let root = root();
        let store = SaveStore::new(&root, 42);
        let mut client = Client::fixture_shared(authority(), root.clone(), store.clone()).unwrap();
        client.require_presentation_restore_ack().unwrap();
        client.enter("Explorer".into()).unwrap();
        if let Some(epoch) = client.snapshot().pending_presentation_restore {
            client.finish_presentation_restore(epoch).unwrap();
        }
        let before = client.snapshot().presentation_epoch;
        assert!(client.load(&store).is_err());
        assert_eq!(client.snapshot().presentation_epoch, before);
        assert_eq!(client.snapshot().pending_presentation_restore, None);
        client.step(Vec2::ZERO, 0., 0.1).unwrap();
        drop(client);
        std::fs::remove_dir_all(root).unwrap();
    }
}
