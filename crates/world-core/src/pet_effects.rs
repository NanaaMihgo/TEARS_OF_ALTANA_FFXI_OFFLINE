//! Saved pet-only spell effects, separate from native actor0..6 effect tables.
//! Magnitudes mirror the existing authored offline combat policy. Identity binds
//! each block to one actual owner/generation; replacing a pet never inherits it.
use crate::{pets, physical::Fighter, spellbook::Spell};
pub const RECORD_SIZE: usize = 256;
const POLICY: &str = "PFX1:1:fixed256:header16:two104:owner-generation:elemental6x5400-dot5-opposed-cycle:burn-int5:frost-dex5-acc10:choke-agi5-eva10:rasp-vit5-def15:shock-mnd5:drown-str5-atk15:shieldbreak-eva40-max18000:enspellII-six10800-threshold15:slow-friendly7x10800-fixed15percent-retain-travel:pet-local-SCB1x64-closing-only:wasp120-damage2-duration360-1080-paidTP-progress-exact:last-closing-WS2x16-in-friendly-tail:zero-padding";
const DOTS: [Spell; 6] = [
    Spell::Burn,
    Spell::Frost,
    Spell::Choke,
    Spell::Rasp,
    Spell::Shock,
    Spell::Drown,
];
const ENSPELLS: [Spell; 6] = [
    Spell::EnfireII,
    Spell::EnblizzardII,
    Spell::EnaeroII,
    Spell::EnstoneII,
    Spell::EnthunderII,
    Spell::EnwaterII,
];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Block {
    generation: u32,
    owner: u32,
    dots: [u16; 6],
    shield: u16,
    weakness: [u16; 6],
    chain: crate::skillchains::State,
    wasp_remaining: u16,
    wasp_elapsed: u16,
    wasp_duration: u16,
    last_ws: u16,
}
impl Block {
    fn active(self) -> bool {
        self.wasp_remaining > 0
            || self.chain != crate::skillchains::State::default()
            || self.shield != 0
            || self
                .dots
                .iter()
                .chain(self.weakness.iter())
                .any(|n| *n != 0)
    }
    fn matches(self, pet: pets::State) -> bool {
        pet.alive() && self.generation == pet.generation() && self.owner == owner(pet)
    }
    fn bind(&mut self, pet: pets::State) -> bool {
        if !pet.alive() || !pet.placed() {
            return false;
        }
        if !self.matches(pet) {
            *self = Self {
                generation: pet.generation(),
                owner: owner(pet),
                ..Self::default()
            };
        }
        true
    }
    fn canonicalize(&mut self) {
        if !self.active() {
            *self = Self::default();
        }
    }
}
fn chain_valid(b: Block) -> bool {
    let used = b.chain != crate::skillchains::State::default();
    if !used {
        return b.last_ws == 0;
    }
    let Ok(id) = crate::weapon_skills::Id::from_id(b.last_ws) else {
        return false;
    };
    b.chain
        .previous_weapon_skill()
        .is_none_or(|previous| previous == id)
}
fn wasp_valid(b: Block) -> bool {
    if b.wasp_remaining == 0 {
        return b.wasp_elapsed == 0 && b.wasp_duration == 0;
    }
    (360..=crate::poison::MAX_DURATION).contains(&b.wasp_duration)
        && b.wasp_remaining <= b.wasp_duration
        && b.wasp_elapsed < crate::poison::PERIOD
        && (b.wasp_duration - b.wasp_remaining) % crate::poison::PERIOD == b.wasp_elapsed
}
fn owner(pet: pets::State) -> u32 {
    match pet.owner() {
        Some(pets::Owner::Hostile(owner)) => owner,
        _ => 0,
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    blocks: [Block; 2],
    slow: [u16; 7],
}
impl Field {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    fn index(pet: pets::State) -> usize {
        usize::from(matches!(pet.owner(), Some(pets::Owner::Hostile(_))))
    }
    fn block(self, pet: pets::State) -> Block {
        let b = self.blocks[Self::index(pet)];
        if b.matches(pet) {
            b
        } else {
            Block::default()
        }
    }
    pub fn wasp_remaining(self, pet: pets::State) -> u16 {
        self.block(pet).wasp_remaining
    }
    pub fn apply_wasp(&mut self, pet: pets::State, tp: u16) -> bool {
        if !(1000..=3000).contains(&tp)
            || u32::from(pet.potency(pets::Status::Poison)) * u32::from(crate::poison::PERIOD)
                > u32::from(crate::poison::DAMAGE) * 180
        {
            return false;
        }
        let b = &mut self.blocks[Self::index(pet)];
        if !b.bind(pet) {
            return false;
        }
        b.wasp_duration = (u32::from(tp) * 360 / 1000) as u16;
        b.wasp_remaining = b.wasp_duration;
        b.wasp_elapsed = 0;
        true
    }
    pub fn clear_wasp(&mut self, pet: pets::State) -> bool {
        let b = &mut self.blocks[Self::index(pet)];
        if !b.matches(pet) {
            return false;
        }
        let changed = b.wasp_remaining > 0;
        b.wasp_remaining = 0;
        b.wasp_elapsed = 0;
        b.wasp_duration = 0;
        b.canonicalize();
        changed
    }
    pub fn prepare_poison(&mut self, pet: pets::State, power: u16) -> bool {
        if self.wasp_remaining(pet) > 0
            && u32::from(power) * u32::from(crate::poison::PERIOD)
                < u32::from(crate::poison::DAMAGE) * 180
        {
            return false;
        }
        self.clear_wasp(pet);
        true
    }
    pub fn previous_weapon_skills(self) -> impl Iterator<Item = crate::weapon_skills::Id> {
        self.blocks
            .into_iter()
            .filter_map(|b| crate::weapon_skills::Id::from_id(b.last_ws).ok())
    }
    pub fn validate_career(
        self,
        pets: pets::Field,
        career: crate::jobs::Career,
        weapon_skills: bool,
    ) -> Result<(), String> {
        self.validate(pets)?;
        if self.blocks[0].chain != crate::skillchains::State::default()
            || self.blocks[0].wasp_remaining > 0
        {
            return Err("Player pet offense effect lacks an actual NPC provenance".into());
        }
        for b in self.blocks {
            if b.chain != crate::skillchains::State::default() && !weapon_skills {
                return Err("Pet skillchain requires the earned weapon skill pack".into());
            }
            b.chain.validate_career(career)?;
        }
        Ok(())
    }
    pub fn elemental_remaining(self, pet: pets::State, spell: Spell) -> u16 {
        DOTS.iter()
            .position(|s| *s == spell)
            .map_or(0, |i| self.block(pet).dots[i])
    }
    pub fn shield_break_remaining(self, pet: pets::State) -> u16 {
        self.block(pet).shield
    }
    pub fn enspell_remaining(self, pet: pets::State, spell: Spell) -> u16 {
        ENSPELLS
            .iter()
            .position(|s| *s == spell)
            .map_or(0, |i| self.block(pet).weakness[i])
    }
    pub fn apply_elemental(&mut self, pet: pets::State, spell: Spell, divisor: u16) -> bool {
        let Some(i) = DOTS.iter().position(|s| *s == spell) else {
            return false;
        };
        if !matches!(divisor, 1 | 2 | 4) {
            return false;
        }
        let b = &mut self.blocks[Self::index(pet)];
        if !b.bind(pet) || b.dots[(i + 5) % 6] > 0 {
            return false;
        }
        b.dots[(i + 1) % 6] = 0;
        b.dots[i] = 5400 / divisor;
        true
    }
    pub fn apply_shield_break(&mut self, pet: pets::State, ticks: u16) -> bool {
        if ticks == 0 || ticks > 18000 {
            return false;
        }
        let b = &mut self.blocks[Self::index(pet)];
        if !b.bind(pet) {
            return false;
        }
        b.shield = ticks;
        true
    }
    pub fn apply_enspell_weakness(&mut self, pet: pets::State, spell: Spell) -> bool {
        let Some(i) = ENSPELLS.iter().position(|s| *s == spell) else {
            return false;
        };
        let b = &mut self.blocks[Self::index(pet)];
        if !b.bind(pet) {
            return false;
        }
        b.weakness[i] = 10800;
        true
    }
    /// Positive accuracy-threshold adjustment; never looks up the native owner.
    pub fn magic_resistance_bonus(self, pet: pets::State, spell: Spell) -> i16 {
        use crate::skillchains::Element;
        let b = self.block(pet);
        let elements = [
            Element::Water,
            Element::Fire,
            Element::Ice,
            Element::Wind,
            Element::Earth,
            Element::Lightning,
        ];
        let weakness = crate::skillchains::spell_element(spell).is_some_and(|element| {
            b.weakness
                .iter()
                .zip(elements)
                .any(|(n, e)| *n > 0 && e == element)
        });
        i16::from(if weakness { 15u8 } else { 0 })
            + if b.dots[4] > 0 { 5 } else { 0 }
            + if b.dots[0] > 0 && spell.elemental_attack() {
                5
            } else {
                0
            }
    }
    pub fn apply_fighter_modifiers(self, pet: pets::State, f: &mut Fighter) {
        use crate::attributes::Attribute;
        let b = self.block(pet);
        let attributes = [
            Attribute::Intelligence,
            Attribute::Dexterity,
            Attribute::Agility,
            Attribute::Vitality,
            Attribute::Mind,
            Attribute::Strength,
        ];
        for (i, a) in attributes.into_iter().enumerate() {
            if b.dots[i] > 0 {
                f.stats.0[a as usize] = f.stats.get(a).saturating_sub(5).max(1);
            }
        }
        if b.dots[1] > 0 {
            f.accuracy = f.accuracy.saturating_sub(10);
        }
        if b.dots[2] > 0 {
            f.evasion = f.evasion.saturating_sub(10);
        }
        if b.dots[3] > 0 {
            f.defense = f.defense.saturating_sub(15);
        }
        if b.dots[5] > 0 {
            f.attack = f.attack.saturating_sub(15);
        }
        if b.shield > 0 {
            f.evasion = f.evasion.saturating_sub(40);
        }
    }
    pub fn closing(
        &mut self,
        pet: pets::State,
        career: crate::jobs::Career,
        id: crate::weapon_skills::Id,
    ) -> Option<crate::skillchains::Closing> {
        let b = &mut self.blocks[Self::index(pet)];
        if !b.bind(pet) {
            return None;
        }
        b.last_ws = id.id();
        Some(b.chain.closing(career, id))
    }
    pub fn burst(self, pet: pets::State, spell: Spell) -> Option<crate::skillchains::Chain> {
        self.block(pet).chain.burst(spell)
    }
    /// Gives the window just opened on `pet` its length in ticks.
    pub fn set_burst_window(&mut self, pet: pets::State, ticks: u16) {
        self.blocks[Self::index(pet)].chain.set_burst_window(ticks);
    }
    /// How many skillchains in a row that window ends.
    pub fn links(self, pet: pets::State) -> u8 {
        self.block(pet).chain.links()
    }
    pub fn slow_remaining(self, actor: u8) -> u16 {
        self.slow.get(usize::from(actor)).copied().unwrap_or(0)
    }
    pub fn apply_slow(&mut self, actor: u8, ticks: u16) -> bool {
        if ticks == 0 || ticks > 10800 {
            return false;
        }
        let Some(n) = self.slow.get_mut(usize::from(actor)) else {
            return false;
        };
        *n = (*n).max(ticks);
        true
    }
    pub fn clear_slow(&mut self, actor: u8) -> bool {
        let Some(n) = self.slow.get_mut(usize::from(actor)) else {
            return false;
        };
        let changed = *n > 0;
        *n = 0;
        changed
    }
    pub fn slow_cycle(self, actor: u8, base: u16) -> u16 {
        if self.slow_remaining(actor) > 0 {
            ((u32::from(base) * 115).div_ceil(100))
                .max(u32::from(base.saturating_add(1)))
                .min(u32::from(u16::MAX)) as u16
        } else {
            base
        }
    }
    pub fn reconcile(&mut self, pets: pets::Field) {
        for (b, p) in self.blocks.iter_mut().zip([pets.player(), pets.hostile()]) {
            if !b.matches(p) {
                *b = Block::default();
            }
        }
    }
    pub fn arrive(&mut self, pets: pets::Field) {
        self.reconcile(pets);
        for b in &mut self.blocks {
            b.chain.clear();
            b.last_ws = 0;
            b.canonicalize();
        }
    }
    /// Returns requested periodic damage. Authority clamps actual HP and settles
    /// KO/source release; this pure clock never grants TP or native rewards.
    pub fn tick(&mut self, pets: pets::Field) -> [u16; 2] {
        self.reconcile(pets);
        let mut damage = [0; 2];
        for (i, b) in self.blocks.iter_mut().enumerate() {
            for n in &mut b.dots {
                if *n > 0 {
                    *n -= 1;
                    if n.is_multiple_of(180) {
                        damage[i] += 5;
                    }
                }
            }
            b.shield = b.shield.saturating_sub(1);
            for n in &mut b.weakness {
                *n = n.saturating_sub(1);
            }
            if b.wasp_remaining > 0 {
                b.wasp_remaining -= 1;
                b.wasp_elapsed += 1;
                if b.wasp_elapsed == crate::poison::PERIOD {
                    b.wasp_elapsed = 0;
                    damage[i] += crate::poison::DAMAGE;
                }
                if b.wasp_remaining == 0 {
                    b.wasp_duration = 0;
                    b.wasp_elapsed = 0;
                }
            }
            b.chain.tick();
            if b.chain == crate::skillchains::State::default() {
                b.last_ws = 0;
            }
            b.canonicalize();
        }
        for n in &mut self.slow {
            *n = n.saturating_sub(1);
        }
        damage
    }
    pub fn validate(self, pets: pets::Field) -> Result<(), String> {
        for (b, p) in self.blocks.into_iter().zip([pets.player(), pets.hostile()]) {
            if b.active() && !b.matches(p)
                || !b.active() && b != Block::default()
                || !wasp_valid(b)
                || !chain_valid(b)
                || b.shield > 18000
                || b.dots.iter().any(|n| *n > 5400)
                || b.weakness.iter().any(|n| *n > 10800)
                || (0..6).any(|i| b.dots[i] > 0 && b.dots[(i + 1) % 6] > 0)
            {
                return Err("Invalid generation-bound pet effect".into());
            }
        }
        for (b, p) in self.blocks.into_iter().zip([pets.player(), pets.hostile()]) {
            if b.wasp_remaining > 0 && p.remaining(pets::Status::Poison) > 0 {
                return Err("Wasp Sting and ordinary poison cannot coexist".into());
            }
        }
        if self.slow.iter().any(|n| *n > 10800) {
            return Err("Invalid shared Slow clock".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        if !self.used() {
            return [0; RECORD_SIZE];
        }
        let mut out = [0; RECORD_SIZE];
        out[..4].copy_from_slice(b"PFX1");
        out[4..8].copy_from_slice(&1u32.to_le_bytes());
        out[8..16].copy_from_slice(&crate::area::fingerprint(POLICY.as_bytes()).to_le_bytes());
        for (i, b) in self.blocks.into_iter().enumerate() {
            let at = 16 + i * 104;
            out[at..at + 4].copy_from_slice(&b.generation.to_le_bytes());
            out[at + 4..at + 8].copy_from_slice(&b.owner.to_le_bytes());
            for (j, n) in b
                .dots
                .into_iter()
                .chain([b.shield])
                .chain(b.weakness)
                .enumerate()
            {
                out[at + 8 + j * 2..at + 10 + j * 2].copy_from_slice(&n.to_le_bytes());
            }
        }
        for (i, b) in self.blocks.into_iter().enumerate() {
            let at = 16 + i * 104;
            for (j, n) in [b.wasp_remaining, b.wasp_elapsed, b.wasp_duration]
                .into_iter()
                .enumerate()
            {
                out[at + 34 + j * 2..at + 36 + j * 2].copy_from_slice(&n.to_le_bytes());
            }
        }
        for (i, b) in self.blocks.into_iter().enumerate() {
            if b.chain != crate::skillchains::State::default() {
                let at = 16 + i * 104 + 40;
                out[at..at + 64].copy_from_slice(&b.chain.encode());
            }
        }
        for (i, b) in self.blocks.into_iter().enumerate() {
            out[238 + i * 2..240 + i * 2].copy_from_slice(&b.last_ws.to_le_bytes());
        }
        for (i, n) in self.slow.into_iter().enumerate() {
            out[224 + i * 2..226 + i * 2].copy_from_slice(&n.to_le_bytes());
        }
        out
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid pet effect extent".into());
        }
        if bytes.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        if &bytes[..4] != b"PFX1"
            || bytes[4..8] != 1u32.to_le_bytes()
            || bytes[8..16] != crate::area::fingerprint(POLICY.as_bytes()).to_le_bytes()
        {
            return Err("Unknown pet effect identity; preserve save".into());
        }
        let word = |at| u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap());
        let mut s = Self::default();
        for (i, b) in s.blocks.iter_mut().enumerate() {
            let at = 16 + i * 104;
            b.generation = u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
            b.owner = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap());
            b.dots = std::array::from_fn(|j| word(at + 8 + j * 2));
            b.shield = word(at + 20);
            b.weakness = std::array::from_fn(|j| word(at + 22 + j * 2));
            b.last_ws = word(238 + i * 2);
            b.wasp_remaining = word(at + 34);
            b.wasp_elapsed = word(at + 36);
            b.wasp_duration = word(at + 38);
            b.chain = crate::skillchains::State::decode(&bytes[at + 40..at + 104])?;
            if !b.active() && *b != Block::default()
                || b.active() && b.generation == 0
                || !wasp_valid(*b)
                || !chain_valid(*b)
                || b.shield > 18000
                || b.dots.iter().any(|n| *n > 5400)
                || b.weakness.iter().any(|n| *n > 10800)
                || (0..6).any(|j| b.dots[j] > 0 && b.dots[(j + 1) % 6] > 0)
            {
                return Err("Invalid saved pet effect block".into());
            }
        }
        s.slow = std::array::from_fn(|i| word(224 + i * 2));
        if s.slow.iter().any(|n| *n > 10800) || s.encode() != bytes {
            return Err("Noncanonical pet effect padding or clock".into());
        }
        Ok(s)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    fn field() -> pets::Field {
        let mut f = pets::Field::default();
        f.player_mut()
            .admit(pets::Admission::called(pets::Owner::Player, 2, 30, 10, 20).unwrap())
            .unwrap();
        f.player_mut().place(10, 20, Vec3::ZERO, 0.);
        f
    }
    #[test]
    fn pet_effects_defaults_cannot_grant_effects() {
        let mut s = Field::default();
        assert_eq!(s.encode(), [0; 256]);
        assert!(!s.apply_slow(7, 2));
        assert!(!s.apply_slow(0, 10801));
        assert!(!s.apply_elemental(pets::State::default(), Spell::Burn, 1));
        assert!(!s.used());
    }
    #[test]
    fn pet_effects_continue_and_opposed_elemental_sources() {
        let f = field();
        let p = f.player();
        let mut s = Field::default();
        assert!(s.apply_elemental(p, Spell::Frost, 2));
        assert!(s.apply_elemental(p, Spell::Burn, 1));
        assert_eq!(s.elemental_remaining(p, Spell::Frost), 0);
        let before = s;
        assert!(!s.apply_elemental(p, Spell::Frost, 1));
        assert_eq!(s, before);
        assert!(s.apply_shield_break(p, 18000));
        assert!(s.apply_enspell_weakness(p, Spell::EnfireII));
        assert_eq!(s.magic_resistance_bonus(p, Spell::Water), 20);
        let mut c = Field::decode(&s.encode()).unwrap();
        s.validate(f).unwrap();
        for _ in 0..181 {
            assert_eq!(s.tick(f), c.tick(f));
            assert_eq!(s, c);
        }
        assert_eq!(s.elemental_remaining(p, Spell::Burn), 5219);
    }
    #[test]
    fn pet_effects_replacement_does_not_inherit_and_travel_keeps_character_clocks() {
        let mut f = field();
        let mut s = Field::default();
        s.apply_elemental(f.player(), Spell::Burn, 1);
        s.apply_slow(6, 90);
        f.arrive();
        s.arrive(f);
        assert_eq!(s.elemental_remaining(f.player(), Spell::Burn), 5400);
        assert_eq!(s.slow_cycle(6, 100), 115);
        f.player_mut().retire();
        s.reconcile(f);
        assert_eq!(s.slow_remaining(6), 90);
        s.tick(f);
        assert_eq!(s.slow_remaining(6), 89);
    }
    #[test]
    fn pet_effects_rejects_padding_and_forged_duration() {
        let f = field();
        let mut s = Field::default();
        s.apply_enspell_weakness(f.player(), Spell::EnfireII);
        let b = s.encode();
        for at in [8, 50, 119, 223, 255] {
            let mut bad = b;
            bad[at] ^= 1;
            assert!(Field::decode(&bad).is_err(), "offset{at}");
        }
        let mut bad = b;
        bad[38..40].copy_from_slice(&10801u16.to_le_bytes());
        assert!(Field::decode(&bad).is_err());
        let mut retired = f;
        retired.player_mut().retire();
        assert!(s.validate(retired).is_err());
    }
    #[test]
    fn pet_effects_wasp_distinct_rate_priority_canonical_progress_and_continue() {
        let mut f = field();
        let p = f.player();
        let mut s = Field::default();
        assert!(!s.apply_wasp(p, 999));
        assert!(s.apply_wasp(p, 2500));
        assert_eq!(s.wasp_remaining(p), 900);
        assert!(!s.prepare_poison(p, 1));
        assert_eq!(s.wasp_remaining(p), 900);
        for _ in 0..61 {
            s.tick(f);
        }
        let b = s.encode();
        let mut c = Field::decode(&b).unwrap();
        let mut damage = 0;
        for _ in 0..839 {
            let a = s.tick(f);
            assert_eq!(a, c.tick(f));
            damage += a[0];
        }
        assert_eq!(damage, 14);
        assert_eq!(s, c);
        assert_eq!(s.wasp_remaining(p), 0);
        let mut bad = b;
        bad[16 + 36] ^= 1;
        assert!(Field::decode(&bad).is_err());
        let mut bad = b;
        bad[16 + 38..16 + 40].copy_from_slice(&1081u16.to_le_bytes());
        assert!(Field::decode(&bad).is_err());
        assert!(s.apply_wasp(p, 1000));
        assert!(s.prepare_poison(p, 4));
        assert_eq!(s.wasp_remaining(p), 0);
        f.player_mut().apply_status(pets::Status::Poison, 100, 4);
        assert!(!s.apply_wasp(f.player(), 3000));
    }
}
