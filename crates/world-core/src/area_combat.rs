//! Authored first-area encounter policy. No retail creature statistics inferred.
//! V1 statistics/timers retain their byte identities. V34 pursuit poses live in
//! area_motion; return recovery waits for home and occupied respawns defer.
use crate::{
    area::{Definition, Role},
    practice::{Opponent, Outcome, Round},
};

pub const HP: u16 = 48;
pub const DAMAGE: u16 = 8;
pub const XP: u32 = 30;
pub const RESPAWN: u32 = 600;
pub const RECOVERY: u32 = 180;
/// Documented modern five-minute NM respawn; other camps retain their authored
/// policy. Changing an existing policy needs a supported save migration.
pub fn respawn_ticks(actor: u32) -> u32 {
    // re749/re752: field spawns (never an existing actor) return after their
    // row's respawn (LandSandBoat's, or five minutes for the spread).
    if let Some(spawn) = crate::field_spawns::spawn(actor) {
        spawn.respawn_ticks()
    } else if actor == 0x0109719f {
        90000
    }
    // documented25-minute High Priest respawn
    else if [
        0x0109600f, 0x01096017, 0x01096036, 0x01094001, 0x01094009, 0x01097180,
    ]
    .contains(&actor)
    {
        57600
    }
    // authored selection of normal16-minute dungeon cadence
    else if [
        0x010700ea,
        0x010700eb,
        0x010700ec,
        0x010a6003,
        0x010a6004,
        0x0106f006,
        0x0106f007,
        0x0106f008,
        0x0106f009,
        crate::nation_mission::magicite::HEADHUNTER,
    ]
    .contains(&actor)
    {
        18000
    } else if actor == crate::nation_mission::magicite::GASCON {
        54000
    } else if (0x01093000..0x01093400).contains(&actor) {
        46800
    } else if [0x0107710a, 0x0107710b].contains(&actor) {
        18000
    } else if actor == crate::nation_mission::appointment::PORPHYRION {
        36000
    } else if actor == crate::nation_mission::journey::ZHUU_BUXU
        || crate::midgame::FIELD_ENEMIES.contains(&actor)
    {
        18000
    } else {
        RESPAWN
    }
}
pub const HOME_RANGE: f32 = 16.;
/// re764: the respawn record value at which a slot's lottery NM waits for
/// its draw (one tick: a valid "not up" record of every saved form).
pub const LOTTERY_WAIT: u32 = 1;
/// How long a defeated notorious monster's wait keeps its authored pace
/// before a shorter one applies: its body has gone by then.
const BODY_TICKS: u32 = 30 * 60;
/// How long a fallen monster is in view: its death, its corpse and the fade
/// (the viewer's five seconds and 90 ticks).
const FALL_TICKS: u32 = 400;
/// The most misses a lottery counts: a 1 % chance is certain by then.
const MAX_MISSES: u8 = 99;
/// The longest wait [`NmSpawns::Standard`] keeps of a notorious monster's:
/// two hours (ENGINE).
pub const NM_WAIT_CAP: u32 = 2 * 60 * 60 * 60;

/// ENGINE: how often notorious monsters come up (Settings > Gameplay). None
/// changes the weather, moon or hours one waits for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NmSpawns {
    /// LandSandBoat's waits and chances.
    #[default]
    Retail,
    /// Waits of at most [`NM_WAIT_CAP`]; a lottery's chance is added again
    /// for every miss, so a 10 % one is certain at the tenth placeholder.
    Standard,
    /// Standard with half the wait and twice the chance.
    Fast,
}
impl NmSpawns {
    pub const ALL: [Self; 3] = [Self::Retail, Self::Standard, Self::Fast];
    pub fn id(self) -> &'static str {
        match self {
            Self::Retail => "retail",
            Self::Standard => "standard",
            Self::Fast => "fast",
        }
    }
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }
    /// The ticks kept of a wait of `total` ticks.
    pub fn wait(self, total: u32) -> u32 {
        match self {
            Self::Retail => total,
            Self::Standard => total.min(NM_WAIT_CAP),
            Self::Fast => total.min(NM_WAIT_CAP) / 2,
        }
    }
    /// The percent chance of a lottery of `base` percent after `misses`.
    pub fn chance(self, base: u8, misses: u8) -> u8 {
        let (base, misses) = (u32::from(base), u32::from(misses));
        let chance = match self {
            Self::Retail => base,
            Self::Standard => base * (misses + 1),
            Self::Fast => 2 * base * (misses + 1),
        };
        chance.min(100) as u8
    }
}
/// The frozen inline extent (the first [`crate::area::LEGACY_ACTORS`] rows).
pub const RECORD_SIZE: usize = 16 + crate::area::LEGACY_ACTORS * 8;
/// re772: the rows beyond the inline ones, carried by the actor extension
/// record (`crate::actor_extension`) of save155, up to
/// [`crate::area::EXTENSION_ACTORS`].
pub const OVERFLOW_SIZE: usize = (crate::area::EXTENSION_ACTORS - crate::area::LEGACY_ACTORS) * 8;
/// Field spawn revision 28: the rows beyond [`crate::area::EXTENSION_ACTORS`],
/// carried by the second actor extension record (AXT2) of save167.
pub const OVERFLOW2_SIZE: usize = (crate::area::MAX_ACTORS - crate::area::EXTENSION_ACTORS) * 8;

