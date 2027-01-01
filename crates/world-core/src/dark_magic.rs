//! Dark Knight's additional pre-2010 magic, outside the frozen 208 spell slots.
//!
//! Authority checks live range, allegiance, resources and channel exclusions,
//! debits MP after `begin`, and applies a released `Impact` exactly once through
//! `resolve`. The separate record retains paid recasts on death,
//! travel and job changes. No default record grants knowledge or a free effect.
use crate::{
    inventory::Item,
    jobs::{Career, Job},
};

pub const SOURCE: &str = include_str!("../content/campaign/dark-magic.txt");
pub const RECORD_SIZE: usize = 128;
pub const ABSORB_DURATION: u16 = 90 * 60;
pub const DRAIN_DURATION: u16 = 60 * 60;
pub const DREAD_DURATION: u16 = 60 * 60;
/// What Dark Seal adds to the chance to land, in percent: the original's 256
/// magic accuracy is past every cap.
pub const DARK_SEAL_ACCURACY: u16 = 100;
pub const SUPPLIER: u32 = 0x010e6061;
pub const SUPPLIER_AREA: u16 = 230;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Spell {
    AbsorbStr = 1,
    AbsorbDex = 2,
    AbsorbVit = 3,
    AbsorbAgi = 4,
    AbsorbInt = 5,
    AbsorbMnd = 6,
    AbsorbChr = 7,
    AbsorbTp = 8,
    AbsorbAccuracy = 9,
    DrainII = 10,
    DreadSpikes = 11,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Stat {
    Strength,
    Dexterity,
    Vitality,
    Agility,
    Intelligence,
    Mind,
    Charisma,
    Accuracy,
}

impl Stat {
    pub const EVERY: [Self; 8] = [
        Self::Strength,
        Self::Dexterity,
        Self::Vitality,
        Self::Agility,
        Self::Intelligence,
        Self::Mind,
        Self::Charisma,
        Self::Accuracy,
    ];
    pub fn spell(self) -> Spell {
        match self {
            Self::Strength => Spell::AbsorbStr,
            Self::Dexterity => Spell::AbsorbDex,
            Self::Vitality => Spell::AbsorbVit,
            Self::Agility => Spell::AbsorbAgi,
            Self::Intelligence => Spell::AbsorbInt,
            Self::Mind => Spell::AbsorbMnd,
            Self::Charisma => Spell::AbsorbChr,
            Self::Accuracy => Spell::AbsorbAccuracy,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Definition {
    pub spell: Spell,
    pub label: &'static str,
    pub level: u8,
    pub spell_id: u16,
    pub mp: u16,
    pub cast_ticks: u16,
    pub recast_ticks: u16,
    pub price: u32,
}

const fn definition(
    spell: Spell,
    label: &'static str,
    level: u8,
    spell_id: u16,
    mp: u16,
    cast_ticks: u16,
    recast_ticks: u16,
) -> Definition {
    Definition {
        spell,
        label,
        level,
        spell_id,
        mp,
        cast_ticks,
        recast_ticks,
        price: level as u32 * 200,
    }
}

pub const DEFINITIONS: [Definition; 11] = [
    definition(Spell::AbsorbStr, "Absorb-STR", 43, 266, 33, 120, 3600),
    definition(Spell::AbsorbDex, "Absorb-DEX", 41, 267, 33, 120, 3600),
    definition(Spell::AbsorbVit, "Absorb-VIT", 35, 268, 33, 120, 3600),
    definition(Spell::AbsorbAgi, "Absorb-AGI", 37, 269, 33, 120, 3600),
    definition(Spell::AbsorbInt, "Absorb-INT", 39, 270, 33, 120, 3600),
    definition(Spell::AbsorbMnd, "Absorb-MND", 31, 271, 33, 120, 3600),
    definition(Spell::AbsorbChr, "Absorb-CHR", 33, 272, 33, 120, 3600),
    definition(Spell::AbsorbTp, "Absorb-TP", 45, 275, 33, 120, 3600),
    definition(Spell::AbsorbAccuracy, "Absorb-ACC", 61, 242, 33, 120, 3600),
    definition(Spell::DrainII, "Drain II", 62, 246, 37, 180, 10800),
    definition(Spell::DreadSpikes, "Dread Spikes", 71, 277, 78, 180, 10800),
];

impl Spell {
    pub const EVERY: [Self; 11] = [
        Self::AbsorbStr,
        Self::AbsorbDex,
        Self::AbsorbVit,
        Self::AbsorbAgi,
        Self::AbsorbInt,
        Self::AbsorbMnd,
        Self::AbsorbChr,
        Self::AbsorbTp,
        Self::AbsorbAccuracy,
        Self::DrainII,
        Self::DreadSpikes,
    ];
    pub fn decode(id: u8) -> Result<Self, String> {
        Self::EVERY
            .into_iter()
            .find(|s| *s as u8 == id)
            .ok_or_else(|| "Unknown Dark Knight spell; preserve save".into())
    }
    fn index(self) -> usize {
        self as usize - 1
    }
    pub fn definition(self) -> &'static Definition {
        &DEFINITIONS[self.index()]
    }
    pub fn label(self) -> &'static str {
        self.definition().label
    }
    /// The spell's retail id.
    pub fn native(self) -> u16 {
        match self {
            Self::AbsorbStr => 266,
            Self::AbsorbDex => 267,
            Self::AbsorbVit => 268,
            Self::AbsorbAgi => 269,
            Self::AbsorbInt => 270,
            Self::AbsorbMnd => 271,
            Self::AbsorbChr => 272,
            Self::AbsorbTp => 275,
            Self::AbsorbAccuracy => 242,
            Self::DrainII => 246,
            Self::DreadSpikes => 277,
        }
    }
    pub fn scroll_id(self) -> u32 {
        40129 + u32::from(self as u8)
    }
    pub fn scroll_item(self) -> Item {
        match self {
            Self::AbsorbStr => Item::AbsorbStrScroll,
            Self::AbsorbDex => Item::AbsorbDexScroll,
            Self::AbsorbVit => Item::AbsorbVitScroll,
            Self::AbsorbAgi => Item::AbsorbAgiScroll,
            Self::AbsorbInt => Item::AbsorbIntScroll,
            Self::AbsorbMnd => Item::AbsorbMndScroll,
            Self::AbsorbChr => Item::AbsorbChrScroll,
            Self::AbsorbTp => Item::AbsorbTpScroll,
            Self::AbsorbAccuracy => Item::AbsorbAccuracyScroll,
            Self::DrainII => Item::DrainIIScroll,
            Self::DreadSpikes => Item::DreadSpikesScroll,
        }
    }
    pub fn stat(self) -> Option<Stat> {
        Stat::EVERY.into_iter().find(|stat| stat.spell() == self)
    }
    pub fn hostile(self) -> bool {
        self != Self::DreadSpikes
    }
    /// Authored bounded potency. Authority supplies actual remaining enemy
    /// resources and resistance, never assumes that this amount was available.
    pub fn potency(self, c: Career) -> u16 {
        let level = u16::from(level(c, false));
        match self {
            Self::AbsorbTp => 300,
            Self::DrainII => 80 + level * 2,
            Self::DreadSpikes => 0,
            _ => (5 + level / 5).min(20),
        }
    }
}

pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}

fn pet_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"DKM1:revision2:typed-pet-cast-and-single-transfer-v1".as_slice(),
            &identity().to_le_bytes(),
        ]
        .concat(),
    )
}

pub fn validate_definition() -> Result<(), String> {
    let rows = SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect::<Vec<_>>();
    if rows.first() != Some(&"FFXI_DARK_MAGIC 1")
        || rows.get(1) != Some(&"record DKM1 revision1 fixed128 separate-learned-spells")
    {
        return Err("Unknown Dark Knight magic definition".into());
    }
    let authored = rows
        .iter()
        .filter(|l| l.starts_with("spell "))
        .copied()
        .collect::<Vec<_>>();
    let expected = DEFINITIONS.map(|d| {
        format!(
            "spell {} {} {} {} {} {} {} {}",
            d.spell as u8,
            d.spell_id,
            d.level,
            d.mp,
            d.cast_ticks,
            d.recast_ticks,
            d.spell.scroll_id(),
            d.price
        )
    });
    if authored != expected.iter().map(String::as_str).collect::<Vec<_>>() {
        return Err("Dark Knight magic source and definitions disagree".into());
    }
    Ok(())
}

