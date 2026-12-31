//! re878: fishing in the authority (`crate::fishing`).
//!
//! Request extension page 1, code 5, eight bytes:
//! - **Cast** (kind 1, with the viewer's water report: 0 unknown, 1 water
//!   within reach, 2 none): a rod and bait equipped and held, a LandSandBoat
//!   fishing area of the zone holding the player (a whole-zone area needs
//!   the water report not to say none; no area, the Mog House, a fight or
//!   another cast refuse it: "You can't fish here." and the other retail
//!   lines). The wait is `fishing::hook_wait`.
//! - **Check** (kind 2): after the wait (LandSandBoat takes it two seconds
//!   early), `fishing::check` with the Fishing level; a hook keeps its
//!   numbers for the viewer's fight (`State::fishing_session`).
//! - **End** (kind 3, the fight's end: 0 landed, 1 time up, 2 gave up):
//!   a landed fight turns into the outcome rolled at the bite (the catch,
//!   or lost / line snaps / rod breaks); bait spent as LandSandBoat's
//!   `BaitLoss`; a landed fish (not an item) may raise Fishing at the
//!   session's skill-up rate (owned messages 38 / 53 through
//!   `battle::Kind::CraftSkill`).
//! - **Warn** (kind 4): the fight's time warning line. **Stop** (kind 5):
//!   reel in before a bite ("You give up.").
//! - re920: a fight or a fall ends the line ([`interrupt`], every frame and
//!   before each intent): a monster that engages the angler, an attack of
//!   the angler's own or being knocked out reels the line in (a hooked
//!   catch is lost: "You lost your catch.", unless knocked out); no bait is
//!   spent, and the check never runs for a fallen angler.
//! - ENGINE: **Gear** (kind 6: rod, bait; 0 removes), **Buy** (7, the
//!   zone's fishing supplies in their hours) and **Sell** (8, creel items
//!   at BaseSell). re916: **Wear** (kind 9: an attire slot and a held piece
//!   of fishing gear for it, 0 takes it off; `fishing::Attire`).
//!
//! re916:
//! - **Monsters on the line**: the check offers the zone's fishing
//!   monsters (`fishing::FishMob`) that are not up and, for a notorious
//!   one, past the respawn window its last defeat started (this session
//!   only). A landed monster comes up two metres before the angler on the
//!   nearest owned floor that bears it (`Authority::fish`, through the
//!   quest monster path, `quest_spawns::Caller::Fished`) and engages unless
//!   the angler has Sneak (LandSandBoat's `CatchMonster`; true-scent
//!   detection is not kept); with no floor it gets away ("You lost your
//!   catch."). It leaves like every called monster (defeat, a save, a
//!   departure); bait is spent, no fatigue and no skill-up.
//! - **Attire** (`State::angling`): the FISH modifier raises the level the
//!   check uses, the set pieces the gold-arrow chance, the Fisher's Rope
//!   shortens the wait; a worn Pelican Ring rolls the skill-up twice.
//! - **Daily limit** (the session's `fishing_limit`, Settings > Gameplay):
//!   with Retail, each landed catch and loss charges the day's catches and
//!   fatigue (JST day from the host's clock); past 200 catches or 20,000
//!   fatigue nothing bites. With None nothing is counted.
//!
//! Every line is a battle-log entry (`battle::Kind::Fishing`). Taken in the
//! Mog House (gear and supplies; a cast there is refused).
use super::*;
use crate::fishing::{self as fish, Catch, Event, FightEnd, Outcome, Store};

/// re916: a monster fished up: its entity id and the spot before the angler
/// (engine frame, before grounding). Transient (never saved: a save first
/// dismisses called monsters).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fished {
    pub id: u32,
    pub at: Vec3,
}

/// re916: today's JST day from the host's clock (0 when the clock is
/// unreadable).
fn fishing_day() -> u32 {
    trusted_utc().map_or(0, fish::jst_day)
}

/// The fishing intent (request extension page 1, code 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    Cast {
        water: u8,
    },
    Check,
    End(FightEnd),
    Warn,
    Stop,
    Gear {
        rod: u16,
        bait: u16,
    },
    Buy {
        item: u16,
        count: u16,
    },
    Sell {
        item: u16,
        count: u16,
    },
    /// re916: put a piece of fishing attire on an attire slot (0 off).
    Wear {
        slot: u8,
        item: u16,
    },
}

