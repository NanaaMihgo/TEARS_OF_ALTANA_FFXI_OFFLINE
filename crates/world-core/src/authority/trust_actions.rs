//! re823: Trust in the authority (`crate::trust`): the nation Trust quests
//! and the later teachers (owned events on the maw channel, as the other
//! quest lines), calling and releasing alter egos and character companions
//! under LandSandBoat's summon rules, and the gambit decisions of every
//! seated alter ego before the companion tick.
use super::*;
use crate::gambit;
use crate::jobs::Job;
use crate::trust::{self, AlterEgo, Event, Kind, Seat, Status};

/// The Trust intent (request extension page 1, code 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    /// Cast a learned Trust spell.
    Call(u16),
    /// Call the character companion the host staged for roster row `row`
    /// with role preset `preset`.
    CallCharacter { row: u8, preset: gambit::Preset },
    /// Release the alter ego in this seat.
    Release(crate::party::Member),
    /// Release every alter ego.
    ReleaseAll,
    /// re824: trade the cipher held to the Trust giver in the open dialogue.
    TradeCipher,
    /// re875: the character companion of roster row `row` changes the item
    /// in its equipment `slot` (from its own save, which the host writes
    /// before the authority sees this intent; see `Session::equipped`).
    EquipCharacter {
        row: u8,
        slot: crate::loadout::Slot,
        item: Option<crate::inventory::Item>,
    },
    /// The character companion of roster row `row` takes another main job,
    /// or (`support`) another support job (`None`: none), of those it has
    /// unlocked; written into its own save as its equipment is.
    ChangeCharacterJob {
        row: u8,
        support: bool,
        job: Option<Job>,
    },
}
impl Intent {
    pub fn encode(self) -> [u8; 4] {
        match self {
            Self::Call(spell) => {
                let [a, b] = spell.to_le_bytes();
                [1, a, b, 0]
            }
            Self::CallCharacter { row, preset } => [2, row, preset as u8, 0],
            Self::Release(m) => [3, m as u8, 0, 0],
            Self::ReleaseAll => [4, 0, 0, 0],
            Self::TradeCipher => [5, 0, 0, 0],
            // re875: the row (a roster holds at most eight) and the slot
            // share a byte; the item id (every engine id is below 65536,
            // 0: empty) takes the other two.
            Self::EquipCharacter { row, slot, item } => {
                let [a, b] = item.map_or(0, |i| i as u32 as u16).to_le_bytes();
                [6, (row << 4) | slot as u8, a, b]
            }
            Self::ChangeCharacterJob { row, support, job } => {
                [7, row, u8::from(support), job.map_or(0, |j| j as u8)]
            }
        }
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let [kind, a, c, d] = b else {
            return Err("Trust intent size".into());
        };
        let intent = match kind {
            1 => Self::Call(u16::from_le_bytes([*a, *c])),
            2 => Self::CallCharacter {
                row: *a,
                preset: gambit::Preset::decode(*c)?,
            },
            3 => Self::Release(crate::party::Member::decode(*a)?),
            4 => Self::ReleaseAll,
            5 => Self::TradeCipher,
            6 => {
                let id = u16::from_le_bytes([*c, *d]);
                Self::EquipCharacter {
                    row: *a >> 4,
                    slot: crate::loadout::Slot::decode(*a & 15)?,
                    item: if id == 0 {
                        None
                    } else {
                        Some(crate::inventory::Item::decode(u32::from(id))?)
                    },
                }
            }
            7 => Self::ChangeCharacterJob {
                row: *a,
                support: *c != 0,
                job: (*d != 0).then(|| Job::decode(*d)).transpose()?,
            },
            _ => return Err("Unknown Trust intent".into()),
        };
        if intent.encode() != [*kind, *a, *c, *d] {
            return Err("Noncanonical Trust intent".into());
        }
        Ok(intent)
    }
}

/// What is being called.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Calling {
    Trust(u16),
    Character(AlterEgo),
}
impl Calling {
    fn name(&self) -> &'static str {
        match self {
            Self::Trust(s) => trust::get(*s).map_or("Alter ego", |t| t.name),
            Self::Character(a) => trust::static_name(&a.name),
        }
    }
    /// The recast clock's key: the Trust spell, or (above the Trust ids) a
    /// hash of the character companion's name, so each has its own recast.
    fn recast_key(&self) -> u16 {
        match self {
            Self::Trust(s) => *s,
            Self::Character(a) => {
                let h = a
                    .name
                    .to_ascii_lowercase()
                    .bytes()
                    .fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
                        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
                    });
                trust::COMPANION_KEY | (h as u16 & 0x7fff)
            }
        }
    }
    fn job(&self) -> Job {
        match self {
            Self::Trust(s) => trust::get(*s).map_or(Job::Warrior, |t| t.main),
            Self::Character(a) => a.job,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cast {
    pub calling: Calling,
    pub remaining: u16,
    pub total: u16,
    pub from: Vec3,
}

/// Session state (never saved; re830: a checkpoint carries the running
/// call recasts with its Trust record, `State::trust_record`; re831: the
/// host keeps them in a sidecar beside the save, not in TRU1).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Session {
    pub cast: Option<Cast>,
    /// (spell, tick it may be cast again).
    pub recasts: Vec<(u16, u64)>,
    /// Per seat, per gambit index: the tick the gambit may fire again.
    pub retry: [[u64; 32]; 6],
    /// Per seat: the enemy Valaineral last used Uriel Blade on by his own
    /// check, and when.
    pub uriel: [Option<(u32, u64)>; 6],
    /// The character companions the host read (read-only) for the roster
    /// rows the player picked, by row.
    pub staged: Vec<(u8, AlterEgo)>,
    /// re875: each character companion's equipped bag as the host last read
    /// it from its own save (`None`: unreadable), by name; a seated
    /// companion fights with it (`party_battle::seat_gear`).
    pub gear: Vec<(String, Option<crate::inventory::Bag>)>,
    /// re875: the outcome of the host's write for the next
    /// `Intent::EquipCharacter` (the companion's name, or the refusal).
    pub equipped: Option<Result<String, &'static str>>,
    /// The outcome of the host's write for the next
    /// `Intent::ChangeCharacterJob`.
    pub rejobbed: Option<Result<String, &'static str>>,
    /// re875: the (level, bag) each seat's gear profile was computed for.
    pub gear_for: [Option<(u8, crate::inventory::Bag)>; 6],
}

impl Session {
    /// re830: a session after a restore: the call recasts the checkpoint's
    /// TRU1 carried, from its clock `now`.
    pub fn resumed(record: &trust::Record, now: u64) -> Self {
        Self {
            recasts: record
                .recasts()
                .map(|(key, left)| (key, now + u64::from(left)))
                .collect(),
            ..Self::default()
        }
    }
}

/// Seconds an alter ego takes to cast for a character companion (the
/// shortest Trust casting time).
const CHARACTER_CAST_MS: u32 = 2000;
/// Recast for a character companion (the Trust spells' own recast).
const CHARACTER_RECAST_MS: u32 = 240_000;

fn zone(state: &State) -> Option<u16> {
    state.area.as_ref().map(|a| a.binding().area_ordinal)
}
fn level(state: &State) -> u8 {
    crate::melee_skills::career_level(state.career)
}
fn log(state: &mut State, events: impl IntoIterator<Item = Event>) {
    for e in events {
        state
            .battle
            .push(state.clock.ticks(), crate::battle::Kind::Trust(e));
    }
}
/// The battle-log line of Trust `spell` learned here.
fn learned(state: &State, spell: u16) -> Event {
    Event::Learned {
        spell,
        zone: zone(state).unwrap_or(0),
    }
}
fn play(state: &mut State, zone: u16, event: u16, params: [i32; 8]) {
    let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
    state.maw_event = Some((zone, event, serial, Some(params)));
}

impl State {
    /// re823: why `calling` cannot be called now (LandSandBoat's
    /// `xi.trust.canCast`), or `None`.
    pub fn trust_call_blocker(&self, calling: &Calling) -> Option<&'static str> {
        if self.career.campaign().is_none() || self.career.main().is_none() {
            return Some("Alter egos answer only a nation's adventurer");
        }
        match calling {
            Calling::Trust(spell) => {
                if trust::get(*spell).is_none() {
                    return Some("Unknown Trust spell");
                }
                // re871: a battle's guest needs no learned spell.
                if !self.trust.learned(*spell) && self.trust.guest != *spell {
                    return Some("You have not learned that Trust spell");
                }
                if self.trust.seat_of(*spell).is_some() {
                    return Some("That alter ego is already in your party");
                }
                let pair = [trust::SHANTOTTO, trust::SHANTOTTO_II];
                if pair.contains(spell) && pair.iter().any(|s| self.trust.seat_of(*s).is_some()) {
                    return Some("Shantotto is already in your party");
                }
            }
            Calling::Character(a) => {
                if !self.trust.permit() {
                    return Some("Character companions answer a Trust permit holder");
                }
                if self.trust.seat_of_alter_ego(&a.name).is_some() {
                    return Some("That companion is already in your party");
                }
            }
        }
        if self.trust_session.cast.is_some() {
            return Some("You are already casting");
        }
        if !zone(self).is_some_and(trust::zone_admits) {
            return Some("You cannot call alter egos here");
        }
        if self.paused || self.conversation.is_open() || self.health.hp == 0 {
            return Some("You cannot call alter egos now");
        }
        if self.stars.inside() || self.career.solo_trial() {
            return Some("You cannot call alter egos in a solo trial");
        }
        if self.practice.is_some_and(|r| r.active()) {
            return Some("You cannot call alter egos while you have enmity");
        }
        if self.career.party().members().count() >= crate::party::MAX_MEMBERS {
            return Some("Your party is full");
        }
        // Four with Rhapsody in White, five with Rhapsody in Umber
        // (Rhapsodies of Vana'diel's key items, kept in the quest log).
        let limit = trust::call_limit(
            crate::rhapsodies::white(&self.quest_log),
            self.quest_log.has_key(crate::rov::RHAPSODY_IN_UMBER),
        );
        if self.trust.called() >= limit {
            return Some(match limit {
                3 => "You cannot call more than three alter egos",
                4 => "You cannot call more than four alter egos",
                _ => "You cannot call more than five alter egos",
            });
        }
        if self.trust_recast(calling) > 0 {
            return Some("That alter ego cannot be called yet");
        }
        if self.free_seat(calling.job()).is_none() {
            return Some("No companion seat is free");
        }
        None
    }
    fn free_seat(&self, job: Job) -> Option<crate::party::Member> {
        trust::seat_order(job)
            .into_iter()
            .find(|m| !self.career.party().is_active(*m) && !self.trust.seat(*m).is_bound())
    }
    /// re823: the learned Trust spells with their blockers, for the Magic
    /// menu's Trust list (name, spell, blocker).
    pub fn trust_list(&self) -> Vec<(&'static str, u16, Option<&'static str>)> {
        self.trust
            .learned_spells()
            .filter_map(|s| {
                trust::get(s).map(|t| (t.name, s, self.trust_call_blocker(&Calling::Trust(s))))
            })
            .collect()
    }
    /// re824: the cipher the open dialogue's Trust giver would take now
    /// (LandSandBoat's onTradeCipher: a permit, the cipher's alter ego not
    /// yet learned): the cipher and the giver's event.
    pub fn cipher_trade(&self) -> Option<(trust::Cipher, u16)> {
        self.cipher_for(self.conversation.npc_id()?)
    }
    /// The cipher the Trust giver `npc` would take now, and their event: with
    /// something offered in the trade window only that, else the first in
    /// the bag.
    fn cipher_for(&self, npc: u32) -> Option<(trust::Cipher, u16)> {
        let zone = zone(self)?;
        let name = &self.npcs.iter().find(|n| n.id == npc)?.name;
        let event = trust::cipher_event(zone, name)?;
        if !self.trust.permit() || self.career.campaign().is_none() {
            return None;
        }
        trust::CIPHERS
            .into_iter()
            .find(|c| {
                super::quest_log_actions::held(self, c.item as u16) > 0
                    && !self.trust.learned(c.spell)
            })
            .map(|c| (c, event))
    }
    /// re830: the Trust record as a checkpoint keeps it: the record with
    /// the call recasts still running (ticks left from now; in memory and
    /// the host's sidecar, never in TRU1's bytes since re831).
    pub fn trust_record(&self) -> trust::Record {
        let now = self.clock.ticks();
        self.trust.with_recasts(
            self.trust_session
                .recasts
                .iter()
                .filter(|(_, at)| *at > now)
                .map(|(key, at)| (*key, (*at - now).min(u64::from(u32::MAX)) as u32)),
        )
    }
    /// re830: the ticks before `calling` may be called again (0: ready).
    pub fn trust_recast(&self, calling: &Calling) -> u64 {
        let (id, now) = (calling.recast_key(), self.clock.ticks());
        self.trust_session
            .recasts
            .iter()
            .filter(|(s, _)| *s == id)
            .map(|(_, at)| at.saturating_sub(now))
            .max()
            .unwrap_or(0)
    }
    /// re823: the casting bar of a Trust call (name, elapsed, total ticks).
    pub fn trust_casting(&self) -> Option<(&'static str, u16, u16)> {
        self.trust_session
            .cast
            .as_ref()
            .map(|c| (c.calling.name(), c.total - c.remaining, c.total))
    }
}

/// The intent (`Command::Trust`).
pub(super) fn command(state: &mut State, intent: Intent) -> Result<bool, String> {
    match intent {
        Intent::Call(spell) => Ok(begin(state, Calling::Trust(spell))),
        Intent::CallCharacter { row, preset } => {
            let Some(mut a) = state
                .trust_session
                .staged
                .iter()
                .find(|(r, _)| *r == row)
                .map(|(_, a)| a.clone())
            else {
                return Ok(false);
            };
            a.preset = preset;
            Ok(begin(state, Calling::Character(a)))
        }
        Intent::Release(m) => Ok(release(state, m, false)),
        Intent::ReleaseAll => {
            let any = state.trust.called() > 0;
            release_all(state);
            Ok(any)
        }
        Intent::TradeCipher => Ok(trade_cipher(state)),
        Intent::EquipCharacter { .. } => {
            let outcome = state.trust_session.equipped.take();
            match outcome {
                Some(Ok(name)) => {
                    apply_gear(state, true);
                    log(state, [Event::Equipped(trust::static_name(&name))]);
                    Ok(true)
                }
                Some(Err(reason)) => {
                    log(state, [Event::Refused(reason)]);
                    Ok(false)
                }
                None => Ok(false),
            }
        }
        Intent::ChangeCharacterJob { .. } => match state.trust_session.rejobbed.take() {
            Some(Ok(name)) => {
                log(state, [Event::JobChanged(trust::static_name(&name))]);
                Ok(true)
            }
            Some(Err(reason)) => {
                log(state, [Event::Refused(reason)]);
                Ok(false)
            }
            None => Ok(false),
        },
    }
}

/// re875: give each seated character companion the profile of its own
/// equipment at the party level (`force`: recompute even when unchanged).
pub(super) fn apply_gear(state: &mut State, force: bool) {
    let level = state.party_battle.level();
    for m in crate::party::Member::ALL {
        let i = m as usize - 1;
        let seat = state.trust.seat(m);
        let bag = (seat.kind == Kind::AlterEgo)
            .then(|| {
                let name = seat.name();
                state
                    .trust_session
                    .gear
                    .iter()
                    .find(|(n, _)| n.eq_ignore_ascii_case(&name))
                    .and_then(|(_, b)| *b)
            })
            .flatten();
        let key = bag.map(|b| (level, b));
        if !force && state.trust_session.gear_for[i] == key {
            continue;
        }
        state.trust_session.gear_for[i] = key;
        let gear = match (bag, seat.job) {
            (Some(b), Some(job)) => crate::party_battle::seat_gear(job, level, &b),
            _ => None,
        };
        state.party_battle.set_seat_gear(m, gear);
    }
}