fn level(c: Career, main_only: bool) -> u8 {
    let Ok(rules) = crate::job_content::rules_for(c) else {
        return 0;
    };
    if c.main() == Some(Job::DarkKnight) {
        return c.progress(Job::DarkKnight, rules).map_or(0, |p| p.level);
    }
    if main_only {
        return 0;
    }
    c.support_level_for_selected(rules)
        .ok()
        .flatten()
        .filter(|(job, _)| *job == Job::DarkKnight)
        .map_or(0, |(_, level)| level)
}

pub fn eligible(c: Career, spell: Spell) -> bool {
    level(c, false) >= spell.definition().level
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CastContext {
    pub ready: bool,
    pub mana: u16,
    pub scene: u64,
    pub target: Option<u32>,
    pub sealed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cast {
    pub spell: Spell,
    pub target: Option<u32>,
    pub scene: u64,
    pub sealed: bool,
    pub remaining: u16,
}

/// Completion token bound to the still-paid pending release. Forging or replaying
/// a token fails unless its exact matching cast has just completed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Impact {
    pub spell: Spell,
    pub target: Option<u32>,
    pub scene: u64,
    pub sealed: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Resolution {
    pub landed: bool,
    /// A partial Absorb resist halves its authored duration; a full resist uses
    /// landed=false and never creates a transfer.
    pub partial_resist: bool,
    /// Actual available enemy stat/TP, or actual final Drain II HP damage.
    pub amount: u16,
    /// Missing HP against the unboosted maximum, before Drain II healing.
    pub missing_hp: u16,
    pub base_max_hp: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Landing {
    pub amount: u16,
    pub healing: u16,
    pub max_hp_bonus: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    learned: u16,
    recasts: [u16; 11],
    cast_spell: u8,
    cast_ticks: u16,
    cast_target: u32,
    cast_scene: u64,
    sealed: bool,
    released: bool,
    transfer_target: u32,
    transfer_scene: u64,
    amounts: [u8; 8],
    remaining: [u16; 8],
    drain_bonus: u16,
    drain_remaining: u16,
    dread_pool: u16,
    dread_ticks: u16,
    tp_scene: u64,
    tp_target: u32,
    enemy_tp: u16,
    transfer_pet_owner: u32,
    transfer_pet_generation: u32,
    cast_pet_generation: u32,
    /// MP owed for cancelled casts (`crate::mp_refund`).
    owed: crate::mp_refund::Amount,
}

impl State {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn learned(self, spell: Spell) -> bool {
        self.learned & (1 << spell.index()) != 0
    }
    pub fn recast(self, spell: Spell) -> u16 {
        self.recasts[spell.index()]
    }
    pub(crate) fn tempo_clear_recast(
        &mut self,
        spell: Spell,
        expected: u16,
    ) -> Result<bool, String> {
        self.validate_record()?;
        if self.recast(spell) != expected || self.cast().is_some_and(|cast| cast.spell == spell) {
            return Ok(false);
        }
        let mut next = *self;
        next.recasts[spell.index()] = 0;
        next.validate_record()?;
        *self = next;
        Ok(true)
    }
    pub fn cast(self) -> Option<Cast> {
        Spell::decode(self.cast_spell).ok().map(|spell| Cast {
            spell,
            target: (self.cast_target != 0).then_some(self.cast_target),
            scene: self.cast_scene,
            sealed: self.sealed,
            remaining: self.cast_ticks,
        })
    }
    /// Typed pet identity is independent of the old native-owner target field.
    pub fn cast_pet_target(self) -> Option<(u32, u32)> {
        (self.cast_pet_generation != 0).then_some((self.cast_target, self.cast_pet_generation))
    }
    pub fn transfer_pet_source(self) -> Option<(u64, u32, u32)> {
        (self.transfer_pet_generation != 0).then_some((
            self.transfer_scene,
            self.transfer_pet_owner,
            self.transfer_pet_generation,
        ))
    }
    pub fn stat_remaining(self, stat: Stat) -> u16 {
        self.remaining[stat as usize]
    }
    fn pet_extension(self) -> bool {
        self.cast_pet_generation != 0 || self.transfer_pet_generation != 0
    }
    pub fn begin_pet(
        &mut self,
        c: Career,
        spell: Spell,
        ctx: CastContext,
        owner: u32,
        generation: u32,
    ) -> bool {
        if owner == 0 || generation == 0 || !spell.hostile() || ctx.target != Some(owner) {
            return false;
        }
        let mut next = *self;
        if !next.begin(c, spell, ctx) {
            return false;
        }
        next.cast_pet_generation = generation;
        *self = next;
        true
    }
    /// Caller removes the purchased scroll only after true; main-job learning
    /// prevents a support job from acquiring permanent native-job knowledge.
    pub fn learn(&mut self, c: Career, spell: Spell) -> bool {
        if self.learned(spell) || level(c, true) < spell.definition().level {
            return false;
        }
        self.learned |= 1 << spell.index();
        true
    }
    /// The caller debits the definition's MP only after true. Every refusal is
    /// atomic, including missing/dead/remote targets represented by `ready=false`.
    pub fn begin(&mut self, c: Career, spell: Spell, ctx: CastContext) -> bool {
        let valid_target = if spell.hostile() {
            ctx.target.is_some_and(|t| t != 0)
        } else {
            ctx.target.is_none()
        };
        if !ctx.ready
            || ctx.scene == 0
            || !valid_target
            || ctx.sealed && (!spell.hostile() || level(c, true) < 75)
            || !eligible(c, spell)
            || !self.learned(spell)
            || ctx.mana < spell.definition().mp
            || self.cast().is_some()
            || self.recast(spell) > 0
        {
            return false;
        }
        self.cast_pet_generation = 0;
        self.cast_spell = spell as u8;
        self.cast_ticks = spell.definition().cast_ticks;
        self.cast_target = ctx.target.unwrap_or(0);
        self.cast_scene = ctx.scene;
        self.sealed = ctx.sealed;
        self.released = false;
        self.recasts[spell.index()] = spell.definition().recast_ticks;
        true
    }
    /// Fast Cast: the spell just begun starts as many ticks on as the percent
    /// takes off, so its clocks stay those of its definition.
    pub fn hurry(&mut self, percent: u32) {
        let Some(cast) = self.cast().filter(|_| !self.released) else {
            return;
        };
        let ahead = crate::real_magic::ahead(cast.remaining, percent);
        let recast = &mut self.recasts[cast.spell.index()];
        if cast.remaining > ahead && *recast > ahead {
            self.cast_ticks -= ahead;
            *recast -= ahead;
        }
    }
    /// The completed cast's recast starts
    /// (`crate::authority`'s `spell_recast_actions`).
    pub(crate) fn start_recast(&mut self, spell: Spell, left: u16) {
        self.recasts[spell.index()] = left.min(spell.definition().recast_ticks);
    }
    pub fn cancel(&mut self) -> bool {
        let changed = self.cast_spell != 0;
        if let Some(cast) = self.cast().filter(|_| !self.released) {
            self.owed.add(cast.spell.definition().mp);
            self.recasts[cast.spell.index()] = 0;
        }
        self.cast_pet_generation = 0;
        self.cast_spell = 0;
        self.cast_ticks = 0;
        self.cast_target = 0;
        self.cast_scene = 0;
        self.sealed = false;
        self.released = false;
        changed
    }
    /// The MP set aside for the cast in progress (`crate::mp_refund`).
    pub(crate) fn set_aside(&self) -> u16 {
        self.cast()
            .filter(|_| !self.released)
            .map_or(0, |cast| cast.spell.definition().mp)
    }
    pub(crate) fn take_owed(&mut self) -> u16 {
        self.owed.take()
    }
    pub fn clear_transfers(&mut self) {
        self.transfer_pet_owner = 0;
        self.transfer_pet_generation = 0;
        self.transfer_target = 0;
        self.transfer_scene = 0;
        self.amounts = [0; 8];
        self.remaining = [0; 8];
    }
    pub fn leave_area(&mut self) {
        self.cancel();
        self.clear_transfers();
        self.clear_enemy_tp();
    }
    pub fn enemy_tp_source(self) -> Option<(u64, u32)> {
        (self.enemy_tp > 0).then_some((self.tp_scene, self.tp_target))
    }
    pub fn enemy_tp(self, scene: u64, target: u32) -> u16 {
        if self.tp_scene == scene && self.tp_target == target {
            self.enemy_tp
        } else {
            0
        }
    }
    /// Authored one-source pool: authority records only actual landed damage
    /// (60 TP received or100 TP dealt). Switching source drops the former pool.
    pub fn record_enemy_tp(&mut self, scene: u64, target: u32, amount: u16) {
        if scene == 0 || target == 0 || amount == 0 {
            return;
        }
        if self.tp_scene != scene || self.tp_target != target {
            self.clear_enemy_tp();
        }
        self.tp_scene = scene;
        self.tp_target = target;
        self.enemy_tp = self
            .enemy_tp
            .saturating_add(amount)
            .min(crate::tactical::MAX_TP);
    }
    pub fn clear_enemy_tp(&mut self) {
        self.tp_scene = 0;
        self.tp_target = 0;
        self.enemy_tp = 0;
    }
    /// Existing scripted enemy WS timing is retained; an actual WS spends this
    /// pool when present and never fabricates TP to satisfy its script.
    pub fn spend_enemy_tp(&mut self, scene: u64, target: u32) -> u16 {
        let amount = self.enemy_tp(scene, target);
        if amount > 0 {
            self.clear_enemy_tp();
        }
        amount
    }
    /// Job changes/level loss and KO remove effects and pending casts, retaining
    /// knowledge and every paid recast. Travel uses `leave_area` separately.
    pub fn reconcile(&mut self, c: Career, alive: bool) {
        if !alive || level(c, false) == 0 {
            self.clear_enemy_tp();
        }
        if self.cast().is_some_and(|cast| {
            !alive || !eligible(c, cast.spell) || cast.sealed && level(c, true) < 75
        }) {
            self.cancel();
        }
        for stat in Stat::EVERY {
            if !alive || !eligible(c, stat.spell()) {
                self.amounts[stat as usize] = 0;
                self.remaining[stat as usize] = 0;
            }
        }
        if self.remaining.iter().all(|n| *n == 0) {
            self.clear_transfers();
        }
        if !alive || !eligible(c, Spell::DrainII) {
            self.drain_bonus = 0;
            self.drain_remaining = 0;
        }
        if !alive || !eligible(c, Spell::DreadSpikes) {
            self.dread_pool = 0;
            self.dread_ticks = 0;
        }
    }
    /// Pauses freeze all clocks. A stale unconsumed release is discarded on the
    /// next active tick; it can never emit a second impact after Continue.
    pub fn tick(&mut self, c: Career, alive: bool, paused: bool) -> Option<Impact> {
        self.tick_with_clock(c, alive, paused, true)
    }
    pub fn tick_with_clock(
        &mut self,
        c: Career,
        alive: bool,
        paused: bool,
        spell_clock: bool,
    ) -> Option<Impact> {
        self.reconcile(c, alive);
        if paused {
            return None;
        }
        if self.released {
            self.cancel();
        }
        if spell_clock {
            for n in &mut self.recasts {
                *n = n.saturating_sub(1);
            }
        }
        for stat in Stat::EVERY {
            let i = stat as usize;
            self.remaining[i] = self.remaining[i].saturating_sub(1);
            if self.remaining[i] == 0 {
                self.amounts[i] = 0;
            }
        }
        if self.remaining.iter().all(|n| *n == 0) {
            self.clear_transfers();
        }
        self.drain_remaining = self.drain_remaining.saturating_sub(1);
        if self.drain_remaining == 0 {
            self.drain_bonus = 0;
        }
        self.dread_ticks = self.dread_ticks.saturating_sub(1);
        if self.dread_ticks == 0 {
            self.dread_pool = 0;
        }
        let cast = self.cast()?;
        if !spell_clock {
            return None;
        }
        self.cast_ticks = self.cast_ticks.saturating_sub(1);
        if self.cast_ticks != 0 {
            return None;
        }
        self.released = true;
        Some(Impact {
            spell: cast.spell,
            target: cast.target,
            scene: cast.scene,
            sealed: cast.sealed,
        })
    }
    /// A live authority result consumes this release on success, miss, immunity,
    /// target disappearance or zero available resource. Duplicate delivery is inert.
    pub fn resolve(
        &mut self,
        impact: Impact,
        c: Career,
        resolution: Resolution,
    ) -> Option<Landing> {
        self.resolve_inner(impact, c, resolution, None)
    }
    /// Resolve an actual native Absorb-TP release against the caller's canonical
    /// pool. The caller must stage this result with that pool's exact debit and
    /// player credit before publication. Resolution.amount already incorporates
    /// actual resistance and player room, as in the original authority path.
    /// This never borrows a PET identity or reads/debits the old numeric mirror.
    pub fn resolve_with_native_tp(
        &mut self,
        impact: Impact,
        c: Career,
        resolution: Resolution,
        available: u16,
    ) -> Option<Landing> {
        if impact.spell != Spell::AbsorbTp
            || self.cast_pet_target().is_some()
            || available > crate::tactical::MAX_TP
        {
            return None;
        }
        self.resolve_inner(impact, c, resolution, Some(available))
    }
    /// Atomically consume a paid native Absorb-TP release and debit its actual
    /// canonical Book row. The outer authority still stages the returned player
    /// credit together with this pair; it supplies the existing resisted request
    /// after limiting it to actual player TP room.
    pub fn resolve_native_tp(
        &mut self,
        book: &mut crate::native_tp::Book,
        context: crate::native_tp::Context<'_>,
        impact: Impact,
        c: Career,
        resolution: Resolution,
    ) -> Result<Option<Landing>, String> {
        if impact.spell != Spell::AbsorbTp || self.cast_pet_target().is_some() {
            return Ok(None);
        }
        if impact.scene != context.world.0 {
            return Err("Native Absorb-TP belongs to another world".into());
        }
        book.validate(context)?;
        let target = impact.target.ok_or("Native Absorb-TP lacks a target")?;
        let available = book
            .amount(target)
            .ok_or("Native Absorb-TP lacks its owned TP row")?;
        let mut next_magic = *self;
        let mut next_book = book.clone();
        let Some(landing) = next_magic.resolve_with_native_tp(impact, c, resolution, available)
        else {
            return Ok(None);
        };
        let taken = next_book.drain(context, target, landing.amount)?;
        if taken != landing.amount {
            return Err("Native Absorb-TP debit differs from its paid resolution".into());
        }
        *self = next_magic;
        *book = next_book;
        Ok(Some(landing))
    }
    /// Worn gear's longer Absorb, just landed.
    pub fn lengthen_absorb(&mut self, stat: Stat, ticks: u16) {
        let left = &mut self.remaining[stat as usize];
        if *left > 0 {
            *left = (*left + ticks).min(ABSORB_DURATION + crate::gear_mods::LONGEST_ABSORB);
        }
    }
    fn resolve_inner(
        &mut self,
        impact: Impact,
        c: Career,
        resolution: Resolution,
        native_tp: Option<u16>,
    ) -> Option<Landing> {
        let cast = self.cast()?;
        if !self.released
            || cast.remaining != 0
            || cast.spell != impact.spell
            || cast.target != impact.target
            || cast.scene != impact.scene
            || cast.sealed != impact.sealed
        {
            return None;
        }
        let pet_source = self.cast_pet_target();
        self.cancel();
        if !resolution.landed || !eligible(c, impact.spell) {
            return Some(Landing::default());
        }
        if let Some(stat) = impact.spell.stat() {
            let amount = resolution.amount.min(impact.spell.potency(c));
            if amount == 0 {
                return Some(Landing::default());
            }
            if self.transfer_target != impact.target.unwrap_or(0)
                || self.transfer_scene != impact.scene
                || self
                    .transfer_pet_source()
                    .map(|(_, owner, generation)| (owner, generation))
                    != pet_source
            {
                self.clear_transfers();
            }
            self.transfer_pet_owner = pet_source.map_or(0, |p| p.0);
            self.transfer_pet_generation = pet_source.map_or(0, |p| p.1);
            self.transfer_target = impact.target.unwrap_or(0);
            self.transfer_scene = impact.scene;
            self.amounts[stat as usize] = amount as u8;
            self.remaining[stat as usize] =
                ABSORB_DURATION / if resolution.partial_resist { 2 } else { 1 };
            return Some(Landing {
                amount,
                ..Default::default()
            });
        }
        match impact.spell {
            Spell::AbsorbTp => {
                let requested = resolution.amount.min(impact.spell.potency(c));
                let amount = if let Some(available) = native_tp {
                    requested.min(available)
                } else if pet_source.is_some() {
                    // Authority supplies actual pet TP; the owner's private pool
                    // is neither read nor debited for a typed pet impact.
                    requested
                } else {
                    let amount =
                        requested.min(self.enemy_tp(impact.scene, impact.target.unwrap_or(0)));
                    self.enemy_tp -= amount;
                    if self.enemy_tp == 0 {
                        self.clear_enemy_tp();
                    }
                    amount
                };
                Some(Landing {
                    amount,
                    ..Default::default()
                })
            }
            Spell::DrainII => {
                let amount = resolution.amount;
                self.drain_bonus = amount
                    .saturating_sub(resolution.missing_hp)
                    .min(resolution.base_max_hp / 2);
                self.drain_remaining = if self.drain_bonus > 0 {
                    DRAIN_DURATION
                } else {
                    0
                };
                Some(Landing {
                    amount,
                    healing: amount.min(resolution.missing_hp.saturating_add(self.drain_bonus)),
                    max_hp_bonus: self.drain_bonus,
                })
            }
            Spell::DreadSpikes => {
                self.dread_pool = resolution.base_max_hp / 2;
                self.dread_ticks = if self.dread_pool > 0 {
                    DREAD_DURATION
                } else {
                    0
                };
                Some(Landing::default())
            }
            _ => None,
        }
    }
    pub fn stat_bonus(self, stat: Stat) -> u16 {
        u16::from(self.amounts[stat as usize])
    }
    pub fn transfer_source(self) -> Option<(u64, u32)> {
        (self.transfer_target != 0 && self.transfer_pet_generation == 0)
            .then_some((self.transfer_scene, self.transfer_target))
    }
    pub fn validate_scene(self, scene: u64) -> Result<(), String> {
        if self
            .transfer_pet_source()
            .is_some_and(|(source, _, _)| source != scene)
            || self.cast().is_some_and(|cast| cast.scene != scene)
            || self
                .transfer_source()
                .is_some_and(|(source, _)| source != scene)
            || self
                .enemy_tp_source()
                .is_some_and(|(source, _)| source != scene)
        {
            return Err("Dark magic source is bound to another area".into());
        }
        Ok(())
    }
    pub fn stat_penalty(self, scene: u64, target: u32, stat: Stat) -> u16 {
        if self.transfer_pet_generation == 0
            && self.transfer_scene == scene
            && self.transfer_target == target
            && target != 0
        {
            self.stat_bonus(stat)
        } else {
            0
        }
    }
    pub fn max_hp_bonus(self) -> u16 {
        self.drain_bonus
    }
    pub fn drain_remaining(self) -> u16 {
        self.drain_remaining
    }
    pub fn dread_remaining(self) -> u16 {
        self.dread_ticks
    }
    pub fn dread_pool(self) -> u16 {
        self.dread_pool
    }
    /// Call after incoming damage: lethal attacks cannot resurrect the caster.
    /// Authority damages the real living source and heals the returned amount.
    pub fn claim_dread(
        &mut self,
        incoming: u16,
        enemy_hp: u16,
        enemy_undead: bool,
        player_alive: bool,
    ) -> u16 {
        if !player_alive || enemy_undead || self.dread_ticks == 0 {
            return 0;
        }
        let amount = incoming.min(enemy_hp).min(self.dread_pool);
        self.dread_pool -= amount;
        if self.dread_pool == 0 {
            self.dread_ticks = 0;
        }
        amount
    }
    pub fn validate(self, c: Career) -> Result<(), String> {
        self.validate_context(c, true)
    }
    pub fn validate_context(self, c: Career, alive: bool) -> Result<(), String> {
        self.validate_record()?;
        if self.cast().is_some_and(|cast| {
            !alive || !eligible(c, cast.spell) || cast.sealed && level(c, true) < 75
        }) || self.enemy_tp > 0 && (!alive || level(c, false) == 0)
            || Stat::EVERY
                .into_iter()
                .any(|stat| self.stat_bonus(stat) > 0 && (!alive || !eligible(c, stat.spell())))
            || self.drain_bonus > 0 && (!alive || !eligible(c, Spell::DrainII))
            || self.dread_ticks > 0 && (!alive || !eligible(c, Spell::DreadSpikes))
        {
            return Err("Dark magic effect lacks its living eligible caster".into());
        }
        Ok(())
    }
    fn validate_record(self) -> Result<(), String> {
        if self.enemy_tp > crate::tactical::MAX_TP
            || (self.enemy_tp > 0) != (self.tp_scene != 0 && self.tp_target != 0)
            || self.enemy_tp == 0 && (self.tp_scene != 0 || self.tp_target != 0)
        {
            return Err("Invalid source-bound enemy tactical points".into());
        }
        if self.learned & !0x07ff != 0 {
            return Err("Unknown dark magic knowledge".into());
        }
        for spell in Spell::EVERY {
            if self.recast(spell) > spell.definition().recast_ticks
                || self.recast(spell) > 0 && !self.learned(spell)
            {
                return Err("Invalid paid dark magic recast".into());
            }
        }
        if let Some(cast) = self.cast() {
            let d = cast.spell.definition();
            if !self.learned(cast.spell)
                || cast.scene == 0
                || cast.spell.hostile() != cast.target.is_some()
                || cast.sealed && !cast.spell.hostile()
                || cast.remaining > d.cast_ticks
                || self.released != (cast.remaining == 0)
                || self.recast(cast.spell) != d.recast_ticks - (d.cast_ticks - cast.remaining)
            {
                return Err("Invalid paid dark magic cast".into());
            }
        } else if self.cast_spell != 0
            || self.cast_ticks != 0
            || self.cast_target != 0
            || self.cast_scene != 0
            || self.sealed
            || self.released
        {
            return Err("Invalid empty dark magic cast".into());
        }
        if self.cast_pet_generation != 0
            && self
                .cast()
                .is_none_or(|cast| !cast.spell.hostile() || cast.target.is_none())
        {
            return Err("Invalid typed pet dark cast".into());
        }
        let transfers = self.remaining.iter().any(|n| *n > 0);
        if (self.transfer_pet_owner != 0) != (self.transfer_pet_generation != 0)
            || self.transfer_pet_generation != 0
                && (!transfers || self.transfer_pet_owner != self.transfer_target)
        {
            return Err("Invalid typed pet dark transfer".into());
        }
        if transfers != (self.transfer_target != 0 && self.transfer_scene != 0)
            || !transfers && (self.transfer_target != 0 || self.transfer_scene != 0)
        {
            return Err("Invalid dark magic transfer source".into());
        }
        for stat in Stat::EVERY {
            let i = stat as usize;
            if self.remaining[i] > ABSORB_DURATION + crate::gear_mods::LONGEST_ABSORB
                || self.amounts[i] > 20
                || (self.remaining[i] > 0) != (self.amounts[i] > 0)
                || self.remaining[i] > 0 && !self.learned(stat.spell())
            {
                return Err("Invalid dark magic stat transfer".into());
            }
        }
        if self.drain_remaining > DRAIN_DURATION
            || self.drain_bonus > u16::MAX / 2
            || (self.drain_remaining > 0) != (self.drain_bonus > 0)
            || self.drain_remaining > 0 && !self.learned(Spell::DrainII)
            || self.dread_ticks > DREAD_DURATION
            || self.dread_pool > u16::MAX / 2
            || (self.dread_ticks > 0) != (self.dread_pool > 0)
            || self.dread_ticks > 0 && !self.learned(Spell::DreadSpikes)
        {
            return Err("Invalid dark magic defensive effect".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        if !self.used() {
            return [0; RECORD_SIZE];
        }
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(b"DKM1");
        b[4..8].copy_from_slice(&(if self.pet_extension() { 2u32 } else { 1u32 }).to_le_bytes());
        b[8..16].copy_from_slice(
            &(if self.pet_extension() {
                pet_identity()
            } else {
                identity()
            })
            .to_le_bytes(),
        );
        b[16..18].copy_from_slice(&self.learned.to_le_bytes());
        b[18] = self.cast_spell;
        b[19] = u8::from(self.sealed);
        b[20..22].copy_from_slice(&self.cast_ticks.to_le_bytes());
        b[22] = u8::from(self.released);
        b[24..28].copy_from_slice(&self.cast_target.to_le_bytes());
        b[28..36].copy_from_slice(&self.cast_scene.to_le_bytes());
        for (i, n) in self.recasts.into_iter().enumerate() {
            b[36 + i * 2..38 + i * 2].copy_from_slice(&n.to_le_bytes());
        }
        b[58..62].copy_from_slice(&self.transfer_target.to_le_bytes());
        b[62..70].copy_from_slice(&self.transfer_scene.to_le_bytes());
        for (i, n) in self.remaining.into_iter().enumerate() {
            b[70 + i * 2..72 + i * 2].copy_from_slice(&n.to_le_bytes());
        }
        b[86..94].copy_from_slice(&self.amounts);
        b[94..96].copy_from_slice(&self.drain_bonus.to_le_bytes());
        b[96..98].copy_from_slice(&self.drain_remaining.to_le_bytes());
        b[98..100].copy_from_slice(&self.dread_pool.to_le_bytes());
        b[100..102].copy_from_slice(&self.dread_ticks.to_le_bytes());
        b[102..110].copy_from_slice(&self.tp_scene.to_le_bytes());
        b[110..114].copy_from_slice(&self.tp_target.to_le_bytes());
        b[114..116].copy_from_slice(&self.enemy_tp.to_le_bytes());
        b[116..120].copy_from_slice(&self.transfer_pet_owner.to_le_bytes());
        b[120..124].copy_from_slice(&self.transfer_pet_generation.to_le_bytes());
        b[124..128].copy_from_slice(&self.cast_pet_generation.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid Dark Knight magic record extent".into());
        }
        if b.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"DKM1"
            || !((b[4..8] == 1u32.to_le_bytes()
                && b[8..16] == identity().to_le_bytes()
                && b[116..].iter().all(|n| *n == 0))
                || (b[4..8] == 2u32.to_le_bytes() && b[8..16] == pet_identity().to_le_bytes()))
            || b[19] > 1
            || b[22] > 1
            || b[23] != 0
        {
            return Err("Unknown Dark Knight magic record; preserve save".into());
        }
        let word = |i| u16::from_le_bytes([b[i], b[i + 1]]);
        let s = Self {
            owed: Default::default(),
            learned: word(16),
            cast_spell: b[18],
            sealed: b[19] != 0,
            cast_ticks: word(20),
            released: b[22] != 0,
            cast_target: u32::from_le_bytes(b[24..28].try_into().unwrap()),
            cast_scene: u64::from_le_bytes(b[28..36].try_into().unwrap()),
            recasts: std::array::from_fn(|i| word(36 + i * 2)),
            transfer_target: u32::from_le_bytes(b[58..62].try_into().unwrap()),
            transfer_scene: u64::from_le_bytes(b[62..70].try_into().unwrap()),
            remaining: std::array::from_fn(|i| word(70 + i * 2)),
            amounts: b[86..94].try_into().unwrap(),
            drain_bonus: word(94),
            drain_remaining: word(96),
            dread_pool: word(98),
            dread_ticks: word(100),
            tp_scene: u64::from_le_bytes(b[102..110].try_into().unwrap()),
            tp_target: u32::from_le_bytes(b[110..114].try_into().unwrap()),
            enemy_tp: word(114),
            transfer_pet_owner: u32::from_le_bytes(b[116..120].try_into().unwrap()),
            transfer_pet_generation: u32::from_le_bytes(b[120..124].try_into().unwrap()),
            cast_pet_generation: u32::from_le_bytes(b[124..128].try_into().unwrap()),
        };
        s.validate_record()?;
        if s.encode() != b {
            return Err("Noncanonical Dark Knight magic record".into());
        }
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn career(job: Job, level: u8) -> Career {
        let mut c =
            Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
        if level > 50 {
            c.unlock_first_limit_break().unwrap();
            c.unlock_mountains().unwrap();
            c.unlock_crests().unwrap();
            c.unlock_clouds().unwrap();
            c.unlock_stars().unwrap();
        }
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c
    }
    fn context(spell: Spell, target: u32) -> CastContext {
        CastContext {
            ready: true,
            mana: 1000,
            scene: 99,
            target: spell.hostile().then_some(target),
            sealed: false,
        }
    }
    fn complete(s: &mut State, c: Career, spell: Spell, target: u32) -> Impact {
        assert!(s.begin(c, spell, context(spell, target)));
        for _ in 1..spell.definition().cast_ticks {
            assert_eq!(s.tick(c, true, false), None);
        }
        s.tick(c, true, false).unwrap()
    }
    #[test]
    fn dark_magic_catalog_preserves_the_frozen_spell_namespace() {
        validate_definition().unwrap();
        assert_eq!(crate::spellbook::SPELL_SLOT_COUNT, 208);
        assert_eq!(Spell::EVERY.len(), 11);
        for spell in Spell::EVERY {
            assert_eq!(Spell::decode(spell as u8).unwrap(), spell);
            assert_eq!(spell.scroll_id(), spell.scroll_item() as u32);
            assert!(crate::spellbook::Spell::decode(spell.definition().spell_id).is_err());
        }
        assert!(Spell::decode(0).is_err());
        assert!(Spell::decode(12).is_err());
        assert_eq!(Spell::AbsorbTp.definition().cast_ticks, 120);
        assert_eq!(Spell::AbsorbAccuracy.definition().level, 61);
        assert_eq!(Spell::DrainII.definition().level, 62);
        assert_eq!(Spell::DreadSpikes.definition().level, 71);
    }
    #[test]
    fn dark_magic_default_and_invalid_targets_grant_no_knowledge_or_free_casts() {
        let c = career(Job::DarkKnight, 75);
        let mut s = State::default();
        assert!(!s.used());
        assert_eq!(s.encode(), [0; RECORD_SIZE]);
        assert!(!s.begin(c, Spell::AbsorbMnd, context(Spell::AbsorbMnd, 4)));
        assert!(s.learn(c, Spell::AbsorbMnd));
        let before = s;
        for ctx in [
            CastContext {
                ready: false,
                ..context(Spell::AbsorbMnd, 4)
            },
            CastContext {
                target: None,
                ..context(Spell::AbsorbMnd, 4)
            },
            context(Spell::AbsorbMnd, 0),
            CastContext {
                scene: 0,
                ..context(Spell::AbsorbMnd, 4)
            },
            CastContext {
                mana: 32,
                ..context(Spell::AbsorbMnd, 4)
            },
        ] {
            assert!(!s.begin(c, Spell::AbsorbMnd, ctx));
            assert_eq!(s, before);
        }
        let forged = Impact {
            spell: Spell::AbsorbMnd,
            target: Some(4),
            scene: 99,
            sealed: false,
        };
        assert_eq!(
            s.resolve(
                forged,
                c,
                Resolution {
                    landed: true,
                    amount: 100,
                    ..Default::default()
                }
            ),
            None
        );
        assert_eq!(s, before);
        assert!(s.learn(c, Spell::DreadSpikes));
        let before = s;
        assert!(!s.begin(
            c,
            Spell::DreadSpikes,
            CastContext {
                target: Some(4),
                ..context(Spell::DreadSpikes, 4)
            }
        ));
        assert_eq!(s, before);
    }
    #[test]
    fn dark_magic_main_learning_and_native_effective_support_limits() {
        let low = career(Job::DarkKnight, 30);
        let high = career(Job::DarkKnight, 75);
        let mut s = State::default();
        assert!(!s.learn(low, Spell::AbsorbMnd));
        assert!(s.learn(high, Spell::AbsorbMnd));
        assert!(!s.learn(high, Spell::AbsorbMnd));
        let mut c = high;
        assert!(c.accept_elder_memories().unwrap());
        let mut bag = crate::inventory::Bag::default();
        for item in crate::support_job::ITEMS {
            assert!(bag.add(item, 1));
            assert_eq!(c.trade_elder_memories(&mut bag), Some(item));
        }
        assert!(c.observe_support_zone());
        let ctx = crate::jobs::ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..Default::default()
        };
        let rules = crate::job_content::rules_for(c).unwrap();
        assert!(c.change_main(Job::Warrior, ctx, rules).unwrap());
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(75)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        assert!(c.select_support(Some(Job::DarkKnight), ctx).unwrap());
        for spell in [
            Spell::AbsorbMnd,
            Spell::AbsorbChr,
            Spell::AbsorbVit,
            Spell::AbsorbAgi,
            Spell::AbsorbInt,
            Spell::AbsorbDex,
            Spell::AbsorbStr,
            Spell::AbsorbTp,
            Spell::DrainII,
            Spell::DreadSpikes,
        ] {
            assert!(eligible(c, spell));
        }
        assert!(!s.learn(c, Spell::AbsorbChr));
        assert!(s.begin(c, Spell::AbsorbMnd, context(Spell::AbsorbMnd, 4)));
        assert!(!eligible(career(Job::BlackMage, 75), Spell::AbsorbMnd));
    }
    #[test]
    fn dark_magic_paid_cast_pause_interruption_and_release_are_once_only() {
        let c = career(Job::DarkKnight, 75);
        let mut s = State::default();
        assert!(s.learn(c, Spell::AbsorbMnd));
        assert!(s.begin(
            c,
            Spell::AbsorbMnd,
            CastContext {
                sealed: true,
                ..context(Spell::AbsorbMnd, 4)
            }
        ));
        let paid = s;
        assert_eq!(s.tick(c, true, true), None);
        assert_eq!(s, paid);
        assert!(s.cancel());
        assert_eq!(s.recast(Spell::AbsorbMnd), 0, "ready again");
        let impact = complete(&mut s, c, Spell::AbsorbMnd, 4);
        s.validate(c).unwrap();
        let mut wrong = impact;
        wrong.target = Some(5);
        assert_eq!(
            s.resolve(
                wrong,
                c,
                Resolution {
                    landed: true,
                    amount: 99,
                    ..Default::default()
                }
            ),
            None
        );
        assert_eq!(
            s.resolve(
                impact,
                c,
                Resolution {
                    landed: true,
                    amount: 99,
                    ..Default::default()
                }
            )
            .unwrap()
            .amount,
            20
        );
        assert_eq!(
            s.resolve(
                impact,
                c,
                Resolution {
                    landed: true,
                    amount: 99,
                    ..Default::default()
                }
            ),
            None
        );
        assert_eq!(s.stat_bonus(Stat::Mind), 20);
        assert_eq!(s.stat_penalty(99, 4, Stat::Mind), 20);
        assert_eq!(s.stat_penalty(100, 4, Stat::Mind), 0);
        assert_eq!(s.stat_penalty(99, 5, Stat::Mind), 0);
        assert_eq!(s.transfer_source(), Some((99, 4)));
        assert!(s.validate_scene(100).is_err());
        s.validate_scene(99).unwrap();
        s.leave_area();
        assert_eq!(s.stat_bonus(Stat::Mind), 0);
        assert_eq!(s.recast(Spell::AbsorbMnd), 3480);
        let mut restored = State::decode(&paid.encode()).unwrap();
        assert_eq!(restored, paid);
        restored.reconcile(c, false);
        assert_eq!(restored.cast(), None);
        assert_eq!(restored.recast(Spell::AbsorbMnd), 0);
    }
    #[test]
    fn dark_magic_transfers_require_actual_resources_partial_resists_expire_and_sources_replace() {
        let c = career(Job::DarkKnight, 75);
        let mut s = State::default();
        for spell in [Spell::AbsorbMnd, Spell::AbsorbChr, Spell::AbsorbTp] {
            assert!(s.learn(c, spell));
        }
        let impact = complete(&mut s, c, Spell::AbsorbMnd, 4);
        s.resolve(
            impact,
            c,
            Resolution {
                landed: true,
                amount: 8,
                partial_resist: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(s.stat_bonus(Stat::Mind), 8);
        let impact = complete(&mut s, c, Spell::AbsorbChr, 5);
        s.resolve(
            impact,
            c,
            Resolution {
                landed: true,
                amount: 9,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(s.stat_bonus(Stat::Mind), 0);
        assert_eq!(s.stat_bonus(Stat::Charisma), 9);
        let impact = complete(&mut s, c, Spell::AbsorbTp, 5);
        s.record_enemy_tp(99, 5, 25);
        assert_eq!(
            s.resolve(
                impact,
                c,
                Resolution {
                    landed: true,
                    amount: 17,
                    ..Default::default()
                }
            )
            .unwrap()
            .amount,
            17
        );
        assert_eq!(s.enemy_tp(99, 5), 8);
        for _ in 0..ABSORB_DURATION {
            s.tick(c, true, false);
        }
        assert_eq!(s.stat_bonus(Stat::Charisma), 0);
        s.validate(c).unwrap();
        let impact = complete(&mut s, c, Spell::AbsorbMnd, 4);
        s.resolve(
            impact,
            c,
            Resolution {
                landed: true,
                amount: 8,
                partial_resist: true,
                ..Default::default()
            },
        )
        .unwrap();
        for _ in 0..ABSORB_DURATION / 2 {
            s.tick(c, true, false);
        }
        assert_eq!(s.stat_bonus(Stat::Mind), 0);
    }
    #[test]
    fn dark_magic_enemy_tp_only_records_actual_source_and_never_fabricates_or_duplicates() {
        let c = career(Job::DarkKnight, 75);
        let mut s = State::default();
        assert!(s.learn(c, Spell::AbsorbTp));
        let impact = complete(&mut s, c, Spell::AbsorbTp, 4);
        assert_eq!(
            s.resolve(
                impact,
                c,
                Resolution {
                    landed: true,
                    amount: 3000,
                    ..Default::default()
                }
            )
            .unwrap()
            .amount,
            0
        );
        s.record_enemy_tp(99, 4, 100);
        s.record_enemy_tp(99, 4, 60);
        assert_eq!(s.enemy_tp(99, 4), 160);
        s.record_enemy_tp(99, 5, 0);
        assert_eq!(s.enemy_tp(99, 4), 160);
        s.record_enemy_tp(99, 5, 60);
        assert_eq!(s.enemy_tp(99, 4), 0);
        assert_eq!(s.enemy_tp(99, 5), 60);
        s.record_enemy_tp(99, 5, 6000);
        assert_eq!(s.enemy_tp(99, 5), 3000);
        assert_eq!(State::decode(&s.encode()).unwrap(), s);
        assert_eq!(s.spend_enemy_tp(100, 5), 0);
        assert_eq!(s.enemy_tp(99, 5), 3000);
        assert_eq!(s.spend_enemy_tp(99, 5), 3000);
        assert_eq!(s.spend_enemy_tp(99, 5), 0);
        s.record_enemy_tp(99, 4, 60);
        s.leave_area();
        assert_eq!(s.enemy_tp_source(), None);
    }
    #[test]
    fn dark_magic_drain_ii_and_dread_have_finite_paid_effects_without_undead_or_lethal_revival() {
        let c = career(Job::DarkKnight, 75);
        let mut s = State::default();
        assert!(s.learn(c, Spell::DrainII));
        assert!(s.learn(c, Spell::DreadSpikes));
        let impact = complete(&mut s, c, Spell::DrainII, 4);
        let landing = s
            .resolve(
                impact,
                c,
                Resolution {
                    landed: true,
                    amount: 150,
                    missing_hp: 20,
                    base_max_hp: 200,
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(
            landing,
            Landing {
                amount: 150,
                healing: 120,
                max_hp_bonus: 100
            }
        );
        let impact = complete(&mut s, c, Spell::DreadSpikes, 0);
        s.resolve(
            impact,
            c,
            Resolution {
                landed: true,
                base_max_hp: 200,
                ..Default::default()
            },
        )
        .unwrap();
        s.leave_area();
        assert_eq!(s.max_hp_bonus(), 100);
        assert_eq!(s.dread_pool(), 100);
        assert_eq!(s.claim_dread(80, 500, true, true), 0);
        assert_eq!(s.claim_dread(80, 500, false, false), 0);
        assert_eq!(s.claim_dread(80, 30, false, true), 30);
        assert_eq!(s.claim_dread(80, 500, false, true), 70);
        assert_eq!(s.claim_dread(80, 500, false, true), 0);
        s.reconcile(career(Job::Warrior, 75), true);
        assert_eq!(s.max_hp_bonus(), 0);
        assert!(s.recast(Spell::DrainII) > 0);
        s.validate_context(c, false).unwrap();
    }
    #[test]
    fn dark_magic_codec_rejects_unknown_reserved_unpaid_and_unbound_records() {
        let c = career(Job::DarkKnight, 75);
        let mut s = State::default();
        assert!(s.learn(c, Spell::AbsorbMnd));
        let impact = complete(&mut s, c, Spell::AbsorbMnd, 4);
        assert_eq!(State::decode(&s.encode()).unwrap(), s);
        s.resolve(
            impact,
            c,
            Resolution {
                landed: true,
                amount: 10,
                ..Default::default()
            },
        )
        .unwrap();
        let bytes = s.encode();
        assert_eq!(State::decode(&bytes).unwrap(), s);
        for offset in [0, 4, 8, 23, 102, 127] {
            let mut bad = bytes;
            bad[offset] ^= 1;
            assert!(State::decode(&bad).is_err(), "offset {offset}");
        }
        let mut bad = bytes;
        bad[16..18].copy_from_slice(&0u16.to_le_bytes());
        assert!(State::decode(&bad).is_err());
        let mut bad = bytes;
        bad[58..62].fill(0);
        assert!(State::decode(&bad).is_err());
        let mut bad = bytes;
        bad[86 + Stat::Mind as usize] = 21;
        assert!(State::decode(&bad).is_err());
        assert!(State::decode(&bytes[..127]).is_err());
        assert_eq!(State::decode(&[0; RECORD_SIZE]).unwrap(), State::default());
        let mut stale = State::default();
        assert!(stale.learn(c, Spell::AbsorbMnd));
        let _impact = complete(&mut stale, c, Spell::AbsorbMnd, 4);
        let mut stale = State::decode(&stale.encode()).unwrap();
        assert_eq!(stale.tick(c, true, false), None);
        assert_eq!(stale.stat_bonus(Stat::Mind), 0);
    }

    #[test]
    fn dark_magic_sealed_cast_requires_native_main75_and_a_hostile_resistance_roll() {
        let low = career(Job::DarkKnight, 31);
        let high = career(Job::DarkKnight, 75);
        let spell = Spell::AbsorbMnd;
        let sealed = CastContext {
            sealed: true,
            ..context(spell, 4)
        };
        let mut state = State::default();
        assert!(state.learn(low, spell));
        let before = state;
        assert!(!state.begin(low, spell, sealed));
        assert_eq!(state, before, "refused sealed cast spends no timer");
        assert!(state.begin(low, spell, context(spell, 4)));
        let mut forged = state.encode();
        forged[19] = 1;
        let forged = State::decode(&forged).unwrap();
        assert!(forged.validate_context(low, true).is_err());
        let mut reconciled = forged;
        reconciled.reconcile(low, true);
        assert_eq!(reconciled.cast(), None);
        assert_eq!(reconciled.recast(spell), 0);

        let mut high_state = before;
        assert!(high_state.begin(high, spell, sealed));
        let high_state = State::decode(&high_state.encode()).unwrap();
        high_state.validate_context(high, true).unwrap();
        assert!(high_state.cast().unwrap().sealed);

        let mut self_state = State::default();
        assert!(self_state.learn(high, Spell::DreadSpikes));
        let before = self_state;
        assert!(!self_state.begin(
            high,
            Spell::DreadSpikes,
            CastContext {
                sealed: true,
                ..context(Spell::DreadSpikes, 0)
            }
        ));
        assert_eq!(self_state, before);
        assert!(self_state.begin(high, Spell::DreadSpikes, context(Spell::DreadSpikes, 0)));
        let mut forged = self_state.encode();
        forged[19] = 1;
        assert!(
            State::decode(&forged).is_err(),
            "self spell cannot carry an accuracy seal"
        );
    }
    #[test]
    fn dark_magic_typed_pet_transfer_never_penalizes_or_spends_native_owner() {
        let c = career(Job::DarkKnight, 75);
        let mut s = State::default();
        assert!(s.learn(c, Spell::AbsorbStr));
        assert!(s.learn(c, Spell::AbsorbTp));
        assert_eq!(u32::from_le_bytes(s.encode()[4..8].try_into().unwrap()), 1);
        assert!(s.begin_pet(c, Spell::AbsorbStr, context(Spell::AbsorbStr, 9), 9, 7));
        let mut continued = State::decode(&s.encode()).unwrap();
        assert_eq!(u32::from_le_bytes(s.encode()[4..8].try_into().unwrap()), 2);
        let mut impact = None;
        for _ in 0..Spell::AbsorbStr.definition().cast_ticks {
            let a = s.tick(c, true, false);
            let b = continued.tick(c, true, false);
            assert_eq!(a, b);
            impact = a.or(impact);
        }
        let impact = impact.unwrap();
        let result = Resolution {
            landed: true,
            amount: 20,
            ..Default::default()
        };
        assert_eq!(
            s.resolve(impact, c, result),
            continued.resolve(impact, c, result)
        );
        assert_eq!(s.transfer_pet_source(), Some((99, 9, 7)));
        assert_eq!(s.transfer_source(), None);
        assert_eq!(s.stat_penalty(99, 9, Stat::Strength), 0);
        assert_eq!(s.stat_bonus(Stat::Strength), 20);
        s.record_enemy_tp(99, 9, 900);
        assert!(s.begin_pet(c, Spell::AbsorbTp, context(Spell::AbsorbTp, 9), 9, 7));
        let mut impact = None;
        for _ in 0..Spell::AbsorbTp.definition().cast_ticks {
            impact = s.tick(c, true, false).or(impact);
        }
        let result = s
            .resolve(
                impact.unwrap(),
                c,
                Resolution {
                    landed: true,
                    amount: 100,
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(result.amount, 100);
        assert_eq!(s.enemy_tp(99, 9), 900);
        s.clear_transfers();
        assert_eq!(u32::from_le_bytes(s.encode()[4..8].try_into().unwrap()), 1);
    }
    #[test]
    fn dark_magic_pet_provenance_rejects_padding_and_source_forgery() {
        let c = career(Job::DarkKnight, 75);
        let mut s = State::default();
        s.learn(c, Spell::AbsorbDex);
        assert!(s.begin_pet(c, Spell::AbsorbDex, context(Spell::AbsorbDex, 9), 9, 2));
        let encoded = s.encode();
        let mut bad = encoded;
        bad[4..8].copy_from_slice(&1u32.to_le_bytes());
        bad[8..16].copy_from_slice(&identity().to_le_bytes());
        assert!(State::decode(&bad).is_err());
        let mut bad = encoded;
        bad[116..120].copy_from_slice(&9u32.to_le_bytes());
        assert!(State::decode(&bad).is_err());
        assert!(s.cancel());
        assert_eq!(s.recast(Spell::AbsorbDex), 0);
        assert_eq!(s.cast_pet_target(), None);
        assert_eq!(u32::from_le_bytes(s.encode()[4..8].try_into().unwrap()), 1);
    }
    #[test]
    fn dark_magic_external_native_tp_uses_exact_pool_zero_and_retains_paid_recast() {
        let c = career(Job::DarkKnight, 75);
        for (available, request, landed, expected) in [
            (0, 100, true, 0),
            (40, 100, true, 40),
            (1000, 800, true, 300),
            (1000, 125, true, 125),
            (1000, 100, false, 0),
        ] {
            let mut state = State::default();
            assert!(state.learn(c, Spell::AbsorbTp));
            state.record_enemy_tp(99, 4, 900);
            let impact = complete(&mut state, c, Spell::AbsorbTp, 4);
            let paid = state.recast(Spell::AbsorbTp);
            let resolution = Resolution {
                landed,
                amount: request,
                partial_resist: request == 125,
                ..Default::default()
            };
            let result = state
                .resolve_with_native_tp(impact, c, resolution, available)
                .unwrap();
            assert_eq!(result.amount, expected);
            assert_eq!(state.enemy_tp(99, 4), 900, "old mirror is inert");
            assert_eq!(state.recast(Spell::AbsorbTp), paid);
            assert!(state.cast().is_none());
            let after = state;
            assert!(state
                .resolve_with_native_tp(impact, c, resolution, available)
                .is_none());
            assert_eq!(state, after, "paid release cannot be replayed");
            assert_eq!(State::decode(&state.encode()).unwrap(), state);
        }
    }
    #[test]
    fn dark_magic_external_native_tp_refuses_wrong_channels_or_forged_release_atomically() {
        let c = career(Job::DarkKnight, 75);
        let resolution = Resolution {
            landed: true,
            amount: 100,
            ..Default::default()
        };
        let mut state = State::default();
        state.learn(c, Spell::AbsorbTp);
        let impact = complete(&mut state, c, Spell::AbsorbTp, 4);
        let before = state;
        assert!(state
            .resolve_with_native_tp(impact, c, resolution, 3001)
            .is_none());
        assert_eq!(state, before);
        let forged = Impact {
            target: Some(5),
            ..impact
        };
        assert!(state
            .resolve_with_native_tp(forged, c, resolution, 100)
            .is_none());
        assert_eq!(state, before);
        let mut pet = State::default();
        pet.learn(c, Spell::AbsorbTp);
        assert!(pet.begin_pet(c, Spell::AbsorbTp, context(Spell::AbsorbTp, 9), 9, 7));
        let mut token = None;
        for _ in 0..Spell::AbsorbTp.definition().cast_ticks {
            token = pet.tick(c, true, false).or(token);
        }
        let token = token.unwrap();
        let before = pet;
        assert!(pet
            .resolve_with_native_tp(token, c, resolution, 100)
            .is_none());
        assert_eq!(pet, before);
        assert_eq!(pet.resolve(token, c, resolution).unwrap().amount, 100);
        let mut other = State::default();
        other.learn(c, Spell::AbsorbStr);
        let token = complete(&mut other, c, Spell::AbsorbStr, 4);
        let before = other;
        assert!(other
            .resolve_with_native_tp(token, c, resolution, 100)
            .is_none());
        assert_eq!(other, before);
        assert_eq!(other.resolve(token, c, resolution).unwrap().amount, 20);
    }
    #[test]
    fn dark_magic_native_book_paid_cold_release_debits_once_and_never_falls_back_to_mirror() {
        use crate::native_tp::{Book, Context as TpContext, Legacy};
        let c = career(Job::DarkKnight, 75);
        let target = 0x01064006;
        let round = crate::practice::Round::for_career(
            crate::practice::Opponent::Area(target),
            crate::resources::caps(c).hp,
            c,
        )
        .unwrap();
        let owners = [Some(round)];
        let ctx = TpContext {
            world: (99, 77),
            owners: &owners,
        };
        let samurai = crate::samurai::State::default();
        let mut magic = State::default();
        magic.learn(c, Spell::AbsorbTp);
        magic.record_enemy_tp(99, target, 80);
        let mut book = Book::default();
        book.adopt_checked(
            ctx,
            Legacy {
                career: c,
                samurai: &samurai,
                dark_magic: &magic,
            },
        )
        .unwrap();
        assert_eq!(book.amount(target), Some(80));
        assert!(magic.begin(c, Spell::AbsorbTp, context(Spell::AbsorbTp, target)));
        let halfway = Spell::AbsorbTp.definition().cast_ticks / 2;
        for _ in 0..halfway {
            assert!(magic.tick(c, true, false).is_none());
        }
        let mut cold_magic = State::decode(&magic.encode()).unwrap();
        let mut cold_book = Book::decode(&book.encode(ctx).unwrap(), ctx).unwrap();
        let mut impact = None;
        for _ in halfway..Spell::AbsorbTp.definition().cast_ticks {
            let live = magic.tick(c, true, false);
            assert_eq!(cold_magic.tick(c, true, false), live);
            impact = live.or(impact);
        }
        let impact = impact.unwrap();
        let resolution = Resolution {
            landed: true,
            amount: 17,
            ..Default::default()
        };
        let before = (magic, book.clone());
        let wrong_world = TpContext {
            world: (100, 77),
            owners: &owners,
        };
        assert!(magic
            .resolve_native_tp(&mut book, wrong_world, impact, c, resolution)
            .is_err());
        assert_eq!((magic, book.clone()), before);
        let mut zero_magic = magic;
        let mut zero_book = book.clone();
        assert_eq!(zero_book.drain(ctx, target, 80).unwrap(), 80);
        assert_eq!(
            zero_magic
                .resolve_native_tp(&mut zero_book, ctx, impact, c, resolution)
                .unwrap()
                .unwrap()
                .amount,
            0
        );
        assert_eq!(zero_book.amount(target), Some(0));
        assert_eq!(zero_magic.enemy_tp(99, target), 80);
        let paid = magic.recast(Spell::AbsorbTp);
        let landed = magic
            .resolve_native_tp(&mut book, ctx, impact, c, resolution)
            .unwrap()
            .unwrap();
        assert_eq!(
            cold_magic
                .resolve_native_tp(&mut cold_book, ctx, impact, c, resolution)
                .unwrap(),
            Some(landed)
        );
        assert_eq!(landed.amount, 17);
        assert_eq!(book.amount(target), Some(63));
        assert_eq!(magic.enemy_tp(99, target), 80);
        assert_eq!(magic.recast(Spell::AbsorbTp), paid);
        assert_eq!((magic, book.clone()), (cold_magic, cold_book));
        let player_before = 2983u16;
        assert_eq!(player_before + landed.amount, crate::tactical::MAX_TP);
        assert_eq!(80 - book.amount(target).unwrap(), landed.amount);
        let after = (magic, book.clone());
        assert!(magic
            .resolve_native_tp(&mut book, ctx, impact, c, resolution)
            .unwrap()
            .is_none());
        assert_eq!((magic, book), after);
        assert_eq!(
            before.1.amount(target),
            Some(80),
            "retained COW checkpoint is isolated"
        );
    }
}