impl Intent {
    pub fn encode(self) -> [u8; 8] {
        let pair = |k: u8, a: u16, b: u16| {
            let [a0, a1] = a.to_le_bytes();
            let [b0, b1] = b.to_le_bytes();
            [k, a0, a1, b0, b1, 0, 0, 0]
        };
        match self {
            Self::Cast { water } => [1, water, 0, 0, 0, 0, 0, 0],
            Self::Check => [2, 0, 0, 0, 0, 0, 0, 0],
            Self::End(e) => [
                3,
                match e {
                    FightEnd::Landed => 0,
                    FightEnd::TimeUp => 1,
                    FightEnd::GaveUp => 2,
                },
                0,
                0,
                0,
                0,
                0,
                0,
            ],
            Self::Warn => [4, 0, 0, 0, 0, 0, 0, 0],
            Self::Stop => [5, 0, 0, 0, 0, 0, 0, 0],
            Self::Gear { rod, bait } => pair(6, rod, bait),
            Self::Buy { item, count } => pair(7, item, count),
            Self::Sell { item, count } => pair(8, item, count),
            Self::Wear { slot, item } => pair(9, u16::from(slot), item),
        }
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let b: [u8; 8] = b.try_into().map_err(|_| "Fishing intent size")?;
        let a = u16::from_le_bytes([b[1], b[2]]);
        let c = u16::from_le_bytes([b[3], b[4]]);
        let intent = match b[0] {
            1 if b[1] <= 2 => Self::Cast { water: b[1] },
            2 => Self::Check,
            3 => Self::End(match b[1] {
                0 => FightEnd::Landed,
                1 => FightEnd::TimeUp,
                2 => FightEnd::GaveUp,
                _ => return Err("Unknown fight end".into()),
            }),
            4 => Self::Warn,
            5 => Self::Stop,
            6 => Self::Gear { rod: a, bait: c },
            7 => Self::Buy { item: a, count: c },
            8 => Self::Sell { item: a, count: c },
            9 if a < fish::Slot::ALL.len() as u16 => Self::Wear {
                slot: a as u8,
                item: c,
            },
            _ => return Err("Unknown fishing intent".into()),
        };
        if intent.encode() != b {
            return Err("Noncanonical fishing intent".into());
        }
        Ok(intent)
    }
}

/// Where a cast stands (transient: never saved).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Idle,
    /// The line is out; the check may come at `Session::ready_at`.
    Waiting,
    /// A catch is on the line (`Session::hook`).
    Hooked,
}

/// The cast in progress (transient).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Session {
    pub phase: Phase,
    pub cast_at: u64,
    pub ready_at: u64,
    pub hook: Option<fish::Hook>,
    pub at: Vec3,
    pub zone: u16,
    pub area: u8,
}

impl Session {
    pub fn active(&self) -> bool {
        self.phase != Phase::Idle
    }
}

/// How far the player may drift from the cast (metres).
const DRIFT: f32 = 1.0;

