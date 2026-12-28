//! Optional owned music and authored effects through one native mix; no guessed track mapping.
//!
//! [`Director`] holds the original music switching rules: eight slots (field
//! day, field night, solo battle, party battle, mount, death 111, Mog House
//! 126, fishing 129/136), the first matching rule picks the slot (Mog House,
//! dead, mounted, fishing, battle, field), battle is "engaged" or a monster
//! claimed by the party within 45 units, solo when the party list holds only
//! the player, field day at Vana'diel hours 6-17. A change fades out over 60
//! ticks (at least 30), waits 4 ticks and starts the new track at its slot
//! volume; leaving a field slot keeps its play position, and only returning
//! from a battle or fishing slot to that same field slot fades in (60 ticks)
//! from the kept position. The original receives the five zone slot ids
//! (0-4) from the server at zone-in. Without zone music the engine has one
//! optional track (`FFXI_BGM_FILE` or the bundle's) in every slot and the
//! director never switches.
//!
//! Stage S4b: the engine is its own server and sends the zone slots from
//! its table (`asset_cache::zone_music`: LandSandBoat's zone music, with
//! the engine's own mount slot). With the private zone music cache (`FFXI_ZONE_MUSIC`)
//! a catalog world's Bgm streams the slot tracks through one switching
//! stream: each change fades out, then the new track starts (decoded off
//! the render thread, fitted to 48 kHz stereo); leaving a field track keeps
//! its frame and returning to it from battle resumes there with the fade-in.
//! The death track plays once.
use asset_cache::zone_music::{Row, ZoneMusic};
use audio::playback::Playback;
use std::{
    collections::HashMap,
    sync::{mpsc, Arc},
};
use winit::keyboard::KeyCode;

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Settings {
    muted: bool,
    volume: u32,
}
impl Settings {
    fn key(&mut self, key: KeyCode, repeat: bool) -> bool {
        if !matches!(key, KeyCode::KeyM | KeyCode::F6 | KeyCode::F7) {
            return false;
        }
        if !repeat {
            match key {
                KeyCode::KeyM => self.muted = !self.muted,
                KeyCode::F6 => self.volume = self.volume.saturating_sub(5),
                KeyCode::F7 => self.volume = (self.volume + 5).min(100),
                _ => unreachable!(),
            }
        }
        true
    }
    fn gain(&self) -> u32 {
        if self.muted {
            0
        } else {
            self.volume
        }
    }
}

/// The original music slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    FieldDay = 0,
    FieldNight = 1,
    SoloBattle = 2,
    PartyBattle = 3,
    Mount = 4,
    Death = 5,
    MogHouse = 6,
    Fishing = 7,
}
/// Fixed original track ids of the death and Mog House slots.
pub(crate) const DEATH_TRACK: u16 = asset_cache::zone_music::DEATH_TRACK;
use asset_cache::zone_music::{BIG_FISH_TRACK, CHOCOBO_TRACK, FISHING_TRACK};
#[cfg(test)]
pub(crate) const MOG_HOUSE_TRACK: u16 = asset_cache::zone_music::MOG_HOUSE_TRACK;
/// Battle is triggered by a party-claimed monster within this distance.
pub(crate) const CLAIM_RANGE: f32 = 45.;
/// Fade-out ticks, its minimum, the silent gap and the fade-in ticks.
pub(crate) const FADE_OUT: u32 = 60;
pub(crate) const FADE_OUT_MIN: u32 = 30;
pub(crate) const GAP: u32 = 4;
pub(crate) const FADE_IN: u32 = 60;

/// What the player is doing, for the slot rules.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Situation {
    pub mog_house: bool,
    pub dead: bool,
    pub mounted: bool,
    pub fishing: bool,
    /// What is on the line is of the large kind.
    pub big_fish: bool,
    pub engaged: bool,
    pub claimed_nearby: bool,
    /// Party list size including the player.
    pub party: usize,
    /// Vana'diel hour 0-23.
    pub hour: u32,
}

/// The slot the original plays, or `None` to leave the music unchanged
/// (fishing without a fishing track). `ids` are the eight slot track ids
/// (0 = none).
pub(crate) fn choose(s: Situation, ids: &[u16; 8]) -> Option<Slot> {
    Some(if s.mog_house {
        Slot::MogHouse
    } else if s.dead {
        Slot::Death
    } else if s.mounted && ids[Slot::Mount as usize] != 0 {
        Slot::Mount
    } else if s.fishing {
        if ids[Slot::Fishing as usize] == 0 {
            return None;
        }
        Slot::Fishing
    } else if let Some(battle) = (s.engaged || s.claimed_nearby)
        .then_some(if s.party <= 1 {
            Slot::SoloBattle
        } else {
            Slot::PartyBattle
        })
        // ENGINE: an area whose battle slot names no track (LandSandBoat
        // gives the Cloisters and a few others 0) keeps its field music in
        // a fight rather than falling silent.
        .filter(|b| ids[*b as usize] != 0)
    {
        battle
    } else if (6..18).contains(&s.hour) {
        Slot::FieldDay
    } else {
        Slot::FieldNight
    })
}

/// One track change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Change {
    pub to: u16,
    pub slot: Slot,
    /// Fade-out ticks of the playing track (none when nothing plays).
    pub fade_out: u32,
    /// Fade-in ticks (resuming the kept field position), or 0 to start at
    /// full volume.
    pub fade_in: u32,
    /// The left field track's position is kept for a later return.
    pub keep_position: bool,
    /// The new track resumes from the kept position.
    pub resume: bool,
}

