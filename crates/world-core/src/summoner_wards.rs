//! Persistent party Wards and source-bound ordinary-enemy debuffs. Favor itself
//! is a live aura; only its resource pulse phase is retained here.
use crate::{attributes::Values, physical::Fighter, skillchains::Element, summoner_pacts::Effect};
pub const SOURCE: &str = include_str!("../content/campaign/summoner-wards.txt");
pub const RECORD_SIZE: usize = 2048;
pub const ACTORS: usize = 7;
pub const MAX_DURATION: u32 = 54000;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Buff {
    pub remaining: u32,
    pub power: u16,
    pub pool: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Row {
    effects: [Buff; 24],
    attributes: [Buff; 7],
    phase: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyEffect {
    LunarCry,
    UltimateTerror,
    EvasionDown,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct EnemyRow {
    id: u32,
    effects: [Buff; 3],
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct PetBlock {
    generation: u32,
    owner: u32,
    scene: u64,
    population: u64,
    effects: [Buff; 3],
}
impl PetBlock {
    fn matches(self, p: crate::pets::State) -> bool {
        p.alive()
            && p.placed()
            && self.generation == p.generation()
            && self.owner == pet_owner(p)
            && self.scene == p.scene()
            && self.population == p.population()
    }
}
fn pet_owner(p: crate::pets::State) -> u32 {
    match p.owner() {
        Some(crate::pets::Owner::Hostile(id)) => id,
        _ => 0,
    }
}
fn effect_index(e: EnemyEffect) -> usize {
    match e {
        EnemyEffect::LunarCry => 0,
        EnemyEffect::UltimateTerror => 1,
        EnemyEffect::EvasionDown => 2,
    }
}
fn debuff_valid(b: Buff, index: usize) -> bool {
    if b.remaining == 0 {
        b == Buff::default()
    } else {
        b.remaining <= 10800 && (1..=30).contains(&b.power) && b.pool == [530, 659, 578][index]
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    pet_blocks: [PetBlock; 2],
    rows: [Row; 7],
    scene: u64,
    population: u64,
    enemies: [EnemyRow; 11],
}
fn slot(e: Effect) -> Option<usize> {
    match e {
        Effect::Defense => Some(0),
        Effect::Attack => Some(1),
        Effect::AccuracyEvasion => Some(2),
        Effect::Stoneskin => Some(3),
        Effect::Blink => Some(4),
        Effect::Haste => Some(5),
        Effect::IceSpikes => Some(6),
        Effect::ShockSpikes => Some(7),
        Effect::Enthunder => Some(8),
        Effect::Phalanx => Some(9),
        Effect::MagicStats => Some(10),
        Effect::PerfectDefense => Some(11),
        _ => None,
    }
}
fn max_power(slot: usize) -> u16 {
    match slot {
        0 | 1 | 2 | 5 | 10 => 50,
        3 => 350,
        4 => 3,
        6..=9 => 50,
        11 => 95,
        _ => 0,
    }
}
fn pool_slot(slot: usize) -> bool {
    matches!(slot, 3 | 4)
}
impl Field {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn effect(self, target: u8, e: Effect) -> Buff {
        self.rows
            .get(usize::from(target))
            .and_then(|r| slot(e).map(|i| r.effects[i]))
            .unwrap_or_default()
    }
    pub fn apply(&mut self, target: u8, e: Effect, power: u16, ticks: u32) -> bool {
        let Some(i) = slot(e) else { return false };
        let Some(row) = self.rows.get_mut(usize::from(target)) else {
            return false;
        };
        if power == 0 || power > max_power(i) || ticks == 0 || ticks > MAX_DURATION {
            return false;
        }
        let old = row.effects[i];
        if (i == 6 && row.effects[7].power > power) || (i == 7 && row.effects[6].power > power) {
            return false;
        }
        if old.power > power
            || old.power == power && old.remaining >= ticks && (!pool_slot(i) || old.pool == power)
        {
            return false;
        }
        if i == 6 {
            row.effects[7] = Buff::default()
        }
        if i == 7 {
            row.effects[6] = Buff::default()
        }
        row.effects[i] = Buff {
            remaining: ticks,
            power,
            pool: if pool_slot(i) { power } else { 0 },
        };
        true
    }
    pub fn apply_attribute(&mut self, target: u8, index: usize, power: u16, ticks: u32) -> bool {
        let Some(b) = self
            .rows
            .get_mut(usize::from(target))
            .and_then(|r| r.attributes.get_mut(index))
        else {
            return false;
        };
        if power == 0
            || power > 30
            || ticks == 0
            || ticks > MAX_DURATION
            || b.power > power
            || b.power == power && b.remaining >= ticks
        {
            return false;
        }
        *b = Buff {
            remaining: ticks,
            power,
            pool: 0,
        };
        true
    }
    pub fn attributes(self, target: u8, mut v: Values) -> Values {
        if let Some(r) = self.rows.get(usize::from(target)) {
            for (n, b) in v.0.iter_mut().zip(r.attributes) {
                *n = n.saturating_add(b.power).min(999)
            }
        }
        v
    }
    pub fn attack_percent(self, t: u8) -> u16 {
        self.effect(t, Effect::Attack).power
    }
    pub fn defense_percent(self, t: u8) -> u16 {
        self.effect(t, Effect::Defense).power
    }
    pub fn accuracy(self, t: u8) -> u16 {
        self.effect(t, Effect::AccuracyEvasion).power
    }
    pub fn evasion(self, t: u8) -> u16 {
        self.effect(t, Effect::AccuracyEvasion).power
    }
    pub fn magic_attack(self, t: u8) -> u16 {
        self.effect(t, Effect::MagicStats).power
    }
    pub fn magic_defense(self, t: u8) -> u16 {
        self.effect(t, Effect::MagicStats)
            .power
            .max(self.effect(t, Effect::Defense).power)
    }
    pub fn haste_percent(self, t: u8) -> u16 {
        self.effect(t, Effect::Haste).power
    }
    pub fn enspell_damage(self, t: u8) -> u16 {
        self.effect(t, Effect::Enthunder).power
    }
    pub fn phalanx(self, t: u8) -> u16 {
        self.effect(t, Effect::Phalanx).power
    }
    pub fn perfect_defense_percent(self, t: u8) -> u16 {
        self.effect(t, Effect::PerfectDefense).power
    }
    pub fn status_guard(self, t: u8) -> bool {
        self.perfect_defense_percent(t) > 0
    }
    pub fn consume_blink(&mut self, t: u8) -> bool {
        let Some(b) = self.rows.get_mut(usize::from(t)).map(|r| &mut r.effects[4]) else {
            return false;
        };
        if b.pool == 0 {
            return false;
        }
        b.pool -= 1;
        if b.pool == 0 {
            *b = Buff::default()
        }
        true
    }
    /// The caller applies bracing/Phalanx/PerfectDefense before this finite pool.
    pub fn absorb(&mut self, t: u8, amount: u16) -> u16 {
        let Some(b) = self.rows.get_mut(usize::from(t)).map(|r| &mut r.effects[3]) else {
            return amount;
        };
        let n = amount.min(b.pool);
        b.pool -= n;
        if b.pool == 0 {
            *b = Buff::default()
        }
        amount - n
    }
    pub fn spikes(self, t: u8) -> Option<(Element, u16)> {
        let ice = self.effect(t, Effect::IceSpikes).power;
        let lightning = self.effect(t, Effect::ShockSpikes).power;
        if ice > 0 {
            Some((Element::Ice, ice))
        } else if lightning > 0 {
            Some((Element::Lightning, lightning))
        } else {
            None
        }
    }
    pub fn reduce_damage(self, t: u8, amount: u16, magical: bool) -> u16 {
        let amount = if magical {
            u32::from(amount) * 100 / (100 + u32::from(self.magic_defense(t)))
        } else {
            u32::from(amount)
        };
        ((amount.saturating_sub(u32::from(self.phalanx(t))))
            * (100 - u32::from(self.perfect_defense_percent(t)))
            / 100) as u16
    }
    pub fn resource_pulse(&mut self, t: u8, hp: u16, mp: u16) -> (u16, u16) {
        let Some(row) = self.rows.get_mut(usize::from(t)) else {
            return (0, 0);
        };
        if hp == 0 && mp == 0 {
            return (0, 0);
        }
        if row.phase == 0 {
            row.phase = 180
        }
        row.phase -= 1;
        if row.phase == 0 {
            row.phase = 180;
            (hp, mp)
        } else {
            (0, 0)
        }
    }
    pub fn pulse_phase(self, t: u8) -> u16 {
        self.rows.get(usize::from(t)).map_or(0, |r| r.phase)
    }
    /// Settle one mutually exclusive native/Ward family without changing any
    /// other effect or its resource pulse phase. This never restores a pool.
    pub fn clear_effect(&mut self, target: u8, effect: Effect) -> bool {
        let Some(index) = slot(effect) else {
            return false;
        };
        let Some(row) = self.rows.get_mut(usize::from(target)) else {
            return false;
        };
        let changed = row.effects[index] != Buff::default();
        row.effects[index] = Buff::default();
        changed
    }
    pub fn clear(&mut self, t: u8) {
        if let Some(r) = self.rows.get_mut(usize::from(t)) {
            *r = Row::default()
        }
    }
    pub fn tick(&mut self) {
        for b in &mut self.pet_blocks {
            for e in &mut b.effects {
                e.remaining = e.remaining.saturating_sub(1);
                if e.remaining == 0 {
                    *e = Buff::default()
                }
            }
            if b.effects == [Buff::default(); 3] {
                *b = PetBlock::default()
            }
        }
        for r in &mut self.rows {
            for b in r.effects.iter_mut().chain(r.attributes.iter_mut()) {
                b.remaining = b.remaining.saturating_sub(1);
                if b.remaining == 0 {
                    *b = Buff::default()
                }
            }
        }
        for r in &mut self.enemies {
            for b in &mut r.effects {
                b.remaining = b.remaining.saturating_sub(1);
                if b.remaining == 0 {
                    *b = Buff::default()
                }
            }
            if r.effects == [Buff::default(); 3] {
                *r = EnemyRow::default()
            }
        }
        self.canonicalize_enemies();
    }
    pub fn arrive(&mut self) {
        self.scene = 0;
        self.population = 0;
        self.enemies = [EnemyRow::default(); 11];
        self.pet_blocks = [PetBlock::default(); 2];
    }
    pub fn enemy_scene(self) -> Option<(u64, u64)> {
        (self.scene != 0).then_some((self.scene, self.population))
    }
    pub fn enemy_ids(self) -> impl Iterator<Item = u32> {
        self.enemies.into_iter().filter(|r| r.id != 0).map(|r| r.id)
    }
    pub fn enemy_effect(self, id: u32, e: EnemyEffect) -> Buff {
        self.enemies
            .into_iter()
            .find(|r| r.id == id)
            .map_or(Buff::default(), |r| {
                r.effects[match e {
                    EnemyEffect::LunarCry => 0,
                    EnemyEffect::UltimateTerror => 1,
                    EnemyEffect::EvasionDown => 2,
                }]
            })
    }
    pub fn apply_enemy(
        &mut self,
        scene: u64,
        population: u64,
        id: u32,
        e: EnemyEffect,
        power: u16,
        ticks: u32,
    ) -> bool {
        if scene == 0
            || population == 0
            || id == 0
            || power == 0
            || power > 30
            || ticks == 0
            || ticks > 10800
            || self.scene != 0 && (scene != self.scene || population != self.population)
        {
            return false;
        }
        let index = match e {
            EnemyEffect::LunarCry => 0,
            EnemyEffect::UltimateTerror => 1,
            EnemyEffect::EvasionDown => 2,
        };
        let Some(at) = self
            .enemies
            .iter()
            .position(|r| r.id == id)
            .or_else(|| self.enemies.iter().position(|r| r.id == 0))
        else {
            return false;
        };
        let b = self.enemies[at].effects[index];
        if b.power > power || b.power == power && b.remaining >= ticks {
            return false;
        }
        self.scene = scene;
        self.population = population;
        self.enemies[at].id = id;
        self.enemies[at].effects[index] = Buff {
            remaining: ticks,
            power,
            pool: [530, 659, 578][index],
        };
        self.enemies
            .sort_by_key(|r| if r.id == 0 { u32::MAX } else { r.id });
        true
    }
    pub fn clear_enemy(&mut self, id: u32) {
        for r in &mut self.enemies {
            if r.id == id {
                *r = EnemyRow::default()
            }
        }
        self.canonicalize_enemies()
    }
    fn canonicalize_enemies(&mut self) {
        self.enemies
            .sort_by_key(|r| if r.id == 0 { u32::MAX } else { r.id });
        if self.enemies.iter().all(|r| r.id == 0) {
            self.scene = 0;
            self.population = 0
        }
    }
    pub fn enemy_fighter(self, id: u32, mut f: Fighter) -> Fighter {
        let lunar = self.enemy_effect(id, EnemyEffect::LunarCry).power;
        f.accuracy = f.accuracy.saturating_sub(lunar);
        f.evasion = f
            .evasion
            .saturating_sub(lunar.max(self.enemy_effect(id, EnemyEffect::EvasionDown).power));
        let drain = self.enemy_effect(id, EnemyEffect::UltimateTerror).power;
        if drain > 0 {
            let old = f.stats;
            for n in &mut f.stats.0 {
                *n = n.saturating_sub(drain).max(1)
            }
            let scale = |v: u16| if f.staff { v * 3 / 4 } else { v / 2 };
            f.attack = f
                .attack
                .saturating_sub(scale(old.0[0]).saturating_sub(scale(f.stats.0[0])));
            f.defense = f.defense.saturating_sub(old.0[2] / 2 - f.stats.0[2] / 2);
            f.accuracy = f
                .accuracy
                .saturating_sub(scale(old.0[1]).saturating_sub(scale(f.stats.0[1])));
            f.evasion = f.evasion.saturating_sub(old.0[3] / 2 - f.stats.0[3] / 2)
        }
        f
    }
    pub fn validate(self) -> Result<(), String> {
        for r in self.rows {
            if r.phase > 180 {
                return Err("Invalid Summoner resource pulse phase".into());
            }
            for (i, b) in r.effects.into_iter().enumerate() {
                if b.remaining == 0 {
                    if b != Buff::default() {
                        return Err("Expired Ward contains data".into());
                    }
                } else if b.remaining > MAX_DURATION
                    || b.power == 0
                    || b.power > max_power(i)
                    || pool_slot(i) && (b.pool == 0 || b.pool > b.power)
                    || !pool_slot(i) && b.pool != 0
                {
                    return Err("Invalid Ward potency/duration/pool".into());
                }
            }
            if r.effects[6].remaining > 0 && r.effects[7].remaining > 0 {
                return Err("Conflicting Ward spikes".into());
            }
            for b in r.attributes {
                if b.remaining == 0 && b != Buff::default()
                    || b.remaining > MAX_DURATION
                    || b.remaining > 0 && (b.power == 0 || b.power > 30 || b.pool != 0)
                {
                    return Err("Invalid Ward attribute".into());
                }
            }
        }
        for (i, b) in self.pet_blocks.into_iter().enumerate() {
            if b == PetBlock::default() {
                continue;
            }
            if b.generation == 0
                || b.scene == 0
                || b.population == 0
                || i == 0 && b.owner != 0
                || i == 1 && b.owner == 0
                || b.effects == [Buff::default(); 3]
                || b.effects
                    .into_iter()
                    .enumerate()
                    .any(|(i, e)| !debuff_valid(e, i))
            {
                return Err("Invalid typed pet Ward debuff".into());
            }
        }
        let mut prior = 0;
        let mut empty = false;
        for r in self.enemies {
            if r.id == 0 {
                empty = true;
                if r != EnemyRow::default() {
                    return Err("Empty Ward enemy contains data".into());
                }
                continue;
            }
            if empty || r.id <= prior || r.effects == [Buff::default(); 3] {
                return Err("Invalid Ward enemy ordering".into());
            }
            prior = r.id;
            for (i, b) in r.effects.into_iter().enumerate() {
                if b.remaining == 0 && b != Buff::default()
                    || b.remaining > 10800
                    || b.remaining > 0
                        && (b.power == 0 || b.power > 30 || b.pool != [530, 659, 578][i])
                {
                    return Err("Invalid source-bound Ward enemy effect".into());
                }
            }
        }
        if (prior != 0) != (self.scene != 0 && self.population != 0)
            || prior == 0 && (self.scene != 0 || self.population != 0)
        {
            return Err("Ward enemy effects lack scene/population".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return b;
        }
        b[..4].copy_from_slice(b"SWD1");
        put32(&mut b, 4, 1);
        put64(&mut b, 8, identity());
        put64(&mut b, 16, self.scene);
        put64(&mut b, 24, self.population);
        for (i, r) in self.rows.into_iter().enumerate() {
            let at = 32 + i * 256;
            for (j, v) in r.effects[..12].iter().copied().enumerate() {
                encode_buff(v, &mut b[at + j * 8..at + j * 8 + 8])
            }
            for (j, v) in r.attributes.into_iter().enumerate() {
                encode_buff(v, &mut b[at + 192 + j * 8..at + 192 + j * 8 + 8])
            }
            put16(&mut b, at + 248, r.phase)
        }
        for (i, r) in self.pet_blocks.into_iter().enumerate() {
            let at = 128 + i * 48;
            put32(&mut b, at, r.generation);
            put32(&mut b, at + 4, r.owner);
            put64(&mut b, at + 8, r.scene);
            put64(&mut b, at + 16, r.population);
            for (j, v) in r.effects.into_iter().enumerate() {
                let at = at + 24 + j * 5;
                put16(&mut b, at, v.remaining as u16);
                b[at + 2] = v.power as u8;
                put16(&mut b, at + 3, v.pool)
            }
        }
        for (i, r) in self.enemies.into_iter().enumerate() {
            let at = 1824 + i * 20;
            put32(&mut b, at, r.id);
            for (j, v) in r.effects.into_iter().enumerate() {
                let at = at + 4 + j * 5;
                put16(&mut b, at, v.remaining as u16);
                b[at + 2] = v.power as u8;
                put16(&mut b, at + 3, v.pool)
            }
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid Ward record extent".into());
        }
        if b.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"SWD1" || get32(b, 4) != 1 || get64(b, 8) != identity() {
            return Err("Unknown Ward record/source; preserve save".into());
        }
        let mut f = Self {
            scene: get64(b, 16),
            population: get64(b, 24),
            ..Self::default()
        };
        for (i, r) in f.rows.iter_mut().enumerate() {
            let at = 32 + i * 256;
            for (j, v) in r.effects[..12].iter_mut().enumerate() {
                *v = decode_buff(&b[at + j * 8..at + j * 8 + 8])
            }
            for (j, v) in r.attributes.iter_mut().enumerate() {
                *v = decode_buff(&b[at + 192 + j * 8..at + 192 + j * 8 + 8])
            }
            r.phase = get16(b, at + 248)
        }
        for (i, r) in f.pet_blocks.iter_mut().enumerate() {
            let at = 128 + i * 48;
            r.generation = get32(b, at);
            r.owner = get32(b, at + 4);
            r.scene = get64(b, at + 8);
            r.population = get64(b, at + 16);
            for (j, v) in r.effects.iter_mut().enumerate() {
                let at = at + 24 + j * 5;
                *v = Buff {
                    remaining: u32::from(get16(b, at)),
                    power: u16::from(b[at + 2]),
                    pool: get16(b, at + 3),
                }
            }
        }
        for (i, r) in f.enemies.iter_mut().enumerate() {
            let at = 1824 + i * 20;
            r.id = get32(b, at);
            for (j, v) in r.effects.iter_mut().enumerate() {
                let at = at + 4 + j * 5;
                *v = Buff {
                    remaining: u32::from(get16(b, at)),
                    power: u16::from(b[at + 2]),
                    pool: get16(b, at + 3),
                }
            }
        }
        f.validate()?;
        if f.encode() != b {
            return Err("Noncanonical Ward record/padding".into());
        }
        Ok(f)
    }
}
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
pub fn validate_definition() -> Result<(), String> {
    const POLICY:[&str;8]=["FFXI_SUMMONER_WARDS 1","record SWD1 revision1 fixed2048 header32 seven256 row0-padding-pet2x48 enemy11x20 reserved4","policy party0-through6 only living-active-actual-recipients no-pet-actor7 source-completion-range10-LOS no-decode-grant","policy persistent-Wards-survive-avatar-dismiss-and-travel clocks-freeze-pause no-offline-ticks stronger-replaces weaker-refused equal-refreshes","policy rows12x8 reserve96 seven-attributes8 pulse2 reserved6 DEF10 ATK15 ACCEVA15 Stoneskin200 Blink2 Haste15 Spikes12 Enspell12 Phalanx13 MagicStats10 PerfectDefense90","policy live-Favor-derived-from-present-source-position-skill-ramp no-persistent-aura-buff phase180-retained-while-inactive no-immediate-heal-refresh","policy enemy11rows scene-population-bound LunarCry530 ACCEVA15 UltimateTerror659 sevenstats10 TailWhip578 EVA15 compact3x5-plus1 shared-actual-fighter-consumers no-gravity-substitute travel-clear","policy native-Blink-and-Stoneskin-share-Ward-family strongest-remaining-pool native-wins-equal settlement-clears-weaker-no-stack-no-refill preserve-other-effects-and-pulse"];
    if !SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq(POLICY)
    {
        return Err("Unknown Ward policy".into());
    }
    Ok(())
}

fn encode_buff(v: Buff, b: &mut [u8]) {
    put32(b, 0, v.remaining);
    put16(b, 4, v.power);
    put16(b, 6, v.pool)
}
fn decode_buff(b: &[u8]) -> Buff {
    Buff {
        remaining: get32(b, 0),
        power: get16(b, 4),
        pool: get16(b, 6),
    }
}
fn put16(b: &mut [u8], i: usize, n: u16) {
    b[i..i + 2].copy_from_slice(&n.to_le_bytes())
}
fn put32(b: &mut [u8], i: usize, n: u32) {
    b[i..i + 4].copy_from_slice(&n.to_le_bytes())
}
fn put64(b: &mut [u8], i: usize, n: u64) {
    b[i..i + 8].copy_from_slice(&n.to_le_bytes())
}
fn get16(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes(b[i..i + 2].try_into().unwrap())
}
fn get32(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
fn get64(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(b[i..i + 8].try_into().unwrap())
}
impl Field {
    pub fn pet_effect(self, p: crate::pets::State, e: EnemyEffect) -> Buff {
        let index = usize::from(matches!(p.owner(), Some(crate::pets::Owner::Hostile(_))));
        let b = self.pet_blocks[index];
        if b.matches(p) {
            b.effects[effect_index(e)]
        } else {
            Buff::default()
        }
    }
    pub fn apply_pet(
        &mut self,
        p: crate::pets::State,
        e: EnemyEffect,
        power: u16,
        ticks: u32,
    ) -> bool {
        if !p.alive()
            || !p.placed()
            || p.owner().is_none()
            || power == 0
            || power > 30
            || ticks == 0
            || ticks > 10800
        {
            return false;
        }
        let index = usize::from(matches!(p.owner(), Some(crate::pets::Owner::Hostile(_))));
        let b = &mut self.pet_blocks[index];
        if !b.matches(p) {
            *b = PetBlock {
                generation: p.generation(),
                owner: pet_owner(p),
                scene: p.scene(),
                population: p.population(),
                ..PetBlock::default()
            }
        }
        let i = effect_index(e);
        let old = b.effects[i];
        if old.power > power || old.power == power && old.remaining >= ticks {
            return false;
        }
        b.effects[i] = Buff {
            remaining: ticks,
            power,
            pool: [530, 659, 578][i],
        };
        true
    }
    pub fn validate_pets(self, pets: crate::pets::Field) -> Result<(), String> {
        for (b, p) in self
            .pet_blocks
            .into_iter()
            .zip([pets.player(), pets.hostile()])
        {
            if b != PetBlock::default() && !b.matches(p) {
                return Err("Ward debuff lost its actual typed pet source/generation".into());
            }
        }
        Ok(())
    }
    pub fn reconcile_pets(&mut self, pets: crate::pets::Field) {
        for (b, p) in self
            .pet_blocks
            .iter_mut()
            .zip([pets.player(), pets.hostile()])
        {
            if !b.matches(p) {
                *b = PetBlock::default()
            }
        }
    }
    pub fn pet_fighter(self, p: crate::pets::State, f: Fighter) -> Fighter {
        let index = usize::from(matches!(p.owner(), Some(crate::pets::Owner::Hostile(_))));
        if !self.pet_blocks[index].matches(p) {
            return f;
        }
        let mut temp = Self::default();
        temp.enemies[0] = EnemyRow {
            id: 1,
            effects: self.pet_blocks[index].effects,
        };
        temp.enemy_fighter(1, f)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fighter() -> Fighter {
        Fighter {
            level: 75,
            stats: Values([60; 7]),
            damage: 30,
            rank: 3,
            attack: 200,
            defense: 150,
            accuracy: 180,
            evasion: 160,
            staff: false,
            critical: false,
            critical_bonus: 0,
            critical_evasion: 0,
            critical_damage: 0,
            critical_defense: 0,
            damage_limit: 0,
            immune: false,
        }
    }
    #[test]
    fn summoner_ward_family_clear_never_changes_other_effects_or_refills_phase() {
        let mut f = Field::default();
        assert!(f.apply(0, Effect::Stoneskin, 200, 180));
        assert!(f.apply(0, Effect::Haste, 15, 180));
        assert_eq!(f.resource_pulse(0, 6, 3), (0, 0));
        let phase = f.pulse_phase(0);
        assert_eq!(f.absorb(0, 23), 0);
        assert!(f.clear_effect(0, Effect::Stoneskin));
        assert!(!f.clear_effect(0, Effect::Stoneskin));
        assert_eq!(f.effect(0, Effect::Stoneskin), Buff::default());
        assert_eq!(f.haste_percent(0), 15);
        assert_eq!(f.pulse_phase(0), phase);
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
    }
    #[test]
    fn summoner_wards_real_pools_stats_haste_and_status_protection_continue_exactly() {
        validate_definition().unwrap();
        let mut f = Field::default();
        assert_eq!(f.encode(), [0; RECORD_SIZE]);
        for (e, p) in [
            (Effect::Defense, 10),
            (Effect::Attack, 15),
            (Effect::AccuracyEvasion, 15),
            (Effect::Stoneskin, 200),
            (Effect::Blink, 2),
            (Effect::Haste, 15),
            (Effect::Enthunder, 12),
            (Effect::Phalanx, 13),
            (Effect::MagicStats, 10),
            (Effect::PerfectDefense, 90),
        ] {
            assert!(f.apply(0, e, p, 10800))
        }
        for i in 0..7 {
            assert!(f.apply_attribute(0, i, 7, 10800))
        }
        assert_eq!(f.attributes(0, Values([60; 7])), Values([67; 7]));
        assert_eq!(
            (
                f.attack_percent(0),
                f.defense_percent(0),
                f.accuracy(0),
                f.evasion(0)
            ),
            (15, 10, 15, 15)
        );
        assert_eq!(
            (f.haste_percent(0), f.enspell_damage(0), f.phalanx(0)),
            (15, 12, 13)
        );
        assert!(f.status_guard(0));
        assert_eq!(f.reduce_damage(0, 113, false), 10);
        assert!(f.consume_blink(0));
        assert_eq!(f.absorb(0, 80), 0);
        assert_eq!(f.effect(0, Effect::Stoneskin).pool, 120);
        let mut saved = Field::decode(&f.encode()).unwrap();
        assert_eq!(f, saved);
        assert!(saved.consume_blink(0));
        assert!(!saved.consume_blink(0));
        assert_eq!(saved.absorb(0, 150), 30);
        saved.arrive();
        assert_eq!(saved.haste_percent(0), 15);
        assert_eq!(saved.effect(0, Effect::Stoneskin), Buff::default());
    }
    #[test]
    fn summoner_wards_weak_replacements_refuse_and_actual_recipient_spikes_are_exclusive() {
        let mut f = Field::default();
        assert!(f.apply(6, Effect::IceSpikes, 12, 180));
        assert_eq!(f.spikes(6), Some((Element::Ice, 12)));
        assert!(f.apply(6, Effect::ShockSpikes, 12, 180));
        assert_eq!(f.spikes(6), Some((Element::Lightning, 12)));
        assert_eq!(f.effect(6, Effect::IceSpikes), Buff::default());
        let before = f;
        assert!(!f.apply(7, Effect::Haste, 15, 180));
        assert!(!f.apply(6, Effect::ShockSpikes, 11, 181));
        assert!(!f.apply(6, Effect::Physical, 12, 180));
        assert_eq!(f, before);
        for _ in 0..180 {
            f.tick()
        }
        assert!(!f.used());
    }
    #[test]
    fn summoner_favor_resource_phase_is_saved_relative_and_inactive_time_cannot_grant_a_pulse() {
        let mut f = Field::default();
        for _ in 0..179 {
            assert_eq!(f.resource_pulse(3, 6, 3), (0, 0))
        }
        assert_eq!(f.pulse_phase(3), 1);
        let mut saved = Field::decode(&f.encode()).unwrap();
        for _ in 0..1000 {
            f.tick();
            assert_eq!(f.resource_pulse(3, 0, 0), (0, 0))
        }
        assert_eq!(f.pulse_phase(3), 1);
        f.arrive();
        assert_eq!(f.resource_pulse(3, 6, 3), (6, 3));
        assert_eq!(saved.resource_pulse(3, 6, 3), (6, 3));
        assert_eq!(f, saved);
        f.clear(3);
        assert_eq!(f.resource_pulse(3, 6, 3), (0, 0));
    }
    #[test]
    fn summoner_native_enemy_effects_use_real_acc_eva_and_all_seven_stats_without_gravity() {
        let mut f = Field::default();
        assert!(f.apply_enemy(10, 20, 17, EnemyEffect::LunarCry, 15, 10800));
        assert!(f.apply_enemy(10, 20, 17, EnemyEffect::EvasionDown, 20, 7200));
        assert!(f.apply_enemy(10, 20, 17, EnemyEffect::UltimateTerror, 10, 10800));
        let adjusted = f.enemy_fighter(17, fighter());
        assert_eq!(adjusted.stats, Values([50; 7]));
        assert_eq!(
            (
                adjusted.attack,
                adjusted.defense,
                adjusted.accuracy,
                adjusted.evasion
            ),
            (195, 145, 160, 135)
        );
        let saved = Field::decode(&f.encode()).unwrap();
        assert_eq!(saved, f);
        assert_eq!(f.enemy_fighter(19, fighter()), fighter());
        let before = f;
        assert!(!f.apply_enemy(11, 20, 18, EnemyEffect::LunarCry, 15, 100));
        assert_eq!(f, before);
        f.arrive();
        assert_eq!(f.enemy_fighter(17, fighter()), fighter());
        assert!(!f.used());
    }
    #[test]
    fn summoner_typed_pet_effects_bind_real_owner_generation_and_never_alias_native_owner() {
        let mut pet = crate::pets::State::default();
        pet.admit(
            crate::pets::Admission::called(crate::pets::Owner::Hostile(17), 4, 50, 10, 20).unwrap(),
        )
        .unwrap();
        assert!(pet.place(10, 20, glam::Vec3::ZERO, 0.));
        let mut pets = crate::pets::Field::default();
        *pets.hostile_mut() = pet;
        let mut f = Field::default();
        assert!(f.apply_pet(pet, EnemyEffect::LunarCry, 15, 180));
        assert!(f.apply_pet(pet, EnemyEffect::UltimateTerror, 10, 180));
        f.validate().unwrap();
        f.validate_pets(pets).unwrap();
        let mut saved = Field::decode(&f.encode()).unwrap();
        assert_eq!(saved, f);
        assert_eq!(f.enemy_fighter(17, fighter()), fighter());
        assert_eq!(f.pet_fighter(pet, fighter()).stats, Values([50; 7]));
        pets.hostile_mut().retire();
        assert!(f.validate_pets(pets).is_err());
        saved.reconcile_pets(pets);
        assert!(!saved.used());
        f.arrive();
        assert!(!f.used());
    }
    #[test]
    fn summoner_ward_codec_rejects_padding_unbounded_pools_source_and_enemy_scene_forgery() {
        let mut f = Field::default();
        assert!(f.apply(1, Effect::Stoneskin, 200, 54000));
        for at in [167, 250, 32 + 256 + 96, 2044, 2047] {
            let mut b = f.encode();
            b[at] = 1;
            assert!(Field::decode(&b).is_err(), "padding {at}")
        }
        let mut b = f.encode();
        let at = 32 + 256 + 3 * 8;
        b[at + 6..at + 8].copy_from_slice(&201u16.to_le_bytes());
        assert!(Field::decode(&b).is_err());
        assert!(f.apply_enemy(10, 20, 17, EnemyEffect::EvasionDown, 15, 10800));
        let mut b = f.encode();
        b[16..24].fill(0);
        assert!(Field::decode(&b).is_err());
        b = f.encode();
        b[1824 + 4 + 2 * 5 + 3] = 0;
        assert!(Field::decode(&b).is_err());
    }
}