impl State {
    /// The current zone's ordinal.
    pub fn fishing_zone(&self) -> Option<u16> {
        Some(self.area.as_ref()?.binding().area_ordinal)
    }
    /// The LandSandBoat fishing area holding the player.
    pub fn fishing_area(&self) -> Option<&'static fish::Area> {
        fish::area_at(
            self.fishing_zone()?,
            fish::server_frame(self.player.position),
        )
    }
    /// How many of a fishing item the character holds (catalog items in the
    /// bag, not counting equipped copies; crafting items in the satchel;
    /// the others in the creel).
    pub fn fish_held(&self, id: u16) -> u16 {
        match fish::item(id).map(|i| i.store) {
            Some(Store::Creel) => self.fishing.creel.count(id),
            _ => self.craft_held(id),
        }
    }
    pub(crate) fn fish_give(&mut self, id: u16, count: u16) -> bool {
        match fish::item(id).map(|i| i.store) {
            Some(Store::Creel) => self.fishing.creel.add(id, count),
            Some(Store::Bag) => crate::inventory::Item::decode(u32::from(id))
                .is_ok_and(|item| self.inventory.add(item, count)),
            Some(Store::Craft) => self.crafts.satchel.add(id, count),
            // Not a fishing item: the bag or the satchel, as before.
            None => self.craft_give(id, count),
        }
    }
    pub(crate) fn fish_take(&mut self, id: u16, count: u16) -> bool {
        match fish::item(id).map(|i| i.store) {
            Some(Store::Creel) => self.fishing.creel.remove(id, count),
            Some(Store::Bag) => crate::inventory::Item::decode(u32::from(id))
                .is_ok_and(|item| self.inventory.remove(item, count)),
            Some(Store::Craft) => self.crafts.satchel.remove(id, count),
            None => self.craft_take(id, count),
        }
    }
    /// The equipped rod and bait, still held.
    pub fn fishing_gear(&self) -> (Option<&'static fish::Rod>, Option<&'static fish::Bait>) {
        let r = fish::rod(self.fishing.rod).filter(|r| self.fish_held(r.id) > 0);
        let b = fish::bait(self.fishing.bait).filter(|b| self.fish_held(b.id) > 0);
        (r, b)
    }
    /// re916: the fishing attire worn and still held.
    pub fn fishing_attire(&self) -> fish::Attire {
        let mut a = self.angling.attire;
        for slot in fish::Slot::ALL {
            let id = a.get(slot);
            if id != 0 && self.fish_held(id) == 0 {
                a.set(slot, 0);
            }
        }
        // The pieces the character wears count as well.
        use crate::loadout::Slot as Worn;
        for (slot, worn) in [
            (fish::Slot::Body, Worn::Body),
            (fish::Slot::Hands, Worn::Hands),
            (fish::Slot::Legs, Worn::Legs),
            (fish::Slot::Feet, Worn::Feet),
        ] {
            let piece = self.inventory.equipped(worn).map(|i| i as u16);
            if let Some(id) = piece.filter(|id| fish::gear(*id).is_some_and(|g| slot.fits(g))) {
                a.set(slot, id);
            }
        }
        a
    }
    /// re916: the zone's fishing monsters that may come up now: not up
    /// (fished and not yet gone), not in the live population, a notorious
    /// one past the respawn window its last defeat started.
    pub fn fishing_mobs_ready(&self, zone: u16) -> Vec<&'static fish::FishMob> {
        let now = self.clock.ticks();
        fish::zone_mobs(zone)
            .filter(|m| {
                !m.quest_only
                    && self.fished.iter().all(|f| f.id != m.id)
                    && self.area.as_ref().is_none_or(|a| a.actor(m.id).is_none())
                    && self
                        .fished_back
                        .iter()
                        .all(|(id, at)| *id != m.id || now >= *at)
            })
            .collect()
    }
    /// re916: today's catches and fatigue (the daily limit's counts).
    pub fn fishing_today(&self) -> (u16, u32) {
        self.angling.today(fishing_day())
    }
    /// re916 (`chargeFishing`): with the retail limit, a catch (`daily` 1)
    /// or a loss and its fatigue.
    fn fishing_charge(&mut self, daily: u16, fatigue: u32) {
        if !self.session_rules.fishing_limit().is_retail() || (daily == 0 && fatigue == 0) {
            return;
        }
        let rod = self.fishing.rod;
        self.angling.charge(fishing_day(), daily, fatigue, rod);
    }
    /// re916 (`chargeFailedCatch`): a lost fish or item.
    fn fishing_charge_loss(&mut self, hook: &fish::Hook) {
        let skill = self.fishing_level();
        let fatigue = match hook.catch {
            Catch::Fish { .. } => fish::extras::failed_fatigue(skill, hook),
            Catch::Item { id } => {
                if u16::from(hook.level) >= u16::from(skill) + 40 {
                    1000
                } else {
                    fish::extras::item_fatigue(id)
                }
            }
            Catch::Monster { .. } => 0,
        };
        self.fishing_charge(0, fatigue);
    }
    /// re916: the fishing level the check uses (`GetFishingSkill`: the
    /// Fishing level plus the attire's FISH modifier).
    pub fn fishing_level(&self) -> u8 {
        self.crafts
            .level(crate::crafting::Craft::Fishing)
            .saturating_add(self.fishing_attire().fish_bonus())
    }
    /// Why a cast cannot start now (`water` as [`Intent::Cast`]).
    pub fn fishing_blocker(&self, water: u8) -> Option<Event> {
        if self.fishing_session.active()
            || self.auto_attack.is_some()
            || self.practice.is_some_and(|r| r.active())
            || self.health.hp == 0
            || self.player_action_blocked()
        {
            return Some(Event::CannotNow);
        }
        if self.mog_house.inside() {
            return Some(Event::CannotHere);
        }
        let area = self.fishing_area();
        if area.is_none() || water == 2 {
            return Some(Event::CannotHere);
        }
        let (rod, bait) = self.fishing_gear();
        if rod.is_none() {
            return Some(Event::NoRod);
        }
        if bait.is_none() {
            return Some(Event::NoBait);
        }
        None
    }
    /// Why `count` of `item` cannot be bought here now.
    pub fn fishing_buy_blocker(&self, item: u16, count: u16) -> Option<&'static str> {
        let hour = fish::Sky::from_clock(self.clock).hour;
        let Some(row) = self
            .fishing_zone()
            .and_then(|z| fish::shops(z).into_iter().find(|s| s.item == item))
        else {
            return Some("Not sold here");
        };
        if !row.open_at(hour) {
            return Some("The guild is closed");
        }
        if count == 0 {
            return Some("Choose how many");
        }
        if u64::from(row.price) * u64::from(count) > u64::from(self.wallet.gil()) {
            return Some("Not enough gil");
        }
        let mut t = self.clone();
        if !t.fish_give(item, count) {
            return Some("No room for it");
        }
        None
    }
    /// LandSandBoat `BaitLoss`: whether the bait went (a lure, stack 1,
    /// stays unless `remove_lure`).
    fn bait_loss(&mut self, remove_lure: bool) -> bool {
        let Some(b) = fish::bait(self.fishing.bait) else {
            return false;
        };
        if !remove_lure && b.info.stack == 1 {
            return false;
        }
        if self.fish_take(b.id, 1) && self.fish_held(b.id) == 0 {
            self.fishing.bait = 0;
        }
        true
    }
    /// LandSandBoat `RodBreak`: a breakable rod becomes its broken rod.
    fn rod_break(&mut self) {
        let Some(r) = fish::rod(self.fishing.rod) else {
            return;
        };
        if !r.breakable || r.broken == 0 {
            return;
        }
        self.bait_loss(true);
        if self.fish_take(r.id, 1) {
            self.fish_give(r.broken, 1);
            if self.fish_held(r.id) == 0 {
                self.fishing.rod = 0;
            }
        }
    }
}