#[derive(Clone, Copy, Debug, Default)]
struct Record {
    id: u32,
    remaining: u32,
    /// A waiting lottery NM's draws that failed ([`MAX_MISSES`] at most).
    misses: u8,
    // Transient authority provenance, never encoded in APC1/APC2. It is
    // drained into the independently persisted Fire witness at boundaries.
    presentation_events: u8,
}
impl PartialEq for Record {
    fn eq(&self, other: &Self) -> bool {
        (self.id, self.remaining, self.misses) == (other.id, other.remaining, other.misses)
    }
}
impl Eq for Record {}
pub(crate) const EVENT_WON: u8 = 1;
pub(crate) const EVENT_AVAILABLE: u8 = 2;
pub(crate) const EVENT_RECREATE: u8 = 4;
pub(crate) const EVENT_AMBIGUOUS: u8 = 8;
impl Record {
    /// The saved wait, with the misses in its top byte.
    fn word(&self) -> u32 {
        self.remaining | u32::from(self.misses) << 24
    }
    fn event(&mut self, event: u8) {
        // Multiple transitions whose ordering cannot be represented force
        // optional presentation invalidation, never guessed actor identity.
        if (event == EVENT_WON && self.presentation_events & EVENT_AVAILABLE != 0)
            || (event == EVENT_RECREATE && self.presentation_events != 0)
            || (event == EVENT_AVAILABLE && self.presentation_events & EVENT_RECREATE != 0)
        {
            self.presentation_events |= EVENT_AMBIGUOUS;
        }
        self.presentation_events |= event;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Population {
    enabled: bool,
    count: usize,
    records: [Record; crate::area::MAX_ACTORS],
}
impl Default for Population {
    fn default() -> Self {
        Self {
            enabled: false,
            count: 0,
            records: [Record::default(); crate::area::MAX_ACTORS],
        }
    }
}
impl Population {
    pub(crate) fn take_presentation_events(&mut self) -> Vec<(u32, u8)> {
        let mut out = Vec::new();
        for record in &mut self.records[..self.count] {
            if record.presentation_events != 0 {
                out.push((record.id, record.presentation_events));
                record.presentation_events = 0;
            }
        }
        out
    }
    pub fn new(area: &Definition) -> Self {
        let mut result = Self {
            enabled: true,
            ..Self::default()
        };
        for actor in area.actors().iter().filter(|a| a.role == Role::Hostile) {
            result.records[result.count].id = actor.id;
            // re764: a slot's lottery NM starts waiting for its placeholder
            // (held at one tick, see `tick_with_participants`).
            if crate::field_spawns::lottery(actor.id).is_some() {
                result.records[result.count].remaining = LOTTERY_WAIT;
            }
            result.count += 1;
        }
        result.records[..result.count].sort_by_key(|r| r.id);
        result
    }
    /// re764: the slot lotteries. A lottery NM (`field_spawns::lottery`)
    /// waits at [`LOTTERY_WAIT`] (its cooldown after a defeat runs down to
    /// it, a fresh population starts there); when its placeholder's respawn
    /// completes this tick (`before` is the population before the tick),
    /// it takes the slot with its chance, drawn from `seed` (the world
    /// clock: deterministic, never saved). While it is up the authority
    /// hides the placeholder; when it is defeated its cooldown starts.
    ///
    /// Two NMs may share a placeholder (LandSandBoat's two Leaping Lizzies,
    /// one place each): one draw picks one of them, and neither is drawn
    /// while the other is up or cooling. `spawns` sets the chance, which
    /// outside [`NmSpawns::Retail`] grows with every miss; the misses are
    /// saved and end when the NM comes up.
    pub(crate) fn draw_lotteries(&mut self, before: &Self, seed: u64, spawns: NmSpawns) {
        for index in 0..self.count {
            let placeholder = self.records[index].id;
            // The tick keeps the rows in place.
            let was = before.records[index];
            if self.records[index].remaining != 0 || was.id != placeholder || was.remaining != 1 {
                continue;
            }
            let sharing: Vec<usize> = crate::field_spawns::lotteries_of_placeholder(placeholder)
                .iter()
                .filter_map(|id| {
                    self.records[..self.count]
                        .binary_search_by_key(id, |r| r.id)
                        .ok()
                })
                .collect();
            if sharing.is_empty()
                || sharing
                    .iter()
                    .any(|i| self.records[*i].remaining != LOTTERY_WAIT)
            {
                continue;
            }
            let mut x = seed
                ^ u64::from(self.records[sharing[0]].id).rotate_left(32)
                ^ u64::from(placeholder);
            x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            x ^= x >> 31;
            let picked = sharing[(x / 100) as usize % sharing.len()];
            let record = self.records[picked];
            let Some((_, base)) = crate::field_spawns::lottery(record.id) else {
                continue;
            };
            let up = x % 100 < u64::from(spawns.chance(base, record.misses));
            for i in sharing {
                self.records[i].misses = match (up, spawns) {
                    (true, _) => 0,
                    (false, NmSpawns::Retail) => record.misses,
                    (false, _) => (record.misses + 1).min(MAX_MISSES),
                };
            }
            if up {
                let record = &mut self.records[picked];
                record.remaining = 0;
                record.event(EVENT_AVAILABLE);
            }
        }
    }
    /// The placeholder respawns that have not brought lottery NM `id` since
    /// it was last up.
    pub fn misses(&self, id: u32) -> u8 {
        self.records[..self.count]
            .iter()
            .find(|r| r.id == id)
            .map_or(0, |r| r.misses)
    }
    /// Shortens the waits of defeated notorious monsters to what `spawns`
    /// keeps of them ([`NmSpawns::wait`]). A body keeps its authored pace for
    /// [`BODY_TICKS`], so its fall is shown as ever; a wait that began under
    /// a slower choice (or in an older save) ends as if it had not.
    pub(crate) fn shorten_notorious(&mut self, spawns: NmSpawns) {
        if spawns == NmSpawns::Retail {
            return;
        }
        for record in &mut self.records[..self.count] {
            if record.remaining <= LOTTERY_WAIT {
                continue;
            }
            let Some(total) = crate::field_spawns::spawn(record.id)
                .filter(|s| s.condition.notorious())
                .map(|s| s.respawn_ticks())
            else {
                continue;
            };
            let wait = spawns.wait(total);
            let elapsed = total.saturating_sub(record.remaining);
            // A recovery after a lost fight is not a respawn wait.
            if wait < total
                && record.remaining > RECOVERY
                && elapsed >= BODY_TICKS
                && record.remaining > wait.saturating_sub(BODY_TICKS)
            {
                record.remaining = wait.saturating_sub(elapsed).max(1);
            }
        }
    }
    /// `ticks` of play in other areas, taken off every wait. A wait that ran
    /// out stops at its last tick, which the area's own first tick completes
    /// as ever (occupied places, held bodies, lottery draws).
    pub fn elsewhere(mut self, ticks: u64) -> Self {
        let ticks = u32::try_from(ticks).unwrap_or(u32::MAX);
        for record in &mut self.records[..self.count] {
            if record.remaining > 0 {
                record.remaining = record.remaining.saturating_sub(ticks).max(1);
            }
        }
        self
    }
    /// re764: whether lottery NM `id` holds its slot now (it is up; its
    /// placeholder is hidden).
    pub fn lottery_up(&self, id: u32) -> bool {
        crate::field_spawns::lottery(id).is_some() && self.available(id)
    }
    /// Initialize only added hostile IDs, retaining every existing cooldown.
    pub fn extend(
        self,
        before: &Definition,
        after: &Definition,
        round: Option<Round>,
    ) -> Result<Self, String> {
        before.validate_extension(after)?;
        self.validate_definition(before, round)?;
        let mut next = Self::new(after);
        for record in &self.records[..self.count] {
            let index = next.records[..next.count]
                .binary_search_by_key(&record.id, |r| r.id)
                .map_err(|_| "Population extension removed a hostile.")?;
            next.records[index] = *record;
        }
        next.validate_definition(after, round)?;
        Ok(next)
    }
    /// re807: the inverse of [`Self::extend`] for a quest monster an event
    /// called up (`crate::quest_spawns`): `before`'s records keep every
    /// timer exactly; the actors only `after` holds are dropped. The caller
    /// first ends any round against them.
    pub fn retract(
        self,
        after: &Definition,
        before: &Definition,
        round: Option<Round>,
    ) -> Result<Self, String> {
        before.validate_extension(after)?;
        self.validate_definition(after, round)?;
        let mut next = Self::new(before);
        for record in &mut next.records[..next.count] {
            *record = *self.records[..self.count]
                .iter()
                .find(|r| r.id == record.id)
                .ok_or("Population retraction lost a hostile.")?;
        }
        next.validate_definition(before, round)?;
        Ok(next)
    }
    /// A rebuild of the same population from a patched install
    /// (`world_host::source_rebase`): `after` holds `before`'s hostiles
    /// under other names, rows or table fingerprints, some possibly left out.
    /// Every kept hostile keeps its record exactly; a left-out one's record
    /// is dropped. `after` may not add a hostile.
    pub fn rebase(
        self,
        before: &Definition,
        after: &Definition,
        round: Option<Round>,
    ) -> Result<Self, String> {
        self.validate_definition(before, round)?;
        let mut next = Self::new(after);
        for record in &mut next.records[..next.count] {
            *record = *self.records[..self.count]
                .iter()
                .find(|r| r.id == record.id)
                .ok_or("A rebuilt population cannot add a hostile.")?;
        }
        next.validate_definition(after, round)?;
        Ok(next)
    }
    pub fn ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.records[..self.count].iter().map(|r| r.id)
    }
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn remaining(&self, id: u32) -> Option<u32> {
        self.records[..self.count]
            .iter()
            .find(|r| r.id == id)
            .map(|r| r.remaining)
    }
    pub fn available(&self, id: u32) -> bool {
        self.remaining(id) == Some(0)
    }
    /// A fallen body's respawn wait ends on the next tick (its last tick
    /// keeps the occupied and held deferrals): a field monster rises again
    /// (`crate::field_reraise`). `false` when it waits for nothing.
    pub(crate) fn wake(&mut self, id: u32) -> bool {
        match self.records[..self.count]
            .iter_mut()
            .find(|r| r.id == id && r.remaining > 0)
        {
            Some(r) => {
                r.remaining = 1;
                true
            }
            None => false,
        }
    }
    pub fn validate(self, identity: u64, round: Option<Round>) -> Result<(), String> {
        if !self.enabled {
            if self != Self::default()
                || round.is_some_and(|r| matches!(r.opponent, Opponent::Area(_)))
            {
                return Err("Area encounter has no population record.".into());
            }
            return Ok(());
        }
        if identity == 0
            || self.count > crate::area::MAX_ACTORS
            || self.records[..self.count].iter().any(|r| {
                r.id <= 3
                    || r.remaining > respawn_ticks(r.id)
                    || r.misses > MAX_MISSES
                    || (r.misses > 0
                        && (r.remaining != LOTTERY_WAIT
                            || crate::field_spawns::lottery(r.id).is_none()))
            })
            || self.records[..self.count]
                .windows(2)
                .any(|r| r[0].id >= r[1].id)
            || self.records[self.count..]
                .iter()
                .any(|r| *r != Record::default())
        {
            return Err("Invalid area encounter population.".into());
        }
        if let Some(round) = round {
            let Opponent::Area(id) = round.opponent else {
                return Err("Area population contains a training encounter.".into());
            };
            let timer = self
                .remaining(id)
                .ok_or("Encounter actor is outside its population.")?;
            let valid = match round.outcome {
                Outcome::Active => timer == 0,
                Outcome::Won => timer > 0,
                Outcome::Lost | Outcome::Stopped => (1..=RECOVERY).contains(&timer),
            };
            if !valid {
                return Err("Area encounter outcome/recovery mismatch.".into());
            }
        }
        Ok(())
    }
    pub fn validate_definition(
        self,
        area: &Definition,
        round: Option<Round>,
    ) -> Result<(), String> {
        self.validate(area.identity(), round)?;
        let expected = Self::new(area);
        if !self.enabled
            || self.count != expected.count
            || self.records[..self.count]
                .iter()
                .zip(&expected.records[..expected.count])
                .any(|(a, b)| a.id != b.id)
        {
            return Err("Saved encounter IDs differ from selected hostile actors.".into());
        }
        Ok(())
    }
    /// Paid battlefield admission creates one fresh opponent instance. Other
    /// actors retain their recovery/respawn records; never called by client IDs.
    pub(crate) fn prepare_trial_actor(&mut self, id: u32) -> Result<(), String> {
        let r = self.records[..self.count]
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or("Missing trial population record")?;
        r.remaining = 0;
        r.misses = 0;
        r.event(EVENT_RECREATE);
        Ok(())
    }
    pub(crate) fn resolve(&mut self, round: Option<Round>) {
        let Some(round) = round.filter(|r| !r.active()) else {
            return;
        };
        let Opponent::Area(id) = round.opponent else {
            return;
        };
        if let Some(record) = self.records[..self.count]
            .iter_mut()
            .find(|r| r.id == id && r.remaining == 0)
        {
            if round.outcome == Outcome::Won {
                record.event(EVENT_WON);
            }
            record.remaining = if round.outcome == Outcome::Won {
                respawn_ticks(id)
            } else {
                RECOVERY
            };
        }
    }
    pub(crate) fn tick_with_motion(
        &mut self,
        round: &mut Option<Round>,
        area: Option<&Definition>,
        player: glam::Vec3,
        motion: Option<&crate::area_motion::Motion>,
    ) {
        self.tick_with_participants(round, area, player, motion, &[]);
    }
    pub(crate) fn tick_with_participants(
        &mut self,
        round: &mut Option<Round>,
        area: Option<&Definition>,
        player: glam::Vec3,
        motion: Option<&crate::area_motion::Motion>,
        held: &[Option<Round>],
    ) {
        for record in &mut self.records[..self.count] {
            if record.remaining > 0 {
                // re764: a lottery NM waits here for its draw, unless it only
                // gave up a fight: it recovers and stands again.
                if record.remaining == LOTTERY_WAIT
                    && crate::field_spawns::lottery(record.id).is_some()
                    && !motion.is_some_and(|m| m.returning(record.id))
                {
                    continue;
                }
                if record.remaining == 1
                    && held.iter().flatten().any(|r| {
                        r.opponent == Opponent::Area(record.id) && r.outcome == Outcome::Won
                    })
                {
                    continue;
                }
                if record.remaining == 1
                    && (area.and_then(|a| a.actor(record.id)).is_some_and(|a| {
                        motion.is_some_and(|m| m.returning(record.id) && !m.at_home(a))
                    }) || area.and_then(|a| a.actor(record.id)).is_some_and(|a| {
                        crate::collision::BodyObstacle {
                            feet: a.home,
                            radius: a.radius,
                            height: a.height,
                        }
                        .blocks(player)
                    }))
                {
                    continue;
                }
                record.remaining -= 1;
                if record.remaining == 0 {
                    record.event(EVENT_AVAILABLE);
                }
                if record.remaining == 0
                    && round.is_some_and(|r| !r.active() && r.opponent == Opponent::Area(record.id))
                {
                    *round = None;
                }
            }
        }
    }
    /// re754: take `extra` more ticks off every respawn wait still above
    /// `floor` (never below it), for a shorter session respawn rate. Recovery
    /// timers (at most [`RECOVERY`]) and the last `floor` ticks of a respawn
    /// keep their authored pace, as do its first [`FALL_TICKS`], so occupied
    /// and held respawns defer as before.
    pub(crate) fn hasten(&mut self, extra: u32, floor: u32) {
        for record in &mut self.records[..self.count] {
            // The body's fall is told from this clock (the viewer's death
            // clip), so it keeps its pace until the body is gone.
            let elapsed = respawn_ticks(record.id).saturating_sub(record.remaining);
            if record.remaining > floor && (elapsed > FALL_TICKS || record.remaining <= RECOVERY) {
                record.remaining = record.remaining.saturating_sub(extra).max(floor);
            }
        }
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut bytes = [0; RECORD_SIZE];
        if self.enabled {
            bytes[..4].copy_from_slice(
                if self.records[..self.count].iter().any(|r| r.misses > 0) {
                    // A row's top byte holds its misses (a wait never
                    // reaches it: a day is under 2^23 ticks).
                    b"APC3"
                } else if self.records[..self.count]
                    .iter()
                    .any(|r| r.remaining > u32::from(u16::MAX))
                {
                    b"APC2"
                } else {
                    b"APC1"
                },
            );
            bytes[4..6].copy_from_slice(&(self.count as u16).to_le_bytes());
            bytes[8..16].copy_from_slice(&identity().to_le_bytes());
            for (record, row) in self.records[..self.count]
                .iter()
                .zip(bytes[16..].as_chunks_mut::<8>().0)
            {
                row[..4].copy_from_slice(&record.id.to_le_bytes());
                row[4..8].copy_from_slice(&record.word().to_le_bytes());
            }
        }
        bytes
    }
    /// re772: whether this population needs the actor extension record
    /// (more rows than the inline record holds).
    pub fn extended(&self) -> bool {
        self.count > crate::area::LEGACY_ACTORS
    }
    /// re772: the rows beyond the inline record (all zero unless
    /// [`Self::extended`]).
    pub fn encode_overflow(&self) -> [u8; OVERFLOW_SIZE] {
        let mut bytes = [0; OVERFLOW_SIZE];
        self.encode_rows(crate::area::LEGACY_ACTORS, &mut bytes);
        bytes
    }
    /// Revision 28: whether this population needs the second actor extension
    /// record (more rows than AXT1 reaches).
    pub fn extended2(&self) -> bool {
        self.count > crate::area::EXTENSION_ACTORS
    }
    /// Revision 28: the rows beyond AXT1 (all zero unless [`Self::extended2`]).
    pub fn encode_overflow2(&self) -> [u8; OVERFLOW2_SIZE] {
        let mut bytes = [0; OVERFLOW2_SIZE];
        self.encode_rows(crate::area::EXTENSION_ACTORS, &mut bytes);
        bytes
    }
    fn encode_rows(&self, from: usize, bytes: &mut [u8]) {
        if self.enabled {
            let rows = self.records[..self.count].iter().skip(from);
            for (record, row) in rows.zip(bytes.as_chunks_mut::<8>().0) {
                row[..4].copy_from_slice(&record.id.to_le_bytes());
                row[4..8].copy_from_slice(&record.word().to_le_bytes());
            }
        }
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        Self::decode_extended(bytes, None)
    }
    /// re772: the inline record and, for a population above the inline
    /// bound, its overflow rows (from the actor extension record). An
    /// overflow given for a smaller population must be all zero. Revision
    /// 28: the overflow is AXT1's rows, or AXT1's and then AXT2's.
    pub fn decode_extended(bytes: &[u8], overflow: Option<&[u8]>) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE
            || overflow.is_some_and(|o| {
                o.len() != OVERFLOW_SIZE && o.len() != OVERFLOW_SIZE + OVERFLOW2_SIZE
            })
        {
            return Err("Invalid area population record extent.".into());
        }
        if bytes == [0; RECORD_SIZE] {
            if overflow.is_some_and(|o| o.iter().any(|b| *b != 0)) {
                return Err("Area population overflow without a population.".into());
            }
            return Ok(Self::default());
        }
        let count = u16::from_le_bytes(bytes[4..6].try_into().unwrap()) as usize;
        if count > crate::area::LEGACY_ACTORS && overflow.is_none() {
            return Err("This area population needs its actor extension record (save155).".into());
        }
        if count <= crate::area::LEGACY_ACTORS
            && overflow.is_some_and(|o| o.iter().any(|b| *b != 0))
        {
            return Err("Area population overflow beyond its count.".into());
        }
        if count > crate::area::EXTENSION_ACTORS
            && overflow.is_none_or(|o| o.len() != OVERFLOW_SIZE + OVERFLOW2_SIZE)
        {
            return Err(
                "This area population needs its second actor extension record (save167).".into(),
            );
        }
        let counted = &bytes[..4] == b"APC3";
        if (!counted && &bytes[..4] != b"APC1" && &bytes[..4] != b"APC2")
            || bytes[6..8] != [0; 2]
            || u64::from_le_bytes(bytes[8..16].try_into().unwrap()) != identity()
            || count > crate::area::MAX_ACTORS
        {
            return Err("Invalid area population record header.".into());
        }
        let mut result = Self {
            enabled: true,
            count,
            ..Self::default()
        };
        let rows = bytes[16..]
            .as_chunks::<8>()
            .0
            .iter()
            .chain(overflow.map_or(&[][..], |o| o.as_chunks::<8>().0));
        for (record, row) in result.records.iter_mut().zip(rows) {
            if &bytes[..4] == b"APC1" && row[6..] != [0; 2] {
                return Err("Invalid area population reserved bytes.".into());
            }
            let mut wait: [u8; 4] = row[4..8].try_into().unwrap();
            let misses = if counted {
                std::mem::take(&mut wait[3])
            } else {
                0
            };
            *record = Record {
                id: u32::from_le_bytes(row[..4].try_into().unwrap()),
                remaining: u32::from_le_bytes(wait),
                misses,
                presentation_events: 0,
            };
        }
        result.validate(1, None)?;
        Ok(result)
    }
}

