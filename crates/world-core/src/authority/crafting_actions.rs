//! re876: crafting in the authority (`crate::crafting`): synthesis, guild
//! rank tests and renouncement, and the ENGINE crafting supplies.
//!
//! - **Synthesis** (request extension page 1, code 4, kind 1): the recipe
//!   the Synthesis menu matched from its crystal and ingredients, and the
//!   crystal used. The authority checks the recipe takes that crystal and
//!   that every item is held (catalog items in the bag, the others in the
//!   satchel), then LandSandBoat's cancels (skill more than 15 levels
//!   under the recipe, a RARE result held) and room for the best result.
//!   It spends the crystal, rolls the outcome, on a break loses each
//!   ingredient by its loss rate, else spends them and gives the result
//!   tier; then the skill-ups at the session's skill-up rate. Every step
//!   is a battle-log line (`battle::Kind::Synthesis*`, `CraftSkill`).
//! - **Synthesize all** (kind 9; 10 stops it; ENGINE): the same recipe
//!   again and again, one every [`RUN_PERIOD`] ticks ([`tick`]), each by the
//!   rules above, until a material or the crystal runs out, the bag is
//!   full, or the character moves, fights or does something else
//!   ([`RunEnd`]). [`Session::made`] names each synthesis's log lines, for
//!   presentation.
//! - **Rank test** (kind 2): the guild master's test item, from the bag or
//!   the satchel, for the next rank (ENGINE: from the menu; at the guild
//!   master, `guild_master_actions`). A craft stopped by its rank's cap says
//!   once per area what to take where ([`tell_capped`]).
//! - **Renounce** (kind 3): back to Craftsman 70.0 (LandSandBoat rule).
//! - **Supplies** (kinds 4 buy, 5 sell; ENGINE): `crafting::ItemInfo::
//!   buy_price` / `sell_price` against the wallet.
//! - Allowed inside the Mog House (retail players craft there).
use super::*;
use crate::crafting::{self as craft, Cancel, Craft, Outcome};

/// The crafting intent (request extension page 1, code 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    /// re919: the recipe id is LandSandBoat's (up to 24 bits; re876 kept
    /// 16 and so mistook the ids past 65535 for others).
    Synthesize {
        recipe: u32,
        crystal: u16,
    },
    RankTest(Craft),
    Renounce(Craft),
    Buy {
        item: u16,
        count: u16,
    },
    Sell {
        item: u16,
        count: u16,
    },
    /// re919: buy a guild key item (ENGINE: for gil, from the menu).
    KeyItem(u16),
    /// Eat a food or use a medicine of the satchel (`crate::meals`).
    Use(u16),
    /// Throw away `count` of a satchel item.
    Drop {
        item: u16,
        count: u16,
    },
    /// ENGINE: the recipe again and again until something ends it.
    SynthesizeAll {
        recipe: u32,
        crystal: u16,
    },
    /// Stop [`Intent::SynthesizeAll`].
    StopSynthesis,
}

/// ENGINE: the ticks from one synthesis of a run to the next (five seconds:
/// the show of one ends before the next begins).
pub const RUN_PERIOD: u64 = 300;

/// A "Synthesize all" under way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub recipe: u32,
    pub crystal: u16,
    /// The syntheses done.
    pub done: u16,
    /// The tick of the next one.
    next: u64,
}

/// A synthesis resolved: its battle-log lines `first..=last`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Made {
    /// Rises with every synthesis.
    pub serial: u64,
    pub recipe: u32,
    pub crystal: u16,
    pub first: u64,
    pub last: u64,
}

/// What crafting keeps for the session only, never saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Session {
    pub run: Option<Run>,
    pub made: Option<Made>,
    /// The crafts (bits) whose cap was explained already.
    told: u16,
}

/// Why a run of syntheses ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunEnd {
    Stopped,
    Moved,
    Attacked,
    /// Something else took the character's hands.
    Busy,
    Cancel(Cancel),
}

