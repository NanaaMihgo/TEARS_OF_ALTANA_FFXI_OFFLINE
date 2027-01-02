//! Remaining player-learnable six-job level75 spell families.
use crate::spellbook::Spell;
pub const SOURCE: &str = include_str!("../content/campaign/complete-magic.txt");
pub const SPELLS: [Spell; 83] = [
    Spell::Barfire,
    Spell::Barblizzard,
    Spell::Baraero,
    Spell::Barstone,
    Spell::Barthunder,
    Spell::Barwater,
    Spell::Barfira,
    Spell::Barblizzara,
    Spell::Baraera,
    Spell::Barstonra,
    Spell::Barthundra,
    Spell::Barwatera,
    Spell::Barsleep,
    Spell::Barpoison,
    Spell::Barparalyze,
    Spell::Barblind,
    Spell::Barsilence,
    Spell::Barpetrify,
    Spell::Barvirus,
    Spell::RecallJugner,
    Spell::RecallPashh,
    Spell::RecallMeriph,
    Spell::Barsleepra,
    Spell::Barpoisonra,
    Spell::Barparalyzra,
    Spell::Barblindra,
    Spell::Barsilencera,
    Spell::Barpetra,
    Spell::Barvira,
    Spell::Auspice,
    Spell::Phalanx,
    Spell::PhalanxII,
    Spell::TeleportYhoat,
    Spell::TeleportAltep,
    Spell::TeleportHolla,
    Spell::TeleportDem,
    Spell::TeleportMea,
    Spell::Protectra,
    Spell::ProtectraII,
    Spell::ProtectraIII,
    Spell::ProtectraIV,
    Spell::ProtectraV,
    Spell::Shellra,
    Spell::ShellraII,
    Spell::ShellraIII,
    Spell::ShellraIV,
    Spell::ShellraV,
    Spell::Reraise,
    Spell::Invisible,
    Spell::Sneak,
    Spell::Deodorize,
    Spell::TeleportVahzl,
    Spell::RaiseIII,
    Spell::ReraiseII,
    Spell::ReraiseIII,
    Spell::Flare,
    Spell::FlareII,
    Spell::Freeze,
    Spell::FreezeII,
    Spell::Tornado,
    Spell::TornadoII,
    Spell::Quake,
    Spell::QuakeII,
    Spell::Burst,
    Spell::BurstII,
    Spell::Flood,
    Spell::FloodII,
    Spell::BioIII,
    Spell::Burn,
    Spell::Frost,
    Spell::Choke,
    Spell::Rasp,
    Spell::Shock,
    Spell::Drown,
    Spell::Retrace,
    Spell::BlazeSpikes,
    Spell::IceSpikes,
    Spell::ShockSpikes,
    Spell::Warp,
    Spell::WarpII,
    Spell::Escape,
    Spell::Tractor,
    Spell::BlindII,
];
pub fn contains(s: Spell) -> bool {
    SPELLS.contains(&s)
}
pub fn catalog() -> &'static [crate::campaign_magic::Entry] {
    static DATA: std::sync::OnceLock<Vec<crate::campaign_magic::Entry>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        crate::campaign_magic::parse_source(SOURCE, &SPELLS).expect("complete spell catalog")
    })
}
pub fn entry(s: Spell) -> &'static crate::campaign_magic::Entry {
    catalog()
        .iter()
        .find(|e| e.definition.spell == s)
        .expect("expansion spell")
}
pub fn fingerprint(s: Spell) -> u64 {
    crate::area::fingerprint(
        SOURCE
            .lines()
            .find(|l| {
                l.split('|')
                    .nth(2)
                    .is_some_and(|id| id == (s as u16).to_string())
            })
            .expect("spell row")
            .as_bytes(),
    )
}
pub const POLICY: &str = include_str!("../content/campaign/complete-spell-policy.txt");
pub fn identity() -> u64 {
    crate::area::fingerprint(format!("{SOURCE}{POLICY}").as_bytes())
}
pub fn ancient(s: Spell) -> bool {
    (204..=215).contains(&(s as u16))
}
pub fn merit(s: Spell) -> bool {
    matches!(
        s as u16,
        107 | 129 | 134 | 205 | 207 | 209 | 211 | 213 | 215 | 232 | 276
    )
}
pub fn friendly(s: Spell) -> bool {
    !ancient(s) && !matches!(s as u16, 232 | 235..=240 | 276)
}
pub fn area(s: Spell) -> bool {
    matches!(s as u16,66..=71|86..=92|96|125..=134|81..=83|120..=124|139|263)
}
pub fn self_only(s: Spell) -> bool {
    matches!(s as u16,60..=78|86..=92|96|106|125..=135|138|139|141|142|249..=251|261|263|81..=83|120..=124)
}
pub fn travel(s: Spell) -> bool {
    matches!(s as u16,81..=83|120..=124|139|241|261..=263)
}
pub fn fallen_target(s: Spell) -> bool {
    matches!(s, Spell::RaiseIII | Spell::Tractor)
}
pub fn duration(s: Spell) -> u32 {
    match s as u16 {
        60..=71 => 9000,
        72..=78 | 86..=92 => 28800,
        106 | 107 | 96 => 10800,
        135 | 141 | 142 => 216000,
        136..=138 | 249..=251 => 18000,
        232 => 10800,
        235..=240 => 5400,
        276 => 10800,
        204..=215 => 1800,
        _ => 0,
    }
}

