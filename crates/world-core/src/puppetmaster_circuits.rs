//! Separately adopted timed channels, conserved payments and finite MP budgets.
use crate::{
    pets::{self, Owner, Recipient, Target},
    puppetmaster::Action,
    puppetmaster_circuits_catalog as catalog,
    puppetmaster_feedback::Key,
};
pub const RECORD_SIZE: usize = 4096;

pub mod expanded;
pub const STUN_DURATION: u16 = 120;
const ACCURACY_SEED: u64 = 0x5043_5431_4143_4331;
pub const SOURCE: &str = catalog::SOURCE;
pub fn identity() -> u64 {
    catalog::identity()
}
pub fn validate_definition() -> Result<(), String> {
    catalog::validate_definition()?;
    Field::default().validate()
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Clock {
    Strobe,
    Flash,
    Shield,
    Bash,
    Converter,
    Erase,
    Economizer,
}
impl Clock {
    pub const fn index(self) -> usize {
        self as usize
    }
    pub fn recast(self) -> u16 {
        catalog::RECASTS[self.index()]
    }
}
/// Matches Tactical's saved xorshift64 stream and upper32 output exactly.
pub fn next_rng(mut rng: u64) -> (u64, u32) {
    rng ^= rng << 13;
    rng ^= rng >> 7;
    rng ^= rng << 17;
    (rng, (rng >> 32) as u32)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpellQuote {
    pub base_mp: u16,
    pub quoted_mp: u16,
    pub ice: u8,
    pub dark: u8,
    pub optic: u8,
    pub channeler: bool,
    pub ice_maker: bool,
    pub conserver: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpellPayment {
    pub paid_mp: u16,
    pub rng_before: u64,
    pub rng_after: u64,
    pub roll: u8,
    pub saving: u8,
}
pub fn quote_spell(
    action: Action,
    channeler: bool,
    ice_maker: bool,
    conserver: bool,
    ice: u8,
    dark: u8,
    optic: u8,
) -> Result<SpellQuote, String> {
    if !action.spell() || ice > 3 || dark > 3 || ice + dark > 3 || !(1..=2).contains(&optic) {
        return Err("Invalid PCT spell quote context".into());
    }
    let elemental = matches!(
        action,
        Action::Fire
            | Action::Blizzard
            | Action::Aero
            | Action::Stone
            | Action::Thunder
            | Action::Water
    );
    let ice = if ice_maker && elemental { ice } else { 0 };
    let dark = if conserver { dark } else { 0 };
    let base_mp = action.mp();
    let mut amount = u32::from(base_mp);
    if channeler {
        amount = amount * 120 / 100;
    }
    if ice_maker && elemental {
        amount = amount * (100 + 20 * u32::from(ice) * u32::from(optic)) / 100;
    }
    let quoted_mp = u16::try_from(amount).map_err(|_| "PCT spell quote overflow")?;
    Ok(SpellQuote {
        base_mp,
        quoted_mp,
        ice,
        dark,
        optic,
        channeler,
        ice_maker,
        conserver,
    })
}
impl SpellQuote {
    pub fn pay(self, rng: u64) -> Result<SpellPayment, String> {
        if rng == 0 || self.dark > 3 || !(1..=2).contains(&self.optic) {
            return Err("Invalid PCT payment RNG/context".into());
        }
        let (mut after, mut roll, mut saving) = (rng, 0, 0);
        if self.conserver {
            let (next, n) = next_rng(after);
            after = next;
            roll = (n % 100) as u8;
            if roll < catalog::conserve_chance(self.dark, self.optic) {
                let (next, n) = next_rng(after);
                after = next;
                saving = 1 + (n % 4) as u8;
            }
        }
        let paid_mp = (u32::from(self.quoted_mp) * u32::from(8 - saving) / 8)
            .max(u32::from(self.base_mp > 0)) as u16;
        Ok(SpellPayment {
            paid_mp,
            rng_before: rng,
            rng_after: after,
            roll,
            saving,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReceiptKind {
    Timed,
    Spell,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub kind: ReceiptKind,
    pub action: u16,
    pub target: Target,
    pub key: Option<Key>,
    pub generation: u32,
    pub scene: u64,
    pub population: u64,
    pub assembly: u64,
    pub fire: u8,
    pub ice: u8,
    pub earth: u8,
    pub light: u8,
    pub dark: u8,
    pub optic: u8,
    pub base_mp: u16,
    pub quoted_mp: u16,
    pub paid_mp: u16,
    pub paid_hp: u16,
    pub rng_before: u64,
    pub rng_after: u64,
    pub roll: u8,
    pub saving: u8,
    pub conserver: bool,
    pub channeler: bool,
    pub ice_maker: bool,
}
impl Receipt {
    pub fn bound(self, p: pets::State, assembly: u64) -> bool {
        self.generation == p.generation()
            && self.scene == p.scene()
            && self.population == p.population()
            && self.assembly == assembly
    }
    pub fn validate(self) -> Result<(), String> {
        if self.generation == 0
            || self.scene == 0
            || self.population == 0
            || self.assembly == 0
            || !(1..=2).contains(&self.optic)
            || [self.fire, self.ice, self.earth, self.light, self.dark]
                .into_iter()
                .any(|n| n > 3)
            || u16::from(self.fire)
                + u16::from(self.ice)
                + u16::from(self.earth)
                + u16::from(self.light)
                + u16::from(self.dark)
                > 3
        {
            return Err("Invalid PCT captured binding/maneuvers".into());
        }
        if let Some(key) = self.key {
            key.validate()?;
            if key.target != self.target {
                return Err("PCT captured target key differs".into());
            }
        }
        match self.kind {
            ReceiptKind::Timed => {
                let row = catalog::timed(self.action).ok_or("Unknown PCT timed action")?;
                if self.base_mp != 0
                    || self.quoted_mp != 0
                    || self.paid_mp != 0
                    || self.rng_before != 0
                    || self.rng_after != 0
                    || self.roll != 0
                    || self.saving != 0
                    || self.conserver
                    || self.channeler
                    || self.ice_maker
                    || self.ice != 0
                {
                    return Err("Timed PCT receipt contains spell proof".into());
                }
                let self_action = matches!(
                    row.clock,
                    Clock::Shield | Clock::Converter | Clock::Erase | Clock::Economizer
                );
                if !self_action && self.key.is_none() {
                    return Err("World PCT action lacks lifetime key".into());
                }
                if self_action
                    && !matches!(self.target,Target::Friendly(Recipient::PlayerPet{generation}|Recipient::HostilePet{generation,..}) if generation==self.generation)
                {
                    return Err("PCT self receipt targets a different generation".into());
                }
                if (row.clock == Clock::Strobe && self.fire == 0)
                    || (matches!(row.clock, Clock::Flash | Clock::Erase) && self.light == 0)
                    || (row.clock == Clock::Shield && self.earth == 0)
                    || (row.clock == Clock::Economizer && self.dark == 0)
                    || (row.clock == Clock::Converter) != (self.paid_hp > 0)
                {
                    return Err("PCT timed qualification/cost mismatch".into());
                }
            }
            ReceiptKind::Spell => {
                let action = Action::decode(self.action).ok_or("Unknown PCT spell action")?;
                if self.key.is_none()
                    || self.fire != 0
                    || self.earth != 0
                    || self.light != 0
                    || self.paid_hp != 0
                {
                    return Err("PCT spell contains timed fields or lacks key".into());
                }
                let q = quote_spell(
                    action,
                    self.channeler,
                    self.ice_maker,
                    self.conserver,
                    self.ice,
                    self.dark,
                    self.optic,
                )?;
                if self.base_mp != q.base_mp
                    || self.quoted_mp != q.quoted_mp
                    || self.ice != q.ice
                    || self.dark != q.dark
                {
                    return Err("PCT quote differs from captured context".into());
                }
                let p = q.pay(self.rng_before)?;
                if (self.paid_mp, self.rng_after, self.roll, self.saving)
                    != (p.paid_mp, p.rng_after, p.roll, p.saving)
                {
                    return Err("PCT Conserve proof does not replay".into());
                }
            }
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pulse {
    pub paid_hp: u16,
    pub total: u16,
    pub completed: u8,
    pub until_next: u16,
}
impl Pulse {
    pub fn new(paid_hp: u16) -> Result<Self, String> {
        let p = Self {
            paid_hp,
            total: paid_hp,
            completed: 0,
            until_next: catalog::PULSE_INTERVAL,
        };
        p.validate()?;
        Ok(p)
    }
    pub fn validate(self) -> Result<(), String> {
        if self.paid_hp == 0
            || self.total != self.paid_hp
            || self.completed >= catalog::PULSES
            || self.until_next == 0
            || self.until_next > catalog::PULSE_INTERVAL
        {
            Err("Invalid finite PCT conversion budget".into())
        } else {
            Ok(())
        }
    }
    pub fn remaining(self) -> u16 {
        self.total.saturating_sub(
            (u32::from(self.total) * u32::from(self.completed.min(catalog::PULSES))
                / u32::from(catalog::PULSES)) as u16,
        )
    }
    pub fn remaining_mp(self) -> u16 {
        self.remaining()
    }
    pub fn next_due(self) -> u16 {
        self.until_next
    }
    pub fn finished(self) -> bool {
        self.completed >= catalog::PULSES
    }
    pub fn tick(&mut self) -> Option<u16> {
        if self.finished() {
            return None;
        }
        self.until_next = self.until_next.saturating_sub(1);
        if self.until_next > 0 {
            return None;
        }
        let before = self.remaining();
        self.completed += 1;
        let amount = before - self.remaining();
        self.until_next = if self.finished() {
            0
        } else {
            catalog::PULSE_INTERVAL
        };
        Some(amount)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Actor {
    pub owner: Option<Owner>,
    pub generation: u32,
    pub scene: u64,
    pub population: u64,
    pub assembly: u64,
    pub rng: u64,
    pub clocks: [u16; 7],
    pub pulse: Option<Pulse>,
    pub pending: Option<Receipt>,
}
impl Actor {
    pub fn bound(self, p: pets::State, assembly: u64) -> bool {
        self.owner == p.owner()
            && self.generation == p.generation()
            && self.scene == p.scene()
            && self.population == p.population()
            && self.assembly == assembly
    }
    pub fn bind(&mut self, p: pets::State, assembly: u64, legacy_clock: u16) {
        if self.owner == p.owner()
            && self.generation == p.generation()
            && self.assembly == assembly
            && self.scene == 0
            && self.population == 0
        {
            self.scene = p.scene();
            self.population = p.population();
        } else if !self.bound(p, assembly) {
            let owner = match p.owner() {
                Some(Owner::Player) => 0x504c4159,
                Some(Owner::Hostile(n)) => u64::from(n),
                None => 0,
            };
            let rng = crate::area::fingerprint(
                &[
                    b"PCT-conserve-1".as_slice(),
                    &owner.to_le_bytes(),
                    &p.generation().to_le_bytes(),
                    &assembly.to_le_bytes(),
                ]
                .concat(),
            ) | 1;
            *self = Self {
                owner: p.owner(),
                generation: p.generation(),
                scene: p.scene(),
                population: p.population(),
                assembly,
                rng,
                clocks: catalog::RECASTS.map(|max| legacy_clock.min(max)),
                ..Self::default()
            };
        }
    }
    pub fn arrive(&mut self) {
        self.scene = 0;
        self.population = 0;
        self.pending = None;
    }
    pub fn random(&mut self) -> u32 {
        let (next, n) = next_rng(self.rng);
        self.rng = next;
        n
    }
    pub fn roll(&mut self, chance: u8) -> bool {
        self.random() % 100 < u32::from(chance)
    }
    pub fn tick(&mut self) {
        for clock in &mut self.clocks {
            *clock = clock.saturating_sub(1);
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    pub key: Option<Key>,
    pub flash_remaining: u16,
    pub flash_power: u16,
    pub slow_remaining: u16,
    pub slow_power: u16,
    pub stun_remaining: u16,
}
impl Cell {
    pub fn tick(&mut self) {
        self.flash_remaining = self.flash_remaining.saturating_sub(1);
        if self.flash_remaining == 0 {
            self.flash_power = 0;
        }
        self.slow_remaining = self.slow_remaining.saturating_sub(1);
        if self.slow_remaining == 0 {
            self.slow_power = 0;
        }
        self.stun_remaining = self.stun_remaining.saturating_sub(1);
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    adopted: bool,
    accuracy_rng: u64,
    pub scene: u64,
    pub population: u64,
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
    pub fn accuracy_rng(&self) -> u64 {
        self.accuracy_rng
    }
    /// Actual Flash fallback rolls only; preserves the absent SKL1 stream.
    pub fn roll_accuracy(&mut self, chance: u8) -> bool {
        if !self.adopted {
            return false;
        }
        let (next, output) = next_rng(if self.accuracy_rng == 0 {
            ACCURACY_SEED
        } else {
            self.accuracy_rng
        });
        self.accuracy_rng = next;
        output % 100 < u32::from(chance)
    }
    pub fn references_key(&self, key: Key) -> bool {
        self.pinned(key) || self.cells.iter().any(|c| c.key == Some(key))
    }
    pub fn pinned(&self, key: Key) -> bool {
        [self.player, self.hostile]
            .into_iter()
            .any(|a| a.pending.is_some_and(|r| r.key == Some(key)))
    }
    pub fn find(&self, key: Key) -> Option<&Cell> {
        self.cells.iter().find(|c| c.key == Some(key))
    }
    pub fn find_mut(&mut self, key: Key) -> Option<&mut Cell> {
        self.cells.iter_mut().find(|c| c.key == Some(key))
    }
    pub fn ensure_cell(&mut self, key: Key) -> Result<(), String> {
        self.allocate_cell(key).map(|_| ())
    }
    pub fn allocate_cell(&mut self, key: Key) -> Result<&mut Cell, String> {
        key.validate()?;
        if !self.adopted || self.scene == 0 || self.population == 0 {
            return Err("Bind PCT before status allocation".into());
        }
        let index = if let Some(i) = self.cells.iter().position(|c| c.key == Some(key)) {
            i
        } else {
            self.cells
                .iter()
                .position(|c| *c == Cell::default())
                .ok_or("PCT status table full; active cells cannot be evicted")?
        };
        self.cells[index].key = Some(key);
        Ok(&mut self.cells[index])
    }
    pub fn remove(&mut self, key: Key) -> bool {
        if self.pinned(key) {
            return false;
        }
        let Some(c) = self.find_mut(key) else {
            return false;
        };
        *c = Cell::default();
        true
    }
    pub fn flash(&self, key: Key) -> u16 {
        self.find(key)
            .filter(|c| c.flash_remaining > 0)
            .map_or(0, |c| c.flash_power)
    }
    pub fn slow(&self, key: Key) -> u16 {
        self.find(key)
            .filter(|c| c.slow_remaining > 0)
            .map_or(0, |c| c.slow_power)
    }
    pub fn stun(&self, key: Key) -> u16 {
        self.find(key).map_or(0, |c| c.stun_remaining)
    }
    /// Only simulation clocks/statuses; runtime applies and consumes pulse dues.
    pub fn tick(&mut self) {
        if !self.adopted {
            return;
        }
        self.player.tick();
        self.hostile.tick();
        for c in &mut self.cells {
            c.tick();
        }
    }
    pub fn arrive(&mut self) {
        self.scene = 0;
        self.population = 0;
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
                Err("Unadopted PCT contains runtime".into())
            };
        }
        if (self.scene == 0) != (self.population == 0) {
            return Err("Invalid PCT scene pair".into());
        }
        for (i, c) in cells.iter().enumerate() {
            let Some(key) = c.key else {
                if *c != Cell::default() {
                    return Err("Unkeyed PCT status cell contains effect".into());
                }
                continue;
            };
            key.validate()?;
            if self.scene == 0
                || cells[..i]
                    .iter()
                    .filter_map(|c| c.key)
                    .any(|k| k == key || k.epoch == key.epoch || k.target == key.target)
                || c.flash_remaining > catalog::FLASH_DURATION
                || c.slow_remaining > catalog::SLOW_DURATION
                || c.stun_remaining > STUN_DURATION
                || (c.flash_remaining == 0) != (c.flash_power == 0)
                || (c.slow_remaining == 0) != (c.slow_power == 0)
                || c.flash_power > 0 && !matches!(c.flash_power, 40 | 80)
                || c.slow_power > 0 && !matches!(c.slow_power, 15 | 20 | 25 | 30 | 40)
            {
                return Err("Invalid PCT finite status/cell binding".into());
            }
        }
        for (a, hostile) in [(self.player, false), (self.hostile, true)] {
            if a.generation == 0 {
                if a != Actor::default() {
                    return Err("Unbound PCT actor contains runtime".into());
                }
                continue;
            }
            if a.assembly == 0
                || a.rng == 0
                || (a.scene == 0) != (a.population == 0)
                || a.scene != 0 && (a.scene != self.scene || a.population != self.population)
                || a.scene == 0 && a.pending.is_some()
                || !matches!(
                    (hostile, a.owner),
                    (false, Some(Owner::Player)) | (true, Some(Owner::Hostile(1..=u32::MAX)))
                )
                || a.clocks
                    .into_iter()
                    .zip(catalog::RECASTS)
                    .any(|(n, max)| n > max)
            {
                return Err("Invalid PCT actor binding/clock/RNG".into());
            }
            if let Some(p) = a.pulse {
                p.validate()?;
            }
            if let Some(r) = a.pending {
                r.validate()?;
                if (r.generation, r.scene, r.population, r.assembly)
                    != (a.generation, a.scene, a.population, a.assembly)
                {
                    return Err("PCT receipt belongs to another binding".into());
                }
                if r.kind == ReceiptKind::Spell && r.rng_after != a.rng {
                    return Err("PCT receipt RNG continuation differs".into());
                }
                if r.kind == ReceiptKind::Timed {
                    let row = catalog::timed(r.action).ok_or("PCT timed catalog")?;
                    if a.clocks[row.clock.index()] == 0 {
                        return Err("PCT receipt lacks paid recast".into());
                    }
                    if matches!(
                        row.clock,
                        Clock::Shield | Clock::Erase | Clock::Converter | Clock::Economizer
                    ) {
                        let own = match a.owner {
                            Some(Owner::Player) => Recipient::PlayerPet {
                                generation: a.generation,
                            },
                            Some(Owner::Hostile(owner)) => Recipient::HostilePet {
                                owner,
                                generation: a.generation,
                            },
                            None => return Err("PCT owner absent".into()),
                        };
                        if r.target != Target::Friendly(own) {
                            return Err("PCT self receipt belongs to another owner".into());
                        }
                    }
                    if row.clock == Clock::Converter && a.pulse.is_some() {
                        return Err("PCT conversion admission overlaps active budget".into());
                    }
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
        b[..4].copy_from_slice(b"PCT1");
        b[4] = 1;
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16..24].copy_from_slice(&self.scene.to_le_bytes());
        b[24..32].copy_from_slice(&self.population.to_le_bytes());
        b[32..40].copy_from_slice(&self.accuracy_rng.to_le_bytes());
        for (a, start) in [(self.player, 64), (self.hostile, 832)] {
            let mut w = Writer {
                b: &mut b[start..start + 768],
                n: 0,
            };
            w.u32(a.generation);
            let (tag, id) = match a.owner {
                None => (0, 0),
                Some(Owner::Player) => (1, 0),
                Some(Owner::Hostile(id)) => (2, id),
            };
            w.u8(tag);
            w.u32(id);
            w.u64(a.scene);
            w.u64(a.population);
            w.u64(a.assembly);
            w.u64(a.rng);
            for c in a.clocks {
                w.u16(c);
            }
            w.u8(u8::from(a.pulse.is_some()));
            if let Some(p) = a.pulse {
                w.u16(p.paid_hp);
                w.u16(p.total);
                w.u8(p.completed);
                w.u16(p.until_next);
            }
            w.n = 64;
            w.receipt(a.pending);
        }
        for (i, c) in self.cells.into_iter().enumerate() {
            encode_cell(c, &mut b[1600 + i * 48..1600 + (i + 1) * 48]);
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("PCT record length".into());
        }
        if b.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"PCT1" || b[4] != 1 || b[8..16] != identity().to_le_bytes() {
            return Err("PCT header/revision/policy".into());
        }
        let mut f = Self {
            adopted: true,
            ..Self::default()
        };
        let mut r = Reader {
            b: &b[16..40],
            n: 0,
        };
        f.scene = r.u64();
        f.population = r.u64();
        f.accuracy_rng = r.u64();
        for (a, start) in [(&mut f.player, 64), (&mut f.hostile, 832)] {
            let mut r = Reader {
                b: &b[start..start + 768],
                n: 0,
            };
            a.generation = r.u32();
            a.owner = match (r.u8(), r.u32()) {
                (0, 0) => None,
                (1, 0) => Some(Owner::Player),
                (2, id) if id > 0 => Some(Owner::Hostile(id)),
                _ => return Err("PCT owner encoding".into()),
            };
            a.scene = r.u64();
            a.population = r.u64();
            a.assembly = r.u64();
            a.rng = r.u64();
            for c in &mut a.clocks {
                *c = r.u16();
            }
            match r.u8() {
                0 => {}
                1 => {
                    a.pulse = Some(Pulse {
                        paid_hp: r.u16(),
                        total: r.u16(),
                        completed: r.u8(),
                        until_next: r.u16(),
                    })
                }
                _ => return Err("PCT pulse tag".into()),
            }
            r.n = 64;
            a.pending = r.receipt()?;
        }
        for (i, c) in f.cells.iter_mut().enumerate() {
            *c = decode_cell(&b[1600 + i * 48..1600 + (i + 1) * 48])?;
        }
        f.validate()?;
        if f.encode().as_slice() != b {
            return Err("PCT noncanonical reserved bytes".into());
        }
        Ok(f)
    }
}
fn encode_cell(cell: Cell, bytes: &mut [u8]) {
    let c = cell;
    let mut w = Writer { b: bytes, n: 0 };
    w.key(c.key);
    w.u16(c.flash_remaining);
    w.u16(c.flash_power);
    w.u16(c.slow_remaining);
    w.u16(c.slow_power);
    w.u16(c.stun_remaining);
}
fn decode_cell(bytes: &[u8]) -> Result<Cell, String> {
    let mut r = Reader { b: bytes, n: 0 };
    Ok(Cell {
        key: r.key()?,
        flash_remaining: r.u16(),
        flash_power: r.u16(),
        slow_remaining: r.u16(),
        slow_power: r.u16(),
        stun_remaining: r.u16(),
    })
}

struct Writer<'a> {
    b: &'a mut [u8],
    n: usize,
}
impl Writer<'_> {
    fn put(&mut self, v: &[u8]) {
        self.b[self.n..self.n + v.len()].copy_from_slice(v);
        self.n += v.len();
    }
    fn u8(&mut self, v: u8) {
        self.put(&[v]);
    }
    fn u16(&mut self, v: u16) {
        self.put(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.put(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.put(&v.to_le_bytes());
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
    fn key(&mut self, key: Option<Key>) {
        self.u8(u8::from(key.is_some()));
        if let Some(k) = key {
            self.target(k.target);
            self.u64(k.epoch);
        } else {
            self.n += 17;
        }
    }
    fn receipt(&mut self, r: Option<Receipt>) {
        self.u8(match r {
            None => 0,
            Some(r) => match r.kind {
                ReceiptKind::Timed => 1,
                ReceiptKind::Spell => 2,
            },
        });
        let Some(r) = r else {
            return;
        };
        self.u16(r.action);
        self.target(r.target);
        self.key(r.key);
        self.u32(r.generation);
        self.u64(r.scene);
        self.u64(r.population);
        self.u64(r.assembly);
        for n in [r.fire, r.ice, r.earth, r.light, r.dark, r.optic] {
            self.u8(n);
        }
        for n in [r.base_mp, r.quoted_mp, r.paid_mp, r.paid_hp] {
            self.u16(n);
        }
        self.u64(r.rng_before);
        self.u64(r.rng_after);
        self.u8(r.roll);
        self.u8(r.saving);
        for n in [r.conserver, r.channeler, r.ice_maker] {
            self.u8(u8::from(n));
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
            _ => Err("PCT boolean encoding".into()),
        }
    }
    fn target(&mut self) -> Result<Target, String> {
        let (tag, id, g) = (self.u8(), self.u32(), self.u32());
        match (tag, id, g) {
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
            _ => Err("PCT target encoding".into()),
        }
    }
    fn key(&mut self) -> Result<Option<Key>, String> {
        match self.u8() {
            0 => {
                self.n += 17;
                Ok(None)
            }
            1 => {
                let k = Key {
                    target: self.target()?,
                    epoch: self.u64(),
                };
                k.validate()?;
                Ok(Some(k))
            }
            _ => Err("PCT key tag".into()),
        }
    }
    fn receipt(&mut self) -> Result<Option<Receipt>, String> {
        let kind = match self.u8() {
            0 => return Ok(None),
            1 => ReceiptKind::Timed,
            2 => ReceiptKind::Spell,
            _ => return Err("PCT receipt tag".into()),
        };
        Ok(Some(Receipt {
            kind,
            action: self.u16(),
            target: self.target()?,
            key: self.key()?,
            generation: self.u32(),
            scene: self.u64(),
            population: self.u64(),
            assembly: self.u64(),
            fire: self.u8(),
            ice: self.u8(),
            earth: self.u8(),
            light: self.u8(),
            dark: self.u8(),
            optic: self.u8(),
            base_mp: self.u16(),
            quoted_mp: self.u16(),
            paid_mp: self.u16(),
            paid_hp: self.u16(),
            rng_before: self.u64(),
            rng_after: self.u64(),
            roll: self.u8(),
            saving: self.u8(),
            conserver: self.boolean()?,
            channeler: self.boolean()?,
            ice_maker: self.boolean()?,
        }))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn field() -> Field {
        let mut f = Field::default();
        f.adopt();
        f.scene = 11;
        f.population = 22;
        f.player = Actor {
            owner: Some(Owner::Player),
            generation: 3,
            scene: 11,
            population: 22,
            assembly: 33,
            rng: 7,
            ..Actor::default()
        };
        f
    }
    fn spell(f: &mut Field, seed: u64) -> Receipt {
        let q = quote_spell(Action::Fire, true, true, true, 1, 2, 2).unwrap();
        let p = q.pay(seed).unwrap();
        f.player.rng = p.rng_after;
        Receipt {
            kind: ReceiptKind::Spell,
            action: Action::Fire as u16,
            target: Target::Enemy(5),
            key: Some(Key {
                target: Target::Enemy(5),
                epoch: 1,
            }),
            generation: 3,
            scene: 11,
            population: 22,
            assembly: 33,
            fire: 0,
            ice: q.ice,
            earth: 0,
            light: 0,
            dark: q.dark,
            optic: q.optic,
            base_mp: q.base_mp,
            quoted_mp: q.quoted_mp,
            paid_mp: p.paid_mp,
            paid_hp: 0,
            rng_before: p.rng_before,
            rng_after: p.rng_after,
            roll: p.roll,
            saving: p.saving,
            conserver: q.conserver,
            channeler: q.channeler,
            ice_maker: q.ice_maker,
        }
    }
    #[test]
    fn puppetmaster_circuits_canonical_adoption_reserved_and_replayed_payment() {
        let mut f = Field::default();
        assert_eq!(f.encode(), [0; 4096]);
        assert!(f.adopt());
        assert!(!f.adopt());
        assert_eq!(f.player, Actor::default());
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
        for index in [5, 40, 127, 384, 1088, 1700, 3136, 4095] {
            let mut b = f.encode();
            b[index] = 1;
            assert!(Field::decode(&b).is_err(), "reserved {index}");
        }
        let mut f = field();
        f.player.pending = Some(spell(&mut f, 1));
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
        let mut forged = f;
        forged.player.pending.as_mut().unwrap().paid_mp += 1;
        assert!(Field::decode(&forged.encode()).is_err());
        let mut forged = f;
        forged.player.pending.as_mut().unwrap().rng_before += 1;
        assert!(Field::decode(&forged.encode()).is_err());
        let mut forged = f;
        forged.player.pending.as_mut().unwrap().channeler = false;
        assert!(Field::decode(&forged.encode()).is_err());
    }
    #[test]
    fn puppetmaster_circuits_proc_varies_and_no_conserver_does_not_draw() {
        let q = quote_spell(Action::CureV, false, false, true, 0, 3, 2).unwrap();
        let costs: std::collections::BTreeSet<_> = (1..=1000)
            .map(|seed| q.pay(seed).unwrap().paid_mp)
            .collect();
        assert!(costs.len() >= 4);
        let q = quote_spell(Action::Fire, true, true, false, 1, 0, 2).unwrap();
        assert_eq!(q.quoted_mp, 19);
        let p = q.pay(123).unwrap();
        assert_eq!(p.rng_after, 123);
        assert_eq!((p.roll, p.saving), (0, 0));
        assert_eq!(p.paid_mp, q.quoted_mp);
        assert!(quote_spell(Action::Melee, false, false, false, 0, 0, 1).is_err());
    }
    #[test]
    fn puppetmaster_circuits_keyless_self_channel_is_paid_and_owner_bound() {
        let mut f = field();
        f.player.clocks[Clock::Converter.index()] = Clock::Converter.recast();
        f.player.pending = Some(Receipt {
            kind: ReceiptKind::Timed,
            action: 464,
            target: Target::Friendly(Recipient::PlayerPet { generation: 3 }),
            key: None,
            generation: 3,
            scene: 11,
            population: 22,
            assembly: 33,
            fire: 0,
            ice: 0,
            earth: 0,
            light: 0,
            dark: 0,
            optic: 1,
            base_mp: 0,
            quoted_mp: 0,
            paid_mp: 0,
            paid_hp: 503,
            rng_before: 0,
            rng_after: 0,
            roll: 0,
            saving: 0,
            conserver: false,
            channeler: false,
            ice_maker: false,
        });
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
        let mut forged = f;
        forged.player.pending.as_mut().unwrap().target = Target::Friendly(Recipient::HostilePet {
            owner: 9,
            generation: 3,
        });
        assert!(Field::decode(&forged.encode()).is_err());
        let mut forged = f;
        forged.player.clocks[Clock::Converter.index()] = 0;
        assert!(Field::decode(&forged.encode()).is_err());
        let mut forged = f;
        let r = forged.player.pending.as_mut().unwrap();
        r.action = 460;
        r.paid_hp = 0;
        r.fire = 1;
        r.target = Target::Enemy(5);
        assert!(Field::decode(&forged.encode()).is_err());
        f.arrive();
        assert_eq!(f.player.pending, None);
        assert_eq!(f.player.clocks[4], 10800);
        assert_eq!(f.player.rng, 7);
    }
    #[test]
    fn puppetmaster_circuits_converter_ten_finite_pulses_preserve_phase_on_arrival() {
        let mut f = field();
        f.player.clocks[Clock::Converter.index()] = 10000;
        f.player.pulse = Some(Pulse::new(503).unwrap());
        let mut restored = 0;
        for _ in 0..179 {
            assert_eq!(f.player.pulse.as_mut().unwrap().tick(), None);
        }
        assert_eq!(f.player.pulse.unwrap().next_due(), 1);
        f.arrive();
        f.validate().unwrap();
        let mut f = Field::decode(&f.encode()).unwrap();
        assert_eq!(f.player.clocks[4], 10000);
        assert_eq!(f.player.pulse.unwrap().next_due(), 1);
        for _ in 0..1621 {
            restored += f.player.pulse.as_mut().unwrap().tick().unwrap_or(0);
        }
        assert_eq!(restored, 503);
        assert!(f.player.pulse.unwrap().finished());
        assert_eq!(f.player.pulse.unwrap().remaining(), 0);
        assert!(f.validate().is_err());
        f.player.pulse = None;
        f.validate().unwrap();
    }
    #[test]
    fn puppetmaster_circuits_debuffs_independent_expiry_capacity_and_lifetime() {
        let mut f = field();
        let key = Key {
            target: Target::Enemy(9),
            epoch: 1,
        };
        *f.allocate_cell(key).unwrap() = Cell {
            key: Some(key),
            flash_remaining: 1,
            flash_power: 80,
            slow_remaining: 600,
            slow_power: 25,
            stun_remaining: 0,
        };
        f.tick();
        assert_eq!(f.flash(key), 0);
        assert_eq!(f.slow(key), 25);
        assert_eq!(f.find(key).unwrap().slow_remaining, 599);
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
        assert_eq!(f.slow(Key { epoch: 2, ..key }), 0);
        assert!(f.remove(key));
        for n in 1..=32 {
            f.ensure_cell(Key {
                target: Target::Enemy(n),
                epoch: u64::from(n),
            })
            .unwrap();
        }
        let before = f;
        assert!(f
            .ensure_cell(Key {
                target: Target::Enemy(33),
                epoch: 33
            })
            .is_err());
        assert_eq!(f, before);
    }
    #[test]
    fn puppetmaster_circuits_accuracy_lazy_stream_is_saved_and_independent() {
        let mut f = Field::default();
        assert_eq!(f.accuracy_rng(), 0);
        assert!(!f.roll_accuracy(100));
        assert_eq!(f, Field::default());
        assert_eq!(Field::decode(&[0; 4096]).unwrap(), f);
        assert!(f.adopt());
        assert_eq!(f.accuracy_rng(), 0);
        assert_eq!(&f.encode()[32..40], &[0; 8]);
        assert!(f.roll_accuracy(12)); // First actual percentile is 11.
        assert_eq!(f.accuracy_rng(), 0xd772_c00f_4899_29f7);
        assert_eq!(f.player.rng, 0);
        let mut continued = Field::decode(&f.encode()).unwrap();
        assert!(!f.roll_accuracy(71)); // Second percentile is 71, strict less-than.
        assert!(!continued.roll_accuracy(71));
        assert_eq!(continued, f);
        assert_eq!(f.accuracy_rng(), 0x10f1_65b7_59b4_8664);
        f.scene = 11;
        f.population = 22;
        let key = Key {
            target: Target::Enemy(9),
            epoch: 1,
        };
        f.ensure_cell(key).unwrap();
        let before = f.accuracy_rng();
        assert!(f.remove(key));
        assert_eq!(f.accuracy_rng(), before);
        f.arrive();
        assert_eq!(f.accuracy_rng(), before);
        let mut continued = Field::decode(&f.encode()).unwrap();
        assert!(f.roll_accuracy(86)); // Third percentile is 85.
        assert!(continued.roll_accuracy(86));
        assert_eq!(continued, f);
        assert_eq!(f.accuracy_rng(), 0x3f06_9449_263a_f668);
        assert_eq!((f.player.rng, f.hostile.rng), (0, 0));
        let invalid = Field {
            accuracy_rng: 1,
            ..Field::default()
        };
        assert!(invalid.validate().is_err());
    }
    #[test]
    fn puppetmaster_circuits_stun_hero_and_companion_roundtrip_finite_exact_key() {
        for target in [
            Target::Friendly(Recipient::Player),
            Target::Friendly(Recipient::Companion(
                crate::party::Member::decode(1).unwrap(),
            )),
        ] {
            let mut f = field();
            let key = Key { target, epoch: 1 };
            f.allocate_cell(key).unwrap().stun_remaining = STUN_DURATION;
            assert_eq!(Field::decode(&f.encode()).unwrap(), f);
            assert_eq!(f.stun(key), 120);
            assert_eq!(f.stun(Key { epoch: 2, ..key }), 0);
            let mut forged = f;
            forged.find_mut(key).unwrap().stun_remaining = 121;
            assert!(Field::decode(&forged.encode()).is_err());
            let mut reserved = f.encode();
            reserved[1600 + 28] = 1;
            assert!(Field::decode(&reserved).is_err());
            for _ in 0..119 {
                f.tick();
            }
            assert_eq!(f.stun(key), 1);
            f.tick();
            assert_eq!(f.stun(key), 0);
            assert_eq!(f.player.rng, 7);
            assert_eq!(Field::decode(&f.encode()).unwrap(), f);
            f.find_mut(key).unwrap().stun_remaining = 1;
            assert!(f.remove(key));
            assert_eq!(f.stun(key), 0);
        }
    }
}