impl RunEnd {
    pub fn text(self) -> &'static str {
        match self {
            RunEnd::Stopped => "You stop.",
            RunEnd::Moved => "You moved.",
            RunEnd::Attacked => "You are in combat.",
            RunEnd::Busy => "You cannot go on.",
            RunEnd::Cancel(Cancel::Missing) => "The materials have run out.",
            RunEnd::Cancel(Cancel::NoRoom) => "You have no room for the result.",
            RunEnd::Cancel(Cancel::RareItem) => "You can hold only one of the result.",
            RunEnd::Cancel(Cancel::SkillTooLow) => "It is beyond your craft skill.",
            RunEnd::Cancel(Cancel::BadRecipe) => "The recipe cannot be made.",
        }
    }
}

impl Intent {
    pub fn encode(self) -> [u8; 8] {
        let pair = |k: u8, a: u16, b: u16| {
            let [a0, a1] = a.to_le_bytes();
            let [b0, b1] = b.to_le_bytes();
            [k, a0, a1, b0, b1, 0, 0, 0]
        };
        match self {
            Self::Synthesize { recipe, crystal } => {
                let mut b = pair(1, recipe as u16, crystal);
                b[5] = (recipe >> 16) as u8;
                b
            }
            Self::RankTest(c) => [2, c as u8, 0, 0, 0, 0, 0, 0],
            Self::Renounce(c) => [3, c as u8, 0, 0, 0, 0, 0, 0],
            Self::Buy { item, count } => pair(4, item, count),
            Self::Sell { item, count } => pair(5, item, count),
            Self::KeyItem(id) => pair(6, id, 0),
            Self::Use(item) => pair(7, item, 0),
            Self::Drop { item, count } => pair(8, item, count),
            Self::SynthesizeAll { recipe, crystal } => {
                let mut b = Self::Synthesize { recipe, crystal }.encode();
                b[0] = 9;
                b
            }
            Self::StopSynthesis => [10, 0, 0, 0, 0, 0, 0, 0],
        }
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let b: [u8; 8] = b.try_into().map_err(|_| "Crafting intent size")?;
        let a = u16::from_le_bytes([b[1], b[2]]);
        let c = u16::from_le_bytes([b[3], b[4]]);
        let intent = match b[0] {
            1 => Self::Synthesize {
                recipe: u32::from(a) | u32::from(b[5]) << 16,
                crystal: c,
            },
            2 => Self::RankTest(Craft::decode(b[1])?),
            3 => Self::Renounce(Craft::decode(b[1])?),
            4 => Self::Buy { item: a, count: c },
            5 => Self::Sell { item: a, count: c },
            6 => Self::KeyItem(a),
            7 => Self::Use(a),
            8 => Self::Drop { item: a, count: c },
            9 => Self::SynthesizeAll {
                recipe: u32::from(a) | u32::from(b[5]) << 16,
                crystal: c,
            },
            10 => Self::StopSynthesis,
            _ => return Err("Unknown crafting intent".into()),
        };
        if intent.encode() != b {
            return Err("Noncanonical crafting intent".into());
        }
        Ok(intent)
    }
}