/// The original switching and fade sequence over the slot ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Director {
    ids: [u16; 8],
    playing: Option<(Slot, u16)>,
    kept: Option<Slot>,
    /// Ticks into the current change and the change itself.
    change: Option<(u32, Change)>,
    /// Stage S4b: whether the current change's new track has started, and
    /// a started change not yet taken by the stream.
    started: bool,
    due: Option<Change>,
}
impl Director {
    pub fn new(ids: [u16; 8]) -> Self {
        Self {
            ids,
            playing: None,
            kept: None,
            change: None,
            started: false,
            due: None,
        }
    }
    /// The engine's single optional track in every zone slot; no fixed
    /// tracks are loaded, so the music never switches.
    pub fn single(track: u16) -> Self {
        Self::new([track, track, track, track, 0, track, track, 0])
    }
    /// Re-evaluates the rules; returns a new change when the chosen slot's
    /// track differs from the one playing.
    pub fn update(&mut self, s: Situation) -> Option<Change> {
        // The fishing slot holds one of two tracks, by what is on the line.
        let fishing = &mut self.ids[Slot::Fishing as usize];
        if s.fishing && [FISHING_TRACK, BIG_FISH_TRACK].contains(fishing) {
            *fishing = if s.big_fish {
                BIG_FISH_TRACK
            } else {
                FISHING_TRACK
            };
        }
        let slot = choose(s, &self.ids)?;
        let to = self.ids[slot as usize];
        if self.playing.map(|p| p.1) == Some(to) {
            return None;
        }
        let field = |s: Slot| matches!(s, Slot::FieldDay | Slot::FieldNight);
        let from = self.playing.map(|p| p.0);
        let keep_position = from.is_some_and(field);
        let resume = !keep_position
            && from
                .is_some_and(|f| matches!(f, Slot::SoloBattle | Slot::PartyBattle | Slot::Fishing))
            && self.kept == Some(slot);
        self.kept = if keep_position { from } else { None };
        let change = Change {
            to,
            slot,
            fade_out: if from.is_some() {
                FADE_OUT.max(FADE_OUT_MIN)
            } else {
                0
            },
            fade_in: if resume { FADE_IN } else { 0 },
            keep_position,
            resume,
        };
        self.playing = Some((slot, to));
        self.change = Some((0, change));
        self.started = false;
        Some(change)
    }
    /// Advances one tick; the music gain (0..1) of the change in progress.
    pub fn tick(&mut self) -> f32 {
        let Some((t, c)) = &mut self.change else {
            return 1.;
        };
        *t += 1;
        let t = *t;
        // The silent gap follows a fade-out; a first track starts at once.
        let gap = if c.fade_out > 0 { GAP } else { 0 };
        if t >= c.fade_out + gap && !self.started {
            self.started = true;
            self.due = Some(*c);
        }
        if t < c.fade_out {
            1. - t as f32 / c.fade_out as f32
        } else if t < c.fade_out + gap {
            0.
        } else if c.fade_in > 0 && t < c.fade_out + gap + c.fade_in {
            (t - c.fade_out - gap) as f32 / c.fade_in as f32
        } else {
            self.change = None;
            1.
        }
    }
    /// Stage S4b: the change whose new track starts now (once, after its
    /// fade-out and gap).
    pub fn take_start(&mut self) -> Option<Change> {
        self.due.take()
    }
}

/// The slot situation of the engine's state. re775: an open Mog House visit
/// plays the Mog House slot. ENGINE: the fishing music plays while something
/// is on the line, not while the line only waits.
pub(crate) fn situation(state: &world_core::authority::State) -> Situation {
    let claimed_nearby = state
        .practice
        .filter(|r| r.outcome == world_core::practice::Outcome::Active)
        // Not before a spell under way reaches it.
        .filter(|r| !state.aggro.unaware(r.opponent.npc_id()))
        .and_then(|r| state.npcs.iter().find(|n| n.id == r.opponent.npc_id()))
        .is_some_and(|n| n.position.distance(state.player.position) <= CLAIM_RANGE);
    let party = 1 + if state.party_battle.used() {
        state.career.party().members().count()
    } else {
        0
    };
    let line = &state.fishing_session;
    let hook = line.hook.as_ref().filter(|_| line.active());
    Situation {
        dead: state.health.hp == 0,
        engaged: state.auto_attack.is_some(),
        claimed_nearby,
        party,
        hour: state.clock.calendar().game_minute / 60,
        mog_house: state.mog_house.inside(),
        mounted: state.ride.is_some(),
        fishing: hook.is_some(),
        big_fish: hook.is_some_and(|h| h.size == 1 || h.legendary),
    }
}

/// Stage S4b: the private zone music cache and the table in force.
#[derive(Clone)]
pub struct ZoneTracks {
    cache: Arc<ZoneMusic>,
    /// The owned tracks no area plays, which events ask for by number
    /// (`FFXI_EVENT_MUSIC`); absent in a build made before it existed.
    events: Option<Arc<ZoneMusic>>,
    rows: Arc<Vec<Row>>,
}
/// The event music cache of `FFXI_EVENT_MUSIC`, if it is set and opens.
fn event_tracks() -> Option<Arc<ZoneMusic>> {
    let path = std::env::var_os("FFXI_EVENT_MUSIC")?;
    match ZoneMusic::open(std::path::Path::new(&path)) {
        Ok(cache) => {
            log::info!("event music: {} more cached tracks", cache.tracks().count());
            Some(Arc::new(cache))
        }
        Err(error) => {
            log::warn!("event music cache unavailable ({error}); event-only tracks stay silent");
            None
        }
    }
}
impl ZoneTracks {
    /// `FFXI_ZONE_MUSIC` (the cache) and the compiled table, or the table
    /// file `FFXI_ZONE_MUSIC_TABLE`. Unset: no zone music.
    pub fn from_environment() -> Option<Self> {
        let path = std::env::var_os("FFXI_ZONE_MUSIC")?;
        let rows = match std::env::var_os("FFXI_ZONE_MUSIC_TABLE") {
            Some(table) => std::fs::read_to_string(&table)
                .map_err(|e| e.to_string())
                .and_then(|text| asset_cache::zone_music::parse(&text)),
            None => Ok(asset_cache::zone_music::table()),
        };
        let opened = rows.and_then(|rows| {
            let cache = ZoneMusic::open(std::path::Path::new(&path))?;
            let missing: Vec<u16> = asset_cache::zone_music::tracks(&rows)
                .into_iter()
                .filter(|t| !cache.contains(*t))
                .collect();
            if !missing.is_empty() {
                log::warn!("zone music cache lacks tracks {missing:?}; those slots stay silent");
            }
            Ok(Self {
                cache: Arc::new(cache),
                events: event_tracks(),
                rows: Arc::new(rows),
            })
        });
        match opened {
            Ok(zone) => {
                log::info!(
                    "engine zone music: {} areas, {} cached tracks",
                    zone.rows.len(),
                    zone.cache.tracks().count()
                );
                Some(zone)
            }
            Err(error) => {
                log::warn!("zone music unavailable ({error}); single-track music");
                None
            }
        }
    }
    fn has(&self, track: u16) -> bool {
        self.cache.contains(track) || self.events.as_ref().is_some_and(|e| e.contains(track))
    }
    /// The eight director slot ids of `area`, if the table has it.
    pub fn ids(&self, area: &str) -> Option<[u16; 8]> {
        self.rows
            .iter()
            .find(|r| r.area == area)
            .map(Row::director_ids)
            .map(|mut ids| {
                // The chocobo's track, where the build has it.
                let mount = &mut ids[Slot::Mount as usize];
                if *mount == 0 && self.has(CHOCOBO_TRACK) {
                    *mount = CHOCOBO_TRACK;
                }
                ids
            })
    }
}