pub mod expanded;

pub const EFFECTS: usize = 128;
pub const EFFECT_BYTES: usize = EFFECTS * 12;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimedEffect {
    pub actor: u32,
    pub spell: u16,
    pub remaining: u32,
    pub strength: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effects {
    rows: [TimedEffect; EFFECTS],
}
impl Default for Effects {
    fn default() -> Self {
        Self {
            rows: [TimedEffect::default(); EFFECTS],
        }
    }
}
pub fn slot(s: Spell) -> u16 {
    match s as u16 {
        60..=71 => 1,
        72..=78 | 86..=92 => 2,
        106 | 107 => 3,
        135 | 141 | 142 => 4,
        136 => 5,
        137 => 6,
        138 => 7,
        249..=251 => 8,
        96 => 9,
        235..=240 => 10 + s as u16 - 235,
        232 => 16,
        276 => 17,
        204..=215 => 18,
        _ => 0,
    }
}
pub fn strength(s: Spell, level: u8) -> u16 {
    match s as u16 {
        60..=71 => 20 + u16::from(level) / 2,
        72..=78 | 86..=92 => 50,
        106 | 107 => 5 + u16::from(level) / 3,
        135 => 25,
        141 => 50,
        142 => 100,
        249 => 10,
        250 => 8,
        251 => 12,
        96 => 10,
        232 => 15,
        276 => 30,
        235..=240 => 5,
        204..=215 => 15,
        _ => 1,
    }
}
impl Effects {
    pub fn rows(&self) -> impl Iterator<Item = TimedEffect> + '_ {
        self.rows.iter().copied().filter(|r| r.spell != 0)
    }
    pub fn used(self) -> bool {
        self.rows().next().is_some()
    }
    pub fn at(self, actor: u32, category: u16) -> Option<TimedEffect> {
        self.rows()
            .find(|r| r.actor == actor && Spell::decode(r.spell).is_ok_and(|s| slot(s) == category))
    }
    pub fn has(self, actor: u32, s: Spell) -> bool {
        self.rows().any(|r| r.actor == actor && r.spell == s as u16)
    }
    pub fn remove(&mut self, actor: u32, category: u16) -> bool {
        let mut removed = false;
        for r in &mut self.rows {
            if r.spell != 0 && r.actor == actor && slot(Spell::decode(r.spell).unwrap()) == category
            {
                *r = TimedEffect::default();
                removed = true;
            }
        }
        removed
    }
    pub fn clear_actor(&mut self, actor: u32, keep_reraise: bool) {
        for r in &mut self.rows {
            if r.spell != 0
                && r.actor == actor
                && !(keep_reraise && slot(Spell::decode(r.spell).unwrap()) == 4)
            {
                *r = TimedEffect::default();
            }
        }
    }
    pub fn clear_enemies(&mut self) {
        for r in &mut self.rows {
            if r.actor > 6 {
                *r = TimedEffect::default();
            }
        }
    }
    pub fn can_apply(self, actor: u32, s: Spell, power: u16) -> bool {
        slot(s) != 0
            && self.at(actor, slot(s)).is_none_or(|r| r.strength <= power)
            && (self.at(actor, slot(s)).is_some() || self.rows.iter().any(|r| r.spell == 0))
    }
    pub fn apply(&mut self, actor: u32, s: Spell, power: u16) -> bool {
        if !self.can_apply(actor, s, power) {
            return false;
        }
        // Opposed elemental debuffs cannot coexist; applying the winning
        // element replaces the one it suppresses, while the reverse rejects.
        if (235..=240).contains(&(s as u16)) {
            let opposed = match s {
                Spell::Burn => Spell::Frost,
                Spell::Frost => Spell::Choke,
                Spell::Choke => Spell::Rasp,
                Spell::Rasp => Spell::Shock,
                Spell::Shock => Spell::Drown,
                _ => Spell::Burn,
            };
            let suppressor = match s {
                Spell::Burn => Spell::Drown,
                Spell::Frost => Spell::Burn,
                Spell::Choke => Spell::Frost,
                Spell::Rasp => Spell::Choke,
                Spell::Shock => Spell::Rasp,
                _ => Spell::Shock,
            };
            if self.has(actor, suppressor) {
                return false;
            }
            self.remove(actor, slot(opposed));
        }
        let index = self
            .rows
            .iter()
            .position(|r| {
                r.actor == actor && r.spell != 0 && slot(Spell::decode(r.spell).unwrap()) == slot(s)
            })
            .or_else(|| self.rows.iter().position(|r| r.spell == 0))
            .unwrap();
        self.rows[index] = TimedEffect {
            actor,
            spell: s as u16,
            remaining: duration(s),
            strength: power,
        };
        true
    }
    pub fn shorten(&mut self, actor: u32, s: Spell, divisor: u16) {
        for r in &mut self.rows {
            if r.actor == actor && r.spell == s as u16 {
                r.remaining = (r.remaining / u32::from(divisor.max(1))).max(1);
            }
        }
    }
    /// An effect given for less than its spell's time.
    pub(crate) fn cap(&mut self, actor: u32, s: Spell, ticks: u32) {
        for r in &mut self.rows {
            if r.actor == actor && r.spell == s as u16 {
                r.remaining = r.remaining.min(ticks);
            }
        }
    }
    /// `more` ticks on top of the duration of the effects `which` picks
    /// (`crate::ability_wait::held`).
    pub(crate) fn lengthen(
        &mut self,
        which: impl Fn(&TimedEffect) -> bool,
        more: impl Fn(u32, u32) -> u32,
        now: u64,
    ) {
        for r in self.rows.iter_mut().filter(|r| r.spell != 0 && which(r)) {
            if let Ok(s) = Spell::decode(r.spell) {
                let own = duration(s);
                crate::ability_wait::hold(&mut r.remaining, own, more(r.actor, own), now);
            }
        }
    }
    /// What is left of `spell` on `actor`.
    pub(crate) fn left(&self, actor: u32, spell: u16) -> Option<u32> {
        self.rows
            .iter()
            .find(|r| r.actor == actor && r.spell == spell && spell != 0)
            .map(|r| r.remaining)
    }
    /// Give `spell` on `actor` one tick back, never above its full time.
    pub(crate) fn give_back(&mut self, actor: u32, spell: u16) {
        for r in &mut self.rows {
            if spell != 0 && r.actor == actor && r.spell == spell {
                if let Ok(s) = Spell::decode(spell) {
                    r.remaining = (r.remaining + 1).min(duration(s).max(r.remaining));
                }
            }
        }
    }
    pub fn tick(&mut self) {
        for r in &mut self.rows {
            if r.spell != 0 {
                r.remaining = r.remaining.saturating_sub(1);
                if r.remaining == 0 {
                    *r = TimedEffect::default();
                }
            }
        }
    }
    pub fn validate(self) -> Result<(), String> {
        let mut keys = std::collections::BTreeSet::new();
        for r in self.rows {
            if r.spell == 0 {
                if r != TimedEffect::default() {
                    return Err("Unused complete-magic effect contains data".into());
                }
                continue;
            }
            let s = Spell::decode(r.spell)?;
            if !contains(s)
                || slot(s) == 0
                || r.remaining == 0
                || r.remaining > duration(s)
                || r.strength == 0
                || r.strength > strength(s, 75)
                || (friendly(s) && r.actor > 6)
                || (!friendly(s) && r.actor <= 6)
                || ((235..=240).contains(&r.spell)
                    && self.has(
                        r.actor,
                        Spell::decode(if r.spell == 240 { 235 } else { r.spell + 1 })?,
                    ))
                || !keys.insert((r.actor, slot(s)))
            {
                return Err(
                    "Invalid complete-magic effect reference, target, stacking or duration".into(),
                );
            }
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; EFFECT_BYTES], String> {
        self.validate()?;
        let mut bytes = [0; EFFECT_BYTES];
        for (i, r) in self.rows.iter().enumerate() {
            let at = i * 12;
            bytes[at..at + 4].copy_from_slice(&r.actor.to_le_bytes());
            bytes[at + 4..at + 6].copy_from_slice(&r.spell.to_le_bytes());
            bytes[at + 6..at + 10].copy_from_slice(&r.remaining.to_le_bytes());
            bytes[at + 10..at + 12].copy_from_slice(&r.strength.to_le_bytes());
        }
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != EFFECT_BYTES {
            return Err("Invalid complete-magic effect extent".into());
        }
        let mut out = Self::default();
        for (i, r) in out.rows.iter_mut().enumerate() {
            let at = i * 12;
            *r = TimedEffect {
                actor: u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()),
                spell: u16::from_le_bytes(bytes[at + 4..at + 6].try_into().unwrap()),
                remaining: u32::from_le_bytes(bytes[at + 6..at + 10].try_into().unwrap()),
                strength: u16::from_le_bytes(bytes[at + 10..at + 12].try_into().unwrap()),
            };
        }
        out.validate()?;
        Ok(out)
    }
}