impl State {
    /// How many of a crafting item the character holds (catalog items in
    /// the bag, not counting equipped copies; the others in the satchel).
    pub fn craft_held(&self, id: u16) -> u16 {
        // A dropped piece may still have copies in the satchel.
        let satchel = self.crafts.satchel_for(id).count(id);
        craft::bag_item(id).map_or(satchel, |item| {
            self.inventory
                .count(item)
                .saturating_sub(self.inventory.equipped_count(item))
                .saturating_add(satchel)
        })
    }
    pub(crate) fn craft_take(&mut self, id: u16, count: u16) -> bool {
        let satchel = self.crafts.satchel_for(id).count(id).min(count);
        let Some(item) = craft::bag_item(id) else {
            return self.crafts.satchel_for_mut(id).remove(id, count);
        };
        if satchel == count && count > 0 {
            return self.crafts.satchel_for_mut(id).remove(id, count);
        }
        self.inventory.remove(item, count - satchel)
            && (satchel == 0 || self.crafts.satchel_for_mut(id).remove(id, satchel))
    }
    pub(crate) fn craft_give(&mut self, id: u16, count: u16) -> bool {
        // The satchel takes a dropped piece the bag has no room for
        // (`settle_dropped_gear` brings it over later).
        craft::bag_item(id).is_some_and(|item| self.inventory.add(item, count))
            || self.crafts.satchel_for_mut(id).add(id, count)
    }
    /// Why this recipe cannot be synthesized with this crystal now.
    pub fn synthesis_blocker(&self, recipe: &craft::Recipe, crystal: u16) -> Option<Cancel> {
        // re919: a key-item recipe without its key item is no recipe
        // (LandSandBoat's CancelBadRecipe).
        if !recipe.takes_crystal(crystal)
            || (recipe.key_item != 0 && !self.crafts.extra.has_key(recipe.key_item))
        {
            return Some(Cancel::BadRecipe);
        }
        if self.craft_held(crystal) == 0
            || recipe
                .materials()
                .iter()
                .any(|(id, n)| self.craft_held(*id) < *n)
        {
            return Some(Cancel::Missing);
        }
        if let Some(c) = self.crafts.blocker(recipe) {
            return Some(c);
        }
        let (result, _) = recipe.results[0];
        if craft::item(result).is_some_and(|i| i.rare()) && self.craft_held(result) > 0 {
            return Some(Cancel::RareItem);
        }
        // Room for every tier's quantity (the materials leave first).
        let mut trial = self.clone();
        trial.craft_take(crystal, 1);
        for (id, n) in recipe.materials() {
            trial.craft_take(id, n);
        }
        for (id, qty) in recipe.results {
            if id == 0 || qty == 0 {
                continue;
            }
            let mut t = trial.clone();
            if !t.craft_give(id, u16::from(qty)) {
                return Some(Cancel::NoRoom);
            }
        }
        None
    }
    /// How many times the materials and crystals held make the recipe (a
    /// break may keep materials, so a run can go on a little longer).
    pub fn synthesis_count(&self, recipe: &craft::Recipe, crystal: u16) -> u16 {
        recipe
            .materials()
            .into_iter()
            .map(|(id, n)| self.craft_held(id) / n)
            .chain([self.craft_held(crystal)])
            .min()
            .unwrap_or(0)
    }
    /// Why a run of syntheses cannot begin or go on now, the recipe aside.
    pub fn synthesis_run_blocker(&self) -> Option<&'static str> {
        self.lifecycle_with_combat(false, false)
    }
    /// Why the craft's rank test cannot be taken now.
    pub fn rank_test_blocker(&self, c: Craft) -> Option<String> {
        if let Some(why) = self.crafts.test_blocker(c) {
            return Some(why);
        }
        let item = self.crafts.test_ready(c)?;
        (self.craft_held(item) == 0)
            .then(|| format!("Bring the test item: {}", craft::item_name(item)))
    }
    /// re919: why the guild key item `id` cannot be bought now (the first
    /// guild that sells it at the character's rank).
    pub fn key_item_blocker(&self, id: u16) -> Option<String> {
        if self.crafts.extra.has_key(id) {
            return Some("Already held".into());
        }
        let offers: Vec<&craft::GuildKeyItem> = craft::guild_key_items()
            .iter()
            .filter(|k| k.id == id && k.sold())
            .collect();
        let Some(first) = offers.first() else {
            return Some("No guild sells it".into());
        };
        let Some(k) = offers.iter().find(|k| self.crafts.rank(k.guild) >= k.rank) else {
            return Some(format!(
                "{} rank {} first",
                first.guild.label(),
                craft::rank_name(first.rank)
            ));
        };
        (k.gil() > self.wallet.gil()).then(|| format!("Costs {} gil", k.gil()))
    }
    /// Why `count` of `item` cannot be bought now.
    pub fn supply_buy_blocker(&self, item: u16, count: u16) -> Option<&'static str> {
        let Some(price) = craft::item(item).and_then(|i| i.buy_price()) else {
            return Some("The supplies do not sell that");
        };
        if count == 0 {
            return Some("Choose how many");
        }
        if u64::from(price) * u64::from(count) > u64::from(self.wallet.gil()) {
            return Some("Not enough gil");
        }
        let mut t = self.clone();
        if !t.craft_give(item, count) {
            return Some("No room for it");
        }
        None
    }
}