/// Stage S4b: one switching stream's tracks.
struct Streaming {
    zone: ZoneTracks,
    /// Fitted PCM of the current, kept and wanted tracks.
    decoded: HashMap<u16, Arc<formats::bgw::Music>>,
    loading: Option<(u16, mpsc::Receiver<Result<formats::bgw::Music, String>>)>,
    /// The track playing (or waiting for its decode), and its start frame.
    current: Option<u16>,
    waiting: Option<(u16, usize)>,
    /// The left field track and its frame.
    kept: Option<(u16, usize)>,
    /// Tracks that failed to load stay silent.
    failed: Vec<u16>,
}
impl Streaming {
    fn new(zone: ZoneTracks) -> Self {
        Self {
            zone,
            decoded: HashMap::new(),
            loading: None,
            current: None,
            waiting: None,
            kept: None,
            failed: Vec::new(),
        }
    }
    /// Starts decoding `track` off the render thread unless it is ready,
    /// loading or failed.
    fn request(&mut self, track: u16, rate: u32) {
        if track == 0
            || self.decoded.contains_key(&track)
            || self.failed.contains(&track)
            || self.loading.as_ref().is_some_and(|l| l.0 == track)
        {
            return;
        }
        if self.loading.is_some() {
            return; // the next poll requests the wanted track again
        }
        let (send, receive) = mpsc::sync_channel(1);
        let cache = match &self.zone.events {
            Some(events) if !self.zone.cache.contains(track) => events.clone(),
            _ => self.zone.cache.clone(),
        };
        let spawned = std::thread::Builder::new()
            .name("zone-music-decode".into())
            .spawn(move || {
                let fitted = cache
                    .decode(track)
                    .map(|m| audio::playback::fit(&m, rate, audio::playback::SWITCH_CHANNELS));
                let _ = send.send(fitted);
            });
        match spawned {
            Ok(_) => self.loading = Some((track, receive)),
            Err(error) => {
                log::warn!("zone music decode thread unavailable: {error}");
                self.failed.push(track);
            }
        }
    }
    /// Collects a finished decode; drops tracks no longer needed.
    fn poll(&mut self) {
        let Some((track, receive)) = &self.loading else {
            return;
        };
        let track = *track;
        match receive.try_recv() {
            Ok(Ok(music)) => {
                self.loading = None;
                self.decoded.insert(track, Arc::new(music));
            }
            Ok(Err(error)) => {
                self.loading = None;
                log::warn!("zone music track {track} unavailable: {error}");
                self.failed.push(track);
            }
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.loading = None;
                self.failed.push(track);
            }
        }
        let keep = [
            self.current,
            self.waiting.map(|w| w.0),
            self.kept.map(|k| k.0),
        ];
        self.decoded.retain(|t, _| keep.contains(&Some(*t)));
    }
}

/// An event's BGM volume (ops 0x5D and 0x5C A0/A1, SPEC-event-host-state):
/// the music's own gain moves linearly from `from` to `to` over `fade`
/// ticks. A track start returns it to full, as the client's track start
/// re-applies the configured volume.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EventVolume {
    serial: u32,
    from: f32,
    to: f32,
    fade: u32,
    t: u32,
}
impl EventVolume {
    fn gain(&self) -> f32 {
        if self.t >= self.fade {
            self.to
        } else {
            self.from + (self.to - self.from) * self.t as f32 / self.fade as f32
        }
    }
    fn tick(&mut self) {
        self.t = (self.t + 1).min(self.fade);
    }
}

/// How far to a side (-1 left, 1 right) a sound at `at` is heard at `eye`;
/// one behind the listener less so, as the original pans it. ENGINE: within
/// two metres it comes to the middle.
fn side(right: glam::Vec3, eye: glam::Vec3, at: glam::Vec3) -> f32 {
    const BEHIND: f32 = 0.65;
    let to = (at - eye).with_y(0.);
    let far = to.length();
    if far < 1e-3 {
        return 0.;
    }
    let ahead = to.dot(glam::Vec3::Y.cross(right));
    let pan = to.dot(right) / far * (far / 2.).min(1.);
    (if ahead < 0. { pan * BEHIND } else { pan }).clamp(-1., 1.)
}

