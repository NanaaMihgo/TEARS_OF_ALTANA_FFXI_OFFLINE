//! re754: session gameplay rates, an engine option (not retail behaviour).
//!
//! The player picks these on the Settings window's Gameplay page; the viewer
//! hands them to the host as trusted session configuration
//! ([`crate::authority::Authority::with_session_rules`]), the way it hands
//! over the field doors or roaming. The host clamps every value to its range
//! here and owns every outcome it scales: the viewer never changes a reward,
//! a drop, a hit or a step itself. The rules are never a command, save,
//! journal or checkpoint field; a reopened session adopts them again.
//!
//! Every value is a whole percent and 100 is today's behaviour. At 100 each
//! hook returns its input unchanged (the original expression, not a
//! multiplication by one), so default play, the recert and the attestations
//! are byte-identical to an engine without these rules.
//!
//! What each rate touches (docs/SETTINGS.md, "Gameplay"):
//! - experience: the job EXP of a won fight (after Corsair's Roll).
//! - drops: the chance of every chance-based enemy drop, capped at 100 %.
//!   A drop that is already certain stays certain at any rate.
//! - gil: the gil an enemy pays (after Gilfinder).
//! - enemy damage: the damage enemies deal to the player and companions.
//! - enemy health (re809): the maximum HP of ordinary enemies; notorious
//!   monster health the maximum HP of notorious monsters (the placed field
//!   NMs and the quest monsters an event calls up, both on the engine's
//!   notorious profile: [`crate::enemies::Definition::notorious`]). Each
//!   encounter adopts its scale once, when it begins (re757's adoption):
//!   a change applies to monsters that appear after it.
//! - movement: the player's walk and run speed together (walk stays a third
//!   of the run, the original's stick steps unchanged).
//! - ability wait: how long the player's job abilities take to be ready
//!   again (their recast), as a share of the normal wait. The recast runs
//!   down faster once the ability's own effect is over; two-hour abilities,
//!   companions, pets and spells keep their wait.
//! - gil from every monster: a monster that carries no gil pays an amount
//!   of its level (ENGINE-AUTHORED, [`monster_gil`]). Off by default.
//! - respawn: the share of a field enemy's respawn wait that is kept.
//! - skill-ups (re760): the chance and size of a combat skill-up
//!   (`melee_skills::State::train`, through its transient rate).
//! - monster aggression (re774): whether aggressive field monsters engage
//!   the party on their own and linking monsters join their kin's fights
//!   (`crate::aggro`). Off in [`Rules::DEFAULT`] (today's behaviour, which
//!   verification keeps); the Settings window's default turns it on, as
//!   in the original game.
//! - magic burst window: how many seconds a skillchain stays open to magic
//!   bursts (`crate::skillchains`): 3 here, what verification keeps; the
//!   Settings window's default is the original game's 10.
//! - notorious monster spawns ([`NmSpawns`]): LandSandBoat's waits and
//!   lottery chances here, what verification keeps; the Settings window's
//!   default is Standard, which caps the waits and lets a lottery's chance
//!   grow. The respawn share above shortens these waits too.
//! - craft skill limit (re877): whether the eight synthesis crafts share
//!   40.0 points past 70.0 (LandSandBoat's retail limit,
//!   [`crate::crafting::CraftLimit::Retail`]) or each rises to 110 on its
//!   own ([`crate::crafting::CraftLimit::None`], the default here and in
//!   the Settings window: user decision 2026-11-26).
//! - fishing daily limit (re916): LandSandBoat's retail 200 catches and
//!   20,000 fatigue a day ([`crate::fishing::FatigueLimit::Retail`]) or
//!   none ([`crate::fishing::FatigueLimit::None`], the default).
//!
//! Event and cutscene timing never reads these rules.

use crate::area_combat::NmSpawns;