/// A meal began or ended: HP and MP above the new maximum come down to it.
pub(super) fn settle_meal(s: &mut State) {
    let caps = s.resource_caps();
    s.health.hp = s.health.hp.min(caps.hp);
    s.magic.mana = s.magic.mana.min(caps.mp);
    if let Some(round) = &mut s.practice {
        round.player_hp = s.health.hp;
    }
}

impl State {
    /// The effects a medicine would remove now.
    pub(super) fn medicine_cures(
        &self,
        medicine: &crate::meals::Medicine,
    ) -> Vec<crate::meals::Cure> {
        let now = self.clock.ticks();
        medicine
            .cures
            .iter()
            .copied()
            .filter(|c| match *c {
                crate::meals::Cure::Affliction(a) => self.afflictions.remaining(0, a) > 0,
                crate::meals::Cure::Status(st) => self.monster_statuses.has(0, st, now),
            })
            .collect()
    }
    /// Why satchel item `item` cannot be eaten or used now.
    pub fn satchel_use_blocker(&self, item: u16) -> Option<&'static str> {
        if crate::meals::food(item).is_some() {
            if self.crafts.satchel_for(item).count(item) == 0 {
                return Some("You have none");
            }
            if self.health.hp == 0 {
                return Some("You are down");
            }
            if self.player_action_blocked() {
                return Some("You cannot act");
            }
            return self
                .meal
                .active()
                .then_some("You are full: your last meal has not worn off");
        }
        self.use_blocker(item)
    }
}

/// Move the dropped pieces an older build kept in the crafting satchel, the
/// quest pouch or the creel (it had no item for them) to the bag, and what else
/// of the pouch is a crafting item now to the satchel, as far as there is room.
pub(super) fn settle_dropped_gear(s: &mut State) {
    let dropped = |id: u16| {
        crate::inventory::Item::decode(u32::from(id))
            .ok()
            .filter(|i| crate::drop_gear::contains(*i))
    };
    for (id, count) in s.crafts.satchel_held() {
        let Some(item) = dropped(id) else { continue };
        for _ in 0..count {
            if !s.inventory.add(item, 1) {
                break;
            }
            s.crafts.satchel_for_mut(id).remove(id, 1);
        }
    }
    for (id, count) in s.fishing.creel.held() {
        let Some(item) = dropped(id) else { continue };
        for _ in 0..count {
            if !s.inventory.add(item, 1) {
                break;
            }
            s.fishing.creel.remove(id, 1);
        }
    }
    let pouch: Vec<_> = s.quest_log.pouch_items().collect();
    for (id, count) in pouch {
        if crate::crafting::satchel_item(id) {
            if s.crafts.satchel_for_mut(id).add(id, count) {
                s.quest_log.spend_pouch(id, count);
            }
            continue;
        }
        let Some(item) = dropped(id) else { continue };
        for _ in 0..count {
            if !s.inventory.add(item, 1) {
                break;
            }
            s.quest_log.spend_pouch(id, 1);
        }
    }
}

/// End what a medicine removes.
pub(super) fn remove_cures(s: &mut State, cures: &[crate::meals::Cure]) {
    for c in cures {
        match *c {
            crate::meals::Cure::Affliction(a) => {
                s.afflictions.remove(0, a);
            }
            crate::meals::Cure::Status(st) => s
                .monster_statuses
                .end(crate::monster_skills::Holder::Friendly(0), st),
        }
    }
}