fn push(s: &mut State, event: Event) {
    let tick = s.clock.ticks();
    s.battle.push(tick, crate::battle::Kind::Fishing(event));
}

/// re920: a line out ends when a fight starts or the angler falls (see the
/// module notes). Whether it ended one.
pub(super) fn interrupt(s: &mut State) -> bool {
    let session = s.fishing_session;
    let fallen = s.health.hp == 0;
    if !session.active()
        || !(fallen || s.auto_attack.is_some() || s.practice.is_some_and(|r| r.active()))
    {
        return false;
    }
    s.fishing_session = Session::default();
    if session.phase == Phase::Hooked && !fallen {
        push(s, Event::Lost(fish::Lost::Plain));
    }
    true
}

pub(super) fn command(s: &mut State, intent: Intent) -> Result<bool, String> {
    let tick = s.clock.ticks();
    if interrupt(s) && !matches!(intent, Intent::Cast { .. }) {
        return Ok(false);
    }
    match intent {
        Intent::Cast { water } => {
            if let Some(why) = s.fishing_blocker(water) {
                push(s, why);
                return Ok(false);
            }
            let area = s.fishing_area().ok_or("fishing area")?;
            let sky = fish::Sky::from_clock(s.clock);
            let wait =
                u64::from(fish::hook_wait_in(sky, s.fishing_attire())) * fish::TICKS_PER_SECOND;
            s.fishing_session = Session {
                phase: Phase::Waiting,
                cast_at: tick,
                ready_at: tick + wait,
                hook: None,
                at: s.player.position,
                zone: area.zone,
                area: area.id,
            };
            push(
                s,
                Event::Cast {
                    zone: area.zone,
                    area: area.id,
                },
            );
            Ok(true)
        }
        Intent::Check => {
            let session = s.fishing_session;
            if session.phase != Phase::Waiting {
                return Ok(false);
            }
            let early = session.ready_at.saturating_sub(2 * fish::TICKS_PER_SECOND);
            let moved = s.player.position.distance(session.at) > DRIFT
                || s.fishing_zone() != Some(session.zone);
            let (rod, bait) = s.fishing_gear();
            let zone = fish::zone(session.zone);
            let (Some(rod), Some(bait), Some(zone), false, true) =
                (rod, bait, zone, moved, tick >= early)
            else {
                s.fishing_session = Session::default();
                push(
                    s,
                    if moved {
                        Event::CannotNow
                    } else {
                        Event::Nothing
                    },
                );
                return Ok(true);
            };
            // re916: past the retail daily limit nothing bites.
            if s.session_rules.fishing_limit().is_retail() && !s.angling.may_bite(fishing_day()) {
                s.fishing_session = Session::default();
                push(s, Event::Nothing);
                return Ok(true);
            }
            let skill = s.crafts.level(crate::crafting::Craft::Fishing);
            // re916: monsters only where a called monster can come up.
            let mobs = if s.area_combat.enabled() {
                s.fishing_mobs_ready(session.zone)
            } else {
                Vec::new()
            };
            let cast = fish::Cast {
                skill,
                rod,
                bait,
                zone,
                area: session.area,
                sky: fish::Sky::from_clock(s.clock),
                attire: s.fishing_attire(),
                mobs: &mobs,
            };
            let mut rng = s.fishing.rng;
            let hook = fish::check(cast, &mut rng);
            s.fishing.rng = rng;
            match hook {
                Some(h) => {
                    s.fishing_session.phase = Phase::Hooked;
                    s.fishing_session.hook = Some(h);
                    push(s, Event::Hooked(h.catch.hooked_kind(h.size)));
                    push(s, Event::Sense(h.sense));
                }
                None => {
                    s.fishing_session = Session::default();
                    push(s, Event::Nothing);
                }
            }
            Ok(true)
        }
        Intent::Warn => {
            if s.fishing_session.phase != Phase::Hooked {
                return Ok(false);
            }
            push(s, Event::Warning);
            Ok(true)
        }
        Intent::Stop => {
            if s.fishing_session.phase != Phase::Waiting {
                return Ok(false);
            }
            s.fishing_session = Session::default();
            push(s, Event::GiveUp { bait_lost: false });
            Ok(true)
        }
        Intent::End(end) => {
            let (Phase::Hooked, Some(hook)) = (s.fishing_session.phase, s.fishing_session.hook)
            else {
                return Ok(false);
            };
            s.fishing_session = Session::default();
            match end {
                FightEnd::GaveUp => {
                    let lost = s.bait_loss(false);
                    push(s, Event::GiveUp { bait_lost: lost });
                }
                FightEnd::TimeUp => {
                    s.fishing_charge_loss(&hook);
                    s.bait_loss(false);
                    push(s, Event::Lost(fish::Lost::Plain));
                }
                FightEnd::Landed => land(s, hook),
            }
            Ok(true)
        }
        Intent::Gear { rod, bait } => {
            if (rod != 0 && (fish::rod(rod).is_none() || s.fish_held(rod) == 0))
                || (bait != 0 && (fish::bait(bait).is_none() || s.fish_held(bait) == 0))
                || s.fishing_session.active()
            {
                return Ok(false);
            }
            s.fishing.rod = rod;
            s.fishing.bait = bait;
            push(s, Event::Gear { rod, bait });
            Ok(true)
        }
        Intent::Wear { slot, item } => {
            let slot = fish::Slot::from_index(slot).ok_or("attire slot")?;
            let fits = item == 0
                || (fish::gear(item).is_some_and(|g| slot.fits(g)) && s.fish_held(item) > 0);
            let mut next = s.angling.attire;
            let was = next.get(slot);
            next.set(slot, item);
            if !fits || s.fishing_session.active() || next.validate().is_err() || was == item {
                return Ok(false);
            }
            s.angling.attire = next;
            push(
                s,
                Event::Wear {
                    item: if item == 0 { was } else { item },
                    on: item != 0,
                },
            );
            Ok(true)
        }
        Intent::Buy { item, count } => {
            if s.fishing_buy_blocker(item, count).is_some() {
                return Ok(false);
            }
            let zone = s.fishing_zone().ok_or("fishing zone")?;
            let row = fish::shops(zone)
                .into_iter()
                .find(|r| r.item == item)
                .ok_or("fishing shop")?;
            let gil = row.price * u32::from(count);
            let mut next = s.clone();
            if !next.wallet.debit(gil) || !next.fish_give(item, count) {
                return Ok(false);
            }
            *s = next;
            push(
                s,
                Event::Supply {
                    item,
                    count,
                    gil,
                    bought: true,
                },
            );
            Ok(true)
        }
        Intent::Sell { item, count } => {
            let Some(price) = fish::item(item).and_then(|i| i.sell_price()) else {
                return Ok(false);
            };
            let gil = price * u32::from(count);
            let mut next = s.clone();
            if count == 0 || !next.fishing.creel.remove(item, count) || !next.wallet.credit(gil) {
                return Ok(false);
            }
            if next.fish_held(next.fishing.rod) == 0 {
                next.fishing.rod = 0;
            }
            if next.fish_held(next.fishing.bait) == 0 {
                next.fishing.bait = 0;
            }
            *s = next;
            push(
                s,
                Event::Supply {
                    item,
                    count,
                    gil,
                    bought: false,
                },
            );
            Ok(true)
        }
    }
}