pub const SUPPLIER: u32 = crate::elemental_area_magic::SUPPLIER;
pub const AREA: u16 = crate::elemental_area_magic::AREA;
pub fn offers() -> Vec<crate::area_shop::Offer> {
    catalog()
        .iter()
        .filter(|e| !merit(e.definition.spell))
        .map(|e| crate::area_shop::Offer {
            item: e.definition.scroll.item(),
            buy: e.buy,
            sell: 0,
        })
        .collect()
}
pub fn has_offers(shop: &crate::area_shop::Definition) -> bool {
    shop.offers()
        .iter()
        .any(|o| o.item.real_scroll().is_some_and(|s| contains(s.spell())))
}
pub fn validate_sources(shops: &[&crate::area_shop::Definition]) -> Result<bool, String> {
    if !shops.iter().any(|s| has_offers(s)) {
        return Ok(false);
    }
    let suppliers = shops
        .iter()
        .filter(|s| s.actor() == SUPPLIER)
        .collect::<Vec<_>>();
    if suppliers.len() != 1
        || offers().iter().any(|o| {
            suppliers[0].offer(o.item) != Some(*o)
                || shops.iter().filter(|s| s.offer(o.item).is_some()).count() != 1
        })
        || shops
            .iter()
            .flat_map(|s| s.offers())
            .any(|o| o.item.real_scroll().is_some_and(|s| merit(s.spell())))
    {
        return Err("Incomplete complete-magic supplier or merit scroll sold".into());
    }
    Ok(true)
}
pub fn extend_shop(
    area: &crate::area::Definition,
    before: &crate::area_shop::Definition,
) -> Result<crate::area_shop::Definition, String> {
    before.validate_area(area)?;
    if area.binding().area_ordinal != AREA || before.actor() != SUPPLIER || has_offers(before) {
        return Err("Expected predecessor Port supplier".into());
    }
    let mut stock = before.offers().to_vec();
    stock.extend(offers());
    let after = crate::area_shop::Definition::new(area, SUPPLIER, stock)?;
    validate_sources(&[&after])?;
    Ok(after)
}