impl State {
    /// re875: why a character companion's equipment cannot be changed now
    /// (the player's own context: not paused, in dialogue or downed).
    pub fn trust_equip_blocker(&self) -> Option<&'static str> {
        if self.paused {
            return Some("Paused");
        }
        if self.conversation.is_open() {
            return Some("Close dialogue first");
        }
        if self.health.hp == 0 {
            return Some("Downed");
        }
        None
    }
}

/// re824: the cipher trade (LandSandBoat's onTradeCipher and the giver's
/// event finish): the cipher is taken, the giver's event plays with the
/// cipher's flags and item, and the alter ego is learned.
fn trade_cipher(state: &mut State) -> bool {
    state
        .conversation
        .npc_id()
        .is_some_and(|npc| take_cipher(state, npc))
}

fn take_cipher(state: &mut State, npc: u32) -> bool {
    let Some((c, event)) = state.cipher_for(npc) else {
        return false;
    };
    let Some(zone) = zone(state) else {
        return false;
    };
    let mut record = state.trust;
    record.learn(c.spell);
    if record.validate().is_err() || !state.inventory.remove(c.item, 1) {
        return false;
    }
    state.trust = record;
    play(
        state,
        zone,
        event,
        [0, 0, i32::from(c.flags), c.item as u32 as i32, 0, 0, 0, 0],
    );
    let learned = learned(state, c.spell);
    log(state, [Event::Traded(c.item), learned]);
    true
}

/// re824: the ciphers San d'Oria 2-3 hands over (LandSandBoat's Journey
/// Abroad: Halver's 505 at the mission's start; Journey to Windurst:
/// Kupipi's 238), when the alter ego is not learned and its cipher not
/// held. The record must already hold Trust progress (TRU1): a cipher is
/// a new item an older build's save reader refuses, so it only joins a
/// save that is already save166. Returns the cipher and the step's event
/// (whose eighth parameter, LandSandBoat's needs-cipher flag, is then set).
pub(super) fn mission_cipher(
    record: &trust::Record,
    inventory: &mut crate::inventory::Bag,
    storage: &crate::storage::Storage,
    before: crate::nation_mission::Progress,
    after: crate::nation_mission::Progress,
    actor: u32,
) -> Option<(crate::inventory::Item, u16)> {
    use crate::nation_mission::journey as j;
    if before.active() != Some(crate::nation_mission::Id::JourneyAbroad)
        && after.active() != Some(crate::nation_mission::Id::JourneyAbroad)
    {
        return None;
    }
    let (s0, s1, route) = (before.stage(), after.stage(), after.journey_route());
    let (cipher, event) = match (s0, s1, route, actor) {
        (0, 1, _, j::HALVER) => (trust::CIPHERS[0], 505),
        (2, 3, 2, j::KUPIPI) => (trust::CIPHERS[1], 238),
        _ => return None,
    };
    if !record.used()
        || record.learned(cipher.spell)
        || inventory.count(cipher.item) > 0
        || storage.count(cipher.item) > 0
        || !inventory.add(cipher.item, 1)
    {
        return None;
    }
    Some((cipher.item, event))
}

/// re824: after a San d'Oria step's event is published: the cipher's log
/// line and the event's needs-cipher parameter.
pub(super) fn cipher_given(
    battle: &mut crate::battle::Feed,
    tick: u64,
    event: &mut Option<crate::sandoria_events::Cue>,
    given: Option<(crate::inventory::Item, u16)>,
) {
    let Some((item, csid)) = given else {
        return;
    };
    battle.push(tick, crate::battle::Kind::Trust(Event::Obtained(item)));
    if let Some(cue) = event.as_mut().filter(|c| c.event == csid) {
        cue.params[7] = 1;
    }
}

fn begin(state: &mut State, calling: Calling) -> bool {
    if let Some(reason) = state.trust_call_blocker(&calling) {
        log(state, [Event::Refused(reason)]);
        return false;
    }
    let ms = match &calling {
        Calling::Trust(s) => trust::get(*s).map_or(CHARACTER_CAST_MS, |t| t.cast_ms),
        Calling::Character(_) => CHARACTER_CAST_MS,
    };
    let total = (ms * 60 / 1000).clamp(1, u32::from(u16::MAX)) as u16;
    log(state, [Event::Casting(calling.name())]);
    state.trust_session.cast = Some(Cast {
        calling,
        remaining: total,
        total,
        from: state.player.position,
    });
    true
}

/// Advance a call in progress; release fallen alter egos, and every alter
/// ego once the area changes (as in the original game).
pub(super) fn tick(state: &mut State) {
    tick_songs(state);
    // re875: a level change (or a restore) recomputes the companions' gear.
    apply_gear(state, false);
    let here = state.area.as_ref().map_or(0, |a| a.identity());
    if state.trust.called() > 0 && state.trust.area != here {
        release_all(state);
    }
    if let Some(mut cast) = state.trust_session.cast.take() {
        let moved = cast.from.distance(state.player.position) > 0.25;
        if moved || state.health.hp == 0 || state.practice.is_some_and(|r| r.active()) {
            log(state, [Event::Interrupted]);
        } else if cast.remaining > 1 {
            cast.remaining -= 1;
            state.trust_session.cast = Some(cast);
        } else if let Err(error) = join(state, cast.calling) {
            let _ = error;
            log(
                state,
                [Event::Refused("The alter ego could not join your party")],
            );
        }
    }
    for m in crate::party::Member::ALL {
        if state.trust.seat(m).is_bound()
            && state.party_battle.used()
            && state.career.party().is_active(m)
            && state.party_battle.actor(m).hp == 0
        {
            release(state, m, true);
        }
    }
}

fn join(state: &mut State, calling: Calling) -> Result<(), String> {
    // The rules may have changed while casting (the cast was taken).
    if let Some(reason) = state.trust_call_blocker(&calling) {
        log(state, [Event::Refused(reason)]);
        return Ok(());
    }
    let job = calling.job();
    let m = state.free_seat(job).ok_or("No companion seat is free")?;
    if !state.party_battle.used() {
        state.party_battle = crate::party_battle::State::adopt_for_alter_egos(
            state.career,
            state.party_battle,
            state.real_magic.party_enabled(),
        )?;
        state.trust.battle_for_alter_egos = true;
    }
    let was_recruited = state.career.party().is_recruited(m);
    let mut career = state.career;
    career.recruit_companion(m)?;
    if !career.invite_companion(m)? {
        return Err("Seat could not join the party".into());
    }
    let (seat, recast_ms, spell) = match &calling {
        Calling::Trust(s) => {
            let t = trust::get(*s).ok_or("Unknown Trust")?;
            (
                Seat {
                    kind: Kind::Trust(*s),
                    job: Some(t.main),
                    sub: t.sub,
                    was_recruited,
                    ..Seat::default()
                },
                t.recast_ms,
                *s,
            )
        }
        Calling::Character(a) => (
            Seat {
                kind: Kind::AlterEgo,
                preset: a.preset,
                job: Some(a.job),
                sub: a.sub,
                was_recruited,
                level: a.level,
                name: trust::name_bytes(&a.name)?,
            },
            CHARACTER_RECAST_MS,
            calling.recast_key(),
        ),
    };
    let mut record = state.trust;
    record.seats[m as usize - 1] = seat;
    record.area = state.area.as_ref().map_or(0, |a| a.identity());
    // The first Trust cast in the nation's field (the quest's step 2).
    if let Calling::Trust(s) = calling {
        for (i, q) in trust::QUESTS.iter().enumerate() {
            if q.first == s
                && record.quests[i] == Status::Accepted
                && record.first[i] == 1
                && zone(state).is_some_and(|z| q.fields.contains(&z))
            {
                record.first[i] = 2;
            }
        }
    }
    record.validate()?;
    state.career = career;
    state.trust = record;
    state
        .party_battle
        .bind_seats(trust::battle_seats(&state.trust));
    state.party_battle.seat_joined(m);
    // re875: a character companion fights with its own equipment.
    apply_gear(state, true);
    state.trust_session.retry[m as usize - 1] = [0; 32];
    let now = state.clock.ticks();
    let ready = now + u64::from(recast_ms) * 60 / 1000;
    state
        .trust_session
        .recasts
        .retain(|(s, at)| *s != spell && *at > now);
    state.trust_session.recasts.push((spell, ready));
    let name = trust::static_name(&seat.name());
    log(state, [Event::Called(name)]);
    Ok(())
}

/// re871: a story battle's guest alter ego (Trust `spell`, unlearned)
/// joins the party at once (no cast, no recast), under the summon rules
/// otherwise: `false` when it cannot (a full party, three alter egos out,
/// no free seat), the battle then fought without it.
pub(super) fn join_guest(state: &mut State, spell: u16) -> bool {
    if state.trust.seat_of(spell).is_some() {
        return true;
    }
    let calling = Calling::Trust(spell);
    let before = state.trust.guest;
    state.trust.guest = spell;
    if let Some(reason) = state.trust_call_blocker(&calling) {
        state.trust.guest = before;
        log(state, [Event::Refused(reason)]);
        return false;
    }
    let joined = join(state, calling).is_ok() && state.trust.seat_of(spell).is_some();
    // A guest leaves no recast behind (its spell is not the character's).
    state.trust_session.recasts.retain(|(s, _)| *s != spell);
    if !joined {
        state.trust.guest = before;
    }
    joined
}

/// re871: the guest alter ego leaves (the battle over, or before a save or
/// a departure): its seat is released and the record holds no guest.
pub(super) fn release_guest(state: &mut State) {
    let spell = state.trust.guest;
    if spell == 0 {
        return;
    }
    if let Some(m) = state.trust.seat_of(spell) {
        release(state, m, false);
    }
    state.trust.guest = 0;
    state.trust_session.recasts.retain(|(s, _)| *s != spell);
}

/// Release the alter ego of seat `m` (`fell`: it was defeated).
pub(super) fn release(state: &mut State, m: crate::party::Member, fell: bool) -> bool {
    let seat = state.trust.seat(m);
    if !seat.is_bound() {
        return false;
    }
    let name = trust::static_name(&seat.name());
    let mut career = state.career;
    if career.dismiss_companion(m).is_err() {
        return false;
    }
    if !seat.was_recruited {
        let _ = career.unrecruit_companion(m);
    }
    let _ = puppetmaster_toolkit_actions::retire_target(
        state,
        crate::pets::Target::Friendly(crate::pets::Recipient::Companion(m)),
    );
    state.career = career;
    // re851: what the alter ego held of the seat's enhancing record leaves
    // with it (the buffs it cast stay on the party, as in retail).
    state
        .party_battle
        .enhancing
        .release_member(m, seat.was_recruited);
    // A spell the player was casting on it has no target any more.
    if state.real_magic.cast().is_some_and(|c| c.friend == Some(m)) {
        state.real_magic.interrupt();
    }
    state.trust.seats[m as usize - 1] = Seat::default();
    // re871: a guest that leaves (or falls) is no longer the record's.
    if seat.kind == Kind::Trust(state.trust.guest) {
        state.trust.guest = 0;
    }
    if state.trust.called() == 0 {
        state.trust.area = 0;
    }
    state.party_battle.cancel_actions();
    state
        .party_battle
        .bind_seats(trust::battle_seats(&state.trust));
    if state.trust.called() == 0 && state.trust.battle_for_alter_egos {
        state.trust.battle_for_alter_egos = false;
        state.party_battle = state.party_battle.released_alter_egos();
    }
    log(
        state,
        [if fell {
            Event::Fell(name)
        } else {
            Event::Released(name)
        }],
    );
    true
}

impl Authority {
    /// A character who left the game comes back alone: the alter egos that
    /// were out when it was saved (by itself, on the way out, or before the
    /// game was closed) are dismissed, without a line in the log. Returns how
    /// many.
    pub fn dismiss_alter_egos(&mut self) -> usize {
        let state = self.state.as_mut();
        let out = state.trust.called();
        if out > 0 {
            let log = state.battle.clone();
            release_all(state);
            state.battle = log;
        }
        out
    }
    /// re851: before a save (and so before Return to Title or an exit), the
    /// companion seats are brought to what their occupants allow: a
    /// defeated alter ego the tick has not yet released leaves, and a seat
    /// no companion holds any longer keeps none of its enhancing record (an
    /// alter ego's Stoneskin recast or skill from an older build's session;
    /// an enhancing record those casts adopted without the character's
    /// additional magic).
    /// The effects they cast stay on the party, as a despawned Trust's do in
    /// retail. Returns how many seats were settled (0 for a valid state).
    pub fn settle_departed_companions(&mut self) -> usize {
        let state = self.state.as_mut();
        let mut settled = 0;
        for m in crate::party::Member::ALL {
            if state.trust.seat(m).is_bound()
                && state.party_battle.used()
                && state.career.party().is_active(m)
                && state.party_battle.actor(m).hp == 0
                && release(state, m, true)
            {
                settled += 1;
            }
        }
        // Only an alter ego's casts (before re851) could adopt the enhancing
        // record without the character's additional magic: none of it is
        // the character's.
        if state.party_battle.enhancing.enabled() && !state.real_magic.additional_enabled() {
            state.party_battle.enhancing = Default::default();
            settled += 1;
        }
        samurai_actions::settle_samurai_context(state);
        for m in crate::party::Member::ALL {
            let pb = &mut state.party_battle;
            if !state.trust.seat(m).is_bound()
                && (!pb.used() || !state.career.party().is_recruited(m))
                && pb.enhancing.holds(m)
            {
                pb.enhancing.release_member(m, false);
                settled += 1;
            }
        }
        settled
    }
}

/// Every alter ego leaves (a change of area, as in the original game).
pub(super) fn release_all(state: &mut State) {
    state.trust_session.cast = None;
    for m in crate::party::Member::ALL {
        release(state, m, false);
    }
}

/// re824: the Trust actors that are not residents: the Prince Royal's door
/// of Chateau d'Oraguille (Trion's teacher), an undrawn talk target at its
/// retail spot where it stands on this collision (unless the area already
/// holds the owned door).
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    if zone != trust::TRION_DOOR_ZONE {
        return Vec::new();
    }
    let at = Vec3::from(trust::TRION_DOOR_AT);
    collision
        .ground(Vec2::new(at.x, at.z), at.y + 2.)
        .filter(|g| (g.height - at.y).abs() <= 2.)
        .map(|g| Npc {
            id: trust::TRION_DOOR,
            name: trust::TRION_DOOR_NAME.into(),
            position: Vec3::new(at.x, g.height, at.z),
            pages: vec!["The door is firmly shut.".into()],
        })
        .into_iter()
        .collect()
}

/// Give a Trust giver or teacher with no talk page one (a session actor of
/// another line may stand there silent), so Interact reaches [`talk`].
pub(super) fn make_talkable(state: &mut State) {
    let Some(zone) = zone(state) else {
        return;
    };
    for npc in &mut state.npcs {
        if npc.pages.is_empty() && trust::npc(zone, &npc.name) {
            npc.pages = vec![crate::lsb_talk::page(&npc.name)];
        }
    }
}

