//! Append-only native automaton casting and target-local toolkit effects.
use crate::{
    pets::{self, Owner, Recipient, Target},
    puppetmaster_circuits::{SpellPayment, SpellQuote},
    puppetmaster_feedback::Key,
    puppetmaster_toolkit_catalog as catalog,
    spellbook::{Effect, Spell},
};
pub const RECORD_SIZE: usize = 4096;

pub mod expanded;
pub const ACTION_BASE: u16 = 0xA000;
pub const MAX_EFFECT: u16 = 3600;
pub const MAX_POWER: u16 = 999;
pub const SOURCE: &str = catalog::SOURCE;
pub fn identity() -> u64 {
    crate::area::fingerprint(
        &[
            catalog::identity().to_le_bytes().as_slice(),
            crate::puppetmaster_toolkit_master::identity()
                .to_le_bytes()
                .as_slice(),
            b"PTK1:4096:header64:actors512x2:cells64x32:conserve-skill-resistance-rng-v1",
        ]
        .concat(),
    )
}
pub fn validate_definition() -> Result<(), String> {
    crate::puppetmaster_toolkit_master::validate_definition()?;
    catalog::validate_definition()?;
    Field::default().validate()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeSpell {
    Common(Spell),
    AbsorbInt,
}
impl NativeSpell {
    pub fn label(self) -> &'static str {
        match self {
            Self::Common(s) => s.definition().label,
            Self::AbsorbInt => "Absorb-INT",
        }
    }
    pub fn native_id(self) -> u16 {
        match self {
            Self::Common(s) => s as u16,
            Self::AbsorbInt => 270,
        }
    }
    pub fn action(self) -> u16 {
        ACTION_BASE + self.native_id()
    }
    pub fn from_native(id: u16) -> Result<Self, String> {
        if id == 270 {
            Ok(Self::AbsorbInt)
        } else {
            Spell::decode(id).map(Self::Common)
        }
    }
    pub fn from_action(action: u16) -> Result<Self, String> {
        Self::from_native(action.checked_sub(ACTION_BASE).ok_or("Not a PTK action")?)
    }
    pub fn common(self) -> Option<Spell> {
        if let Self::Common(s) = self {
            Some(s)
        } else {
            None
        }
    }
    pub fn elemental(self) -> bool {
        self.common().is_some_and(|s| {
            matches!(
                s.definition().effect,
                Effect::EarthDamage
                    | Effect::FireDamage
                    | Effect::IceDamage
                    | Effect::WindDamage
                    | Effect::LightningDamage
                    | Effect::WaterDamage
            )
        })
    }
}
pub fn quote_spell(
    spell: NativeSpell,
    channeler: bool,
    ice_maker: bool,
    conserver: bool,
    ice: u8,
    dark: u8,
    optic: u8,
) -> Result<SpellQuote, String> {
    let row = catalog::row(spell).ok_or("Unselected PTK spell")?;
    if ice > 3 || dark > 3 || ice + dark > 3 || !(1..=2).contains(&optic) {
        return Err("Invalid PTK quote maneuvers".into());
    }
    let ice = if ice_maker && spell.elemental() {
        ice
    } else {
        0
    };
    let dark = if conserver { dark } else { 0 };
    let mut amount = u32::from(row.mp);
    if channeler {
        amount = amount * 120 / 100;
    }
    if ice_maker && spell.elemental() {
        amount = amount * (100 + 20 * u32::from(ice) * u32::from(optic)) / 100;
    }
    Ok(SpellQuote {
        base_mp: row.mp,
        quoted_mp: u16::try_from(amount).map_err(|_| "PTK quote overflow")?,
        ice,
        dark,
        optic,
        channeler,
        ice_maker,
        conserver,
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub spell: NativeSpell,
    pub target: Target,
    pub key: Option<Key>,
    pub generation: u32,
    pub scene: u64,
    pub population: u64,
    pub assembly: u64,
    pub windup: u16,
    pub recovery: u16,
    pub cadence: u16,
    pub base_mp: u16,
    pub quoted_mp: u16,
    pub paid_mp: u16,
    pub ice: u8,
    pub dark: u8,
    pub optic: u8,
    pub channeler: bool,
    pub ice_maker: bool,
    pub conserver: bool,
    pub booster: bool,
    pub rng_before: u64,
    pub rng_after: u64,
    pub roll: u8,
    pub saving: u8,
}
impl Receipt {
    pub fn bound(self, p: pets::State, assembly: u64) -> bool {
        self.generation == p.generation()
            && self.scene == p.scene()
            && self.population == p.population()
            && self.assembly == assembly
    }
    pub fn validate(self) -> Result<(), String> {
        let row = catalog::row(self.spell).ok_or("PTK receipt spell absent")?;
        if self.generation == 0
            || self.scene == 0
            || self.population == 0
            || self.assembly == 0
            || self.windup != row.windup
            || self.recovery != row.recovery
            || self.cadence
                != (if self.booster { 900 } else { 1200 }) + if self.channeler { 300 } else { 0 }
            || self.key.is_some_and(|k| k.target != self.target)
        {
            return Err("Invalid PTK binding/timing".into());
        }
        if let Some(k) = self.key {
            k.validate()?;
        }
        // Decode/encode also checks the exact target representation.
        let quote = quote_spell(
            self.spell,
            self.channeler,
            self.ice_maker,
            self.conserver,
            self.ice,
            self.dark,
            self.optic,
        )?;
        let payment = quote.pay(self.rng_before)?;
        if quote.base_mp != self.base_mp
            || quote.quoted_mp != self.quoted_mp
            || quote.ice != self.ice
            || quote.dark != self.dark
            || payment.paid_mp != self.paid_mp
            || payment.rng_after != self.rng_after
            || payment.roll != self.roll
            || payment.saving != self.saving
        {
            return Err("PTK paid native quote/proof differs".into());
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Actor {
    pub owner: Option<Owner>,
    pub generation: u32,
    pub scene: u64,
    pub population: u64,
    pub assembly: u64,
    pub conserve_rng: u64,
    pub skill_rng: u64,
    pub cadence: u16,
    pub int_boost: u16,
    pub int_boost_remaining: u16,
    pub pending: Option<Receipt>,
}
fn next_rng(mut n: u64) -> (u64, u32) {
    n ^= n << 13;
    n ^= n >> 7;
    n ^= n << 17;
    (n, (n >> 32) as u32)
}
impl Actor {
    pub fn bound(self, p: pets::State, assembly: u64) -> bool {
        p.present()
            && self.generation != 0
            && self.owner == p.owner()
            && self.generation == p.generation()
            && self.scene == p.scene()
            && self.population == p.population()
            && self.assembly == assembly
    }
    pub fn bind(&mut self, p: pets::State, assembly: u64, legacy_clock: u16) {
        if !p.present() || p.generation() == 0 || p.owner().is_none() || assembly == 0 {
            *self = Self::default();
            return;
        }
        if self.owner == p.owner() && self.generation == p.generation() && self.assembly == assembly
        {
            if self.scene != p.scene() || self.population != p.population() {
                self.pending = None;
            }
            self.scene = p.scene();
            self.population = p.population();
        } else {
            *self = Self {
                owner: p.owner(),
                generation: p.generation(),
                scene: p.scene(),
                population: p.population(),
                assembly,
                cadence: legacy_clock.min(1500),
                ..Self::default()
            };
        }
    }
    fn seed(self, label: &[u8]) -> u64 {
        let (tag, id) = match self.owner {
            Some(Owner::Player) => (1u8, 0u32),
            Some(Owner::Hostile(id)) => (2, id),
            None => (0, 0),
        };
        crate::area::fingerprint(
            &[
                label,
                &[tag],
                &id.to_le_bytes(),
                &self.generation.to_le_bytes(),
                &self.assembly.to_le_bytes(),
            ]
            .concat(),
        ) | 1
    }
    fn can_draw(self) -> bool {
        self.generation > 0
            && self.owner.is_some()
            && self.assembly > 0
            && self.scene > 0
            && self.population > 0
    }
    pub fn pay_quote(&mut self, quote: SpellQuote) -> Result<SpellPayment, String> {
        if !self.can_draw() {
            return Err("Unbound PTK payment stream".into());
        }
        if self.conserve_rng == 0 {
            self.conserve_rng = self.seed(b"PTK-Conserve-1");
        }
        let paid = quote.pay(self.conserve_rng)?;
        self.conserve_rng = paid.rng_after;
        Ok(paid)
    }
    pub fn roll_skill(&mut self, chance: u8) -> bool {
        if !self.can_draw() || chance == 0 || chance > 100 {
            return false;
        }
        if self.skill_rng == 0 {
            self.skill_rng = self.seed(b"PTK-Skill-1");
        }
        let (next, n) = next_rng(self.skill_rng);
        self.skill_rng = next;
        n % 100 < u32::from(chance)
    }
    pub fn int_bonus(self) -> u16 {
        if self.int_boost_remaining > 0 {
            self.int_boost
        } else {
            0
        }
    }
    pub fn set_int_boost(&mut self, power: u16, ticks: u16) -> bool {
        if power == 0
            || power > MAX_POWER
            || ticks == 0
            || ticks > MAX_EFFECT
            || power < self.int_bonus()
        {
            return false;
        }
        let changed = power != self.int_boost || ticks > self.int_boost_remaining;
        if changed {
            self.int_boost_remaining = if self.int_boost == power {
                self.int_boost_remaining.max(ticks)
            } else {
                ticks
            };
            self.int_boost = power;
        }
        changed
    }
    pub fn arrive(&mut self) {
        self.scene = 0;
        self.population = 0;
        self.pending = None;
    }
    pub fn tick(&mut self) {
        self.cadence = self.cadence.saturating_sub(1);
        self.int_boost_remaining = self.int_boost_remaining.saturating_sub(1);
        if self.int_boost_remaining == 0 {
            self.int_boost = 0;
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectKind {
    EvasionDown,
    IntelligenceDown,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimedEffect {
    pub power: u16,
    pub remaining: u16,
}
impl TimedEffect {
    fn tick(&mut self) {
        self.remaining = self.remaining.saturating_sub(1);
        if self.remaining == 0 {
            self.power = 0;
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    pub key: Option<Key>,
    pub evasion_down: TimedEffect,
    pub intelligence_down: TimedEffect,
    pub dot: TimedSpell,
    pub regen: TimedSpell,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimedSpell {
    pub spell: Option<Spell>,
    pub remaining: u16,
    pub phase: u16,
}
fn family(spell: Spell) -> Option<(usize, u8)> {
    Some(match spell {
        Spell::Dia => (0, 1),
        Spell::Bio => (0, 2),
        Spell::DiaII => (0, 3),
        Spell::BioII => (0, 4),
        Spell::Regen => (1, 1),
        Spell::RegenII => (1, 2),
        Spell::RegenIII => (1, 3),
        _ => return None,
    })
}
impl TimedSpell {
    fn tick(&mut self) -> Option<Spell> {
        self.remaining = self.remaining.saturating_sub(1);
        if self.remaining == 0 {
            *self = Self::default();
            return None;
        }
        self.phase = self.phase.saturating_sub(1);
        if self.phase == 0 {
            self.phase = 180;
            self.spell
        } else {
            None
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    adopted: bool,
    resistance_rng: u64,
    pub player: Actor,
    pub hostile: Actor,
    pub cells: [Cell; 32],
}
impl Field {
    pub fn used(self) -> bool {
        self.adopted
    }
    pub fn adopted(self) -> bool {
        self.adopted
    }
    pub fn adopt(&mut self) -> bool {
        if self.adopted {
            false
        } else {
            self.adopted = true;
            true
        }
    }
    pub fn resistance_rng(self) -> u64 {
        self.resistance_rng
    }
    pub fn roll_resist(&mut self, chance: u8) -> bool {
        if !self.adopted || chance == 0 || chance > 100 {
            return false;
        }
        if self.resistance_rng == 0 {
            self.resistance_rng = 0x5054_4b31_5245_5331;
        }
        let (next, n) = next_rng(self.resistance_rng);
        self.resistance_rng = next;
        n % 100 < u32::from(chance)
    }
    pub fn effect(&self, key: Key, kind: EffectKind) -> Option<TimedEffect> {
        self.cells
            .iter()
            .find(|c| c.key == Some(key))
            .map(|c| match kind {
                EffectKind::EvasionDown => c.evasion_down,
                EffectKind::IntelligenceDown => c.intelligence_down,
            })
            .filter(|e| e.remaining > 0)
    }
    pub fn dot(&self, key: Key) -> Option<TimedSpell> {
        self.cells
            .iter()
            .find(|c| c.key == Some(key))
            .map(|c| c.dot)
            .filter(|d| d.remaining > 0)
    }
    pub fn periodic(&self, key: Key, spell: Spell) -> Option<TimedSpell> {
        let (f, _) = family(spell)?;
        let c = self.cells.iter().find(|c| c.key == Some(key))?;
        let d = match f {
            0 => c.dot,
            _ => c.regen,
        };
        (d.remaining > 0).then_some(d)
    }
    pub fn set_periodic(&mut self, key: Key, spell: Spell, ticks: u16) -> Result<bool, String> {
        key.validate()?;
        let (f, rank) = family(spell).ok_or("PTK periodic family")?;
        if f == 0
            && !matches!(
                key.target,
                Target::Friendly(Recipient::Player | Recipient::Companion(_))
            )
            || f == 1 && !matches!(key.target, Target::Enemy(_))
        {
            return Err("PTK periodic recipient".into());
        }
        if !self.adopted || ticks == 0 || ticks > MAX_EFFECT {
            return Err("PTK periodic duration".into());
        }
        let i = self
            .cells
            .iter()
            .position(|c| c.key == Some(key))
            .or_else(|| self.cells.iter().position(|c| *c == Cell::default()))
            .ok_or("PTK effects full")?;
        apply_periodic(&mut self.cells[i], key, spell, ticks, f, rank)
    }
    pub fn set_effect(
        &mut self,
        key: Key,
        kind: EffectKind,
        power: u16,
        ticks: u16,
    ) -> Result<bool, String> {
        if !self.adopted || power == 0 || power > MAX_POWER || ticks == 0 || ticks > MAX_EFFECT {
            return Err("Invalid PTK effect quote".into());
        }
        key.validate()?;
        let index = self
            .cells
            .iter()
            .position(|c| c.key == Some(key))
            .or_else(|| self.cells.iter().position(|c| *c == Cell::default()))
            .ok_or("PTK effect table full")?;
        apply_effect(&mut self.cells[index], key, kind, power, ticks)
    }
    pub fn references_key(self, key: Key) -> bool {
        self.cells.iter().any(|c| c.key == Some(key))
            || [self.player, self.hostile]
                .iter()
                .any(|a| a.pending.is_some_and(|r| r.key == Some(key)))
    }
    pub fn remove(&mut self, key: Key) -> bool {
        let mut changed = false;
        for c in &mut self.cells {
            if c.key == Some(key) {
                *c = Cell::default();
                changed = true;
            }
        }
        changed
    }
    pub fn tick(&mut self) -> Vec<(Key, Spell)> {
        let mut pulses = Vec::new();
        self.player.tick();
        self.hostile.tick();
        for c in &mut self.cells {
            advance_cell(c, &mut pulses);
        }
        pulses
    }
    pub fn arrive(&mut self) {
        self.player.arrive();
        self.hostile = Actor::default();
        self.cells = [Cell::default(); 32];
    }
    pub fn validate(self) -> Result<(), String> {
        self.validate_with_cells(&self.cells)
    }
    fn validate_with_cells(self, cells: &[Cell]) -> Result<(), String> {
        if !self.adopted {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Unadopted PTK runtime".into())
            };
        }
        for (a, h) in [(self.player, false), (self.hostile, true)] {
            if a.generation == 0 {
                if a != Actor::default() {
                    return Err("Unbound PTK runtime".into());
                }
                continue;
            }
            if a.assembly == 0
                || (a.scene == 0) != (a.population == 0)
                || h && a.scene == 0
                || a.cadence > 1500
                || !matches!(
                    (h, a.owner),
                    (false, Some(Owner::Player)) | (true, Some(Owner::Hostile(1..=u32::MAX)))
                )
                || (a.int_boost == 0) != (a.int_boost_remaining == 0)
                || a.int_boost > MAX_POWER
                || a.int_boost_remaining > MAX_EFFECT
            {
                return Err("Invalid PTK actor".into());
            }
            if let Some(r) = a.pending {
                r.validate()?;
                if r.generation != a.generation
                    || r.scene != a.scene
                    || r.population != a.population
                    || r.assembly != a.assembly
                    || r.rng_after != a.conserve_rng
                {
                    return Err("PTK receipt actor proof".into());
                }
            }
        }
        let mut keys = Vec::new();
        for c in cells.iter().copied() {
            let Some(key) = c.key else {
                if c != Cell::default() {
                    return Err("PTK unkeyed effect".into());
                }
                continue;
            };
            key.validate()?;
            if keys.contains(&key)
                || c.evasion_down.remaining == 0
                    && c.intelligence_down.remaining == 0
                    && c.dot.remaining == 0
                    && c.regen.remaining == 0
            {
                return Err("PTK duplicate/empty effect key".into());
            }
            keys.push(key);
            for e in [c.evasion_down, c.intelligence_down] {
                if (e.power == 0) != (e.remaining == 0)
                    || e.power > MAX_POWER
                    || e.remaining > MAX_EFFECT
                {
                    return Err("PTK invalid timed effect".into());
                }
            }
            if c.dot.remaining > 0
                && !matches!(
                    key.target,
                    Target::Friendly(Recipient::Player | Recipient::Companion(_))
                )
                || c.regen.remaining > 0 && !matches!(key.target, Target::Enemy(_))
            {
                return Err("PTK periodic recipient".into());
            }
            for (f, d) in [c.dot, c.regen].into_iter().enumerate() {
                match d.spell {
                    None if d == TimedSpell::default() => {}
                    Some(spell)
                        if family(spell).is_some_and(|v| v.0 == f)
                            && d.remaining > 0
                            && d.remaining <= MAX_EFFECT
                            && (1..=180).contains(&d.phase) => {}
                    _ => return Err("PTK periodic proof".into()),
                }
            }
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return b;
        }
        b[..4].copy_from_slice(b"PTK1");
        b[4] = 1;
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[32..40].copy_from_slice(&self.resistance_rng.to_le_bytes());
        for (a, start) in [(self.player, 64), (self.hostile, 576)] {
            let mut w = Writer {
                b: &mut b[start..start + 512],
                n: 0,
            };
            let (tag, id) = match a.owner {
                None => (0, 0),
                Some(Owner::Player) => (1, 0),
                Some(Owner::Hostile(id)) => (2, id),
            };
            w.u8(tag);
            w.u32(id);
            w.u32(a.generation);
            for n in [
                a.scene,
                a.population,
                a.assembly,
                a.conserve_rng,
                a.skill_rng,
            ] {
                w.u64(n);
            }
            w.u16(a.cadence);
            w.u16(a.int_boost);
            w.u16(a.int_boost_remaining);
            w.receipt(a.pending);
        }
        for (i, c) in self.cells.into_iter().enumerate() {
            encode_cell(c, &mut b[1088 + i * 64..1088 + (i + 1) * 64]);
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("PTK extent".into());
        }
        if b.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"PTK1" || b[4] != 1 || b[8..16] != identity().to_le_bytes() {
            return Err("PTK policy/header".into());
        }
        let mut f = Self {
            adopted: true,
            resistance_rng: u64::from_le_bytes(b[32..40].try_into().unwrap()),
            ..Self::default()
        };
        for (a, start) in [(&mut f.player, 64), (&mut f.hostile, 576)] {
            let mut r = Reader {
                b: &b[start..start + 512],
                n: 0,
            };
            a.owner = match (r.u8(), r.u32()) {
                (0, 0) => None,
                (1, 0) => Some(Owner::Player),
                (2, id) if id > 0 => Some(Owner::Hostile(id)),
                _ => return Err("PTK owner".into()),
            };
            a.generation = r.u32();
            a.scene = r.u64();
            a.population = r.u64();
            a.assembly = r.u64();
            a.conserve_rng = r.u64();
            a.skill_rng = r.u64();
            a.cadence = r.u16();
            a.int_boost = r.u16();
            a.int_boost_remaining = r.u16();
            a.pending = r.receipt()?;
        }
        for (i, c) in f.cells.iter_mut().enumerate() {
            *c = decode_cell(&b[1088 + i * 64..1088 + (i + 1) * 64])?;
        }
        f.validate()?;
        if f.encode().as_slice() != b {
            return Err("Noncanonical PTK reserved bytes".into());
        }
        Ok(f)
    }
}
fn apply_periodic(
    cell: &mut Cell,
    key: Key,
    spell: Spell,
    ticks: u16,
    f: usize,
    rank: u8,
) -> Result<bool, String> {
    let d = match f {
        0 => &mut cell.dot,
        _ => &mut cell.regen,
    };
    let oldrank = d.spell.and_then(family).map_or(0, |v| v.1);
    if rank < oldrank || rank == oldrank && d.remaining >= ticks {
        return Ok(false);
    }
    let phase = if oldrank > 0 { d.phase } else { 180 };
    *d = TimedSpell {
        spell: Some(spell),
        remaining: ticks,
        phase,
    };
    cell.key = Some(key);
    Ok(true)
}
fn apply_effect(
    cell: &mut Cell,
    key: Key,
    kind: EffectKind,
    power: u16,
    ticks: u16,
) -> Result<bool, String> {
    let old = match kind {
        EffectKind::EvasionDown => cell.evasion_down,
        EffectKind::IntelligenceDown => cell.intelligence_down,
    };
    if old.power > power || old.power == power && old.remaining >= ticks {
        return Ok(false);
    }
    cell.key = Some(key);
    let effect = TimedEffect {
        power,
        remaining: if power == old.power {
            old.remaining.max(ticks)
        } else {
            ticks
        },
    };
    match kind {
        EffectKind::EvasionDown => cell.evasion_down = effect,
        EffectKind::IntelligenceDown => cell.intelligence_down = effect,
    };
    Ok(true)
}
fn advance_cell(c: &mut Cell, pulses: &mut Vec<(Key, Spell)>) {
    c.evasion_down.tick();
    c.intelligence_down.tick();
    for d in [&mut c.dot, &mut c.regen] {
        if let Some(spell) = d.tick() {
            if let Some(k) = c.key {
                pulses.push((k, spell));
            }
        }
    }
    if c.evasion_down.remaining == 0
        && c.intelligence_down.remaining == 0
        && c.dot.remaining == 0
        && c.regen.remaining == 0
    {
        *c = Cell::default();
    }
}

fn encode_cell(cell: Cell, bytes: &mut [u8]) {
    let c = cell;
    let mut w = Writer { b: bytes, n: 0 };
    w.key(c.key);
    for e in [c.evasion_down, c.intelligence_down] {
        w.u16(e.power);
        w.u16(e.remaining);
    }
    for d in [c.dot, c.regen] {
        w.u16(d.spell.map_or(0, |s| s as u16));
        w.u16(d.remaining);
        w.u16(d.phase);
    }
}
fn decode_cell(bytes: &[u8]) -> Result<Cell, String> {
    fn periodic(r: &mut Reader<'_>) -> Result<TimedSpell, String> {
        let native = r.u16();
        Ok(TimedSpell {
            spell: if native == 0 {
                None
            } else {
                Some(Spell::decode(native)?)
            },
            remaining: r.u16(),
            phase: r.u16(),
        })
    }
    let mut r = Reader { b: bytes, n: 0 };
    Ok(Cell {
        key: r.key()?,
        evasion_down: TimedEffect {
            power: r.u16(),
            remaining: r.u16(),
        },
        intelligence_down: TimedEffect {
            power: r.u16(),
            remaining: r.u16(),
        },
        dot: periodic(&mut r)?,
        regen: periodic(&mut r)?,
    })
}

struct Writer<'a> {
    b: &'a mut [u8],
    n: usize,
}
impl Writer<'_> {
    fn put(&mut self, b: &[u8]) {
        self.b[self.n..self.n + b.len()].copy_from_slice(b);
        self.n += b.len();
    }
    fn u8(&mut self, n: u8) {
        self.put(&[n]);
    }
    fn u16(&mut self, n: u16) {
        self.put(&n.to_le_bytes());
    }
    fn u32(&mut self, n: u32) {
        self.put(&n.to_le_bytes());
    }
    fn u64(&mut self, n: u64) {
        self.put(&n.to_le_bytes());
    }
    fn target(&mut self, t: Target) {
        let (tag, id, g) = match t {
            Target::Enemy(id) => (0, id, 0),
            Target::Friendly(Recipient::Player) => (1, 0, 0),
            Target::Friendly(Recipient::Companion(m)) => (2, m as u32, 0),
            Target::Friendly(Recipient::PlayerPet { generation }) => (3, 0, generation),
            Target::Friendly(Recipient::HostilePet { owner, generation }) => (4, owner, generation),
        };
        self.u8(tag);
        self.u32(id);
        self.u32(g);
    }
    fn key(&mut self, k: Option<Key>) {
        self.u8(u8::from(k.is_some()));
        if let Some(k) = k {
            self.target(k.target);
            self.u64(k.epoch);
        } else {
            self.n += 17;
        }
    }
    fn receipt(&mut self, r: Option<Receipt>) {
        self.u8(u8::from(r.is_some()));
        if let Some(r) = r {
            self.u16(r.spell.native_id());
            self.target(r.target);
            self.key(r.key);
            self.u32(r.generation);
            for n in [r.scene, r.population, r.assembly] {
                self.u64(n);
            }
            for n in [
                r.windup,
                r.recovery,
                r.cadence,
                r.base_mp,
                r.quoted_mp,
                r.paid_mp,
            ] {
                self.u16(n);
            }
            for n in [r.ice, r.dark, r.optic] {
                self.u8(n);
            }
            for n in [r.channeler, r.ice_maker, r.conserver, r.booster] {
                self.u8(u8::from(n));
            }
            self.u64(r.rng_before);
            self.u64(r.rng_after);
            self.u8(r.roll);
            self.u8(r.saving);
        }
    }
}
struct Reader<'a> {
    b: &'a [u8],
    n: usize,
}
impl Reader<'_> {
    fn get<const N: usize>(&mut self) -> [u8; N] {
        let v = self.b[self.n..self.n + N].try_into().unwrap();
        self.n += N;
        v
    }
    fn u8(&mut self) -> u8 {
        self.get::<1>()[0]
    }
    fn u16(&mut self) -> u16 {
        u16::from_le_bytes(self.get())
    }
    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.get())
    }
    fn u64(&mut self) -> u64 {
        u64::from_le_bytes(self.get())
    }
    fn boolean(&mut self) -> Result<bool, String> {
        match self.u8() {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("PTK boolean".into()),
        }
    }
    fn target(&mut self) -> Result<Target, String> {
        match (self.u8(), self.u32(), self.u32()) {
            (0, id, 0) if id > 0 => Ok(Target::Enemy(id)),
            (1, 0, 0) => Ok(Target::Friendly(Recipient::Player)),
            (2, id, 0) if (1..=6).contains(&id) => Ok(Target::Friendly(Recipient::Companion(
                crate::party::Member::decode(id as u8)?,
            ))),
            (3, 0, generation) if generation > 0 => {
                Ok(Target::Friendly(Recipient::PlayerPet { generation }))
            }
            (4, owner, generation) if owner > 0 && generation > 0 => {
                Ok(Target::Friendly(Recipient::HostilePet {
                    owner,
                    generation,
                }))
            }
            _ => Err("PTK target".into()),
        }
    }
    fn key(&mut self) -> Result<Option<Key>, String> {
        if self.boolean()? {
            Ok(Some(Key {
                target: self.target()?,
                epoch: self.u64(),
            }))
        } else {
            self.n += 17;
            Ok(None)
        }
    }
    fn receipt(&mut self) -> Result<Option<Receipt>, String> {
        if !self.boolean()? {
            return Ok(None);
        }
        Ok(Some(Receipt {
            spell: NativeSpell::from_native(self.u16())?,
            target: self.target()?,
            key: self.key()?,
            generation: self.u32(),
            scene: self.u64(),
            population: self.u64(),
            assembly: self.u64(),
            windup: self.u16(),
            recovery: self.u16(),
            cadence: self.u16(),
            base_mp: self.u16(),
            quoted_mp: self.u16(),
            paid_mp: self.u16(),
            ice: self.u8(),
            dark: self.u8(),
            optic: self.u8(),
            channeler: self.boolean()?,
            ice_maker: self.boolean()?,
            conserver: self.boolean()?,
            booster: self.boolean()?,
            rng_before: self.u64(),
            rng_after: self.u64(),
            roll: self.u8(),
            saving: self.u8(),
        }))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn key() -> Key {
        Key {
            target: Target::Friendly(Recipient::Player),
            epoch: 1,
        }
    }
    fn actor() -> Actor {
        Actor {
            owner: Some(Owner::Player),
            generation: 1,
            scene: 7,
            population: 8,
            assembly: 9,
            ..Actor::default()
        }
    }
    fn paid(spell: NativeSpell) -> Field {
        let mut f = Field::default();
        assert!(f.adopt());
        f.player = actor();
        let q = quote_spell(spell, true, true, true, 1, 1, 2).unwrap();
        let p = f.player.pay_quote(q).unwrap();
        f.player.cadence = 1500;
        f.player.pending = Some(Receipt {
            spell,
            target: key().target,
            key: Some(key()),
            generation: 1,
            scene: 7,
            population: 8,
            assembly: 9,
            windup: 120,
            recovery: 240,
            cadence: 1500,
            base_mp: q.base_mp,
            quoted_mp: q.quoted_mp,
            paid_mp: p.paid_mp,
            ice: q.ice,
            dark: q.dark,
            optic: q.optic,
            channeler: q.channeler,
            ice_maker: q.ice_maker,
            conserver: q.conserver,
            booster: false,
            rng_before: p.rng_before,
            rng_after: p.rng_after,
            roll: p.roll,
            saving: p.saving,
        });
        f
    }
    #[test]
    fn toolkit_native_namespace_has_no_frozen_spellbook_alias() {
        assert_eq!(
            NativeSpell::from_native(270).unwrap(),
            NativeSpell::AbsorbInt
        );
        assert!(Spell::decode(270).is_err());
        for row in catalog::SPELLS {
            assert_eq!(
                NativeSpell::from_action(row.spell.action()).unwrap(),
                row.spell
            );
            assert_eq!(row.native, row.spell.native_id());
        }
        assert!(catalog::row(NativeSpell::Common(Spell::ThunderIV)).is_none());
    }
    #[test]
    fn toolkit_quote_replays_actual_row_then_channeler_and_ice() {
        let q = quote_spell(NativeSpell::Common(Spell::Fire), true, true, true, 1, 1, 2).unwrap();
        assert_eq!((q.base_mp, q.quoted_mp, q.ice), (24, 39, 1));
        let f = paid(NativeSpell::Common(Spell::Fire));
        f.validate().unwrap();
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
        let mut forged = f;
        forged.player.pending.as_mut().unwrap().paid_mp += 1;
        assert!(forged.validate().is_err());
        let mut forged = f;
        forged.player.pending.as_mut().unwrap().roll ^= 1;
        assert!(forged.validate().is_err());
    }
    #[test]
    fn toolkit_codec_zero_reserved_and_all_selected_payment_proofs() {
        assert_eq!(Field::default().encode(), [0; 4096]);
        assert_eq!(Field::decode(&[0; 4096]).unwrap(), Field::default());
        for row in catalog::SPELLS {
            let f = paid(row.spell);
            f.validate().unwrap();
            assert_eq!(Field::decode(&f.encode()).unwrap(), f);
        }
        let f = paid(NativeSpell::AbsorbInt);
        for offset in [5, 16, 40, 560, 1087, 4095] {
            let mut b = f.encode();
            b[offset] ^= 1;
            assert!(Field::decode(&b).is_err(), "reserved offset{offset}");
        }
    }
    #[test]
    fn toolkit_periodic_families_keep_phase_and_continue_exactly() {
        let mut f = Field::default();
        f.adopt();
        f.set_periodic(key(), Spell::Dia, 600).unwrap();
        for _ in 0..100 {
            assert!(f.tick().is_empty());
        }
        assert!(f.set_periodic(key(), Spell::BioII, 900).unwrap());
        assert!(!f.set_periodic(key(), Spell::DiaII, 1200).unwrap());
        assert_eq!(f.dot(key()).unwrap().phase, 80);
        let mut restored = Field::decode(&f.encode()).unwrap();
        for _ in 0..79 {
            assert!(f.tick().is_empty());
            assert!(restored.tick().is_empty());
        }
        assert_eq!(f.tick(), vec![(key(), Spell::BioII)]);
        assert_eq!(restored.tick(), vec![(key(), Spell::BioII)]);
        assert_eq!(restored, f);
        let mut short = Field::default();
        short.adopt();
        short.set_periodic(key(), Spell::Dia, 180).unwrap();
        for _ in 0..180 {
            assert!(short.tick().is_empty());
        }
        assert!(short.dot(key()).is_none());
    }
    #[test]
    fn toolkit_arrival_preserves_paid_clocks_streams_and_int_without_local_effects() {
        let mut f = paid(NativeSpell::AbsorbInt);
        f.player.set_int_boost(20, 1800);
        f.player.roll_skill(50);
        f.roll_resist(30);
        f.set_effect(key(), EffectKind::EvasionDown, 50, 1800)
            .unwrap();
        let before = f.player;
        let resist = f.resistance_rng();
        f.arrive();
        f.validate().unwrap();
        assert_eq!(f.player.cadence, before.cadence);
        assert_eq!(f.player.conserve_rng, before.conserve_rng);
        assert_eq!(f.player.skill_rng, before.skill_rng);
        assert_eq!(f.player.int_bonus(), 20);
        assert_eq!(f.resistance_rng(), resist);
        assert!(f.player.pending.is_none());
        assert_eq!(f.player.scene, 0);
        assert!(f.cells.iter().all(|c| *c == Cell::default()));
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
    }
    #[test]
    fn toolkit_resistance_stream_is_independent_and_queries_do_not_seed() {
        let mut f = Field::default();
        assert!(!f.roll_resist(100));
        assert_eq!(f, Field::default());
        f.adopt();
        assert!(!f.roll_resist(0));
        assert_eq!(f.resistance_rng(), 0);
        f.player = actor();
        let mut a = f;
        f.roll_resist(50);
        assert_ne!(f.resistance_rng(), 0);
        assert_eq!(f.player, a.player);
        let mut b = Field::decode(&f.encode()).unwrap();
        assert_eq!(f.roll_resist(50), b.roll_resist(50));
        assert_eq!(f, b);
        a.player.roll_skill(50);
        assert_eq!(a.resistance_rng(), 0);
    }
}