impl Authority {
    /// re916: a fishing intent, then a monster it landed comes up and
    /// engages (LandSandBoat's `CatchMonster`).
    pub(super) fn fish(&mut self, intent: Intent) -> Result<bool, String> {
        let before = self.state.fished.len();
        let done = command(self.state.as_mut(), intent)?;
        if self.state.fished.len() > before {
            let id = self.state.fished.last().map_or(0, |f| f.id);
            if self.summon_quest_spawns().is_err()
                || !self.state.quest_spawn_present(id)
                || self.state.area.as_ref().and_then(|a| a.actor(id)).is_none()
            {
                // No owned floor bears it (or no fights here): it gets away.
                let state = self.state.as_mut();
                state.fished.retain(|f| f.id != id);
                push(state, Event::Lost(fish::Lost::Plain));
                return Ok(done);
            }
            let state = self.state.as_mut();
            let sneak = state
                .real_magic
                .complete_effects()
                .has(0, crate::spellbook::Spell::Sneak);
            if !sneak {
                aggro_actions::admit(state, id, 0);
            }
        }
        Ok(done)
    }
}

/// re916: a fished monster's defeat: it is no longer up, and a notorious
/// one with a respawn window waits it out (`fishing_mobs_ready`).
pub(super) fn fished_defeated(state: &mut State, id: u32) -> bool {
    let Some(at) = state.fished.iter().position(|f| f.id == id) else {
        return false;
    };
    state.fished.remove(at);
    if let Some(m) = fish::mob(id).filter(|m| m.nm && m.max_respawn > 0) {
        let mut rng = state.fishing.rng;
        let wait = rng
            .range(m.min_respawn as i32, m.max_respawn as i32 + 1)
            .max(0) as u64;
        state.fishing.rng = rng;
        let back = state.clock.ticks() + wait * fish::TICKS_PER_SECOND;
        state.fished_back.retain(|(m, _)| *m != id);
        state.fished_back.push((id, back));
    }
    true
}