/// Talking to `actor`: a Trust quest or teacher step. `true` when it
/// answered (the resident's own talk then stays silent).
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = zone(state) else {
        return false;
    };
    if state.career.campaign().is_none() {
        return false;
    }
    // re824: Trust: Trion at the Prince Royal's door (LandSandBoat `_6h0`):
    // nation rank 6, the San d'Oria permit, Trion not yet learned.
    if (zone, actor) == (trust::TRION_DOOR_ZONE, trust::TRION_DOOR) {
        let mut record = state.trust;
        if !trust::trion_teachable(state.nation_rank(), &record) {
            return false;
        }
        record.learn(trust::TRION);
        if record.validate().is_err() {
            return false;
        }
        state.trust = record;
        // The Trust memories (LandSandBoat's TrustMemory): Lightbringer
        // (San d'Oria 8-2, rank 9 after it) is the one this engine records.
        let memories = if state.career.campaign() == Some(crate::campaign::Campaign::SanDoria)
            && state.nation_rank() >= 9
        {
            2
        } else {
            0
        };
        play(
            state,
            zone,
            trust::TRION_EVENT,
            [0, 0, 0, memories, 0, 0, 0, 0],
        );
        let learned = learned(state, trust::TRION);
        log(state, [learned]);
        return true;
    }
    let Some(name) = state
        .npcs
        .iter()
        .find(|n| n.id == actor)
        .map(|n| n.name.clone())
    else {
        return false;
    };
    // A Trust giver also hands over the Rhapsodies of Vana'diel ciphers
    // still owed (`rov_ciphers`), before its own step.
    if trust::cipher_event(zone, &name).is_some() {
        // A cipher in the bag (or the one offered in the trade window) is
        // taken and its alter ego learned, as quest people take what they
        // ask for.
        if take_cipher(state, actor) {
            return true;
        }
        rov_ciphers(state);
        let owned = |c: &trust::Cipher| {
            super::quest_log_actions::held(state, c.item as u16) > 0
                && !state.trust.learned(c.spell)
        };
        if !state.trust.permit() && trust::CIPHERS.iter().any(owned) {
            log(state, [Event::Refused(CIPHER_NEEDS_PERMIT)]);
        }
    }
    let rank3 = i32::from(state.nation_rank() >= 3);
    let params = [0, 0, 0, 0, 0, 0, 0, rank3];
    let mut record = state.trust;
    let before = record;
    let mut events = Vec::new();
    let mut step = None;
    let mut offer = None;
    for (i, q) in trust::QUESTS.iter().enumerate() {
        let other_done = record
            .quests
            .iter()
            .enumerate()
            .any(|(j, s)| j != i && *s == Status::Completed);
        let other_started = record
            .quests
            .iter()
            .enumerate()
            .any(|(j, s)| j != i && *s != Status::Available);
        if (zone, name.as_str()) == (q.giver_zone, q.giver) {
            step = match record.quests[i] {
                Status::Available if level(state) >= 5 => {
                    if !other_started || other_done {
                        // re828: the giver's menu answers (LandSandBoat's
                        // option 2 accepts); the card's line waits for it.
                        offer = Some(q.card);
                        record.quests[i] = Status::Accepted;
                        Some(q.giver_events[usize::from(other_done)])
                    } else {
                        None
                    }
                }
                Status::Available => None,
                Status::Accepted => Some(q.giver_events[2]),
                Status::Completed => Some(q.giver_events[3]),
            };
            break;
        }
        if (zone, name.as_str()) == (q.teacher_zone, q.teacher)
            && record.quests[i] == Status::Accepted
        {
            step = if other_done {
                // Taught and completed at once (another nation's permit held).
                if record.learn(q.first) {
                    events.push(learned(state, q.first));
                }
                record.quests[i] = Status::Completed;
                record.first[i] = 0;
                events.push(Event::KeyItemLost(q.card));
                events.push(Event::KeyItem(q.permit));
                Some(q.teacher_events[3])
            } else {
                match record.first[i] {
                    0 => {
                        record.learn(q.first);
                        record.first[i] = 1;
                        events.push(learned(state, q.first));
                        Some(q.teacher_events[0])
                    }
                    1 => Some(q.teacher_events[1]),
                    _ => {
                        record.quests[i] = Status::Completed;
                        record.first[i] = 0;
                        events.push(Event::KeyItemLost(q.card));
                        events.push(Event::KeyItem(q.permit));
                        events.push(Event::CanCallMultiple);
                        Some(q.teacher_events[2])
                    }
                }
            };
            break;
        }
    }
    if step.is_none() {
        for t in trust::TEACHERS {
            if (zone, name.as_str()) != (t.zone, t.npc) || record.learned(t.spell) {
                continue;
            }
            let permitted = match t.needs {
                trust::Needs::AnyPermit => record.permit(),
                trust::Needs::Nation(n) => record.status(n) == Status::Completed,
            };
            if permitted
                && state.nation_rank() >= t.rank
                && t.after.iter().all(|s| record.learned(*s))
            {
                record.learn(t.spell);
                events.push(learned(state, t.spell));
                step = Some(t.event);
                break;
            }
        }
    }
    // re830: the hidden Trust quests the engine's progress records can
    // answer (Maat, Cherukiki, Shikaree Z, Nashmeira; Ingrid, Shantotto and
    // Abquhbah's cipher).
    let mut params = params;
    let mut table = None;
    let mut cipher = None;
    if step.is_none() {
        for t in trust::HIDDEN {
            if (zone, name.as_str()) != (t.zone, t.npc) || record.learned(t.spell) {
                continue;
            }
            let permitted = match t.permit {
                Some(n) => record.status(n) == Status::Completed,
                None => record.permit(),
            };
            if !permitted || !hidden_met(state, t.requires) {
                continue;
            }
            params = t.params;
            table = t.table;
            if let Some(item) = t.cipher {
                // LandSandBoat's Trust_Abquhbah: the cipher, unless it is
                // held (the nation as the third parameter).
                if held(state, item) {
                    continue;
                }
                params[2] = state.career.campaign().map_or(0, |c| c as i32 - 1);
                cipher = Some(item);
            } else {
                record.learn(t.spell);
                events.push(learned(state, t.spell));
            }
            step = Some(t.event);
            break;
        }
    }
    let Some(event) = step else {
        return false;
    };
    if record.validate().is_err() {
        return false;
    }
    if let Some(item) = cipher {
        if !state.inventory.add(item, 1) {
            log(state, [Event::Refused(CIPHER_NO_ROOM)]);
            return true;
        }
        events.push(Event::Obtained(item));
    }
    state.trust = record;
    match table {
        Some(table) => super::sandoria_event_actions::play(
            state,
            crate::sandoria_events::table_cue(zone, table, event, params),
        ),
        None => play(state, zone, event, params),
    }
    log(state, events);
    if let Some(card) = offer {
        super::event_answer_actions::expect(
            state,
            actor,
            crate::event_answer::Keeps::Is(TRUST_ACCEPTS),
            crate::event_answer::Otherwise::Trust {
                before: Box::new(before),
                card,
            },
        );
    }
    true
}

/// re830: whether the engine's progress records meet a hidden Trust
/// quest's condition (LandSandBoat's `hiddenQuests/Trust_*` checks).
pub(super) fn hidden_met(state: &State, requires: trust::Requires) -> bool {
    use crate::mission_line as ml;
    let cop = state.cop.completed();
    match requires {
        trust::Requires::MaatWins(n) => {
            Job::ROSTER.iter().filter(|j| state.stars.won(**j)).count() >= usize::from(n)
        }
        trust::Requires::PromathiaChainsToWarrior => {
            (cop > ml::CHAINS_AND_BONDS && cop < ml::WARRIORS_PATH) || state.cop.finished()
        }
        trust::Requires::PromathiaThreePaths => {
            cop > ml::THREE_PATHS
                && !(ml::FLAMES_IN_THE_DARKNESS..=ml::FIRE_IN_THE_EYES).contains(&cop)
                && cop != ml::A_FATE_DECIDED
        }
        trust::Requires::AhtUrhganEmpress => state.aht.completed() > ml::THE_EMPRESS_CROWNED,
        trust::Requires::AdoulinMercilessOne => state.soa.mission() > crate::soa::THE_MERCILESS_ONE,
        trust::Requires::CursesFoiledAGolem => {
            state
                .quest_log
                .status(CURSES_FOILED_A_GOLEM.0, CURSES_FOILED_A_GOLEM.1)
                == crate::quest_log::Status::Completed
                && trust::SHANTOTTO_AFTER
                    .iter()
                    .all(|s| state.trust.learned(*s))
        }
        trust::Requires::AbquhbahCipher => {
            state.aht.completed() > ml::IMMORTAL_SENTRIES
                && state.rov.mission() >= crate::rov::EVER_FORWARD
        }
    }
}

/// Windurst's quest Curses, Foiled... a Golem!? (quest log 2, id 63;
/// `content/lsb/quest-chains.tsv`).
pub(super) const CURSES_FOILED_A_GOLEM: (u8, u16) = (2, 63);

/// ENGINE-AUTHORED: the line when the bag has no room for a cipher.
pub(super) const CIPHER_NO_ROOM: &str =
    "You cannot carry the cipher. Make room in your bag and come back.";

/// ENGINE-AUTHORED: the line when a cipher is held without a Trust permit.
pub(super) const CIPHER_NEEDS_PERMIT: &str =
    "The cipher waits: finish your first Trust quest here, then bring it again.";

/// Whether `item` is in the bag or the Mog House storage.
fn held(state: &State, item: crate::inventory::Item) -> bool {
    state.inventory.count(item) > 0 || state.storage.count(item) > 0
}

/// The Rhapsodies of Vana'diel ciphers (`crate::rov::CIPHERS`) whose mission
/// is done, whose alter ego is not learned and which are neither in the bag
/// nor in storage, handed over (LandSandBoat gives each as its mission's
/// reward). Like San d'Oria 2-3's, a cipher only joins a save that already
/// holds Trust progress (TRU1). ENGINE: a cipher the bag cannot take then
/// (or before the first Trust quest) waits; speaking to a Trust giver
/// (Gondebaud, Clarion Star, Wetata) hands it over (LandSandBoat's own
/// stopgap is Norg's door for Zeid II's).
///
/// The ciphers of the Records of Eminence objectives come the same way to who
/// completed one before the engine had its cipher.
pub(super) fn rov_ciphers(state: &mut State) {
    if !state.trust.used() {
        return;
    }
    let objectives = owed_by_objectives(state);
    for item in crate::rov::owed_ciphers(state.rov).chain(objectives) {
        let Some(c) = trust::cipher(item) else {
            continue;
        };
        if state.trust.learned(c.spell) || held(state, item) {
            continue;
        }
        if state.inventory.add(item, 1) {
            log(state, [Event::Obtained(item)]);
        }
    }
}

/// The ciphers among the bonus items of the objectives completed.
fn owed_by_objectives(state: &State) -> Vec<crate::inventory::Item> {
    crate::objectives::all()
        .iter()
        .filter(|o| state.roe.ledger.completed(o.id))
        .flat_map(|o| o.gifts())
        .filter_map(|(id, _)| crate::inventory::Item::decode(u32::from(id)).ok())
        .filter(|i| trust::cipher(*i).is_some())
        .collect()
}

/// re828: the giver's offer menu option that takes the Trust quest
/// (LandSandBoat's Gondebaud 3500/3504, Clarion Star 434/438, Wetata
/// 863/867: `option == 2`).
pub(super) const TRUST_ACCEPTS: i32 = 2;

/// The statuses the evaluator sees on party slot `t` (0 the player).
fn statuses(state: &State, t: u8) -> u32 {
    use crate::friendly_afflictions::Effect;
    use gambit::Status as S;
    let mut s = 0;
    let mut set = |on: bool, st: S| {
        if on {
            s |= st.bit();
        }
    };
    let a = state.afflictions;
    set(a.remaining(t, Effect::Silence) > 0, S::Silence);
    set(a.remaining(t, Effect::Paralyze) > 0, S::Paralysis);
    set(a.remaining(t, Effect::Poison) > 0, S::Poison);
    set(a.remaining(t, Effect::Blind) > 0, S::Blindness);
    set(state.friendly_asleep(t), S::Sleep);
    let pb = state.party_battle;
    set(pb.traits_extra.petrified(t), S::Petrification);
    set(pb.traits.virus(t) > 0, S::Disease);
    set(pb.combat_curse().remaining(t) > 0, S::Curse);
    set(pb.absorption.at(t).capacity > 0, S::Stoneskin);
    let e = state.real_magic.effects;
    for (slot, st) in [S::Protect, S::Shell, S::Regen, S::Refresh, S::Haste]
        .into_iter()
        .enumerate()
    {
        set(e.power(t, slot) > 0, st);
    }
    let ab = state.tactical.abilities;
    for (ability, st) in [
        (crate::job_abilities::Ability::Berserk, S::Berserk),
        (crate::job_abilities::Ability::Defender, S::Defender),
        (crate::job_abilities::Ability::Aggressor, S::Aggressor),
        (crate::job_abilities::Ability::Focus, S::Focus),
        (crate::job_abilities::Ability::Dodge, S::Dodge),
    ] {
        set(ab.remaining(t, ability) > 0, st);
    }
    // re830: the alter-ego Bards' songs on this slot.
    let song = |family, set: &mut dyn FnMut(bool, S)| {
        use crate::trust_combat::SongFamily as F;
        match family {
            F::Ballad => set(true, S::Ballad),
            F::Minuet => set(true, S::Minuet),
            F::Madrigal => set(true, S::Madrigal),
            F::March => set(true, S::March),
            // No status of their own (`sings`).
            F::Paeon | F::Minne => {}
        }
    };
    for e in pb.trust_fx.songs_on(usize::from(t)) {
        if let Some(row) = crate::trust_combat::song(e.id) {
            song(row.family, &mut set);
        }
    }
    // The player's own songs count as the alter egos' do.
    for family in player_songs(state, t) {
        song(family, &mut set);
    }
    // re824: the alter egos' own effects (`crate::trust_combat`).
    if (1..=6).contains(&t) {
        use crate::trust_combat::Action;
        let fx = pb.trust_fx;
        let i = usize::from(t) - 1;
        for (a, st) in [
            (Action::Sentinel, S::Sentinel),
            (Action::Hasso, S::Hasso),
            (Action::ThirdEye, S::ThirdEye),
            (Action::Meditate, S::Meditate),
            (Action::Retaliation, S::Retaliation),
        ] {
            set(fx.active(i, a), st);
        }
    }
    s
}

/// The families of the songs a Bard player's own songs give party slot `t`.
fn player_songs(
    state: &State,
    t: u8,
) -> impl Iterator<Item = crate::trust_combat::SongFamily> + '_ {
    use crate::{bard_effects::BuffTarget, pets::Recipient};
    let who = match crate::party::Member::decode(t) {
        Ok(m) => Recipient::Companion(m),
        Err(_) => Recipient::Player,
    };
    state
        .bard_effects
        .beneficial_songs()
        .filter(move |(to, _)| *to == BuffTarget::Friendly(who))
        .filter_map(|(_, song)| crate::trust_combat::song(song.native()))
        .map(|row| row.family)
}