/// Experience, drop, gil and skill-up rates: percent (0.5x to 10x).
pub const RATE_RANGE: (u16, u16) = (50, 1000);
/// Enemy damage: percent (0.5x to 3x).
pub const ENEMY_DAMAGE_RANGE: (u16, u16) = (50, 300);
/// re809: enemy and notorious monster HP: percent (0.25x to 5x).
pub const ENEMY_HP_RANGE: (u16, u16) = (25, 500);
/// Player movement speed: percent (0.5x to 2x).
pub const MOVEMENT_RANGE: (u16, u16) = (50, 200);
/// Field enemy respawn wait kept: percent (a quarter to all of it). The
/// wait never grows: a saved timer above the authored wait is refused.
pub const RESPAWN_RANGE: (u16, u16) = (25, 100);
/// Job ability wait kept: percent (a tenth to all of it).
pub const ABILITY_WAIT_RANGE: (u16, u16) = (10, 100);
/// Magic burst window: seconds.
pub const BURST_WINDOW_RANGE: (u16, u16) = (3, 30);
/// ENGINE-AUTHORED: the gil a monster of `level` pays when it carries none
/// of its own and every monster drops gil (2 at level 1, 47 at 40, 126 at
/// 75; near the field enemies that do carry gil).
pub fn monster_gil(level: u8) -> u32 {
    let level = u32::from(level);
    level * level / 64 + level / 2 + 2
}
/// The respawn wait below which a timer always runs at the normal rate (a
/// defeat's last moments and every recovery timer keep their authored pace).
const RESPAWN_FLOOR: u32 = crate::area_combat::RECOVERY;