pub fn describe(s: Spell) -> String {
    let target = if area(s) {
        "Party within 10m"
    } else if self_only(s) {
        "Self"
    } else if friendly(s) {
        "Friendly target within 20m"
    } else {
        "Enemy within 20m"
    };
    if ancient(s) {
        return format!(
            "{target} | Base damage {} + elemental weakness",
            crate::spell_power::base(s as u16).unwrap_or(entry(s).potency)
        );
    }
    if travel(s) {
        return "Whole party | Paid journey | Visit anchor first where required".into();
    }
    if matches!(s, Spell::RaiseIII | Spell::Tractor) {
        return format!(
            "Fallen companion | {}",
            if s == Spell::Tractor {
                "Move body to caster"
            } else {
                "Revive with weakness"
            }
        );
    }
    let seconds = if s.support() {
        crate::support_magic::duration(s)
    } else {
        duration(s)
    } / 60;
    format!(
        "{target} | {seconds}s | {}",
        if merit(s) {
            "Earned level 75 merit"
        } else {
            "Authored offline effect"
        }
    )
}

pub fn resistance_adjustment(effects: Effects, id: u32, s: Spell) -> i16 {
    let mut n = crate::campaign_magic::elemental_resistance_adjustment(id, s);
    if effects.has(id, Spell::Shock) {
        n -= 5;
    }
    if effects.has(id, Spell::Burn) && s.elemental_attack() {
        n -= 5;
    }
    if effects.at(id, 18).is_some_and(|e| {
        Spell::decode(e.spell).is_ok_and(|old| old.definition().effect == s.definition().effect)
    }) {
        n -= 15;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_magic_catalog_and_merits_are_coherent() {
        assert_eq!(catalog().len(), 83);
        crate::merits::validate_definition().unwrap();
        for s in SPELLS {
            assert_eq!(s.definition().spell, s);
            assert_eq!(s.definition().scroll.spell(), s);
            assert!(s.index() >= 125);
        }
    }
    #[test]
    fn complete_magic_effect_stacking_and_corrupt_book_rejected() {
        let mut effects = Effects::default();
        assert!(effects.apply(100, Spell::Frost, 5));
        assert!(effects.apply(100, Spell::Burn, 5));
        assert!(!effects.has(100, Spell::Frost));
        assert!(!effects.apply(100, Spell::Frost, 5));
        assert!(effects.apply(100, Spell::Choke, 5));
        assert!(effects.apply(0, Spell::PhalanxII, 30));
        assert!(!effects.apply(0, Spell::Phalanx, 20));
        let mut bytes = effects.encode().unwrap();
        // A forged adjacent opposing debuff cannot bypass runtime stacking.
        bytes[16..18].copy_from_slice(&(Spell::Frost as u16).to_le_bytes());
        assert!(Effects::decode(&bytes).is_err());
        let mut book = crate::additional_magic::Book::default();
        book.adopt();
        book.learn(Spell::Warp);
        let bytes = book.encode().unwrap();
        for offset in [4, 32, 47, 1600] {
            let mut bad = bytes;
            bad[offset] ^= 128;
            assert!(
                crate::additional_magic::Book::decode(&bad).is_err(),
                "offset {offset}"
            );
        }
    }
    #[test]
    fn complete_magic_all_knowledge_and_effects_roundtrip() {
        let mut book = crate::additional_magic::Book::default();
        book.adopt();
        for s in crate::additional_magic::ALL {
            assert!(book.learn(s));
        }
        assert!(book.effects.apply(0, Spell::ReraiseIII, 100));
        assert!(book.effects.apply(0, Spell::Barfira, 57));
        assert!(book.effects.apply(0, Spell::Phalanx, 30));
        assert!(book.effects.apply(100, Spell::Burn, 5));
        let bytes = book.encode().unwrap();
        assert_eq!(&bytes[..4], b"XMB2");
        assert_eq!(book, crate::additional_magic::Book::decode(&bytes).unwrap());
    }
}