pub struct Bgm {
    playback: Playback,
    right: std::cell::Cell<glam::Vec3>,
    fire: std::cell::RefCell<FireStream>,
    settings: Settings,
    observer: crate::sound::Observer,
    director: Director,
    gain: f32,
    /// re693 Settings: the player's master/music/effects/voice percents.
    levels: viewer::settings::AudioSettings,
    pub cues_submitted: u64,
    /// re704: the owned battle routines voice melee hits, misses and deaths
    /// (`FFXI_BATTLE_EFFECTS`), so the authored strike/hurt/downed tones,
    /// which the client does not have, stay silent.
    pub owned_battle: bool,
    /// Stage S4b: the zone tracks of a switching stream.
    streaming: Option<Streaming>,
    /// Gate E1: the zone slot ids an event's music replaced.
    event_saved: Option<[u16; 8]>,
    /// The event's BGM volume, until the next track starts.
    event_volume: Option<EventVolume>,
}
struct FireStream {
    /// `None`: the Fire stream runs on the caller's event clock.
    device: Option<String>,
    playback: Option<Playback>,
    active: bool,
    held: bool,
}
pub(crate) struct FireRestoreTicket {
    playback: Option<Playback>,
    ticket: audio::playback::checkpoint::RestoreTicket,
}
pub(crate) struct FireRestore {
    playback: Playback,
    ready: audio::playback::checkpoint::ReadyRestore,
}
/// A fresh Fire stream on the selected device, or on the event clock.
fn fire_playback(device: &Option<String>) -> Result<Playback, String> {
    match device {
        Some(device) => Playback::checkpointed_effects(device.clone()),
        None => Playback::checkpointed_effects_on_event_clock(),
    }
}
impl FireRestoreTicket {
    pub(crate) fn try_take(&mut self) -> Result<Option<FireRestore>, String> {
        let playback = self
            .playback
            .as_ref()
            .ok_or("Fire audio ticket already consumed")?;
        if playback.failed() {
            return Err("fresh Fire audio worker unavailable".into());
        }
        let Some(ready) = self.ticket.try_take()? else {
            return Ok(None);
        };
        Ok(Some(FireRestore {
            playback: self.playback.take().unwrap(),
            ready,
        }))
    }
}
impl FireRestore {
    pub(crate) fn stream(&self) -> u64 {
        self.ready.stream()
    }
    pub(crate) fn mapping(&self) -> &[(audio::voices::VoiceId, audio::voices::VoiceId)] {
        self.ready.mapping()
    }
}
impl Bgm {
    pub fn from_environment() -> Option<Self> {
        let music =
            std::env::var_os("FFXI_BGM_FILE").and_then(|path| {
                match asset_cache::music::load(std::path::Path::new(&path)) {
                    Ok(music) => Some(music),
                    Err(error) => {
                        log::warn!("optional BGM file {:?} unavailable: {error}", path);
                        None
                    }
                }
            });
        let result = Self::from_optional_pcm(music);
        match result {
            Ok(bgm) => Some(bgm),
            Err(error) => {
                log::warn!("optional audio unavailable: {error}");
                None
            }
        }
    }
    pub fn from_pcm(music: formats::bgw::Music) -> Result<Self, String> {
        Self::from_optional_pcm(Some(music))
    }
    pub fn from_optional_pcm(music: Option<formats::bgw::Music>) -> Result<Self, String> {
        let device = std::env::var("FFXI_AUDIO_DEVICE").unwrap_or_else(|_| "default".into());
        let playback = match music {
            Some(music) => Playback::start(music, device.clone())?,
            None => Playback::effects(device.clone())?,
        };
        Ok(Self::effects_with(playback, Some(device)))
    }
    /// Effects (and Fire) streams on the caller's event clock, for checks
    /// that run event frames faster than real time: voices end, stop and
    /// count against the voice limit at event frames, never wall-clock time.
    /// The caller advances it with [`Self::advance_event_frame`]; it opens
    /// no device.
    pub fn on_event_clock() -> Result<Self, String> {
        Ok(Self::effects_with(
            Playback::effects_on_event_clock()?,
            None,
        ))
    }
    /// One 60 Hz event frame of simulated time on event-clock streams; a
    /// device-paced stream ignores it.
    pub fn advance_event_frame(&self) {
        let frames = |playback: &Playback| {
            let rate = u64::from(playback.rate());
            debug_assert_eq!(rate % 60, 0, "event frames are whole stream frames");
            rate / 60
        };
        self.playback.advance_clock(frames(&self.playback));
        if let Some(fire) = &self.fire.borrow().playback {
            fire.advance_clock(frames(fire));
        }
    }
    /// `device: None` puts the Fire stream on the event clock too.
    fn effects_with(playback: Playback, device: Option<String>) -> Self {
        Self {
            fire: std::cell::RefCell::new(FireStream {
                device,
                playback: None,
                active: false,
                held: false,
            }),
            playback,
            right: Default::default(),
            settings: Settings {
                muted: false,
                volume: 35,
            },
            observer: crate::sound::Observer::default(),
            director: Director::single(1),
            gain: 1.,
            cues_submitted: 0,
            owned_battle: false,
            streaming: None,
            event_saved: None,
            event_volume: None,
            levels: viewer::settings::AudioSettings::default(),
        }
    }
    /// Stage S4b: a switching stream over the zone slot `ids` (see
    /// [`ZoneTracks::ids`]).
    pub fn zone(zone: ZoneTracks, ids: [u16; 8]) -> Result<Self, String> {
        let device = std::env::var("FFXI_AUDIO_DEVICE").unwrap_or_else(|_| "default".into());
        Self::zone_on(zone, ids, device)
    }
    fn zone_on(zone: ZoneTracks, ids: [u16; 8], device: String) -> Result<Self, String> {
        Ok(Self {
            right: Default::default(),
            fire: std::cell::RefCell::new(FireStream {
                device: Some(device.clone()),
                playback: None,
                active: false,
                held: false,
            }),
            playback: Playback::switching(device)?,
            settings: Settings {
                muted: false,
                volume: 35,
            },
            observer: crate::sound::Observer::default(),
            director: Director::new(ids),
            gain: 1.,
            cues_submitted: 0,
            owned_battle: false,
            streaming: Some(Streaming::new(zone)),
            event_saved: None,
            event_volume: None,
            levels: viewer::settings::AudioSettings::default(),
        })
    }
    /// One director update and tick: a change keeps the left field
    /// track's frame (the original's "keep position" at the change) and
    /// decodes the new track during the fade-out; the new track starts after
    /// the fade-out and gap.
    fn step(&mut self, situation: Situation) {
        if let Some(change) = self.director.update(situation) {
            log::info!("music slot {:?} (track {})", change.slot, change.to);
            if let Some(streaming) = &mut self.streaming {
                if change.keep_position {
                    streaming.kept = streaming
                        .current
                        .map(|t| (t, self.playback.music_position()));
                }
                let rate = self.playback.rate();
                streaming.request(change.to, rate);
            }
        }
        let gain = self.director.tick();
        if let Some(change) = self.director.take_start() {
            self.start(change);
        }
        if let Some(v) = &mut self.event_volume {
            v.tick();
            self.apply_event_volume();
        }
        self.stream();
        if gain != self.gain {
            self.gain = gain;
            self.set_volume();
        }
    }
    /// Stage S4b: start the change's track; a returning field track
    /// resumes from its kept frame.
    fn start(&mut self, change: Change) {
        let Some(streaming) = &mut self.streaming else {
            return;
        };
        let frame = match streaming.kept {
            Some((track, frame)) if change.resume && track == change.to => frame,
            _ => 0,
        };
        if !change.keep_position {
            streaming.kept = None;
        }
        log::info!(
            "music track {} starts at frame {frame} (fade-in {} ticks)",
            change.to,
            change.fade_in
        );
        streaming.current = Some(change.to);
        streaming.waiting = None;
        // The client's track start re-applies the configured volume.
        if self.event_volume.take().is_some() {
            self.playback.set_music_volume(u32::from(self.levels.music));
        }
        match streaming.decoded.get(&change.to) {
            Some(music) => {
                self.playback
                    .set_music(Some(music.clone()), frame, change.to == DEATH_TRACK);
            }
            None => {
                self.playback.set_music(None, 0, false);
                if change.to != 0 && !streaming.failed.contains(&change.to) {
                    streaming.waiting = Some((change.to, frame));
                }
            }
        }
    }
    /// Stage S4b: requests decodes and starts a track whose decode
    /// finished after its start time.
    fn stream(&mut self) {
        let rate = self.playback.rate();
        let Some(streaming) = &mut self.streaming else {
            return;
        };
        streaming.poll();
        if let Some((track, frame)) = streaming.waiting {
            if let Some(music) = streaming.decoded.get(&track) {
                self.playback
                    .set_music(Some(music.clone()), frame, track == DEATH_TRACK);
                streaming.waiting = None;
            } else if streaming.failed.contains(&track) {
                streaming.waiting = None;
            } else {
                streaming.request(track, rate);
            }
        }
        if let Some(track) = streaming.current {
            streaming.request(track, rate);
        }
    }
    /// Gate E1: an event's music. `Some(track)` plays that track in every
    /// slot through the ordinary director change (fade-out, then the new
    /// track); `None` restores the zone's slots. Only a switching (zone
    /// music) stream changes; a single-track stream keeps its music.
    pub fn set_event_track(&mut self, track: Option<u16>) {
        if self.streaming.is_none() {
            return;
        }
        match (track, self.event_saved) {
            (Some(t), saved) => {
                if saved.is_none() {
                    self.event_saved = Some(self.director.ids);
                }
                if self.director.ids != [t; 8] {
                    log::info!("event music: track {t}");
                    self.director.ids = [t; 8];
                }
            }
            (None, Some(saved)) => {
                log::info!("event music ends; zone slots restored");
                self.director.ids = saved;
                self.event_saved = None;
            }
            (None, None) => {}
        }
    }
    /// An event's BGM volume request (ops 0x5D / 0x5C A0/A1): each new
    /// request fades the music's own gain from where it is to the target.
    pub fn set_event_volume(&mut self, v: engine::event::BgmVolume) {
        if self.event_volume.is_some_and(|e| e.serial == v.serial) {
            return;
        }
        let from = self.event_volume.map_or(1., |e| e.gain());
        log::info!("event music volume {} over {} ticks", v.volume, v.fade);
        self.event_volume = Some(EventVolume {
            serial: v.serial,
            from,
            to: v.gain(),
            fade: v.fade,
            t: 0,
        });
        self.apply_event_volume();
    }
    /// The event ended: its request serials end with it (the next event
    /// counts from 1 again); the gain stays until the next track starts.
    pub fn event_volume_ended(&mut self) {
        if let Some(v) = &mut self.event_volume {
            v.serial = 0;
        }
    }
    /// The music's own gain an event set (1 when none).
    pub fn event_music_gain(&self) -> f32 {
        self.event_volume.map_or(1., |e| e.gain())
    }
    fn apply_event_volume(&self) {
        let event = (self.event_music_gain() * 100.).round() as u32;
        self.playback
            .set_music_volume(event * u32::from(self.levels.music) / 100);
    }
    /// re693 Settings: the player's audio levels. 100 everywhere is the
    /// mix the engine always had.
    pub(crate) fn set_levels(&mut self, levels: viewer::settings::AudioSettings) {
        if self.levels == levels {
            return;
        }
        self.levels = levels;
        self.set_volume();
        self.apply_event_volume();
        self.playback.set_effects_volume(u32::from(levels.effects));
        self.playback.set_voice_volume(u32::from(levels.voice));
        if let Some(fire) = &self.fire.borrow().playback {
            fire.set_effects_volume(u32::from(levels.effects));
            fire.set_voice_volume(u32::from(levels.voice));
        }
    }
    /// The stream volume: the F6/F7 setting (or mute) under the director's
    /// fade, scaled by the master level.
    fn stream_volume(&self) -> u32 {
        let base = (self.settings.gain() as f32 * self.gain).round() as u32;
        base * u32::from(self.levels.master) / 100
    }
    pub(crate) fn preferences(&self) -> Settings {
        self.settings
    }
    pub(crate) fn apply_preferences(&mut self, settings: Settings) {
        self.settings = settings;
        self.set_volume();
    }
    fn set_volume(&self) {
        self.playback.set_volume(self.stream_volume());
        if let Some(fire) = &self.fire.borrow().playback {
            fire.set_volume(self.stream_volume());
        }
    }
    pub fn reset_cues(&mut self) {
        self.observer.reset();
        self.playback.cancel_cues();
    }
    pub fn available(&self) -> bool {
        !self.playback.failed()
    }
    pub fn observe(&mut self, state: &world_core::authority::State, active: bool) {
        if active {
            self.step(situation(state));
        }
        for cue in self.observer.observe(state, active) {
            let owned = matches!(
                cue,
                audio::cues::Cue::Strike | audio::cues::Cue::Hurt | audio::cues::Cue::Downed
            );
            if owned && self.owned_battle {
                continue;
            }
            if self.playback.cue(cue) {
                self.cues_submitted += 1;
            }
        }
    }
    pub fn key(&mut self, key: KeyCode, repeat: bool) -> bool {
        let handled = self.settings.key(key, repeat);
        if handled {
            self.set_volume();
        }
        handled
    }
    /// One-shot owned PCM (S2n creation foley): mono samples at `rate`,
    /// resampled linearly to the stream rate and scaled by `gain`.
    pub fn play_pcm(&self, samples: &[i16], rate: u32, gain: f32) -> bool {
        let target = self.playback.rate();
        if samples.is_empty() || rate == 0 || !gain.is_finite() || gain <= 0. {
            return false;
        }
        let step = rate as f64 / target as f64;
        let count = ((samples.len() as f64) / step).floor() as usize;
        let out = (0..count)
            .map(|i| {
                let at = i as f64 * step;
                let j = at as usize;
                let a = f64::from(samples[j]);
                let b = f64::from(*samples.get(j + 1).unwrap_or(&samples[j]));
                ((a + (b - a) * at.fract()) * f64::from(gain.min(1.)))
                    .clamp(i16::MIN as f64, i16::MAX as f64) as i16
            })
            .collect();
        self.playback.pcm(out)
    }
    /// Owned action voice; PCM is baked, never decoded from the install here.
    pub fn play_voice(
        &self,
        pcm: &formats::bgw::Music,
        gain: f32,
    ) -> Option<audio::voices::VoiceId> {
        pcm.validate().ok()?;
        let mono = audio::playback::fit(pcm, self.playback.rate(), 1);
        self.playback
            .voice_with_loop(mono.samples, mono.loop_start, gain)
    }
    pub fn stop_voice(&self, voice: audio::voices::VoiceId, total: u32) -> bool {
        self.playback.stop_voice(voice, total)
    }
    pub fn voice_gain(&self, voice: audio::voices::VoiceId, gain: f32) -> bool {
        self.playback.voice_gain(voice, gain)
    }
    /// The listener's right-hand side (unit, level), once a frame.
    pub fn face(&self, right: glam::Vec3) {
        self.right.set(right.with_y(0.).normalize_or_zero());
    }
    /// Put `voice` on the side the sound at `at` is heard from at `eye`.
    pub fn voice_side(&self, voice: audio::voices::VoiceId, eye: glam::Vec3, at: glam::Vec3) {
        let pan = side(self.right.get(), eye, at);
        self.playback.voice_pan(voice, pan);
    }
    pub fn voice_active(&self, voice: audio::voices::VoiceId) -> bool {
        self.playback.voice_active(voice)
    }
    pub fn voice_epoch(&self) -> u64 {
        self.playback.identity()
    }
    /// Only witnessed Fire owners use this separate stream. Ordinary action,
    /// ambience, music and UI voices retain their existing mixer and ownership.
    pub(crate) fn play_fire_voice(
        &self,
        pcm: &formats::bgw::Music,
        gain: f32,
    ) -> Option<(u64, audio::voices::VoiceId)> {
        pcm.validate().ok()?;
        let mut state = self.fire.borrow_mut();
        if state.playback.is_none() {
            let playback = fire_playback(&state.device).ok()?;
            playback.set_volume(self.stream_volume());
            playback.set_voice_volume(u32::from(self.levels.voice));
            playback.set_active(state.active && !state.held);
            state.playback = Some(playback);
        }
        let playback = state.playback.as_ref()?;
        let mono = audio::playback::fit(pcm, playback.rate(), 1);
        playback
            .voice_with_loop(mono.samples, mono.loop_start, gain)
            .map(|id| (playback.identity(), id))
    }
    pub(crate) fn fire_voice_epoch(&self) -> Option<u64> {
        self.fire.borrow().playback.as_ref().map(Playback::identity)
    }
    /// Idempotent explicit scene-life teardown. An already retired/replaced
    /// epoch is complete; a newer stream is never stopped by this request.
    pub(crate) fn retire_fire_stream(&self, stream: u64) -> bool {
        let mut state = self.fire.borrow_mut();
        let retired = if state
            .playback
            .as_ref()
            .is_some_and(|p| p.identity() == stream)
        {
            state.held = false;
            state.playback.take()
        } else {
            None
        };
        drop(state);
        drop(retired);
        true
    }
    pub(crate) fn stop_fire_voice(
        &self,
        stream: u64,
        voice: audio::voices::VoiceId,
        total: u32,
    ) -> bool {
        self.fire
            .borrow()
            .playback
            .as_ref()
            .filter(|p| p.identity() == stream)
            .is_some_and(|p| p.stop_voice(voice, total))
    }
    pub(crate) fn fire_voice_gain(
        &self,
        stream: u64,
        voice: audio::voices::VoiceId,
        gain: f32,
    ) -> bool {
        self.fire
            .borrow()
            .playback
            .as_ref()
            .filter(|p| p.identity() == stream)
            .is_some_and(|p| p.voice_gain(voice, gain))
    }
    pub(crate) fn fire_voice_active(&self, stream: u64, voice: audio::voices::VoiceId) -> bool {
        self.fire
            .borrow()
            .playback
            .as_ref()
            .filter(|p| p.identity() == stream)
            .is_some_and(|p| p.voice_active(voice))
    }
    pub(crate) fn capture_fire_voices(
        &self,
        stream: u64,
        voices: &[audio::voices::VoiceId],
    ) -> Result<audio::playback::checkpoint::CaptureTicket, String> {
        self.fire
            .borrow()
            .playback
            .as_ref()
            .filter(|p| p.identity() == stream)
            .ok_or("Fire voice stream was replaced")?
            .capture_voices(voices)
    }
    pub(crate) fn stage_fire_voices(
        &self,
        snapshot: audio::voices::checkpoint::Snapshot,
        resources: Vec<audio::voices::checkpoint::RestoreResource>,
    ) -> Result<FireRestoreTicket, String> {
        let playback = fire_playback(&self.fire.borrow().device)?;
        playback.set_volume(self.stream_volume());
        playback.set_voice_volume(u32::from(self.levels.voice));
        let ticket = playback.stage_voices(snapshot, resources)?;
        Ok(FireRestoreTicket {
            playback: Some(playback),
            ticket,
        })
    }
    /// All other controller/effect/GPU candidates are validated before this
    /// synchronous publication. The old stream identity never controls a new
    /// numeric voice ID. Normal runtime device failure remains observable.
    pub(crate) fn publish_fire_restore(&self, restored: FireRestore) {
        let mut state = self.fire.borrow_mut();
        restored.playback.set_volume(self.stream_volume());
        restored
            .playback
            .set_voice_volume(u32::from(self.levels.voice));
        restored.playback.set_active(false);
        state.held = true;
        let old = state.playback.replace(restored.playback);
        restored.ready.commit();
        drop(state);
        drop(old);
    }
    pub(crate) fn fire_restore_committed(&self, stream: u64) -> Result<bool, String> {
        let state = self.fire.borrow();
        let playback = state
            .playback
            .as_ref()
            .filter(|p| p.identity() == stream)
            .ok_or("restored Fire stream was replaced")?;
        if playback.failed() {
            return Err("restored Fire audio worker failed".into());
        }
        Ok(playback.restore_committed())
    }
    /// Only after the worker commit ACK, frozen first GPU frame and matching
    /// host release. A stale stream cannot release a newer held continuation.
    pub(crate) fn release_fire_restore(&self, stream: u64) -> bool {
        let mut state = self.fire.borrow_mut();
        let Some(playback) = state.playback.as_ref().filter(|p| p.identity() == stream) else {
            return false;
        };
        if !playback.restore_committed() {
            return false;
        }
        playback.set_active(state.active);
        state.held = false;
        true
    }
    pub fn active(&self, active: bool) {
        self.playback.set_active(active);
        let mut state = self.fire.borrow_mut();
        state.active = active;
        if let Some(playback) = &state.playback {
            playback.set_active(active && !state.held);
        }
    }