pub(super) fn command(s: &mut State, intent: Intent) -> Result<bool, String> {
    let tick = s.clock.ticks();
    match intent {
        // Food is eaten at once; the rest takes its time (`item_use_actions`).
        Intent::Use(item) if crate::meals::food(item).is_none() => {
            Ok(super::item_use_actions::begin(s, item))
        }
        Intent::Use(item) => {
            if s.satchel_use_blocker(item).is_some()
                || !s.crafts.satchel_for_mut(item).remove(item, 1)
            {
                return Ok(false);
            }
            let food = crate::meals::food(item).ok_or("satchel food")?;
            s.meal = crate::meals::Meal::eat(food);
            settle_meal(s);
            s.battle.push(
                tick,
                crate::battle::Kind::SatchelUsed {
                    item,
                    ate: true,
                    hp: 0,
                    mp: 0,
                    removed: 0,
                },
            );
            Ok(true)
        }
        Intent::Drop { item, count } => {
            Ok(count > 0 && s.crafts.satchel_for_mut(item).remove(item, count))
        }
        Intent::Synthesize { recipe, crystal } => {
            let Some(recipe) = craft::recipe(recipe) else {
                s.battle.push(
                    tick,
                    crate::battle::Kind::SynthesisCanceled(Cancel::BadRecipe),
                );
                return Ok(false);
            };
            if let Some(why) = s.synthesis_blocker(recipe, crystal) {
                s.battle
                    .push(tick, crate::battle::Kind::SynthesisCanceled(why));
                return Ok(false);
            }
            // One by hand ends a run.
            s.craft_session.run = None;
            synthesize(s, recipe, crystal)?;
            Ok(true)
        }
        Intent::SynthesizeAll { recipe, crystal } => {
            let why = match craft::recipe(recipe) {
                None => Some(Cancel::BadRecipe),
                Some(r) => s.synthesis_blocker(r, crystal),
            };
            if let Some(why) = why {
                s.battle
                    .push(tick, crate::battle::Kind::SynthesisCanceled(why));
                return Ok(false);
            }
            if s.synthesis_run_blocker().is_some() || s.player_action_blocked() {
                return Ok(false);
            }
            s.craft_session.run = Some(Run {
                recipe,
                crystal,
                done: 0,
                next: tick,
            });
            step(s)?;
            Ok(true)
        }
        Intent::StopSynthesis => Ok(end_run(s, RunEnd::Stopped)),
        Intent::RankTest(c) => rank_test(s, c),
        Intent::Renounce(c) => {
            let limit = s.session_rules.craft_limit();
            if !s.crafts.renounceable(c, limit) {
                return Ok(false);
            }
            s.crafts.renounce(c, limit)?;
            s.battle
                .push(tick, crate::battle::Kind::CraftRenounced { craft: c });
            Ok(true)
        }
        Intent::Buy { item, count } => {
            if s.supply_buy_blocker(item, count).is_some() {
                return Ok(false);
            }
            let price = craft::item(item)
                .and_then(|i| i.buy_price())
                .ok_or("supply price")?
                * u32::from(count);
            let mut next = s.clone();
            if !next.wallet.debit(price) || !next.craft_give(item, count) {
                return Ok(false);
            }
            *s = next;
            s.battle.push(
                tick,
                crate::battle::Kind::CraftSupply {
                    item,
                    count,
                    gil: price,
                    bought: true,
                },
            );
            Ok(true)
        }
        Intent::KeyItem(id) => {
            if s.key_item_blocker(id).is_some() {
                return Ok(false);
            }
            let gil = craft::guild_key_items()
                .iter()
                .find(|k| k.id == id && k.sold())
                .map(|k| k.gil())
                .ok_or("key item price")?;
            let mut next = s.clone();
            if !next.wallet.debit(gil) || !next.crafts.extra.grant_key(id) {
                return Ok(false);
            }
            *s = next;
            s.battle
                .push(tick, crate::battle::Kind::CraftKeyItem { id, gil });
            Ok(true)
        }
        Intent::Sell { item, count } => {
            let Some(price) = craft::item(item).and_then(|i| i.sell_price()) else {
                return Ok(false);
            };
            let gil = price * u32::from(count);
            let mut next = s.clone();
            if count == 0
                || !next.crafts.satchel_for_mut(item).remove(item, count)
                || !next.wallet.credit(gil)
            {
                return Ok(false);
            }
            *s = next;
            s.battle.push(
                tick,
                crate::battle::Kind::CraftSupply {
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

/// Hand over the craft's rank test item: the next rank. `false` (nothing
/// spent) when the test is not open or the item not held.
pub(super) fn rank_test(s: &mut State, c: Craft) -> Result<bool, String> {
    if s.rank_test_blocker(c).is_some() {
        return Ok(false);
    }
    let item = s.crafts.test_ready(c).ok_or("rank test")?;
    if !s.craft_take(item, 1) {
        return Ok(false);
    }
    let rank = s.crafts.advance(c)?;
    s.craft_session.told &= !(1 << c.index());
    s.battle.push(
        s.clock.ticks(),
        crate::battle::Kind::CraftRank { craft: c, rank },
    );
    Ok(true)
}

/// Say, once per area and rank, what raises the cap that holds `c` back.
pub(super) fn tell_capped(s: &mut State, c: Craft) {
    let bit = 1 << c.index();
    if !s.crafts.held_back(c) || s.craft_session.told & bit != 0 {
        return;
    }
    s.craft_session.told |= bit;
    s.battle.push(
        s.clock.ticks(),
        crate::battle::Kind::CraftCapped {
            craft: c,
            rank: s.crafts.rank(c),
        },
    );
}

/// End the run of syntheses under way; `false`: there was none.
pub(super) fn end_run(s: &mut State, why: RunEnd) -> bool {
    let Some(run) = s.craft_session.run.take() else {
        return false;
    };
    s.battle.push(
        s.clock.ticks(),
        crate::battle::Kind::SynthesisRunEnded {
            done: run.done,
            why,
        },
    );
    true
}

/// The run's next synthesis.
fn step(s: &mut State) -> Result<(), String> {
    let Some(mut run) = s.craft_session.run else {
        return Ok(());
    };
    let recipe = craft::recipe(run.recipe).ok_or("synthesis run recipe")?;
    if let Some(why) = s.synthesis_blocker(recipe, run.crystal) {
        end_run(s, RunEnd::Cancel(why));
        return Ok(());
    }
    synthesize(s, recipe, run.crystal)?;
    run.done = run.done.saturating_add(1);
    run.next = s.clock.ticks() + RUN_PERIOD;
    s.craft_session.run = Some(run);
    Ok(())
}

/// Once a tick: the run of syntheses under way.
pub(super) fn tick(s: &mut State) -> Result<(), String> {
    let Some(run) = s.craft_session.run else {
        return Ok(());
    };
    let why = if s.moving || s.player.motion.airborne() {
        Some(RunEnd::Moved)
    } else if s.lifecycle_with_combat(false, true).is_none() && s.synthesis_run_blocker().is_some()
    {
        Some(RunEnd::Attacked)
    } else if s.synthesis_run_blocker().is_some() || s.player_action_blocked() {
        Some(RunEnd::Busy)
    } else {
        None
    };
    if let Some(why) = why {
        end_run(s, why);
        return Ok(());
    }
    if s.clock.ticks() >= run.next {
        step(s)?;
    }
    Ok(())
}

fn synthesize(s: &mut State, recipe: &craft::Recipe, crystal: u16) -> Result<(), String> {
    let tick = s.clock.ticks();
    let before = s.battle.entries().back().map(|e| e.sequence);
    if !s.craft_take(crystal, 1) {
        return Err("synthesis crystal".into());
    }
    let meal = s.meal.craft();
    let outcome = if recipe.desynth {
        s.crafts.desynth_outcome(recipe)
    } else {
        let worn = craft::Craft::ALL.map(|c| s.gear_craft(c));
        s.crafts.outcome_with(recipe, worn, meal)
    };
    let materials = recipe.materials();
    let broke = matches!(outcome, Outcome::Break(_));
    // The result's line comes after the skill it raised.
    let mut made = None;
    if broke {
        s.battle.push(tick, crate::battle::Kind::SynthesisFailed);
        // Each ingredient slot is checked on its own.
        for id in recipe.ingredients.iter().copied().filter(|i| *i != 0) {
            if s.crafts.loses_with(id, meal.loss) {
                if !s.craft_take(id, 1) {
                    return Err("synthesis material".into());
                }
                s.battle
                    .push(tick, crate::battle::Kind::SynthesisLost { item: id });
            }
        }
    } else {
        for (id, n) in &materials {
            if !s.craft_take(*id, *n) {
                return Err("synthesis material".into());
            }
        }
        let tier = match outcome {
            Outcome::High(t) => usize::from(t),
            _ => 0,
        };
        let (mut item, mut qty) = recipe.results[tier];
        if item == 0 || qty == 0 {
            (item, qty) = recipe.results[0];
        }
        if !s.craft_give(item, u16::from(qty)) {
            return Err("synthesis result room".into());
        }
        made = Some(if recipe.desynth {
            crate::battle::Kind::Desynthesized {
                item,
                count: qty,
                quality: tier as u8,
            }
        } else {
            crate::battle::Kind::Synthesized {
                item,
                count: qty,
                quality: tier as u8,
            }
        });
    }
    let percent = s.session_rules.skill_up_percent();
    let limit = s.session_rules.craft_limit();
    // The meal's, and the worn gear's (the Shaper's Shawl).
    let worn = s.gear(crate::gear_mods::Mod::SynthGain);
    let gain = (i32::from(meal.gain) + worn).clamp(0, 99) as u8;
    for change in s.crafts.skill_up_with(recipe, broke, percent, limit, gain) {
        s.battle.push(tick, crate::battle::Kind::CraftSkill(change));
    }
    // A recipe that would raise a craft its rank holds back says so.
    for (c, level) in recipe.involved() {
        if u16::from(level) * 10 > s.crafts.skill(c) {
            tell_capped(s, c);
        }
    }
    if let Some(kind) = made {
        s.battle.push(tick, kind);
    }
    let lines = s.battle.entries().iter().map(|e| e.sequence);
    let first = lines.filter(|q| before.is_none_or(|b| *q > b)).min();
    let last = s.battle.entries().back().map(|e| e.sequence);
    if let (Some(first), Some(last)) = (first, last) {
        s.craft_session.made = Some(Made {
            serial: s.craft_session.made.map_or(1, |m| m.serial + 1),
            recipe: recipe.id,
            crystal,
            first,
            last,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intents_round_trip_canonically() {
        for i in [
            Intent::Synthesize {
                recipe: 2,
                crystal: 4098,
            },
            Intent::RankTest(Craft::Cooking),
            Intent::Renounce(Craft::Smithing),
            Intent::Buy {
                item: 688,
                count: 12,
            },
            Intent::Sell {
                item: 705,
                count: 3,
            },
            Intent::KeyItem(1986),
            Intent::Use(4376),
            Intent::Drop { item: 5, count: 2 },
            Intent::SynthesizeAll {
                recipe: 75537,
                crystal: 4096,
            },
            Intent::StopSynthesis,
        ] {
            assert_eq!(Intent::decode(&i.encode()), Ok(i));
        }
        assert!(Intent::decode(&[2, 9, 0, 0, 0, 0, 0, 0]).is_err());
        assert!(Intent::decode(&[2, 1, 1, 0, 0, 0, 0, 0]).is_err());
        assert!(Intent::decode(&[11, 0, 0, 0, 0, 0, 0, 0]).is_err());
        assert!(Intent::decode(&[7, 1, 0, 1, 0, 0, 0, 0]).is_err());
        assert!(Intent::decode(&[6, 1, 0, 1, 0, 0, 0, 0]).is_err());
    }
}