/// Whether the alter ego in seat `i` (party slot `i + 1`) may begin song
/// `spell` now: its recast is over, no song of the family is on it already,
/// and fewer than two of its own (LandSandBoat's limit) are: it lets its
/// songs run out before it sings again.
fn sings(state: &State, i: usize, spell: u16) -> bool {
    let fx = &state.party_battle.trust_fx;
    let Some(row) = crate::trust_combat::song(spell) else {
        return false;
    };
    let family = |id: u16| crate::trust_combat::song(id).map(|r| r.family);
    fx.casting(i).is_none()
        && fx.song_casting(i).is_none()
        && fx.song_recast(i, spell) == 0
        && fx.songs_on(i + 1).all(|e| family(e.id) != Some(row.family))
        && fx
            .songs_on(i + 1)
            .filter(|e| usize::from(e.singer) == i + 1)
            .count()
            < crate::trust_combat::SONGS_PER_SINGER
        && player_songs(state, i as u8 + 1).all(|f| f != row.family)
}

/// LandSandBoat's own check for Valaineral's Uriel Blade: the enemy he
/// fights has turned on the player, or another one attacks the player from
/// nearby. Every 30 s on one enemy, 5 s after his last on a new one.
fn uriel_due(state: &State, i: usize, enemy: u32, top: u8, now: u64) -> bool {
    const NEAR: f32 = 10.;
    let rested = state.trust_session.uriel[i]
        .is_none_or(|(last, at)| now >= at + if last == enemy { 30 * 60 } else { 5 * 60 });
    rested
        && (top == 0
            || state.combat_rounds().into_iter().flatten().any(|r| {
                let id = r.opponent.npc_id();
                r.active()
                    && id != enemy
                    && super::physical_party_defender_for(state, id).is_none()
                    && super::control_position(state, id)
                        .is_some_and(|at| at.distance(state.player.position) <= NEAR)
            }))
}

/// re824: the enemy's statuses the evaluator sees: the control field (the
/// player's and the alter egos' enfeebles) and Despoil's Slow.
fn enemy_statuses(state: &State, id: u32) -> u32 {
    use gambit::Status as S;
    let buffs = if state.mixed.owners.used() {
        state.mixed.control.buffs(&state.battle_group.controls, id)
    } else {
        state.battle_group.controls.buffs(id)
    };
    let on = |k: usize| buffs[k].remaining > 0;
    let mut s = 0;
    for (k, st) in [
        (1, S::Poison),
        (2, S::Sleep),
        (5, S::Slow),
        (6, S::Paralysis),
        (7, S::Silence),
    ] {
        if on(k) {
            s |= st.bit();
        }
    }
    if on(8) {
        s |= if buffs[8].spell == Some(crate::spellbook::Spell::Flash) {
            S::Flash.bit()
        } else {
            S::Blindness.bit()
        };
    }
    if matches!(
        state.party_battle.trust_fx.debuff_on(id),
        Some((crate::trust_combat::Debuff::Slow, _))
    ) {
        s |= S::Slow.bit();
    }
    s
}

/// re824: whether a Despoil from the party could take an item from `id`
/// now (LandSandBoat's checkDespoil: the enemy holds an item not yet
/// stolen, the master's bag has room).
fn despoilable(state: &State, id: u32) -> bool {
    if state.steal_claims.spent(id) {
        return false;
    }
    let Some(item) = state.steal_item(id) else {
        return false;
    };
    let mut bag = state.inventory;
    bag.add(item, 1)
}

/// The gambit decision of every seated alter ego (`party_battle::set_plans`),
/// from this tick's reach (`reach`: seat to enemy, `heal`: seat to slot).
pub(super) fn plan(state: &mut State, reach: [bool; 6], heal: [[bool; 7]; 6]) {
    let pb = state.party_battle;
    if !pb.used()
        || !pb.seats().iter().any(|s| s.bound())
        || pb.order() != crate::party_battle::Order::Assist
    {
        return;
    }
    let party = state.career.party();
    let caps = state.resource_caps();
    let top = pb.defender(party).map_or(0, |m| m as u8);
    let mut members = vec![gambit::Member {
        slot: 0,
        alive: state.health.hp > 0,
        reach: true,
        hp: state.health.hp,
        hp_max: caps.hp,
        mp: state.magic.mana,
        mp_max: caps.mp,
        tp: 0,
        statuses: statuses(state, 0),
        top_enmity: top == 0,
        role: gambit::Preset::Auto
            .for_job(state.career.main().unwrap_or(Job::Warrior))
            .role(),
        job: state.career.main(),
        chosen_role: false,
    }];
    for m in party.members() {
        let a = pb.actor(m);
        let cap = pb.member_caps(m);
        let seat = pb.seat(m);
        members.push(gambit::Member {
            slot: m as u8,
            alive: a.hp > 0 && a.placed,
            reach: true,
            hp: a.hp,
            hp_max: cap.hp,
            mp: a.mp,
            mp_max: cap.mp,
            tp: a.tp,
            statuses: statuses(state, m as u8),
            top_enmity: top == m as u8,
            role: if seat.bound() {
                seat.role
            } else {
                gambit::Preset::Auto
                    .for_job(crate::party_battle::job(m))
                    .role()
            },
            job: Some(pb.seat_job(m)),
            // A character companion's chosen preset decides its role.
            chosen_role: seat.trust.is_none()
                && seat.bound()
                && state.trust.seat(m).preset != gambit::Preset::Auto,
        });
    }
    let enemy_id = state
        .practice
        .filter(|r| r.active())
        .map(|r| r.opponent.npc_id());
    let enemy = state
        .practice
        .filter(|r| r.active())
        .map(|r| gambit::Enemy {
            hp_percent: (u32::from(r.enemy_hp) * 100 / u32::from(r.max_hp().max(1))).min(100) as u8,
            statuses: enemy_statuses(state, r.opponent.npc_id()),
            casting: monster_spell_actions::casting(state, r.opponent.npc_id())
                || state.battle_magic.casting(r.opponent.npc_id()).is_some(),
            // re830: the monster readies a TP move (READYING_MS).
            readying: monster_skill_actions::readying(state, r.opponent.npc_id()).is_some(),
            reach: true,
        });
    let despoil_ok = enemy_id.is_some_and(|id| despoilable(state, id));
    let control = state.real_magic.control_enabled();
    // re824: each seat's spell reach on the enemy (LandSandBoat's 20.0
    // spell range, in sight): an alter ego casts from where it stands.
    let enemy_at =
        enemy_id.and_then(|id| state.npcs.iter().find(|n| n.id == id).map(|n| n.position));
    let spell_reach: [bool; 6] = std::array::from_fn(|i| {
        let m = crate::party::Member::ALL[i];
        let a = pb.actor(m);
        party.is_active(m)
            && a.placed
            && enemy_at.is_some_and(|at| {
                a.position.distance(at) <= SPELL_RANGE
                    && state
                        .collision
                        .segment_hit(a.position + Vec3::Y, at + Vec3::Y)
                        .is_none()
            })
    });
    let level = pb.level();
    let now = state.clock.ticks();
    let skillchain_open = state.skillchains.previous_weapon_skill().is_some();
    let burst_open = state.skillchains.burst_remaining() > 0;
    let mut plans = [None; 6];
    let mut retries = Vec::new();
    let mut due = Vec::new();
    for m in party.members() {
        let i = m as usize - 1;
        let seat = state.trust.seat(m);
        let a = pb.actor(m);
        if !seat.is_bound()
            || a.hp == 0
            || !a.placed
            || a.cast != u16::MAX
            || pb.trust_fx.readying(i).is_some()
            || pb.trust_fx.song_casting(i).is_some()
        {
            continue;
        }
        let job = pb.seat_job(m);
        let sub = pb.seat(m).sub;
        let t = match seat.kind {
            Kind::Trust(s) => trust::get(s),
            _ => None,
        };
        let silenced = state.afflictions.silenced(m as u8);
        let known = |spell: u16| match t {
            Some(t) => t.knows(spell, level),
            None => crate::spellbook::Spell::decode(spell).is_ok_and(|s| {
                let d = crate::party_battle::companion_definition(s);
                d.eligible(job, level) || sub.is_some_and(|sub| d.eligible(sub, (level / 2).max(1)))
            }),
        };
        let can_cast = |spell: u16| {
            if silenced {
                return false;
            }
            // re830: the alter-ego Bards' songs (a Trust's own list; no MP).
            if crate::trust_combat::song(spell).is_some() {
                return t.is_some_and(|t| t.knows(spell, level))
                    && enemy.is_some()
                    && sings(state, i, spell);
            }
            // re824: Flash, Paralyze and Slow (`crate::trust_combat`): the
            // control field's enemy statuses, at LandSandBoat's cost.
            if let Some(e) = crate::trust_combat::Enfeeble::from_spell(spell) {
                let learned = match t {
                    Some(t) => t.knows(spell, level),
                    None => {
                        let d = crate::control_magic::definition(e.spell());
                        d.eligible(job, level)
                            || sub.is_some_and(|sub| d.eligible(sub, (level / 2).max(1)))
                    }
                };
                return learned
                    && control
                    && enemy.is_some()
                    && pb.trust_fx.casting(i).is_none()
                    && pb.trust_fx.spell_recast(i, e) == 0
                    && a.mp >= e.row().mp;
            }
            pb.gambit_castable(m, spell, known(spell))
        };
        let can_ability = |id: u16| {
            if id == crate::party_battle::PROVOKE {
                return a.provoke_recast == 0
                    && (t.is_some() || job == Job::Warrior || sub == Some(Job::Warrior));
            }
            // re824: the alter-ego abilities. A Trust uses what its data
            // names (LandSandBoat applies no level gate to a Trust's
            // ability); a character companion its main job's at its level,
            // or its support job's at half.
            if let Some(act) = crate::trust_combat::Action::from_lsb(id) {
                let row = crate::lsb_battle::tables()
                    .abilities
                    .iter()
                    .find(|r| r.id == id)
                    .map_or(1, |r| r.level);
                let owned = t.is_some()
                    || job == act.job() && level >= row
                    || sub == Some(act.job()) && level / 2 >= row;
                return owned
                    && pb.trust_fx.recast(i, act) == 0
                    && (act != crate::trust_combat::Action::Despoil
                        || despoil_ok && enemy.is_some() && reach[i]);
            }
            crate::party_battle::engine_ability(id).is_some_and(|ab| {
                let d = ab.definition();
                crate::party_battle::job(m) == d.job
                    && level >= d.level
                    && state.tactical.abilities.recast(m as u8, ab) == 0
            })
        };
        // re824: a gambit's TP move needs the weapon-skill 1,000 TP; the TP
        // settings' own move waits for the Trust's threshold (below).
        let can_tp =
            |s: u16| crate::trust_combat::move_tp(s, a.tp).is_some() && enemy.is_some() && reach[i];
        let retry = &state.trust_session.retry[i];
        let ready = |g: usize| retry.get(g).is_none_or(|at| *at <= now);
        let mut damage: Vec<u16> = match t {
            Some(t) => t.spells.iter().map(|(s, _, _)| *s).collect(),
            None => crate::spellbook::Spell::SUPPORTED
                .iter()
                .map(|s| *s as u16)
                .collect(),
        };
        damage.retain(|s| {
            crate::spellbook::Spell::decode(*s)
                .is_ok_and(|sp| !sp.friendly() && crate::party_battle::companion_slot(sp).is_some())
        });
        damage.sort_by_key(|s| {
            crate::spellbook::Spell::decode(*s).map_or(0, crate::companion_magic::potency)
        });
        // The spells the open magic burst takes.
        let burst: Vec<u16> = damage
            .iter()
            .copied()
            .filter(|s| {
                crate::spellbook::Spell::decode(*s)
                    .is_ok_and(|s| state.skillchains.burst(s).is_some())
            })
            .collect();
        let slots: Vec<gambit::Member> = members
            .iter()
            .map(|x| gambit::Member {
                reach: x.slot == m as u8 || heal[i][usize::from(x.slot)],
                ..*x
            })
            .collect();
        let ctx = gambit::Context {
            actor: m as u8,
            level,
            party: &slots,
            enemy: enemy.map(|e| gambit::Enemy {
                reach: reach[i] || spell_reach[i],
                ..e
            }),
            skillchain_open,
            burst_open,
            can_cast: &can_cast,
            can_ability: &can_ability,
            can_tp_move: &can_tp,
            ready: &ready,
            damage_spells: &damage,
            burst_spells: &burst,
            uriel: enemy_id.is_some_and(|id| uriel_due(state, i, id, top, now)),
        };
        let gambits = trust::gambits(&seat);
        // The TP settings (LandSandBoat's setTrustTPSkillSettings): a
        // weapon skill once TP reaches the threshold, when no gambit fired;
        // an eager alter ego's comes before its gambits.
        let tp_move = || {
            let t = t?;
            let moves: Vec<u16> = t.moves(level).collect();
            (!moves.is_empty()
                && can_tp(0)
                && t.tp_trigger.acts(a.tp, t.tp_threshold, skillchain_open))
            .then(|| {
                let skill = moves[trust::Trust::pick(now, moves.len())];
                (usize::MAX, gambit::Choice::TpMove { skill })
            })
        };
        let eager = t.is_some_and(|t| t.eager);
        let choice = eager
            .then(tp_move)
            .flatten()
            .or_else(|| gambit::evaluate(&gambits, &ctx))
            .or_else(tp_move);
        if let Some((index, c)) = choice {
            plans[i] = Some(c);
            // A gambit's own Uriel Blade starts its check's clock.
            if let (gambit::Choice::TpMove { skill }, Some(id)) = (c, enemy_id) {
                if gambits.get(index).is_some()
                    && crate::trust_combat::signature(skill).is_some_and(|s| s.free)
                {
                    due.push((i, (id, now)));
                }
            }
            if let Some(g) = gambits.get(index).filter(|g| g.retry > 0) {
                retries.push((i, index, now + u64::from(g.retry) * 60));
            }
        }
    }
    for (i, index, at) in retries {
        if let Some(slot) = state.trust_session.retry[i].get_mut(index) {
            *slot = at;
        }
    }
    for (i, used) in due {
        state.trust_session.uriel[i] = Some(used);
    }
    state.party_battle.set_plans(plans);
    state.party_battle.set_spell_reach(spell_reach);
}

/// re830: an alter-ego Bard's song takes effect on every living party
/// member within its radius (LandSandBoat's song AoE) at the power its
/// level gives; one battle-log line per recipient.
fn sing(state: &mut State, m: crate::party::Member, id: u16) {
    let Some(row) = crate::trust_combat::song(id) else {
        return;
    };
    let pb = state.party_battle;
    let party = state.career.party();
    let from = pb.actor(m).position;
    let radius = row.radius();
    let mut on = [false; 7];
    on[0] = state.health.hp > 0 && state.player.position.distance(from) <= radius;
    for r in party.members() {
        let a = pb.actor(r);
        on[r as usize] = a.placed && a.hp > 0 && a.position.distance(from) <= radius;
    }
    let power = row.power_at(pb.level());
    let took = state
        .party_battle
        .trust_fx
        .sing(m as usize - 1, id, power, on);
    let mut events = Vec::new();
    for (r, took) in took.into_iter().enumerate() {
        if !took {
            continue;
        }
        let target = if r == 0 {
            "You"
        } else {
            crate::party::Member::decode(r as u8).map_or("A companion", |t| {
                let seat = state.trust.seat(t);
                if seat.is_bound() {
                    trust::static_name(&seat.name())
                } else {
                    crate::party_battle::label(t)
                }
            })
        };
        events.push(Event::SongEffect {
            target,
            family: row.family,
        });
    }
    log(state, events);
}