/// Pins the authored policy so changes cannot silently reinterpret saved combat.
pub fn identity() -> u64 {
    crate::area::fingerprint(b"own-area-combat-v1:hp48:damage8:xp30:stationary:reach2.5:home16:respawn600:recovery180:relative-ticks:occupied-respawn-deferred:no-drops")
}

#[cfg(test)]
mod tests {
    #[test]
    fn centralized_fire_life_events_distinguish_respawn_from_recovery() {
        use crate::practice::{Opponent, Outcome, Round};
        let id = 0x010690bc;
        let mut p = Population {
            enabled: true,
            count: 1,
            ..Default::default()
        };
        p.records[0].id = id;
        let mut witness = crate::fire_witness::State::default();
        witness.begin_area(8, &[id]).unwrap();
        let life = witness.creature_life(id).unwrap();
        let mut lost = Round::for_opponent(Opponent::Area(id), 100);
        lost.finish(Outcome::Lost);
        p.resolve(Some(lost));
        witness.observe_population(&mut p);
        p.records[0].remaining = 1;
        p.tick_with_motion(&mut None, None, glam::Vec3::ZERO, None);
        witness.observe_population(&mut p);
        assert_eq!(witness.creature_life(id), Some(life));
        let mut won = Round::for_opponent(Opponent::Area(id), 100);
        won.finish(Outcome::Won);
        p.resolve(Some(won));
        let bytes = p.encode();
        let mut pending_population = p;
        let mut pending_witness = witness.clone();
        pending_witness.observe_population(&mut pending_population);
        let restored =
            crate::fire_witness::State::decode(&pending_witness.encode(0).unwrap(), 0).unwrap();
        assert_eq!(
            restored, pending_witness,
            "undrained event must survive checkpoint"
        );
        witness.observe_population(&mut p);
        assert_eq!(p.encode(), bytes, "provenance must not change legacy bytes");
        p.records[0].remaining = 1;
        p.tick_with_participants(&mut None, None, glam::Vec3::ZERO, None, &[Some(won)]);
        witness.observe_population(&mut p);
        assert_eq!(p.remaining(id), Some(1));
        assert_eq!(witness.creature_life(id), Some(life));
        p.tick_with_motion(&mut None, None, glam::Vec3::ZERO, None);
        witness.observe_population(&mut p);
        assert_ne!(witness.creature_life(id), Some(life));
        // A replacement after an undrained won event has ambiguous ordering;
        // only optional presentation is retired.
        p.resolve(Some(won));
        p.prepare_trial_actor(id).unwrap();
        witness.observe_population(&mut p);
        assert_eq!(witness.area(), 0);
        assert!(witness.used());
        assert_eq!(p.remaining(id), Some(0));
    }
    #[test]
    fn long_priest_respawn_reuses_reserved_bytes_and_old_timers_stay_exact() {
        let mut p = Population {
            enabled: true,
            count: 1,
            ..Default::default()
        };
        p.records[0] = Record {
            id: 0x0109719f,
            remaining: 90000,
            misses: 0,
            presentation_events: 0,
        };
        let b = p.encode();
        assert_eq!(&b[..4], b"APC2");
        assert_eq!(Population::decode(&b).unwrap(), p);
        let mut forged = b;
        forged[..4].copy_from_slice(b"APC1");
        assert!(Population::decode(&forged).is_err());
        let mut round = None;
        p.tick_with_motion(&mut round, None, glam::Vec3::ZERO, None);
        assert_eq!(p.remaining(0x0109719f), Some(89999));
        p.records[0] = Record {
            id: 9,
            remaining: 600,
            misses: 0,
            presentation_events: 0,
        };
        let b = p.encode();
        assert_eq!(&b[..4], b"APC1");
        assert_eq!(&b[22..24], &[0, 0]);
        assert_eq!(Population::decode(&b).unwrap().encode(), b);
    }
    #[test]
    fn introduced_shield_nm_cooldown_persists_for_five_minutes() {
        let actor = crate::nation_mission::journey::ZHUU_BUXU;
        let area = Definition::new(
            crate::area::Binding {
                scene: crate::nation_mission::journey::GIDDEUS,
                area_ordinal: 145,
                entity_slot: 6865,
                entity_source: 91,
                area_source: 92,
            },
            vec![crate::area::Actor {
                id: actor,
                source_row: 7,
                name: "Zhuu Buxu the Silent".into(),
                role: Role::Hostile,
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
            }],
        )
        .unwrap();
        let mut population = Population::new(&area);
        let career = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let mut won = Round::for_career(Opponent::Area(actor), 100, career).unwrap();
        won.enemy_hp = 0;
        won.finish(Outcome::Won);
        population.resolve(Some(won));
        assert_eq!(population.remaining(actor), Some(18000));
        population = Population::decode(&population.encode()).unwrap();
        population.validate_definition(&area, Some(won)).unwrap();
        let mut round = None;
        for _ in 0..17999 {
            population.tick_with_motion(&mut round, None, glam::Vec3::ZERO, None);
        }
        assert_eq!(population.remaining(actor), Some(1));
        assert!(!population.available(actor));
        population.tick_with_motion(&mut round, None, glam::Vec3::ZERO, None);
        assert!(population.available(actor));
    }