/// The session's gameplay rates, each a clamped whole percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rules {
    experience: u16,
    drops: u16,
    gil: u16,
    enemy_damage: u16,
    movement: u16,
    respawn: u16,
    /// re760: combat skill-ups.
    skill_ups: u16,
    /// re809: ordinary enemies' maximum HP.
    enemy_hp: u16,
    /// re809: notorious monsters' maximum HP.
    nm_hp: u16,
    /// re774: field monster aggression and linking.
    aggression: bool,
    /// re775: the LandSandBoat resident shops (song, ninja tool, guild and
    /// other town shops, `lsb_shops`). On by default.
    retail_shops: bool,
    /// re775: the single-player Auction House (`lsb_shops::auction`). On by
    /// default.
    auction_house: bool,
    /// re877: the crafts' combined limit past 70.0 (none by default).
    craft_limit: crate::crafting::CraftLimit,
    /// re916: the fishing daily limit (none by default).
    fishing_limit: crate::fishing::FatigueLimit,
    /// Whether an advanced job must be earned by its original quest
    /// (`crate::quest_log`; off by default: every job is open).
    job_quests: bool,
    /// Whether the local map of an area that has a map (its own or its
    /// region's) is shown only once that map is held (`crate::map_vendors`; off by default).
    owned_maps: bool,
    /// The share of a job ability's wait that is kept (100 by default).
    ability_wait: u16,
    /// Whether a monster that carries no gil pays some anyway (off by
    /// default).
    all_gil: bool,
    /// The magic burst window, seconds (3 by default).
    burst_window: u16,
    /// How often notorious monsters come up (LandSandBoat's by default).
    nm_spawns: NmSpawns,
}
impl Default for Rules {
    fn default() -> Self {
        Self::DEFAULT
    }
}
fn clamp(value: u16, (lo, hi): (u16, u16)) -> u16 {
    value.clamp(lo, hi)
}
impl Rules {
    /// Today's behaviour: every rate 100 %.
    pub const DEFAULT: Self = Self {
        experience: 100,
        drops: 100,
        gil: 100,
        enemy_damage: 100,
        movement: 100,
        respawn: 100,
        skill_ups: 100,
        enemy_hp: 100,
        nm_hp: 100,
        aggression: false,
        retail_shops: true,
        auction_house: true,
        craft_limit: crate::crafting::CraftLimit::None,
        fishing_limit: crate::fishing::FatigueLimit::None,
        job_quests: false,
        owned_maps: false,
        ability_wait: 100,
        all_gil: false,
        burst_window: 3,
        nm_spawns: NmSpawns::Retail,
    };
    /// The host's validation: each requested percent clamped to its range.
    /// Enemy and notorious monster HP stay 1x ([`Rules::with_hp`]).
    pub fn new(
        experience: u16,
        drops: u16,
        gil: u16,
        enemy_damage: u16,
        movement: u16,
        respawn: u16,
        skill_ups: u16,
    ) -> Self {
        Self {
            experience: clamp(experience, RATE_RANGE),
            drops: clamp(drops, RATE_RANGE),
            gil: clamp(gil, RATE_RANGE),
            enemy_damage: clamp(enemy_damage, ENEMY_DAMAGE_RANGE),
            movement: clamp(movement, MOVEMENT_RANGE),
            respawn: clamp(respawn, RESPAWN_RANGE),
            skill_ups: clamp(skill_ups, RATE_RANGE),
            enemy_hp: 100,
            nm_hp: 100,
            aggression: false,
            retail_shops: true,
            auction_house: true,
            craft_limit: crate::crafting::CraftLimit::None,
            fishing_limit: crate::fishing::FatigueLimit::None,
            job_quests: false,
            owned_maps: false,
            ability_wait: 100,
            all_gil: false,
            burst_window: 3,
            nm_spawns: NmSpawns::Retail,
        }
    }
    /// re809: these rules with ordinary enemy and notorious monster HP
    /// percents, each clamped to [`ENEMY_HP_RANGE`].
    pub fn with_hp(self, enemy_hp: u16, nm_hp: u16) -> Self {
        Self {
            enemy_hp: clamp(enemy_hp, ENEMY_HP_RANGE),
            nm_hp: clamp(nm_hp, ENEMY_HP_RANGE),
            ..self
        }
    }
    /// re774: these rules with monster aggression on or off.
    pub fn with_aggression(self, on: bool) -> Self {
        Self {
            aggression: on,
            ..self
        }
    }
    /// re774: whether aggressive field monsters engage on their own.
    pub fn aggression(self) -> bool {
        self.aggression
    }
    /// re775: the town services the session offers (the retail resident
    /// shops and the Auction House).
    pub fn with_services(mut self, retail_shops: bool, auction_house: bool) -> Self {
        self.retail_shops = retail_shops;
        self.auction_house = auction_house;
        self
    }
    pub fn services(self) -> (bool, bool) {
        (self.retail_shops, self.auction_house)
    }
    pub fn retail_shops(self) -> bool {
        self.retail_shops
    }
    pub fn auction_house(self) -> bool {
        self.auction_house
    }
    /// re877: these rules with the crafts' combined limit.
    pub fn with_craft_limit(self, craft_limit: crate::crafting::CraftLimit) -> Self {
        Self {
            craft_limit,
            ..self
        }
    }
    /// re877: the crafts' combined limit past 70.0.
    pub fn craft_limit(self) -> crate::crafting::CraftLimit {
        self.craft_limit
    }
    /// re916: these rules with the fishing daily limit.
    pub fn with_fishing_limit(self, fishing_limit: crate::fishing::FatigueLimit) -> Self {
        Self {
            fishing_limit,
            ..self
        }
    }
    /// re916: the fishing daily limit.
    pub fn fishing_limit(self) -> crate::fishing::FatigueLimit {
        self.fishing_limit
    }
    /// Re-clamp (rules built in this crate are always clamped already).
    pub fn validated(self) -> Self {
        Self::new(
            self.experience,
            self.drops,
            self.gil,
            self.enemy_damage,
            self.movement,
            self.respawn,
            self.skill_ups,
        )
        .with_hp(self.enemy_hp, self.nm_hp)
        .with_aggression(self.aggression)
        .with_services(self.retail_shops, self.auction_house)
        .with_craft_limit(self.craft_limit)
        .with_fishing_limit(self.fishing_limit)
        .with_job_quests(self.job_quests)
        .with_owned_maps(self.owned_maps)
        .with_ability_wait(self.ability_wait)
        .with_all_gil(self.all_gil)
        .with_burst_window(self.burst_window)
        .with_nm_spawns(self.nm_spawns)
    }
    /// These rules with how often notorious monsters come up.
    pub fn with_nm_spawns(self, nm_spawns: NmSpawns) -> Self {
        Self { nm_spawns, ..self }
    }
    pub fn nm_spawns(self) -> NmSpawns {
        self.nm_spawns
    }
    /// These rules with a magic burst window of `seconds`, clamped to
    /// [`BURST_WINDOW_RANGE`].
    pub fn with_burst_window(self, seconds: u16) -> Self {
        Self {
            burst_window: clamp(seconds, BURST_WINDOW_RANGE),
            ..self
        }
    }
    pub fn burst_seconds(self) -> u16 {
        self.burst_window
    }
    /// The magic burst window in ticks.
    pub fn burst_ticks(self) -> u16 {
        self.burst_window * 60
    }
    /// These rules with a share of the job abilities' wait, clamped to
    /// [`ABILITY_WAIT_RANGE`].
    pub fn with_ability_wait(self, percent: u16) -> Self {
        Self {
            ability_wait: clamp(percent, ABILITY_WAIT_RANGE),
            ..self
        }
    }
    pub fn ability_wait_percent(self) -> u16 {
        self.ability_wait
    }
    /// The recast ticks to take off beyond the ordinary one on tick `now`,
    /// so that a wait lasts its share: 0 at 100 %, 1 at 50 %, 9 at 10 %.
    pub fn ability_wait_extra(self, now: u64) -> u32 {
        if self.ability_wait == 100 {
            return 0;
        }
        let (kept, cut) = (
            u64::from(self.ability_wait),
            100 - u64::from(self.ability_wait),
        );
        // Only the tick's place in a round of `kept` ticks matters.
        let now = now % kept;
        ((now + 1) * cut / kept - now * cut / kept) as u32
    }
    /// These rules with gil from every monster on or off.
    pub fn with_all_gil(self, on: bool) -> Self {
        Self {
            all_gil: on,
            ..self
        }
    }
    /// The gil an enemy of `level` that carries `own` pays, before
    /// Gilfinder and the gil rate.
    pub fn enemy_gil(self, own: u32, level: u8) -> u32 {
        if own == 0 && self.all_gil {
            monster_gil(level)
        } else {
            own
        }
    }
    /// These rules with an area's own map needed for its local map, or not.
    pub fn with_owned_maps(self, on: bool) -> Self {
        Self {
            owned_maps: on,
            ..self
        }
    }
    pub fn owned_maps(self) -> bool {
        self.owned_maps
    }
    /// These rules with the advanced jobs behind their original quests, or
    /// open.
    pub fn with_job_quests(self, on: bool) -> Self {
        Self {
            job_quests: on,
            ..self
        }
    }
    /// Whether an advanced job must be earned by its original quest.
    pub fn job_quests(self) -> bool {
        self.job_quests
    }
    pub fn is_default(self) -> bool {
        self == Self::DEFAULT
    }
    pub fn experience_percent(self) -> u16 {
        self.experience
    }
    pub fn drop_percent(self) -> u16 {
        self.drops
    }
    pub fn gil_percent(self) -> u16 {
        self.gil
    }
    pub fn enemy_damage_percent(self) -> u16 {
        self.enemy_damage
    }
    pub fn movement_percent(self) -> u16 {
        self.movement
    }
    pub fn respawn_percent(self) -> u16 {
        self.respawn
    }
    /// re760: the skill-up rate, handed to the player's skill record as its
    /// transient rate (`melee_skills::State::adopt_skill_up_percent`).
    pub fn skill_up_percent(self) -> u16 {
        self.skill_ups
    }