    pub fn line(&self) -> String {
        if self.playback.failed() {
            "Audio unavailable".into()
        } else if self.settings.muted {
            "Audio muted | Shift+M unmute, F6/F7 volume".into()
        } else {
            format!(
                "Audio {}% | Shift+M mute, F6/F7 volume",
                self.settings.volume
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn event_bgm_volume_fades_the_music_gain_and_applies_each_request_once() {
        let mut bgm = Bgm::on_event_clock().unwrap();
        assert_eq!(bgm.event_music_gain(), 1.);
        let request = |serial, volume, fade| engine::event::BgmVolume {
            serial,
            tick: 0,
            volume,
            fade,
        };
        bgm.set_event_volume(request(1, 0, 4));
        assert_eq!(bgm.playback.music_volume(), 100, "the fade starts at 1");
        let mut gains = Vec::new();
        for _ in 0..5 {
            bgm.step(Situation::default());
            gains.push(bgm.playback.music_volume());
        }
        assert_eq!(gains, [75, 50, 25, 0, 0]);
        // The same request again changes nothing; a new one fades from 0.
        bgm.set_event_volume(request(1, 0, 4));
        assert_eq!(bgm.event_music_gain(), 0.);
        bgm.set_event_volume(request(2, 127, 2));
        bgm.step(Situation::default());
        assert_eq!(bgm.playback.music_volume(), 50);
        bgm.step(Situation::default());
        assert_eq!(bgm.playback.music_volume(), 100);
        // A new event's first request (serial 1) is not mistaken for one
        // already applied once the old event ended.
        bgm.event_volume_ended();
        bgm.set_event_volume(request(1, 0, 0));
        assert_eq!(bgm.playback.music_volume(), 0, "fade 0 is immediate");
    }
    #[test]
    fn mute_repeat_and_bounded_volume() {
        let mut s = Settings {
            muted: false,
            volume: 35,
        };
        s.key(KeyCode::KeyM, false);
        assert_eq!(s.gain(), 0);
        s.key(KeyCode::KeyM, true);
        assert!(s.muted);
        s.key(KeyCode::F7, false);
        assert_eq!(s.volume, 40);
        assert_eq!(s.gain(), 0);
        s.key(KeyCode::KeyM, false);
        assert_eq!(s.gain(), 40);
        for _ in 0..100 {
            s.key(KeyCode::F6, false);
        }
        assert_eq!(s.gain(), 0);
        for _ in 0..100 {
            s.key(KeyCode::F7, false);
        }
        assert_eq!(s.gain(), 100);
        assert!(!s.key(KeyCode::KeyW, false));
    }

    fn field(hour: u32) -> Situation {
        Situation {
            party: 1,
            hour,
            ..Situation::default()
        }
    }

    #[test]
    fn slot_rules_take_the_first_match() {
        let ids = [10, 11, 12, 13, 14, DEATH_TRACK, MOG_HOUSE_TRACK, 129];
        assert_eq!(choose(field(6), &ids), Some(Slot::FieldDay));
        assert_eq!(choose(field(17), &ids), Some(Slot::FieldDay));
        assert_eq!(choose(field(18), &ids), Some(Slot::FieldNight));
        assert_eq!(choose(field(5), &ids), Some(Slot::FieldNight));
        let engaged = Situation {
            engaged: true,
            ..field(12)
        };
        assert_eq!(choose(engaged, &ids), Some(Slot::SoloBattle));
        // ENGINE: no battle track keeps the field music.
        let mut quiet = ids;
        quiet[Slot::SoloBattle as usize] = 0;
        assert_eq!(choose(engaged, &quiet), Some(Slot::FieldDay));
        let party = Situation {
            party: 3,
            ..engaged
        };
        assert_eq!(choose(party, &ids), Some(Slot::PartyBattle));
        let nearby = Situation {
            claimed_nearby: true,
            ..field(12)
        };
        assert_eq!(choose(nearby, &ids), Some(Slot::SoloBattle));
        let fishing = Situation {
            fishing: true,
            ..engaged
        };
        assert_eq!(choose(fishing, &ids), Some(Slot::Fishing));
        let mut none = ids;
        none[7] = 0;
        assert_eq!(choose(fishing, &none), None, "no fishing track: unchanged");
        let mounted = Situation {
            mounted: true,
            ..fishing
        };
        assert_eq!(choose(mounted, &ids), Some(Slot::Mount));
        none[4] = 0;
        assert_eq!(choose(mounted, &none), None, "no mount track falls through");
        let dead = Situation {
            dead: true,
            ..mounted
        };
        assert_eq!(choose(dead, &ids), Some(Slot::Death));
        let home = Situation {
            mog_house: true,
            ..dead
        };
        assert_eq!(choose(home, &ids), Some(Slot::MogHouse));
    }

    #[test]
    fn riding_and_a_fish_on_the_line_have_their_music() {
        let mut big = Situation {
            fishing: true,
            ..field(12)
        };
        let ids = [10, 11, 12, 13, CHOCOBO_TRACK, 1, 2, FISHING_TRACK];
        let mut d = Director::new(ids);
        assert_eq!(d.update(big).unwrap().to, FISHING_TRACK);
        big.big_fish = true;
        assert_eq!(d.update(big).unwrap().to, BIG_FISH_TRACK);
        // An event's own track in every slot is left alone.
        d.ids = [77; 8];
        assert_eq!(d.update(big).unwrap().to, 77);
    }

    #[test]
    fn changes_fade_keep_and_resume_the_field_track() {
        let mut d = Director::new([10, 11, 12, 13, 0, DEATH_TRACK, MOG_HOUSE_TRACK, 0]);
        let first = d.update(field(12)).unwrap();
        assert_eq!((first.to, first.fade_out, first.fade_in), (10, 0, 0));
        assert_eq!(d.tick(), 1., "the first track starts at full volume");
        assert_eq!(d.update(field(13)), None, "same track: no change");
        while d.tick() < 1. || d.change.is_some() {}
        let fight = d
            .update(Situation {
                engaged: true,
                ..field(12)
            })
            .unwrap();
        assert_eq!(
            (
                fight.to,
                fight.fade_out,
                fight.fade_in,
                fight.keep_position,
                fight.resume
            ),
            (12, 60, 0, true, false)
        );
        // 60 ticks out, 4 silent, then full volume at once.
        let gains: Vec<f32> = (0..66).map(|_| d.tick()).collect();
        assert!((gains[29] - 0.5).abs() < 1e-6);
        assert_eq!(&gains[59..64], &[0., 0., 0., 0., 1.]);
        let back = d.update(field(12)).unwrap();
        assert_eq!(
            (back.to, back.fade_in, back.keep_position, back.resume),
            (10, 60, false, true)
        );
        let gains: Vec<f32> = (0..130).map(|_| d.tick()).collect();
        assert_eq!(gains[63], 0.);
        assert!((gains[93] - 0.5).abs() < 1e-6, "fades in over 60 ticks");
        assert_eq!(gains[129], 1.);
        // Field -> battle -> death -> field: the kept position is dropped.
        d.update(Situation {
            engaged: true,
            ..field(12)
        });
        d.update(Situation {
            dead: true,
            ..field(12)
        });
        let after = d.update(field(12)).unwrap();
        assert_eq!((after.fade_in, after.resume), (0, false));
        // Day -> night: a field change, kept but not resumed.
        let night = d.update(field(20)).unwrap();
        assert_eq!(
            (night.to, night.keep_position, night.resume),
            (11, true, false)
        );
    }

    #[test]
    fn a_change_starts_its_track_once_after_fade_and_gap() {
        let mut d = Director::new([10, 11, 12, 13, 0, DEATH_TRACK, MOG_HOUSE_TRACK, 0]);
        d.update(field(12)).unwrap();
        assert_eq!(d.take_start(), None, "nothing before the first tick");
        d.tick();
        assert_eq!(
            d.take_start().map(|c| c.to),
            Some(10),
            "first track at once"
        );
        assert_eq!(d.take_start(), None, "once");
        while d.change.is_some() {
            d.tick();
        }
        d.update(Situation {
            engaged: true,
            ..field(12)
        });
        let mut started = Vec::new();
        for t in 1..=70 {
            d.tick();
            if let Some(c) = d.take_start() {
                started.push((t, c.to, c.keep_position));
            }
        }
        assert_eq!(started, [(64, 12, true)], "after 60 out + 4 silent");
        d.update(field(12));
        let mut resumed = None;
        for t in 1..=70 {
            d.tick();
            if let Some(c) = d.take_start() {
                resumed = Some((t, c.to, c.resume));
            }
        }
        assert_eq!(resumed, Some((64, 10, true)));
        // A change replaced before its start never starts.
        d.update(Situation {
            engaged: true,
            ..field(12)
        });
        for _ in 0..10 {
            d.tick();
        }
        d.update(Situation {
            dead: true,
            ..field(12)
        });
        let mut all = Vec::new();
        for _ in 0..70 {
            d.tick();
            all.extend(d.take_start().map(|c| c.to));
        }
        assert_eq!(all, [DEATH_TRACK]);
    }

    #[test]
    fn the_zone_table_gives_every_catalog_area_switching_slots() {
        let rows = asset_cache::zone_music::table();
        let ronfaure = rows.iter().find(|r| r.area == "West Ronfaure").unwrap();
        let ids = ronfaure.director_ids();
        let mut d = Director::new(ids);
        assert_eq!(d.update(field(12)).map(|c| c.to), Some(109));
        assert_eq!(
            d.update(Situation {
                engaged: true,
                ..field(12)
            })
            .map(|c| c.to),
            Some(101)
        );
        assert_eq!(
            d.update(Situation {
                engaged: true,
                party: 3,
                ..field(12)
            })
            .map(|c| c.to),
            Some(103)
        );
        assert_eq!(
            d.update(Situation {
                dead: true,
                ..field(12)
            })
            .map(|c| c.to),
            Some(DEATH_TRACK)
        );
    }

    /// Stage S4b: a real switching stream over owned tracks: the field
    /// track starts, battle replaces it after the fade, and returning
    /// resumes the field track at its kept frame.
    #[test]
    #[cfg(target_os = "linux")]
    fn owned_tracks_switch_and_resume_on_a_null_stream() {
        let (Ok(root), Ok(_)) = (
            owned_tests::reference_var(),
            std::env::var("FFXI_TEST_AUDIO"),
        ) else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tracks = [101u16, 109].into_iter().collect();
        let streams = asset_cache::zone_music::collect(root, &tracks).unwrap();
        let dir = std::env::temp_dir().join(format!("s4b-music-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("zone.music");
        std::fs::write(&path, asset_cache::zone_music::encode(&streams).unwrap()).unwrap();
        let zone = ZoneTracks {
            cache: Arc::new(ZoneMusic::open(&path).unwrap()),
            events: None,
            rows: Arc::new(Vec::new()),
        };
        let mut bgm = Bgm::zone_on(zone, [109, 109, 101, 101, 0, 0, 0, 0], "null".into()).unwrap();
        bgm.active(true);
        let run = |bgm: &mut Bgm, s: Situation, ticks: usize| {
            for _ in 0..ticks {
                bgm.step(s);
                std::thread::sleep(std::time::Duration::from_millis(16));
            }
        };
        run(&mut bgm, field(12), 90);
        let streaming = bgm.streaming.as_ref().unwrap();
        assert_eq!(streaming.current, Some(109));
        assert!(streaming.waiting.is_none(), "decoded");
        let before = bgm.playback.music_position();
        assert!(before > 0, "the field track plays");
        run(
            &mut bgm,
            Situation {
                engaged: true,
                ..field(12)
            },
            80,
        );
        let streaming = bgm.streaming.as_ref().unwrap();
        assert_eq!(streaming.current, Some(101));
        let (kept_track, kept) = streaming.kept.unwrap();
        assert_eq!(kept_track, 109);
        assert!(kept >= before, "the field frame is kept at the change");
        run(&mut bgm, field(12), 66);
        assert_eq!(bgm.streaming.as_ref().unwrap().current, Some(109));
        assert!(
            bgm.playback.music_position() >= kept,
            "resumed from the kept frame"
        );
        assert!(!bgm.playback.failed());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_single_engine_track_never_switches() {
        let mut d = Director::single(1);
        assert!(d.update(field(12)).is_some());
        for s in [
            Situation {
                engaged: true,
                ..field(12)
            },
            Situation {
                party: 4,
                claimed_nearby: true,
                ..field(2)
            },
            Situation {
                dead: true,
                ..field(12)
            },
            field(23),
        ] {
            assert_eq!(d.update(s), None);
        }
    }
}