/// The rest of an alter ego's area TP move that dealt `n` to the enemy
/// `main`: the same damage to every other enemy around it (the move's own
/// radius), and its Flash on each of them. ENGINE: the others take what the
/// first took.
fn area_move(
    state: &mut State,
    m: crate::party::Member,
    own: &crate::trust_combat::Signature,
    n: u16,
    main: u32,
) -> Result<(), String> {
    let row = crate::lsb_battle::tables().mob_skills.get(&own.skill);
    let radius = row
        .filter(|r| r.aoe == 1)
        .and_then(|r| r.radius.parse::<f32>().ok())
        .unwrap_or(0.);
    let from = state.party_battle.actor(m).position;
    if radius > 0. {
        super::area_targets::gather(state, from, radius, m as u8)?;
    }
    let mut hit = vec![main];
    for mut round in state.combat_rounds().into_iter().flatten() {
        let id = round.opponent.npc_id();
        let near = super::control_position(state, id)
            .is_some_and(|at| super::area_targets::within(from, at, radius));
        if id == main || !round.active() || !near {
            continue;
        }
        let dealt = round.support_damage(n);
        super::store_control_round(state, round)?;
        if dealt > 0 {
            super::hurt_control_target(state, id, true);
            super::enmity_damage(state, id, m as u8, dealt);
        }
        if round.active() {
            hit.push(id);
        }
        super::award_control_secondary(state, round)?;
    }
    if own.flash == 0 || !state.real_magic.control_enabled() {
        return Ok(());
    }
    let spell = crate::spellbook::Spell::Flash;
    let ticks = (own.flash * 60).min(crate::control_magic::duration(spell));
    for id in hit {
        let rounds = state.combat_rounds();
        control_ops!(state).prepare_pools(&rounds);
        if control_ops!(state).apply_duration(id, spell, ticks) {
            let target = trust::enemy_name(
                state
                    .npcs
                    .iter()
                    .find(|n| n.id == id)
                    .map_or("", |n| n.name.as_str()),
            );
            log(
                state,
                [Event::Enfeebled {
                    spell,
                    target,
                    divisor: 1,
                }],
            );
        }
    }
    Ok(())
}

/// re830: the songs' clocks; Paeon's HP and Ballad's MP every 3 s (the player and the
/// seats, within their caps); a fallen member loses its songs.
pub(super) fn tick_songs(state: &mut State) {
    if state.health.hp == 0 {
        state.party_battle.trust_fx.clear_songs(0);
    }
    for m in crate::party::Member::ALL {
        if state.party_battle.actor(m).hp == 0 {
            state.party_battle.trust_fx.clear_songs(m as usize);
        }
    }
    let restored = state.party_battle.trust_fx.tick_songs();
    let (hp, mp) = restored[0];
    if hp > 0 || mp > 0 {
        let caps = state.resource_caps();
        if state.health.hp > 0 && state.health.hp < caps.hp {
            state.health.hp = state.health.hp.saturating_add(hp).min(caps.hp);
        }
        if state.magic.mana < caps.mp {
            state.magic.mana = state.magic.mana.saturating_add(mp).min(caps.mp);
        }
    }
    let party = state.career.party();
    for m in party.members() {
        let (hp, mp) = restored[m as usize];
        if hp > 0 {
            state.party_battle.restore_member(party, m, hp);
        }
        if mp > 0 {
            state.party_battle.refresh_member(party, m, mp);
        }
    }
}

/// re824: LandSandBoat's spell range (`spell_list.spell_range` 200: 20.0).
const SPELL_RANGE: f32 = 20.;