    use super::*;
    fn definition() -> Definition {
        Definition::new(
            crate::area::Binding {
                scene: 71,
                area_ordinal: 110,
                entity_slot: 6830,
                entity_source: 91,
                area_source: 92,
            },
            [17, 9, 24]
                .into_iter()
                .enumerate()
                .map(|(i, id)| crate::area::Actor {
                    id,
                    source_row: i as u32 + 1,
                    name: "Fixture".into(),
                    home: glam::Vec3::X * i as f32 * 3.,
                    radius: 0.3,
                    height: 1.8,
                    role: if id == 24 {
                        Role::Interactable
                    } else {
                        Role::Hostile
                    },
                })
                .collect(),
        )
        .unwrap()
    }
    #[test]
    fn independent_actor_recovery_rules_identity_and_strict_record_validation() {
        let area = definition();
        let mut state = Population::new(&area);
        assert_eq!(state.remaining(24), None);
        let mut won = Round::for_opponent(Opponent::Area(9), 100);
        won.enemy_hp = 0;
        won.finish(Outcome::Won);
        state.resolve(Some(won));
        state.resolve(Some(won));
        assert_eq!(state.remaining(9), Some(RESPAWN));
        assert!(state.available(17));
        state.validate_definition(&area, Some(won)).unwrap();
        assert!(state
            .validate(
                area.identity(),
                Some(Round::for_opponent(Opponent::Area(9), 100))
            )
            .is_err());
        let bytes = state.encode();
        assert_eq!(Population::decode(&bytes).unwrap(), state);
        for offset in [0, 6, 8, 22, 32] {
            let mut corrupt = bytes;
            corrupt[offset] ^= 1;
            assert!(Population::decode(&corrupt).is_err(), "offset {offset}");
        }
        assert!(Population::decode(&bytes[..RECORD_SIZE - 1]).is_err());
        assert!(Population::default().validate(0, Some(won)).is_err());
        let mut foreign = definition().actors().to_vec();
        foreign[0].id = 18;
        let foreign = Definition::new(area.binding(), foreign).unwrap();
        assert!(state.validate_definition(&foreign, None).is_err());
    }
    #[test]
    fn area_round_and_spell_codecs_preserve_full_id_and_reject_legacy_readers() {
        let actor = Opponent::Area(0x0106e00b);
        let mut round = Round::for_opponent(actor, 100);
        assert!(round.attack_with_hands(20, 60, 1));
        for _ in 0..15 {
            round.tick_events(true, false);
        }
        let bytes = Round::encode_saved(Some(round));
        assert!(Round::decode_saved_with_equipment(&bytes, 100, true, true).is_err());
        assert_eq!(
            Round::decode_saved_with_area(&bytes, 100, true, false, true).unwrap(),
            Some(round)
        );
        let mut magic = crate::magic::Magic::default();
        assert!(magic.begin_spell(crate::magic::Spell::Spark, Some(actor)));
        let bytes = magic.encode();
        assert!(crate::magic::Magic::decode(&bytes).is_err());
        assert_eq!(
            crate::magic::Magic::decode_with_area(&bytes, 40, actor.area_id()).unwrap(),
            magic
        );
        let mut career = crate::jobs::Career::start_real(crate::jobs::Job::BlackMage).unwrap();
        let mut bag = crate::inventory::Bag::default();
        assert!(bag.add(crate::spellbook::Scroll::Stone.item(), 1));
        assert!(bag
            .learn_real_scroll(
                &mut career,
                crate::spellbook::Scroll::Stone,
                crate::journey::Journey::Available
            )
            .unwrap());
        let mut real = crate::real_magic::State::default();
        let mut mana = 40;
        assert!(real
            .begin(
                crate::spellbook::Spell::Stone,
                Some(actor),
                career,
                &mut mana
            )
            .unwrap());
        let bytes = real.encode().unwrap();
        assert!(crate::real_magic::State::decode(&bytes).is_err());
        assert_eq!(
            crate::real_magic::State::decode_with_area(&bytes, true).unwrap(),
            real
        );
        let mut poison = crate::poison::Poison::default();
        poison.apply(actor, 1000);
        let bytes = poison.encode();
        assert!(crate::poison::Poison::decode(&bytes).is_err());
        assert_eq!(
            crate::poison::Poison::decode_with_area(&bytes, true).unwrap(),
            poison
        );
    }
}