/// A landed fight: the outcome rolled at the bite.
fn land(s: &mut State, hook: fish::Hook) {
    let tick = s.clock.ticks();
    if !matches!(hook.outcome, Outcome::Lands) {
        s.fishing_charge_loss(&hook);
    }
    match hook.outcome {
        Outcome::Lost(l) => {
            s.bait_loss(false);
            push(s, Event::Lost(l));
        }
        Outcome::LineSnaps => {
            s.bait_loss(true);
            push(s, Event::LineBreaks);
        }
        Outcome::RodBreaks => {
            s.rod_break();
            push(s, Event::RodBreaks);
        }
        Outcome::Lands if hook.catch.monster().is_some() => {
            // re916: `CatchMonster`: it comes up two metres before the
            // angler (`Authority::fish` calls it up); bait is spent.
            let id = hook.catch.monster().unwrap_or_default();
            let h = s.player.heading;
            let at = s.player.position + Vec3::new(h.sin(), 0., h.cos()) * 2.;
            s.fished.push(Fished { id, at });
            s.bait_loss(false);
            push(s, Event::Monster);
        }
        Outcome::Lands => {
            let id = hook.catch.id();
            let count = u16::from(hook.catch.count());
            if fish::item(id).is_some_and(|i| i.rare()) && s.fish_held(id) > 0 {
                push(s, Event::RareHeld { item: id });
                return;
            }
            if !s.fish_give(id, count) {
                push(s, Event::Released { item: id });
                return;
            }
            s.fishing.caught = s.fishing.caught.saturating_add(u32::from(count));
            push(
                s,
                Event::Caught {
                    item: id,
                    count: hook.catch.count(),
                },
            );
            // re916: `chargeCatch` (an item with no fatigue charges nothing).
            let level = s.fishing_level();
            match hook.catch {
                Catch::Item { id } => {
                    let f = fish::extras::item_fatigue(id);
                    if f > 0 {
                        s.fishing_charge(1, f);
                    }
                }
                _ => s.fishing_charge(1, fish::extras::catch_fatigue(level, &hook)),
            }
            // An item catch keeps the bait.
            if let Catch::Fish { .. } = hook.catch {
                s.bait_loss(false);
                let c = crate::crafting::Craft::Fishing;
                let zone = fish::zone(s.fishing_zone().unwrap_or(0));
                // re916: a worn Pelican Ring rolls twice.
                let rolls = if s.fishing_attire().pelican() { 2 } else { 1 };
                for _ in 0..rolls {
                    let mut rng = s.fishing.rng;
                    let n = fish::skill_up(
                        s.crafts.skill(c),
                        s.crafts.cap(c),
                        hook.level,
                        zone.is_some_and(|z| z.city),
                        s.fishing.rod,
                        // ENGINE: a meal's points as a percent of the chance.
                        s.session_rules.skill_up_percent()
                            * (100 + u16::from(s.meal.craft().fishing))
                            / 100,
                        &mut rng,
                    );
                    s.fishing.rng = rng;
                    for change in s.crafts.raise_fishing(n) {
                        s.battle.push(tick, crate::battle::Kind::CraftSkill(change));
                    }
                }
                super::crafting_actions::tell_capped(s, c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intents_round_trip_canonically() {
        for i in [
            Intent::Cast { water: 0 },
            Intent::Cast { water: 2 },
            Intent::Check,
            Intent::End(FightEnd::Landed),
            Intent::End(FightEnd::TimeUp),
            Intent::End(FightEnd::GaveUp),
            Intent::Warn,
            Intent::Stop,
            Intent::Gear {
                rod: 17391,
                bait: 17396,
            },
            Intent::Buy {
                item: 17396,
                count: 12,
            },
            Intent::Sell { item: 90, count: 1 },
            Intent::Wear {
                slot: 2,
                item: 13808,
            },
        ] {
            assert_eq!(Intent::decode(&i.encode()), Ok(i));
        }
        assert!(Intent::decode(&[1, 3, 0, 0, 0, 0, 0, 0]).is_err());
        assert!(Intent::decode(&[3, 3, 0, 0, 0, 0, 0, 0]).is_err());
        assert!(Intent::decode(&[2, 1, 0, 0, 0, 0, 0, 0]).is_err());
        assert!(Intent::decode(&[10, 0, 0, 0, 0, 0, 0, 0]).is_err());
    }
}