/// re824: what an alter ego's action does to the enemy once the companion
/// tick produced it: an enfeeble's roll and status (the control field the
/// player's spells use), Despoil's steal and debuff, a TP move's stun.
pub(super) fn resolve(state: &mut State, event: crate::party_battle::Event) -> Result<(), String> {
    use crate::party_battle::Event as E;
    if let E::Song(m, id) = event {
        sing(state, m, id);
        return Ok(());
    }
    let Some(round) = state.practice.filter(|r| r.active() && r.enemy_hp > 0) else {
        return Ok(());
    };
    let id = round.opponent.npc_id();
    let target = trust::enemy_name(
        state
            .npcs
            .iter()
            .find(|n| n.id == id)
            .map_or("", |n| n.name.as_str()),
    );
    let level = state.party_battle.level();
    let foe = crate::melee_skills::foe_level(round);
    match event {
        E::Enfeeble(_, spell) => {
            let Some(e) = crate::trust_combat::Enfeeble::from_spell(spell as u16) else {
                return Ok(());
            };
            let threshold = crate::control_magic::resist_threshold(level, foe);
            let divisor =
                crate::control_magic::resist_divisor(state.tactical.skills.percentile(), threshold);
            let applied = divisor > 0 && state.real_magic.control_enabled() && {
                // LandSandBoat's duration, within the control field's own cap.
                let ticks = (e.duration_ticks() / u16::from(divisor))
                    .min(crate::control_magic::duration(spell))
                    .max(1);
                let rounds = state.combat_rounds();
                control_ops!(state).prepare_pools(&rounds);
                control_ops!(state).apply_duration(id, spell, ticks)
            };
            log(
                state,
                [Event::Enfeebled {
                    spell,
                    target,
                    divisor: if applied { divisor } else { 0 },
                }],
            );
        }
        E::TrustAbility(m, crate::trust_combat::Action::Despoil) => {
            let by = trust::static_name(&state.trust.seat(m).name());
            let item = state
                .steal_item(id)
                .filter(|_| !state.steal_claims.spent(id));
            let chance = (crate::trust_combat::Action::Despoil.row().power as i32
                + i32::from(level)
                - i32::from(foe))
            .clamp(0, 100) as u8;
            let roll = state.tactical.skills.percentile();
            let mut taken = None;
            let mut debuff = None;
            if let Some(item) = item.filter(|_| roll < chance) {
                if state.inventory.add(item, 1) && state.steal_claims.mark(id) {
                    let (d, power) = crate::trust_combat::despoil_debuff(
                        item as u32 as u16,
                        state.tactical.skills.percentile(),
                    );
                    if d == crate::trust_combat::Debuff::Slow && state.real_magic.control_enabled()
                    {
                        let ticks = crate::trust_combat::Action::Despoil
                            .row()
                            .duration_ticks()
                            .min(crate::control_magic::duration(
                                crate::spellbook::Spell::Slow,
                            ));
                        let rounds = state.combat_rounds();
                        control_ops!(state).prepare_pools(&rounds);
                        control_ops!(state).apply_duration(
                            id,
                            crate::spellbook::Spell::Slow,
                            ticks,
                        );
                    }
                    state.party_battle.trust_fx.despoil(id, d, power);
                    taken = Some(item);
                    debuff = Some(d);
                }
            }
            log(
                state,
                [Event::Despoiled {
                    by,
                    target,
                    item: taken,
                    debuff,
                }],
            );
        }
        E::WeaponSkill(m, skill, n) if n > 0 => {
            if let Some(own) = crate::trust_combat::signature(skill) {
                area_move(state, m, own, n, id)?;
            }
            if let Some(secs) = crate::trust_combat::tp_move_stun(skill) {
                let spell = crate::spellbook::Spell::Stun;
                let ticks = (secs * 60).min(crate::control_magic::duration(spell));
                if state.real_magic.control_enabled() {
                    let rounds = state.combat_rounds();
                    control_ops!(state).prepare_pools(&rounds);
                    if control_ops!(state).apply_duration(id, spell, ticks) {
                        log(state, [Event::Stunned(target)]);
                    }
                }
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intents_round_trip() {
        for intent in [
            Intent::Call(899),
            Intent::CallCharacter {
                row: 3,
                preset: gambit::Preset::Healer,
            },
            Intent::Release(crate::party::Member::SanDoriaHealer),
            Intent::ReleaseAll,
            Intent::TradeCipher,
            Intent::ChangeCharacterJob {
                row: 2,
                support: false,
                job: Some(Job::RedMage),
            },
            Intent::ChangeCharacterJob {
                row: 2,
                support: true,
                job: None,
            },
        ] {
            assert_eq!(Intent::decode(&intent.encode()).unwrap(), intent);
        }
        assert!(Intent::decode(&[9, 0, 0, 0]).is_err());
        assert!(Intent::decode(&[5, 1, 0, 0]).is_err());
        assert!(Intent::decode(&[4, 1, 0, 0]).is_err());
    }

    fn send(h: &mut Authority, c: Command) -> bool {
        h.receive(
            &Request {
                sequence: h.next_sequence(),
                command: c,
            }
            .encode()
            .unwrap(),
        )
        .unwrap()
    }
    fn lines(h: &Authority) -> Vec<String> {
        h.state()
            .battle
            .entries()
            .iter()
            .map(|e| e.kind.line())
            .collect()
    }

    /// The steal fixture's Quadav engaged at level 50 with `trusts` called.
    fn engaged(trusts: &[u16]) -> (Authority, u32) {
        engaged_at(50, trusts)
    }
    fn engaged_at(at_level: u8, trusts: &[u16]) -> (Authority, u32) {
        let mut h = crate::steal::tests::authority_fixture();
        let enemy = 0x0109_3199;
        let mut cp = h.checkpoint();
        {
            let d = cp.data_mut();
            let rules = crate::job_content::rules_for(d.career).unwrap();
            let job = d.career.main().unwrap();
            let xp = crate::campaign::progression()
                .unwrap()
                .threshold(at_level)
                .unwrap()
                .saturating_sub(d.career.xp_of(job));
            d.career.award(xp, rules).unwrap();
            d.inventory.reconcile_loadout(d.career);
            d.trust.quests[0] = Status::Completed;
            d.trust.quests[1] = Status::Completed;
            for t in trusts {
                d.trust.learn(*t);
            }
        }
        h.restore(cp).unwrap();
        let full = h.state().resource_caps().hp;
        let mut cp = h.checkpoint();
        cp.health.hp = full;
        h.restore(cp).unwrap();
        for spell in trusts {
            assert!(
                send(&mut h, Command::Trust(Intent::Call(*spell))),
                "{:?}",
                lines(&h)
            );
            for _ in 0..140 {
                h.advance(1. / 60.).unwrap();
            }
        }
        assert_eq!(h.state().trust.called(), trusts.len(), "{:?}", lines(&h));
        assert!(send(&mut h, Command::SelectTarget(Some(enemy))));
        assert!(
            send(&mut h, Command::Engage),
            "{:?} {:?}",
            h.state().action_blocker(Action::Strike),
            lines(&h)
        );
        (h, enemy)
    }
    /// re824: a level-50 Thief of the steal fixture calls `trusts` and
    /// fights the fixture's Quadav for up to three minutes: every battle-log
    /// line, in order.
    fn fight(trusts: &[u16]) -> Vec<String> {
        let (mut h, _) = engaged(trusts);
        let mut seen: Vec<String> = Vec::new();
        let mut last = h
            .state()
            .battle
            .entries()
            .back()
            .map(|e| (e.tick, e.kind.line()));
        for _ in 0..180 * 60 {
            h.advance(1. / 60.).unwrap();
            let s = h.state();
            let entries = s.battle.entries();
            // The entries after the last one already read.
            let from = last
                .as_ref()
                .and_then(|(t, l)| {
                    entries
                        .iter()
                        .rposition(|e| e.tick == *t && e.kind.line() == *l)
                        .map(|i| i + 1)
                })
                .unwrap_or(0);
            seen.extend(entries.iter().skip(from).map(|e| e.kind.line()));
            last = entries.back().map(|e| (e.tick, e.kind.line()));
            if s.practice.is_none_or(|r| !r.active() || r.enemy_hp == 0) || s.health.hp == 0 {
                break;
            }
        }
        eprintln!("TRUST FIGHT {trusts:?}\n{}", seen.join("\n"));
        seen
    }

    /// re824: through the authority, in a fight: Kupipi's Paralyze, Slow
    /// and Flash land on the enemy's control field (the gambits then see
    /// them), Excenmille's Sentinel and Flash.
    #[test]
    fn bard_alter_egos_sing_their_songs_in_a_real_fight() {
        // Ulmia sings Madrigal and Minuet; Joachim, March and what is left.
        let seen = fight(&[911, 914]);
        let any = |needle: &str| seen.iter().any(|l| l.contains(needle));
        assert!(any("begins casting Advancing March"), "{seen:#?}");
        assert!(any("casts Advancing March"), "{seen:#?}");
        assert!(any("You gain the effect of March."), "{seen:#?}");
        assert!(any("begins casting Sword Madrigal"), "{seen:#?}");
        assert!(any("You gain the effect of Madrigal."), "{seen:#?}");
        assert!(any("gains the effect of"), "a seat in range: {seen:#?}");
    }

    fn seat_of(h: &Authority, trust: u16) -> usize {
        h.state.trust.seat_of(trust).expect("called") as usize - 1
    }
    /// Alone, Joachim keeps March and Madrigal on himself; a hit does not
    /// break his song, and he sings nothing more while the two last.
    #[test]
    fn joachim_sings_march_and_madrigal_through_the_enemys_blows() {
        let (mut h, _) = engaged(&[911]);
        let i = seat_of(&h, 911);
        let m = crate::party::Member::ALL[i];
        let mut sung = Vec::new();
        let mut hurt = 0;
        for tick in 0..40 * 60 {
            // The fight goes on however long he sings.
            if let Some(r) = h.state.as_mut().practice.as_mut() {
                r.enemy_hp = r.enemy_hp.max(200);
            }
            // Nobody needs his cures, and his MP asks for no Ballad.
            h.state.as_mut().health.hp = h.state().resource_caps().hp;
            let party = h.state().career.party();
            h.state.as_mut().party_battle.restore_member(party, m, 9999);
            h.state.as_mut().party_battle.refresh_member(party, m, 9999);
            h.advance(1. / 60.).unwrap();
            if let Some(c) = h.state.party_battle.trust_fx.song_casting(i) {
                if sung.last() != Some(&c.id) {
                    sung.push(c.id);
                }
                if tick % 120 == 0 {
                    h.state.as_mut().party_battle.hurt(m, 1);
                    hurt += 1;
                }
            }
        }
        assert_eq!(sung, [419, 399]);
        assert!(hurt > 2);
        let fx = h.state.party_battle.trust_fx;
        use crate::trust_combat::SongFamily as F;
        for r in [0, i + 1] {
            assert!(fx.song_power(r, F::March) > 0 && fx.song_power(r, F::Madrigal) > 0);
        }
        // Below 90 % HP Paeon comes first once a song may be sung.
        assert!(!sings(h.state(), i, 380), "two of his songs still last");
        h.state.as_mut().party_battle.trust_fx.clear_songs(i + 1);
        assert!(sings(h.state(), i, 380));
    }

    /// Valaineral uses Uriel Blade once the enemy turns on the player, needs
    /// no TP for it, and lays Flash.
    #[test]
    fn valaineral_answers_with_uriel_blade() {
        let (mut h, enemy) = engaged(&[910]);
        let i = seat_of(&h, 910);
        assert!(uriel_due(h.state(), i, enemy, 0, 0));
        assert!(
            !uriel_due(h.state(), i, enemy, i as u8 + 1, 0),
            "he holds it"
        );
        h.state.as_mut().trust_session.uriel[i] = Some((enemy, 100));
        assert!(!uriel_due(h.state(), i, enemy, 0, 100 + 1799));
        assert!(uriel_due(h.state(), i, enemy, 0, 100 + 1800));
        assert!(uriel_due(h.state(), i, enemy + 1, 0, 100 + 300));
        h.state.as_mut().trust_session.uriel[i] = None;
        let mut seen = false;
        for _ in 0..60 * 60 {
            if let Some(r) = h.state.as_mut().practice.as_mut() {
                r.enemy_hp = r.enemy_hp.max(200);
            }
            h.advance(1. / 60.).unwrap();
            if h.state.battle.entries().iter().any(|e| {
                matches!(e.kind, crate::battle::Kind::CompanionAction(
                    crate::party_battle::Event::WeaponSkill(_, 238, n)) if n > 0)
            }) {
                seen = true;
                break;
            }
        }
        assert!(seen, "{:#?}", lines(&h));
        assert!(h.state.trust_session.uriel[i].is_some());
        let said = lines(&h);
        assert!(said.iter().any(|l| l.contains("Uriel Blade")), "{said:#?}");
        assert!(said.iter().any(|l| l.contains("Flash")), "{said:#?}");
    }

    /// Valaineral never holds his TP: at 1,000 he uses Red Lotus Blade or
    /// Uriel Blade, whatever else he could do, and no other weapon skill.
    #[test]
    fn valaineral_spends_his_tp_at_once_on_one_of_two_weapon_skills() {
        let (mut h, _) = engaged(&[910]);
        let i = seat_of(&h, 910);
        let m = crate::party::Member::ALL[i];
        let (mut used, mut held, mut full) = ([0; 2], 0, 0);
        for _ in 0..180 * 60 {
            if let Some(r) = h.state.as_mut().practice.as_mut() {
                r.enemy_hp = r.max_hp();
            }
            h.state.as_mut().health.hp = h.state().resource_caps().hp;
            let party = h.state().career.party();
            h.state.as_mut().party_battle.restore_member(party, m, 9999);
            // He has 1,000 TP again two seconds after each weapon skill.
            full += 1;
            if full == 120 {
                h.state.as_mut().party_battle.grant_tp(m, 1000);
            }
            let before = h.state.party_battle.actor(m).tp;
            let seen = h.state.battle.entries().back().map_or(0, |e| e.sequence);
            h.advance(1. / 60.).unwrap();
            for e in h
                .state
                .battle
                .entries()
                .iter()
                .filter(|e| e.sequence > seen)
            {
                if let crate::battle::Kind::CompanionAction(
                    crate::party_battle::Event::WeaponSkill(who, skill, _),
                ) = e.kind
                {
                    assert_eq!(who, m);
                    let n = [34, 238].iter().position(|s| *s == skill);
                    used[n.unwrap_or_else(|| panic!("{skill}"))] += 1;
                    full = 0;
                }
            }
            held = if before >= 1000 { held + 1 } else { 0 };
            // A swing or a spell under way ends first.
            assert!(held < 5 * 60, "{:#?}", lines(&h));
        }
        assert!(used[0] > 3 && used[1] > 3, "{used:?}");
    }

    /// Shantotto II: never beside Shantotto; she casts and uses her own TP
    /// moves.
    #[test]
    fn shantotto_ii_fights_with_her_own_moves() {
        let (mut h, _) = engaged(&[1019]);
        h.state.as_mut().trust.learn(896);
        assert_eq!(
            h.state().trust_call_blocker(&Calling::Trust(896)),
            Some("Shantotto is already in your party")
        );
        let (mut cast, mut moved) = (false, false);
        let m = crate::party::Member::ALL[seat_of(&h, 1019)];
        // Alone she waits for 2,500 TP, some minutes of blows.
        for _ in 0..420 * 60 {
            if let Some(r) = h.state.as_mut().practice.as_mut() {
                r.enemy_hp = r.enemy_hp.max(400);
            }
            let party = h.state().career.party();
            h.state.as_mut().party_battle.restore_member(party, m, 9999);
            let full = h.state().resource_caps().hp;
            h.state.as_mut().health.hp = full;
            h.advance(1. / 60.).unwrap();
            for e in h.state.battle.entries() {
                use crate::party_battle::Event as E;
                match e.kind {
                    crate::battle::Kind::CompanionAction(E::SpellHit(_, _, n)) => {
                        cast |= n > 200;
                    }
                    crate::battle::Kind::CompanionAction(E::WeaponSkill(_, s, _)) => {
                        moved |= [3740, 3742, 3743].contains(&s);
                    }
                    _ => {}
                }
            }
            if cast && moved {
                break;
            }
        }
        let tp = h.state.party_battle.actor(m).tp;
        assert!(cast && moved, "{cast} {moved} {tp} {:#?}", lines(&h));
    }

    /// The steal fixture's Quadav engaged at level 50, its TP at the
    /// threshold: the tick its "readies" entry is pushed (if any).
    fn quadav_readying() -> (Authority, u32) {
        let mut h = crate::steal::tests::authority_fixture();
        let enemy = 0x0109_3199;
        let mut cp = h.checkpoint();
        cp.health.hp = h.state().resource_caps().hp;
        h.restore(cp).unwrap();
        assert!(send(&mut h, Command::SelectTarget(Some(enemy))));
        assert!(send(&mut h, Command::Engage));
        crate::authority::engage_actions::act(&mut h);
        h.state
            .monster_tp
            .credit(enemy, crate::monster_skills::THRESHOLD);
        (h, enemy)
    }
    fn readies(h: &Authority) -> Option<(u64, crate::monster_skills::Skill)> {
        h.state()
            .battle
            .entries()
            .iter()
            .find_map(|e| match e.kind {
                crate::battle::Kind::MonsterReadies { skill, .. } => Some((e.tick, skill)),
                _ => None,
            })
    }
    fn landed(h: &Authority) -> Option<u64> {
        h.state()
            .battle
            .entries()
            .iter()
            .find_map(|e| match e.kind {
                crate::battle::Kind::Hit {
                    outgoing: false,
                    source: crate::battle::Source::MonsterSkill(_),
                    ..
                } => Some(e.tick),
                _ => None,
            })
    }

    #[test]
    fn a_monster_readies_its_move_and_a_stun_interrupts_it() {
        // re830: "readies" first (LandSandBoat's category 7, message 43);
        // the move lands its LandSandBoat prepare time later; meanwhile the
        // monster holds its swing and the alter egos see READYING_MS.
        let (mut h, enemy) = quadav_readying();
        let mut ready = None;
        for _ in 0..1200 {
            h.advance(1. / 60.).unwrap();
            ready = readies(&h);
            if ready.is_some() {
                break;
            }
        }
        let (at, skill) = ready.expect("the Quadav readies a move");
        let window = u64::from(skill.definition().prepare_ticks());
        assert!(window > 0, "{}", skill.name());
        assert!(readies(&h)
            .is_some_and(|_| super::monster_skill_actions::readying(&h.state, enemy).is_some()));
        assert_eq!(
            h.state.monster_tp.amount(enemy),
            0,
            "TP spent when it readies"
        );
        assert!(landed(&h).is_none());
        assert!(h.state().battle.entries().iter().any(|e| e
            .kind
            .line()
            .contains(&format!("readies {}.", skill.name()))));
        for _ in 0..window + 2 {
            h.advance(1. / 60.).unwrap();
        }
        assert_eq!(landed(&h), Some(at + window), "lands after its window");
        assert!(super::monster_skill_actions::readying(&h.state, enemy).is_none());

        // A stun during the window: the move never lands.
        let (mut h, enemy) = quadav_readying();
        for _ in 0..1200 {
            h.advance(1. / 60.).unwrap();
            if readies(&h).is_some() {
                break;
            }
        }
        assert!(readies(&h).is_some());
        let rounds = h.state.combat_rounds();
        control_ops!(h.state).prepare_pools(&rounds);
        let stun = crate::spellbook::Spell::Stun;
        let ticks = crate::control_magic::duration(stun);
        assert!(control_ops!(h.state).apply_duration(enemy, stun, ticks));
        for _ in 0..240 {
            h.advance(1. / 60.).unwrap();
        }
        assert!(landed(&h).is_none(), "an interrupted move never lands");
        assert!(h
            .state()
            .battle
            .entries()
            .iter()
            .any(|e| matches!(e.kind, crate::battle::Kind::MonsterSkillInterrupted { .. })));
    }

    /// re831: a monster fighting alter egos gains TP from them too
    /// (LandSandBoat: every physical exchange, whoever the other side is):
    /// its swings landed on Excenmille and the seats' landed hits credit it
    /// beyond what the player's own exchanges give, so it readies its move.
    #[test]
    fn monster_tp_comes_from_alter_ego_exchanges_too() {
        use super::monster_skill_actions::{HIT_TAKEN_TP, LANDED_SWING_TP};
        let (mut h, enemy) = engaged(&[899, 902]);
        let mut next = h
            .state()
            .battle
            .entries()
            .back()
            .map_or(0, |e| e.sequence + 1);
        let (mut credited, mut player_rule, mut party_hits, mut party_hurt) = (0u32, 0u32, 0, 0);
        let mut readied = false;
        for _ in 0..180 * 60 {
            let before = h.state.monster_tp.amount(enemy);
            h.advance(1. / 60.).unwrap();
            let after = h.state.monster_tp.amount(enemy);
            for e in h
                .state()
                .battle
                .entries()
                .iter()
                .filter(|e| e.sequence >= next)
            {
                match e.kind {
                    crate::battle::Kind::Hit {
                        opponent: crate::practice::Opponent::Area(id),
                        outgoing,
                        amount,
                        source,
                        ..
                    } if id == enemy && amount > 0 => {
                        if outgoing {
                            player_rule += u32::from(HIT_TAKEN_TP);
                        } else if source == crate::battle::Source::Strike {
                            player_rule += u32::from(LANDED_SWING_TP);
                        }
                    }
                    crate::battle::Kind::CompanionAction(crate::party_battle::Event::Hit(_, n))
                        if n > 0 =>
                    {
                        party_hits += 1
                    }
                    crate::battle::Kind::CompanionAction(crate::party_battle::Event::Hurt(
                        _,
                        n,
                    )) if n > 0 => party_hurt += 1,
                    crate::battle::Kind::MonsterReadies { .. }
                    | crate::battle::Kind::MonsterSkill { .. } => readied = true,
                    _ => {}
                }
            }
            next = h
                .state()
                .battle
                .entries()
                .back()
                .map_or(next, |e| e.sequence + 1);
            if after > before {
                credited += u32::from(after - before);
            }
            let s = h.state();
            if readied || s.practice.is_none_or(|r| !r.active() || r.enemy_hp == 0) {
                break;
            }
        }
        assert!(
            party_hits > 0 && party_hurt > 0,
            "{party_hits} {party_hurt}"
        );
        assert!(
            readied,
            "the Quadav used a TP move ({credited} TP credited)"
        );
        assert!(
            credited > player_rule,
            "alter egos credited TP: {credited} > {player_rule}"
        );
    }

    #[test]
    fn lion_answers_a_readied_move_and_trion_readies_his_own() {
        // re830: Lion's READYING_MS gambit (Grapeshot) is observed now that
        // a monster readies its moves; Trion's and Lion's own moves ready
        // (LandSandBoat's 1.5 s) before they land, a weapon skill does not.
        let lion = trust::get(907).unwrap();
        let row = lion
            .gambits
            .iter()
            .find(|g| g.any_of.contains(&gambit::Condition::EnemyReadying))
            .expect("Lion's READYING_MS row");
        assert!(row.observed());
        assert_eq!(row.candidates, [3198]);
        assert_eq!(crate::trust_combat::ready_ticks(3198), 90);
        assert_eq!(crate::trust_combat::ready_ticks(968), 90);
        assert_eq!(crate::trust_combat::ready_ticks(112), 0);
    }

    #[test]
    fn alter_egos_enfeeble_and_guard_in_a_real_fight() {
        let seen = fight(&[898, 899]);
        let any = |needle: &str| seen.iter().any(|l| l.contains(needle));
        assert!(any("Healer casts Paralyze"), "{seen:#?}");
        assert!(
            any("Paralyze takes effect") || any("resists Paralyze"),
            "{seen:#?}"
        );
        assert!(any("Healer casts Slow"), "{seen:#?}");
        assert!(any("Guardian uses Sentinel"), "{seen:#?}");
        assert!(any("Guardian casts Flash"), "{seen:#?}");
        // Paralyze once landed is not recast while it holds (its retry is
        // 60 s and the enemy status is observed).
        let casts = seen
            .iter()
            .filter(|l| l.contains("begins casting Paralyze"))
            .count();
        assert!(casts <= 3, "{casts} Paralyze casts in three minutes");
    }

    /// re824: Ayame's Hasso, Third Eye and Meditate, Nanaa Mihgo's Despoil
    /// and Volker's Retaliation in a fight with no tank.
    #[test]
    fn samurai_thief_and_warrior_alter_egos_use_their_abilities() {
        let seen = fight(&[900, 901, 903]);
        let any = |needle: &str| seen.iter().any(|l| l.contains(needle));
        assert!(any("uses Hasso"), "{seen:#?}");
        assert!(any("uses Meditate") || any("uses Third Eye"), "{seen:#?}");
        assert!(any("uses Retaliation"), "{seen:#?}");
        assert!(any("despoil"), "{seen:#?}");
    }

    /// re824: Trust: Trion at the Prince Royal's door (rank 6, the San
    /// d'Oria permit) and the cipher trade at a giver.
    #[test]
    fn hidden_trust_quests_name_their_alter_egos_and_wait_for_progress() {
        // re830: LandSandBoat's hidden Trust quests the engine's progress
        // records answer: each teacher is a Trust NPC of its zone and
        // teaches the named alter ego; a fresh character meets none.
        let names = [
            "Maat",
            "Cherukiki",
            "Shikaree Z",
            "Nashmeira",
            "Ingrid",
            "Shantotto",
            "Abquhbah",
        ];
        assert_eq!(trust::HIDDEN.len(), names.len());
        for (t, name) in trust::HIDDEN.iter().zip(names) {
            assert_eq!(trust::get(t.spell).unwrap().name, name);
            assert!(trust::npc(t.zone, t.npc));
            if let Some(item) = t.cipher {
                assert_eq!(trust::cipher(item).map(|c| c.spell), Some(t.spell));
            }
        }
        let h = crate::steal::tests::authority_fixture();
        for t in trust::HIDDEN {
            assert!(!hidden_met(&h.state, t.requires), "{}", t.npc);
        }
    }

    /// A Windurst Warrior at level 10 in `zone` on a flat floor around the
    /// resident `name` (LandSandBoat's spot), holding the Windurst permit:
    /// the authority and the resident's id.
    fn beside(zone: u16, name: &str) -> (Authority, u32) {
        let row = crate::lsb_npcs::area_npcs(zone)
            .find(|r| r.name == name)
            .unwrap_or_else(|| panic!("{name} in {zone}"));
        let p = row.position;
        let scene = crate::warp_network::scene(zone).unwrap();
        let definition = std::sync::Arc::new(
            crate::area::Definition::new_with_spawn(
                crate::area::Binding {
                    scene,
                    area_ordinal: zone,
                    entity_slot: 6720 + u32::from(zone),
                    entity_source: 91,
                    area_source: 97,
                },
                vec![],
                p,
            )
            .unwrap(),
        );
        let (x, y, z, r) = (p.x, p.y, p.z, 12.);
        let mut h = Authority::new_area(
            CollisionWorld::new([
                [[x - r, y, z - r], [x + r, y, z + r], [x + r, y, z - r]],
                [[x - r, y, z - r], [x - r, y, z + r], [x + r, y, z + r]],
            ]),
            Vec2::new(p.x, p.z),
            scene,
            definition,
        )
        .unwrap();
        let state = h.state.as_mut();
        let mut c = crate::jobs::Career::start_campaign_encounters(
            Job::Warrior,
            crate::campaign::Campaign::Windurst,
        )
        .unwrap();
        let rules = crate::job_content::rules_for(c).unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(10)
                .unwrap(),
            rules,
        )
        .unwrap();
        state.career = c;
        state.trust.quests[2] = Status::Completed;
        assert!(
            state.npcs.iter().any(|n| n.id == row.id),
            "{name} stands in {zone}"
        );
        (h, row.id)
    }

    /// The event `talk` played on the maw channel, or on the mission
    /// channel with its table.
    fn played(h: &Authority) -> Option<(u16, Option<u16>, u16, [i32; 8])> {
        h.state
            .sandoria_event
            .map(|c| (c.zone, c.table, c.event, c.params))
            .or_else(|| {
                h.state
                    .maw_event
                    .map(|(z, e, _, p)| (z, None, e, p.unwrap_or([0; 8])))
            })
    }

    /// LandSandBoat's Trust_Shantotto: Curses, Foiled... a Golem!? done and
    /// the nine nation alter egos learned, Shantotto's 529 teaches her (the
    /// eighth parameter 1); before either, she does not answer for Trust.
    #[test]
    fn shantotto_teaches_after_her_golem_quest_and_the_nine_alter_egos() {
        let (mut h, shantotto) = beside(239, "Shantotto");
        assert!(
            crate::quest_log::chain(CURSES_FOILED_A_GOLEM.0, CURSES_FOILED_A_GOLEM.1).is_some()
        );
        assert!(!talk(h.state.as_mut(), shantotto));
        for s in trust::SHANTOTTO_AFTER {
            h.state.as_mut().trust.learn(s);
        }
        assert!(!talk(h.state.as_mut(), shantotto), "the quest not done");
        h.state.as_mut().quest_log.mark(
            CURSES_FOILED_A_GOLEM.0,
            CURSES_FOILED_A_GOLEM.1,
            crate::quest_log::Status::Completed,
        );
        assert!(talk(h.state.as_mut(), shantotto));
        assert_eq!(played(&h), Some((239, None, 529, [0, 0, 0, 0, 0, 0, 0, 1])));
        assert!(h.state.trust.learned(896));
        assert!(lines(&h).iter().any(|l| l == "Learned Trust: Shantotto!"));
        assert!(!talk(h.state.as_mut(), shantotto), "learned");
    }

    /// LandSandBoat's Trust_Ingrid: Rigobertine's 5062 after The Merciless
    /// One.
    #[test]
    fn rigobertine_teaches_ingrid_after_the_merciless_one() {
        let (mut h, rigobertine) = beside(257, "Rigobertine");
        h.state.as_mut().soa = crate::soa::Record::coalition_seed(10)
            .unwrap()
            .mission_step_seed(crate::soa::THE_MERCILESS_ONE)
            .unwrap();
        assert!(!talk(h.state.as_mut(), rigobertine));
        h.state.as_mut().soa = crate::soa::Record::coalition_seed(10)
            .unwrap()
            .mission_step_seed(crate::soa::A_CURSE_FROM_THE_PAST)
            .unwrap();
        assert!(talk(h.state.as_mut(), rigobertine));
        assert_eq!(
            played(&h),
            Some((257, None, 5062, [257, 0, 0, 255, 255, 4352, 1, 0]))
        );
        assert!(h.state.trust.learned(921));
    }

    /// LandSandBoat's Trust_Abquhbah: after Immortal Sentries and with
    /// Rhapsodies of Vana'diel at Ever Forward, Abquhbah's 170 (Whitegate's
    /// second table) hands over his cipher, once; it is traded at a giver.
    #[test]
    fn abquhbah_hands_over_his_cipher() {
        use crate::inventory::Item;
        let (mut h, abquhbah) = beside(50, "Abquhbah");
        assert!(!talk(h.state.as_mut(), abquhbah));
        let mut aht = crate::mission_line::AhtUrhganProgress::default();
        let mut keys = crate::key_items::KeyItems::default();
        let fields = crate::battlefield::Ledger::default();
        while aht.completed() <= crate::mission_line::IMMORTAL_SENTRIES {
            assert!(aht.complete(&mut keys, &fields).unwrap());
        }
        h.state.as_mut().aht = aht;
        assert!(
            !talk(h.state.as_mut(), abquhbah),
            "the line before Ever Forward"
        );
        h.state.as_mut().rov = crate::rov::Record::at(crate::rov::EVER_FORWARD, 1);
        assert!(talk(h.state.as_mut(), abquhbah));
        assert_eq!(
            played(&h),
            Some((
                50,
                Some(crate::aht_urhgan_events::SECOND_TABLE),
                170,
                [0, 1, 2, 0, 0, 0, 0, 0]
            ))
        );
        assert_eq!(h.state.inventory.count(Item::CipherAbquhbah), 1);
        assert!(!h.state.trust.learned(982), "taught by the trade");
        assert!(lines(&h).iter().any(|l| l == "Obtained: Cipher: Abquhbah."));
        assert!(!talk(h.state.as_mut(), abquhbah), "held");
    }

    /// The Rhapsodies key items raise the alter-ego limit: three, four with
    /// Rhapsody in White, five with Rhapsody in Umber.
    #[test]
    fn rhapsody_key_items_allow_a_fourth_and_fifth_alter_ego() {
        assert_eq!(trust::call_limit(false, false), 3);
        assert_eq!(trust::call_limit(false, true), 5);
        assert_eq!(trust::call_limit(true, false), 4);
        assert_eq!(trust::call_limit(true, true), 5);
        let mut h = crate::steal::tests::authority_fixture();
        let mut cp = h.checkpoint();
        {
            let d = cp.data_mut();
            let rules = crate::job_content::rules_for(d.career).unwrap();
            let job = d.career.main().unwrap();
            let xp = crate::campaign::progression()
                .unwrap()
                .threshold(50)
                .unwrap()
                .saturating_sub(d.career.xp_of(job));
            d.career.award(xp, rules).unwrap();
            d.inventory.reconcile_loadout(d.career);
            d.trust.quests[0] = Status::Completed;
            for s in [899, 902, 897, 898, 901] {
                d.trust.learn(s);
            }
        }
        h.restore(cp).unwrap();
        let call = |h: &mut Authority, s: u16| {
            let ok = send(h, Command::Trust(Intent::Call(s)));
            for _ in 0..140 {
                h.advance(1. / 60.).unwrap();
            }
            ok && h.state().trust.seat_of(s).is_some()
        };
        for s in [899, 902, 897] {
            assert!(call(&mut h, s), "{s} {:?}", lines(&h));
        }
        assert!(!call(&mut h, 898), "a fourth needs Rhapsody in White");
        assert!(lines(&h)
            .iter()
            .any(|l| l == "You cannot call more than three alter egos"));
        h.state
            .as_mut()
            .quest_log
            .give_key(crate::rov::RHAPSODY_IN_WHITE);
        assert!(call(&mut h, 898), "{:?}", lines(&h));
        assert!(!call(&mut h, 901), "a fifth needs Rhapsody in Umber");
        h.state
            .as_mut()
            .quest_log
            .give_key(crate::rov::RHAPSODY_IN_UMBER);
        assert!(call(&mut h, 901), "{:?}", lines(&h));
        assert_eq!(h.state().trust.called(), 5);
        assert!(h.state().trust.validate().is_ok());
        // The party is full: the player and five.
        assert_eq!(
            h.state().career.party().members().count(),
            crate::party::MAX_MEMBERS
        );
    }

    /// The Rhapsodies ciphers: owed once their mission is done, handed over
    /// to a character with Trust progress, never twice nor once learned.
    #[test]
    fn rhapsodies_ciphers_are_handed_over_once() {
        use crate::inventory::Item;
        for (id, item) in [
            (10159, Item::CipherLionII),
            (10160, Item::CipherZeidII),
            (10167, Item::CipherTenzenII),
            (10168, Item::CipherPrisheII),
            (10169, Item::CipherAbquhbah),
            (10170, Item::CipherNashmeiraII),
            (10171, Item::CipherLilisetteII),
        ] {
            assert_eq!(Item::decode(id).unwrap(), item);
            assert_eq!(item as u32, id);
            assert!(trust::cipher(item).is_some());
        }
        let mut h = crate::steal::tests::authority_fixture();
        let state = h.state.as_mut();
        state.rov = crate::rov::Record::at(crate::rov::CALL_TO_SERVE, 1);
        rov_ciphers(state);
        assert_eq!(state.inventory.count(Item::CipherLionII), 0, "no TRU1");
        state.trust.quests[0] = Status::Completed;
        state.trust.learn(1010);
        rov_ciphers(state);
        rov_ciphers(state);
        assert_eq!(state.inventory.count(Item::CipherLionII), 1);
        assert_eq!(state.inventory.count(Item::CipherTenzenII), 1);
        assert_eq!(state.inventory.count(Item::CipherZeidII), 0, "learned");
        assert_eq!(state.inventory.count(Item::CipherPrisheII), 0, "not yet");
        let owed: Vec<_> =
            crate::rov::owed_ciphers(crate::rov::Record::at(crate::rov::STOP, 1)).collect();
        assert_eq!(owed.len(), 6);
    }

    /// A cipher still owed (the line done before Trust began) is handed
    /// over when a Trust giver is spoken to, and traded to the same giver
    /// teaches its alter ego (LandSandBoat's onTradeCipher, event 862 with
    /// the cipher's item).
    #[test]
    fn a_trust_giver_hands_over_an_owed_cipher_and_takes_it() {
        use crate::inventory::Item;
        let (mut h, wetata) = beside(241, "Wetata");
        h.state.as_mut().rov = crate::rov::Record::at(crate::rov::FATES_CALL, 1);
        assert!(send(&mut h, Command::Interact));
        assert_eq!(h.state.conversation.npc_id(), Some(wetata));
        assert_eq!(h.state.inventory.count(Item::CipherLionII), 1);
        assert!(lines(&h).iter().any(|l| l == "Obtained: Cipher: Lion II."));
        let (c, event) = h.state.cipher_trade().expect("Lion II to trade");
        assert_eq!((c.item, c.spell, event), (Item::CipherLionII, 1009, 862));
        assert!(send(&mut h, Command::Trust(Intent::TradeCipher)));
        assert!(h.state.trust.learned(1009));
        assert_eq!(h.state.inventory.count(Item::CipherLionII), 0);
        assert_eq!(
            played(&h).map(|p| (p.2, p.3[3])),
            Some((862, Item::CipherLionII as i32))
        );
        // Learned: never handed over again.
        assert!(send(&mut h, Command::CloseDialogue));
        assert!(send(&mut h, Command::Interact));
        assert_eq!(h.state.inventory.count(Item::CipherLionII), 0);
    }

    /// Every cipher is taken from the bag by speaking to any of the three
    /// Trust givers and in the trade window, which takes the one offered;
    /// without a permit it stays and the giver says why.
    #[test]
    fn trust_givers_take_ciphers_by_talk_and_by_trade() {
        use crate::inventory::Item;
        for (zone, name) in [(230, "Gondebaud"), (236, "Clarion Star"), (241, "Wetata")] {
            for c in trust::CIPHERS {
                let (mut h, _) = beside(zone, name);
                assert!(h.state.inventory.add(c.item, 1));
                assert!(send(&mut h, Command::Interact), "{name}");
                assert!(h.state.trust.learned(c.spell), "{name} {:?}", c.item);
                assert_eq!(h.state.inventory.count(c.item), 0);
                // The log says so, in the area's own words where it has them.
                let event = Event::Learned {
                    spell: c.spell,
                    zone,
                };
                let line = format!("Learned Trust: {}!", trust::trust_name(c.spell));
                assert!(lines(&h).contains(&line), "{:?}", lines(&h));
                let kind = crate::battle::Kind::Trust(event);
                assert!(h.state.battle.entries().iter().any(|e| e.kind == kind));
                assert!(crate::activity_lines::original(&kind).is_some());
            }
        }
        let (mut h, _) = beside(236, "Clarion Star");
        assert!(h.state.inventory.add(Item::CipherRahal, 1));
        assert!(h.state.inventory.add(Item::CipherValaineral, 1));
        let mut offer = TradeOffer::default();
        offer[0] = (Item::CipherValaineral as u16, 1);
        assert!(send(&mut h, Command::Trade { offer }));
        let c = trust::cipher(Item::CipherValaineral).unwrap();
        assert!(h.state.trust.learned(c.spell));
        assert_eq!(h.state.inventory.count(Item::CipherRahal), 1);

        let (mut h, _) = beside(236, "Clarion Star");
        h.state.trust.quests = Default::default();
        assert!(!h.state.trust.permit());
        assert!(h.state.inventory.add(Item::CipherRahal, 1));
        assert!(send(&mut h, Command::Interact));
        assert_eq!(h.state.inventory.count(Item::CipherRahal), 1);
        assert!(lines(&h).iter().any(|l| l.contains("first Trust quest")));
    }

    /// Records of Eminence: calling an alter ego gives the first cipher; who
    /// completed that before the engine had it gets it from a Trust giver,
    /// and every cipher of the chain and of the Sparks shops can be traded.
    #[test]
    fn objectives_and_sparks_shops_give_ciphers() {
        use crate::inventory::Item;
        let o = crate::objectives::get(932).unwrap();
        assert_eq!(o.gifts().next(), Some((Item::CipherValaineral as u16, 1)));
        for item in [
            Item::CipherValaineral,
            Item::CipherMihli,
            Item::CipherTenzen,
            Item::CipherAdelheid,
            Item::CipherJoachim,
        ] {
            assert!(trust::cipher(item).is_some());
            let of = |o: &crate::objectives::Objective| o.gifts().any(|(i, _)| i == item as u16);
            assert!(crate::objectives::all().iter().any(of), "{item:?}");
        }
        // The shop's five, and Shantotto II's (ENGINE).
        assert_eq!(crate::roe::category(11).count(), 6);
        assert!(crate::roe::category(11).any(|o| o.item == Item::CipherShantottoII));
        for offer in crate::roe::category(11) {
            assert!(trust::cipher(offer.item).is_some(), "{:?}", offer.item);
        }
        let (mut h, _) = beside(241, "Wetata");
        h.state.as_mut().roe.ledger.complete(o, 1);
        assert!(send(&mut h, Command::Interact));
        assert_eq!(h.state.inventory.count(Item::CipherValaineral), 1);
        assert!(send(&mut h, Command::Trust(Intent::TradeCipher)));
        assert!(h.state.trust.learned(910));
        assert_eq!(h.state.inventory.count(Item::CipherValaineral), 0);
    }

    #[test]
    fn trion_door_and_cipher_rules() {
        assert_eq!(
            trust::TRION_DOOR,
            crate::nation_mission::rank_three::PRINCE_DOOR
        );
        assert_eq!(trust::cipher_event(230, "Gondebaud"), Some(3503));
        assert_eq!(trust::cipher_event(241, "Wetata"), Some(862));
        assert_eq!(
            trust::cipher(crate::inventory::Item::CipherHalver).map(|c| c.spell),
            Some(972)
        );
        assert!(trust::get(972).is_some() && trust::get(940).is_some());
        let mut r = trust::Record::default();
        assert!(!trust::trion_teachable(6, &r), "no permit");
        r.quests[1] = Status::Completed;
        assert!(!trust::trion_teachable(6, &r), "Bastok's permit");
        r.quests[0] = Status::Completed;
        assert!(!trust::trion_teachable(5, &r), "rank 5");
        assert!(trust::trion_teachable(6, &r));
        r.learn(trust::TRION);
        assert!(!trust::trion_teachable(10, &r), "learned");
    }

    /// re833: through the authority, Excenmille, Ayame and Kupipi called
    /// 11 m from the fixture's Quadav follow the player who walks up to it
    /// and engages; Excenmille and Ayame close to melee range, Kupipi
    /// stands where she reaches the player and the Quadav (LandSandBoat's
    /// MELEE / NO_MOVE), and nobody stays at the call spot.
    #[test]
    fn three_alter_egos_engage_a_monster_eleven_metres_off() {
        let mut h = crate::steal::tests::authority_fixture();
        let enemy = 0x0109_3199;
        let trusts = [899, 900, 898];
        let mut cp = h.checkpoint();
        {
            let d = cp.data_mut();
            let rules = crate::job_content::rules_for(d.career).unwrap();
            let job = d.career.main().unwrap();
            let xp = crate::campaign::progression()
                .unwrap()
                .threshold(50)
                .unwrap()
                .saturating_sub(d.career.xp_of(job));
            d.career.award(xp, rules).unwrap();
            d.inventory.reconcile_loadout(d.career);
            d.trust.quests[0] = Status::Completed;
            d.trust.quests[1] = Status::Completed;
            for t in trusts {
                d.trust.learn(t);
            }
        }
        h.restore(cp).unwrap();
        let full = h.state().resource_caps().hp;
        let mut cp = h.checkpoint();
        cp.health.hp = full;
        h.restore(cp).unwrap();
        h.relocate_within_area(Vec3::new(-8., 0., 0.), 0.).unwrap();
        for spell in trusts {
            assert!(send(&mut h, Command::Trust(Intent::Call(spell))));
            // The call of a learned spell is the cast the viewer shows
            // (its cast bar, the cast clips and the Trust cast effects):
            // it runs from 0 to its full time and then ends.
            let (_, elapsed, total) = h.state().trust_casting().expect("a call being cast");
            assert!(elapsed == 0 && total > 60, "{elapsed}/{total}");
            h.advance(1. / 60.).unwrap();
            let (_, later, _) = h.state().trust_casting().expect("still casting");
            assert!(later > elapsed);
            for _ in 0..140 {
                h.advance(1. / 60.).unwrap();
            }
            assert!(h.state().trust_casting().is_none(), "the call completed");
        }
        let seat_of = |h: &Authority, spell: u16| {
            crate::party::Member::ALL
                .into_iter()
                .find(|m| h.state().party_battle.seat(*m).trust == Some(spell))
                .unwrap()
        };
        let at =
            |h: &Authority, spell: u16| h.state().party_battle.actor(seat_of(h, spell)).position;
        let enemy_at = |h: &Authority| {
            h.state()
                .npcs
                .iter()
                .find(|n| n.id == enemy)
                .unwrap()
                .position
        };
        let called: Vec<Vec3> = trusts.iter().map(|t| at(&h, *t)).collect();
        assert!(enemy_at(&h).distance(h.state().player.position) > 10.);
        assert!(send(&mut h, Command::SelectTarget(Some(enemy))));
        let mut engaged = false;
        for _ in 0..12 * 60 {
            let d = enemy_at(&h) - h.state().player.position;
            if !engaged && d.length() < 2.5 {
                engaged = send(&mut h, Command::Engage);
            }
            let movement = if d.length() > 2. { Vec2::Y } else { Vec2::ZERO };
            send(
                &mut h,
                Command::Input {
                    movement,
                    yaw: (-d.x).atan2(-d.z),
                },
            );
            h.advance(1. / 60.).unwrap();
        }
        assert!(engaged, "{:?}", lines(&h));
        assert!(
            h.state().practice.is_some_and(|r| r.active()),
            "{:?}",
            lines(&h)
        );
        let e = enemy_at(&h);
        let owner = h.state().player.position;
        for (i, t) in trusts.iter().enumerate() {
            assert!(
                at(&h, *t).distance(called[i]) > 3.,
                "{t} stayed at the call spot"
            );
        }
        for t in [899, 900] {
            assert!(
                at(&h, t).distance(e) <= 2.5,
                "{t} at {}, monster {e}",
                at(&h, t)
            );
        }
        let k = at(&h, 898);
        assert!(
            k.distance(owner) <= crate::spellbook::STARTER_RANGE_METRES
                && k.distance(e) <= crate::trust_movement::CASTING_DISTANCE,
            "Kupipi at {k}, player {owner}, monster {e}"
        );
    }

    /// re836: the steal fixture's Platinum Quadav and a level-50 `job`
    /// master 11 m from it with `trusts` called (a Black Mage has Stone and
    /// full MP); nothing selected or engaged.
    fn called_beside_quadav(job: crate::jobs::Job, trusts: &[u16]) -> (Authority, u32) {
        let mut h = crate::steal::tests::authority_fixture();
        let enemy = 0x0109_3199;
        let mut cp = h.checkpoint();
        {
            let d = cp.data_mut();
            if d.career.main() != Some(job) {
                d.career
                    .change_main(
                        job,
                        crate::jobs::ChangeContext {
                            at_job_change_location: true,
                            alive: true,
                            ..Default::default()
                        },
                        crate::job_content::rules_for(d.career).unwrap(),
                    )
                    .unwrap();
            }
            let rules = crate::job_content::rules_for(d.career).unwrap();
            let xp = crate::campaign::progression()
                .unwrap()
                .threshold(50)
                .unwrap()
                .saturating_sub(d.career.xp_of(job));
            d.career.award(xp, rules).unwrap();
            d.inventory.reconcile_loadout(d.career);
            d.trust.quests[0] = Status::Completed;
            d.trust.quests[1] = Status::Completed;
            for t in trusts {
                d.trust.learn(*t);
            }
            if job == crate::jobs::Job::BlackMage {
                assert!(d.inventory.add(crate::spellbook::Scroll::Stone.item(), 1));
            }
        }
        h.restore(cp).unwrap();
        let caps = h.state().resource_caps();
        let mut cp = h.checkpoint();
        cp.health.hp = caps.hp;
        cp.magic.mana = caps.mp;
        h.restore(cp).unwrap();
        if job == crate::jobs::Job::BlackMage {
            assert!(
                send(
                    &mut h,
                    Command::LearnRealScroll(crate::spellbook::Scroll::Stone)
                ),
                "{:?}",
                h.state()
                    .real_scroll_learning_blocker(crate::spellbook::Scroll::Stone)
            );
        }
        h.relocate_within_area(Vec3::new(-8., 0., 0.), 0.).unwrap();
        for spell in trusts {
            assert!(
                send(&mut h, Command::Trust(Intent::Call(*spell))),
                "{:?}",
                lines(&h)
            );
            for _ in 0..140 {
                h.advance(1. / 60.).unwrap();
            }
        }
        assert_eq!(h.state().trust.called(), trusts.len(), "{:?}", lines(&h));
        (h, enemy)
    }
    fn quadav_at(h: &Authority, enemy: u32) -> Vec3 {
        h.state()
            .npcs
            .iter()
            .find(|n| n.id == enemy)
            .unwrap()
            .position
    }
    /// Stand still facing the monster for one tick.
    fn hold(h: &mut Authority, enemy: u32) {
        let d = quadav_at(h, enemy) - h.state().player.position;
        send(
            h,
            Command::Input {
                movement: Vec2::ZERO,
                yaw: (-d.x).atan2(-d.z),
            },
        );
        h.advance(1. / 60.).unwrap();
    }
    /// The seated alter egos swinging this tick, by trust spell.
    fn alter_ego_swings(h: &Authority) -> Vec<u16> {
        crate::party::Member::ALL
            .into_iter()
            .filter(|m| {
                h.state().party_battle.seat(*m).bound()
                    && h.state().party_battle.actor(*m).swing != u16::MAX
            })
            .filter_map(|m| h.state().party_battle.seat(m).trust)
            .collect()
    }

    /// re836: a Black Mage who never engages (no attack command, no swing)
    /// casts Stone on the Quadav from 11 m: the claimed monster brings
    /// Excenmille and Ayame in, and they melee it.
    #[test]
    fn a_caster_only_master_gets_alter_ego_melee_after_an_offensive_spell() {
        let (mut h, enemy) = called_beside_quadav(crate::jobs::Job::BlackMage, &[899, 900]);
        assert!(send(&mut h, Command::SelectTarget(Some(enemy))));
        for _ in 0..60 {
            hold(&mut h, enemy);
            assert_eq!(h.trust_engaged, None, "engaged before any claim");
        }
        assert!(
            send(&mut h, Command::CastReal(crate::spellbook::Spell::Stone)),
            "{:?}",
            lines(&h)
        );
        let mut swung = std::collections::BTreeSet::new();
        let mut first = None;
        let mut was = false;
        for tick in 0..20 * 60 {
            hold(&mut h, enemy);
            assert_eq!(h.state().auto_attack, None, "the master engaged");
            let Some(r) = h.state().practice.filter(|r| r.active()) else {
                break;
            };
            assert!(r.player_swing.is_none(), "the master swung");
            // They join when the spell lands, not as it is cast.
            let casting = h.state().real_magic.cast().is_some();
            assert!(!casting || h.trust_engaged.is_none());
            if tick > 1 && !casting && was {
                assert_eq!(h.trust_engaged, None, "joins from the next tick on");
            } else if tick > 1 && !casting {
                assert_eq!(h.trust_engaged, Some(enemy));
            }
            was = casting;
            for t in alter_ego_swings(&h) {
                first.get_or_insert(tick);
                swung.insert(t);
            }
            if swung.len() == 2 {
                break;
            }
        }
        eprintln!(
            "re836: first alter-ego swing {first:?} ticks after Stone; {:?}",
            lines(&h)
        );
        assert_eq!(
            swung.into_iter().collect::<Vec<_>>(),
            vec![899, 900],
            "{:?}",
            lines(&h)
        );
        assert!(
            lines(&h).iter().any(|l| l.contains("Stone")),
            "{:?}",
            lines(&h)
        );
    }

    /// A Thief who engages the Quadav from out of reach and stays there does
    /// not wake it, and Excenmille and Ayame wait with him; once he walks
    /// into reach the fight begins and both close in and swing
    /// (LandSandBoat's default: they follow the master's first swing).
    #[test]
    fn the_alter_egos_wait_for_the_master_to_reach_an_engaged_monster() {
        let (mut h, enemy) = called_beside_quadav(crate::jobs::Job::Thief, &[899, 900]);
        // Inside the engine's 10 m engage range, well out of reach.
        h.relocate_within_area(Vec3::new(-6., 0., 0.), 0.).unwrap();
        assert!(send(&mut h, Command::SelectTarget(Some(enemy))));
        assert!(
            send(&mut h, Command::Engage),
            "{:?} {:?}",
            h.state().engage_blocker(),
            lines(&h)
        );
        for _ in 0..5 * 60 {
            hold(&mut h, enemy);
            assert!(h.state().practice.filter(|r| r.active()).is_none());
            assert_eq!(h.trust_engaged, None);
        }
        // Walked there (a relocation would end the engagement).
        h.state.player.position = quadav_at(&h, enemy) - Vec3::X * 1.5;
        let mut swung = std::collections::BTreeSet::new();
        for _ in 0..15 * 60 {
            hold(&mut h, enemy);
            swung.extend(alter_ego_swings(&h));
            if swung.len() == 2 {
                break;
            }
        }
        let e = quadav_at(&h, enemy);
        assert_eq!(
            swung.into_iter().collect::<Vec<_>>(),
            vec![899, 900],
            "{:?}",
            lines(&h)
        );
        for m in crate::party::Member::ALL {
            if h.state().party_battle.seat(m).bound() {
                let at = h.state().party_battle.actor(m).position;
                assert!(
                    at.distance(e) <= crate::monster_size::melee_reach(enemy),
                    "{m:?} at {at}, monster {e}"
                );
            }
        }
    }

    /// re836: an idle master (nothing engaged, nothing claimed) 6 m from the
    /// Quadav, even with it selected: no round, no engagement, no alter-ego
    /// swing, and the alter egos keep the formation beside the master.
    #[test]
    fn an_idle_master_beside_an_unclaimed_monster_gets_no_engagement() {
        let (mut h, enemy) = called_beside_quadav(crate::jobs::Job::Thief, &[899, 900]);
        h.relocate_within_area(Vec3::new(-3., 0., 0.), 0.).unwrap();
        assert!(send(&mut h, Command::SelectTarget(Some(enemy))));
        for _ in 0..10 * 60 {
            hold(&mut h, enemy);
            assert!(
                h.state().practice.is_none_or(|r| !r.active()),
                "{:?}",
                lines(&h)
            );
            assert_eq!(h.trust_engaged, None);
            assert!(alter_ego_swings(&h).is_empty(), "{:?}", lines(&h));
        }
        let owner = h.state().player.position;
        for m in crate::party::Member::ALL {
            if h.state().party_battle.seat(m).bound() {
                let at = h.state().party_battle.actor(m).position;
                assert!(at.distance(owner) <= 5., "{m:?} at {at}, master {owner}");
            }
        }
        assert_eq!(super::super::trust_engagement(None), None);
    }

    /// re851 (re850's stuck save): a party wipe in a real fight with Kupipi
    /// (Protectra, Shellra) and Cherukiki out at a level the Quadav
    /// outclasses. Every alter ego falls and leaves, the seats keep none of
    /// their enhancing record and the state is a valid checkpoint (the save
    /// before re851 refused: "Enhancing resources belong to an absent
    /// companion"); a departed seat's leftover record is settled before a
    /// save.
    #[test]
    fn a_party_wipe_beside_kupipi_leaves_a_savable_state() {
        let (mut h, _) = engaged_at(12, &[898, 916]);
        let wanted = [
            "casts Protectra",
            "Kupipi is defeated and leaves your party.",
        ];
        let mut found = [false; 2];
        let mut seen = Vec::new();
        for _ in 0..600 * 60 {
            h.advance(1. / 60.).unwrap();
            seen = lines(&h);
            for (f, w) in found.iter_mut().zip(wanted) {
                *f |= seen.iter().any(|l| l.contains(w));
            }
            if h.state().health.hp == 0 && h.state().trust.called() == 0 {
                break;
            }
        }
        let s = h.state();
        assert_eq!(s.health.hp, 0, "the party wiped: {seen:#?}");
        assert_eq!(s.trust.called(), 0, "{seen:#?}");
        assert_eq!(found, [true; 2], "{seen:#?}");
        for m in crate::party::Member::ALL {
            assert!(!s.party_battle.enhancing.holds(m), "{m:?}");
        }
        let cp = h.checkpoint();
        h.restore(cp).unwrap();
        assert_eq!(h.settle_departed_companions(), 0, "nothing left to settle");
        // What an older build's session left (Kupipi's Protectra trained
        // the Healer's seat and adopted the record although this character
        // has no additional magic; a Stoneskin recast) is settled, never
        // refused.
        assert!(!h.state().real_magic.additional_enabled());
        let healer = crate::party::Member::SanDoriaHealer;
        h.state.party_battle.enhancing.train_member(healer, 12);
        h.state.party_battle.enhancing.start(healer);
        assert!(h.state().party_battle.enhancing.holds(healer));
        assert!(h.settle_departed_companions() >= 1);
        assert_eq!(
            h.state().party_battle.enhancing,
            Default::default(),
            "no record of the character's own"
        );
        let cp = h.checkpoint();
        h.restore(cp).unwrap();
    }
}