    /// The job EXP of a won fight.
    pub fn experience(self, base: u32) -> u32 {
        scale_u32(base, self.experience)
    }
    /// The gil an enemy pays.
    pub fn gil(self, base: u32) -> u32 {
        scale_u32(base, self.gil)
    }
    /// Damage an enemy deals to the player side.
    pub fn enemy_damage(self, base: u16) -> u16 {
        if self.enemy_damage == 100 {
            base
        } else {
            // A landed hit keeps at least 1 damage, so it stays a hit.
            let scaled = (u32::from(base) * u32::from(self.enemy_damage) / 100)
                .min(u32::from(u16::MAX)) as u16;
            if base > 0 {
                scaled.max(1)
            } else {
                0
            }
        }
    }
    /// re757: the ordinary enemy HP percent (re809: its own rate, no
    /// longer the Difficulty's enemy damage value).
    pub fn enemy_hp_percent(self) -> u16 {
        self.enemy_hp
    }
    /// re809: the notorious monster HP percent.
    pub fn nm_hp_percent(self) -> u16 {
        self.nm_hp
    }
    /// re809: the HP percent an encounter adopts: the notorious monster
    /// rate for a notorious monster, else the enemy rate.
    pub fn hp_percent(self, notorious: bool) -> u16 {
        if notorious {
            self.nm_hp
        } else {
            self.enemy_hp
        }
    }
    /// A drop percent chance (0..=100) at this rate, capped at 100.
    pub fn drop_chance(self, percent: u8) -> u8 {
        if self.drops == 100 {
            percent
        } else {
            (u32::from(percent) * u32::from(self.drops) / 100).min(100) as u8
        }
    }
    /// re817: a per-mille drop rate (0..=1000) at this rate, capped at
    /// certain; a certain drop stays certain.
    pub fn drop_permille(self, permille: u16) -> u16 {
        if self.drops == 100 {
            permille
        } else {
            (u32::from(permille) * u32::from(self.drops) / 100).min(1000) as u16
        }
    }
    /// These rules with every drop `percent` more frequent (Treasure Hunter).
    pub fn hunting(mut self, percent: u16) -> Self {
        let more = u32::from(self.drops) * u32::from(100 + percent) / 100;
        self.drops = more.min(u32::from(u16::MAX)) as _;
        self
    }
    /// A percent roll (uniform 0..=99) for a drop tested as `roll < chance`,
    /// rescaled so the same test passes at this rate: `roll < chance` then
    /// holds with probability `min(1, chance * rate)`.
    pub fn drop_roll(self, roll: u8) -> u8 {
        if self.drops == 100 {
            roll
        } else {
            (u32::from(roll) * 100 / u32::from(self.drops)).min(u32::from(u8::MAX)) as u8
        }
    }
    /// A one-in-`n` drop decided from `roll`: today's `roll % n == 0` at the
    /// default, else a chance of `min(1, rate / n)` from the same roll.
    pub fn one_in(self, roll: u64, n: u64) -> bool {
        if self.drops == 100 || n == 0 {
            return roll.is_multiple_of(n.max(1));
        }
        let scale = 100 * n;
        u64::from(self.drops) >= scale || mix(roll) % scale < u64::from(self.drops)
    }
    /// The player's own movement rules: the original client's, with walk and
    /// run speed scaled together.
    pub fn player_movement(self) -> crate::collision::Rules {
        let original = crate::collision::Rules::ORIGINAL;
        if self.movement == 100 {
            original
        } else {
            crate::collision::Rules {
                speed: crate::collision::RUN_SPEED * f32::from(self.movement) / 100.,
                ..original
            }
        }
    }
    /// Extra respawn ticks to take off on host tick `tick` (0 at the
    /// default). Over many ticks the wait runs at 100 / respawn times speed.
    pub fn respawn_extra(self, tick: u64) -> u32 {
        if self.respawn == 100 {
            return 0;
        }
        // Speed in thousandths: 1000 * 100 / respawn.
        let speed = 100_000 / u64::from(self.respawn);
        let step = (tick + 1) * speed / 1000 - tick * speed / 1000;
        step.saturating_sub(1) as u32
    }
    /// Respawn timers above this keep the hastened pace; below it they run
    /// at the authored rate.
    pub fn respawn_floor(self) -> u32 {
        RESPAWN_FLOOR
    }
}
/// re757: an enemy's maximum HP at `percent` (0 and 100 return it
/// unchanged; a scaled maximum keeps at least 1 and fits the record).
pub fn scale_hp(base: u16, percent: u16) -> u16 {
    if percent == 0 || percent == 100 {
        base
    } else {
        (u32::from(base) * u32::from(percent) / 100).clamp(1, u32::from(u16::MAX)) as u16
    }
}
fn scale_u32(base: u32, percent: u16) -> u32 {
    if percent == 100 {
        base
    } else {
        (u64::from(base) * u64::from(percent) / 100).min(u64::from(u32::MAX)) as u32
    }
}
/// A fixed bit mixer so a scaled one-in-`n` test reads every bit of the roll
/// (a sequential nonce would otherwise repeat with the modulus).
fn mix(mut n: u64) -> u64 {
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    n ^ (n >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(f: impl FnOnce(&mut Rules)) -> Rules {
        let mut r = Rules::DEFAULT;
        f(&mut r);
        r.validated()
    }

    #[test]
    fn defaults_return_every_input_unchanged() {
        let r = Rules::default();
        assert!(r.is_default());
        for base in [0, 1, 7, 30, 99, 1000, u32::MAX] {
            assert_eq!(r.experience(base), base);
            assert_eq!(r.gil(base), base);
        }
        for base in [0, 1, 8, 255, u16::MAX] {
            assert_eq!(r.enemy_damage(base), base);
        }
        for roll in 0..=u8::MAX {
            assert_eq!(r.drop_roll(roll), roll);
        }
        for p in 0..=100 {
            assert_eq!(r.drop_chance(p), p);
        }
        for roll in 0..2000u64 {
            for n in [1, 2, 5, 7, 10] {
                assert_eq!(r.one_in(roll, n), roll.is_multiple_of(n));
            }
        }
        // The player's rules are the original's bit for bit.
        assert_eq!(r.player_movement(), crate::collision::Rules::ORIGINAL);
        assert_eq!(
            r.player_movement().speed.to_bits(),
            crate::collision::RUN_SPEED.to_bits()
        );
        for tick in 0..10_000 {
            assert_eq!(r.respawn_extra(tick), 0);
        }
    }

    #[test]
    fn every_rate_clamps_to_its_range() {
        let low = Rules::new(0, 1, 49, 0, 10, 0, 2);
        assert_eq!(
            (
                low.experience_percent(),
                low.drop_percent(),
                low.gil_percent(),
                low.enemy_damage_percent(),
                low.movement_percent(),
                low.respawn_percent(),
                low.skill_up_percent()
            ),
            (50, 50, 50, 50, 50, 25, 50)
        );
        let high = Rules::new(u16::MAX, 1001, 5000, 301, 201, 101, 1001);
        assert_eq!(
            (
                high.experience_percent(),
                high.drop_percent(),
                high.gil_percent(),
                high.enemy_damage_percent(),
                high.movement_percent(),
                high.respawn_percent(),
                high.skill_up_percent()
            ),
            (1000, 1000, 1000, 300, 200, 100, 1000)
        );
        assert_eq!(
            Rules::new(100, 100, 100, 100, 100, 100, 100),
            Rules::DEFAULT
        );
        assert_eq!(Rules::DEFAULT.skill_up_percent(), 100);
    }

    #[test]
    fn experience_and_gil_scale_and_saturate() {
        let r = with(|r| {
            r.experience = 250;
            r.gil = 50;
        });
        assert_eq!(r.experience(100), 250);
        assert_eq!(r.experience(3), 7);
        assert_eq!(r.gil(100), 50);
        assert_eq!(r.gil(3), 1);
        let ten = with(|r| r.experience = 1000);
        assert_eq!(ten.experience(u32::MAX), u32::MAX);
        assert_eq!(ten.experience(400), 4000);
    }

    #[test]
    fn enemy_damage_scales_and_saturates() {
        let hard = with(|r| r.enemy_damage = 150);
        assert_eq!(hard.enemy_damage(20), 30);
        assert_eq!(hard.enemy_damage(u16::MAX), u16::MAX);
        let easy = with(|r| r.enemy_damage = 50);
        assert_eq!(easy.enemy_damage(9), 4);
        assert_eq!(easy.enemy_damage(1), 1);
        assert_eq!(easy.enemy_damage(0), 0);
    }

    #[test]
    fn drop_chances_scale_and_cap_at_certain() {
        let double = with(|r| r.drops = 200);
        assert_eq!(double.drop_chance(25), 50);
        assert_eq!(double.drop_chance(60), 100);
        // A 25 % roll passes for exactly 50 of 100 rolls at 2x ...
        let passes = |r: Rules, chance: u8| (0..100u8).filter(|x| r.drop_roll(*x) < chance).count();
        assert_eq!(passes(double, 25), 50);
        assert_eq!(passes(Rules::DEFAULT, 25), 25);
        // ... every roll at 10x, and half as many at 0.5x.
        assert_eq!(passes(with(|r| r.drops = 1000), 25), 100);
        assert_eq!(passes(with(|r| r.drops = 50), 25), 13);
        // One in five: about 20 % by default, 40 % at 2x, always at 5x.
        let share = |r: Rules| (0..100_000u64).filter(|x| r.one_in(*x, 5)).count();
        assert_eq!(share(Rules::DEFAULT), 20_000);
        let doubled = share(double);
        assert!((39_000..41_000).contains(&doubled), "{doubled}");
        assert_eq!(share(with(|r| r.drops = 500)), 100_000);
        let halved = share(with(|r| r.drops = 50));
        assert!((9_500..10_500).contains(&halved), "{halved}");
    }

    #[test]
    fn movement_scales_walk_and_run_together() {
        let fast = with(|r| r.movement = 200);
        let rules = fast.player_movement();
        assert_eq!(rules.speed, crate::collision::RUN_SPEED * 2.);
        // Everything but the speed stays the original's.
        assert_eq!(
            crate::collision::Rules {
                speed: crate::collision::RUN_SPEED,
                ..rules
            },
            crate::collision::Rules::ORIGINAL
        );
        assert_eq!(with(|r| r.movement = 50).player_movement().speed, 2.5);
    }

    #[test]
    fn respawn_runs_faster_by_the_kept_share() {
        let half = with(|r| r.respawn = 50);
        let extra: u32 = (0..600).map(|t| half.respawn_extra(t)).sum();
        assert_eq!(extra, 600);
        let quarter = with(|r| r.respawn = 25);
        let extra: u32 = (0..600).map(|t| quarter.respawn_extra(t)).sum();
        assert_eq!(extra, 1800);
        let three_quarters = with(|r| r.respawn = 75);
        let extra: u32 = (0..600).map(|t| three_quarters.respawn_extra(t)).sum();
        assert_eq!(extra, 199);
    }
}

#[cfg(test)]
mod hp_tests {
    #[test]
    fn enemy_hp_is_its_own_rate_and_keeps_its_base_at_100() {
        // re809: the Difficulty (enemy damage) no longer sets HP.
        let hard = super::Rules::new(100, 100, 100, 150, 100, 100, 100);
        assert_eq!((hard.enemy_hp_percent(), hard.nm_hp_percent()), (100, 100));
        assert_eq!(super::Rules::DEFAULT.enemy_hp_percent(), 100);
        assert_eq!(super::Rules::DEFAULT.nm_hp_percent(), 100);
        let tough = super::Rules::DEFAULT.with_hp(150, 300);
        assert_eq!(
            (tough.enemy_hp_percent(), tough.nm_hp_percent()),
            (150, 300)
        );
        assert_eq!(
            (tough.hp_percent(false), tough.hp_percent(true)),
            (150, 300)
        );
        assert_eq!(tough.enemy_damage_percent(), 100);
        assert!(!tough.is_default());
        assert_eq!(tough.validated(), tough);
        assert!(super::Rules::DEFAULT.with_hp(100, 100).is_default());
        // Each clamps to 0.25x..5x.
        let low = super::Rules::DEFAULT.with_hp(0, 24);
        assert_eq!((low.enemy_hp_percent(), low.nm_hp_percent()), (25, 25));
        let high = super::Rules::DEFAULT.with_hp(501, u16::MAX);
        assert_eq!((high.enemy_hp_percent(), high.nm_hp_percent()), (500, 500));
        assert_eq!(super::scale_hp(48, 100), 48);
        assert_eq!(super::scale_hp(48, 0), 48);
        assert_eq!(super::scale_hp(48, 150), 72);
        assert_eq!(super::scale_hp(1, 50), 1, "a maximum keeps at least 1");
        assert_eq!(super::scale_hp(60_000, 300), u16::MAX);
    }

    #[test]
    fn notorious_spawns_keep_retail_until_chosen() {
        let d = super::Rules::DEFAULT;
        assert_eq!(d.nm_spawns(), super::NmSpawns::Retail);
        for s in super::NmSpawns::ALL {
            let r = d.with_nm_spawns(s);
            assert_eq!(r.validated().nm_spawns(), s);
            assert_eq!(r.is_default(), s == super::NmSpawns::Retail);
            assert_eq!(super::NmSpawns::from_id(s.id()), Some(s));
        }
        use super::NmSpawns::{Fast, Retail, Standard};
        assert_eq!(
            [Retail, Standard, Fast].map(|s| s.chance(10, 0)),
            [10, 10, 20]
        );
        assert_eq!(
            [Retail, Standard, Fast].map(|s| s.chance(10, 9)),
            [10, 100, 100]
        );
        assert_eq!(Fast.chance(100, 99), 100);
    }

    #[test]
    fn the_burst_window_is_clamped_and_kept() {
        use super::Rules;
        let d = Rules::DEFAULT;
        assert_eq!(d.burst_ticks(), crate::skillchains::BURST_WINDOW);
        assert_eq!(d.with_burst_window(0).burst_seconds(), 3);
        assert_eq!(
            d.with_burst_window(99).burst_ticks(),
            crate::skillchains::MAX_BURST_WINDOW
        );
        let ten = d.with_burst_window(10);
        assert_eq!((ten.validated(), ten.burst_ticks()), (ten, 600));
    }
    #[test]
    fn ability_wait_and_gil_from_every_monster() {
        use super::{monster_gil, Rules};
        let d = Rules::DEFAULT;
        assert!((0..500).all(|t| d.ability_wait_extra(t) == 0));
        assert_eq!((d.enemy_gil(0, 75), d.enemy_gil(80, 75)), (0, 80));
        for percent in [10u16, 25, 30, 50, 70, 90] {
            let r = d.with_ability_wait(percent);
            // A five-minute wait lasts its share of the time.
            let (mut left, mut ticks) = (18_000u32, 0u64);
            while left > 0 {
                left = left.saturating_sub(1 + r.ability_wait_extra(ticks));
                ticks += 1;
            }
            let want = 18_000 * u64::from(percent) / 100;
            assert!(ticks.abs_diff(want) <= 2, "{percent}: {ticks} {want}");
        }
        assert_eq!(d.with_ability_wait(0).ability_wait_percent(), 10);
        assert_eq!(d.with_ability_wait(500), d);
        let on = d.with_all_gil(true);
        assert_eq!((on.enemy_gil(0, 1), on.enemy_gil(80, 75)), (2, 80));
        assert!((1..=99).all(|l| monster_gil(l) < monster_gil(l + 2)));
        assert_eq!(
            on.with_ability_wait(40).validated(),
            on.with_ability_wait(40)
        );
    }
}
