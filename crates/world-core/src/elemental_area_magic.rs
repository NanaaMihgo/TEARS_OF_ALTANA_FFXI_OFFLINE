//! Full six-element, three-tier area-damage family. The numeric baseline comes
//! from the owned-client audit; targeting, damage and acquisition are offline policy.
use crate::{
    area_shop::{Definition as Shop, Offer},
    spellbook::Spell,
};
pub const SOURCE: &str = include_str!("../content/campaign/elemental-area-magic.txt");
pub const SUPPLIER: u32 = 17727504;
pub const AREA: u16 = 232;
pub const CAST_RANGE: f32 = 20.;
pub const RADIUS: f32 = 10.;
pub const SPELLS: [Spell; 18] = [
    Spell::Firaga,
    Spell::FiragaII,
    Spell::FiragaIII,
    Spell::Blizzaga,
    Spell::BlizzagaII,
    Spell::BlizzagaIII,
    Spell::Aeroga,
    Spell::AerogaII,
    Spell::AerogaIII,
    Spell::Stonega,
    Spell::StonegaII,
    Spell::StonegaIII,
    Spell::Thundaga,
    Spell::ThundagaII,
    Spell::ThundagaIII,
    Spell::Waterga,
    Spell::WatergaII,
    Spell::WatergaIII,
];
pub fn catalog() -> &'static [crate::campaign_magic::Entry] {
    static DATA: std::sync::OnceLock<Vec<crate::campaign_magic::Entry>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        crate::campaign_magic::parse_source(SOURCE, &SPELLS)
            .expect("complete elemental area family")
    })
}
pub fn entry(spell: Spell) -> &'static crate::campaign_magic::Entry {
    catalog()
        .iter()
        .find(|e| e.definition.spell == spell)
        .expect("elemental area spell")
}
pub fn fingerprint(spell: Spell) -> u64 {
    let row = SOURCE
        .lines()
        .find(|line| {
            line.split('|')
                .nth(2)
                .is_some_and(|id| id == (spell as u16).to_string())
        })
        .expect("elemental area row");
    crate::area::fingerprint(row.as_bytes())
}
pub fn identity() -> u64 {
    crate::area::fingerprint(&[b"elemental-area-v1:18-spells:range20:radius10:engaged-los:per-target-full-potency-resistance:one-paid-cast:fontoumant-no-resale".as_slice(), SOURCE.as_bytes()].concat())
}
pub fn offers() -> Vec<Offer> {
    catalog()
        .iter()
        .map(|e| Offer {
            item: e.definition.scroll.item(),
            buy: e.buy,
            sell: 0,
        })
        .collect()
}
pub fn has_offers(shop: &Shop) -> bool {
    shop.offers().iter().any(|o| {
        o.item
            .real_scroll()
            .is_some_and(|s| s.spell().elemental_area())
    })
}
pub fn validate_sources(shops: &[&Shop]) -> Result<bool, String> {
    if !shops.iter().any(|s| has_offers(s)) {
        return Ok(false);
    }
    let suppliers = shops
        .iter()
        .filter(|s| s.actor() == SUPPLIER)
        .collect::<Vec<_>>();
    if suppliers.len() != 1
        || offers().iter().any(|offer| {
            suppliers[0].offer(offer.item) != Some(*offer)
                || shops
                    .iter()
                    .filter(|s| s.offer(offer.item).is_some())
                    .count()
                    != 1
        })
    {
        return Err("Incomplete/conflicting elemental area family supplier or prices".into());
    }
    Ok(true)
}
pub fn extend_shop(area: &crate::area::Definition, before: &Shop) -> Result<Shop, String> {
    before.validate_area(area)?;
    if area.binding().area_ordinal != AREA || before.actor() != SUPPLIER || has_offers(before) {
        return Err("Expected unchanged Port San d'Oria predecessor supplier".into());
    }
    let mut stock = before.offers().to_vec();
    stock.extend(offers());
    let after = Shop::new(area, SUPPLIER, stock)?;
    validate_sources(&[&after])?;
    crate::area_shop::Binding::new(before).extend(before, &after)?;
    Ok(after)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn elemental_area_family_book_preserves_all_recasts_and_legacy_rows() {
        let mut book = crate::additional_magic::Book::default();
        book.adopt();
        assert!(book.learn(Spell::Paralyna));
        let predecessor = book.encode().unwrap();
        let mut legacy = crate::additional_magic::Book::decode(&predecessor).unwrap();
        assert_eq!(legacy.encode().unwrap(), predecessor);
        for spell in SPELLS {
            assert!(legacy.learn(spell));
            legacy.set_recast(spell, spell.definition().recast_ticks);
        }
        legacy.tick();
        let encoded = legacy.encode().unwrap();
        let decoded = crate::additional_magic::Book::decode(&encoded).unwrap();
        assert_eq!(decoded, legacy);
        for spell in SPELLS {
            assert!(decoded.knows(spell));
            assert_eq!(
                decoded.remaining(spell),
                spell.definition().recast_ticks - 1
            );
        }
        let mut corrupt = encoded;
        corrupt[64 + 16 + 4] ^= 1;
        assert!(crate::additional_magic::Book::decode(&corrupt).is_err());
    }
    #[test]
    fn elemental_area_family_has_exact_owned_metadata_and_unique_append_only_indices() {
        use crate::{
            jobs::Job,
            spellbook::{Effect, Scroll},
        };
        let expected = [
            (174, 4782, 28, 71, 210, 915, Effect::FireDamage),
            (175, 4783, 53, 158, 315, 1395, Effect::FireDamage),
            (176, 4784, 69, 277, 435, 1890, Effect::FireDamage),
            (179, 4787, 32, 82, 225, 990, Effect::IceDamage),
            (180, 4788, 57, 175, 330, 1470, Effect::IceDamage),
            (181, 4789, 71, 299, 450, 1965, Effect::IceDamage),
            (184, 4792, 23, 57, 180, 810, Effect::WindDamage),
            (185, 4793, 48, 138, 300, 1305, Effect::WindDamage),
            (186, 4794, 67, 252, 405, 1785, Effect::WindDamage),
            (189, 4797, 15, 37, 150, 660, Effect::EarthDamage),
            (190, 4798, 40, 109, 255, 1140, Effect::EarthDamage),
            (191, 4799, 63, 211, 375, 1635, Effect::EarthDamage),
            (194, 4802, 36, 95, 240, 1065, Effect::LightningDamage),
            (195, 4803, 61, 193, 360, 1560, Effect::LightningDamage),
            (196, 4804, 73, 322, 465, 2040, Effect::LightningDamage),
            (199, 4807, 19, 47, 165, 735, Effect::WaterDamage),
            (200, 4808, 44, 123, 270, 1215, Effect::WaterDamage),
            (201, 4809, 65, 231, 390, 1710, Effect::WaterDamage),
        ];
        for (i, (id, scroll, level, mp, cast, recast, effect)) in expected.into_iter().enumerate() {
            let spell = Spell::decode(id).unwrap();
            let d = spell.definition();
            assert_eq!(d.scroll, Scroll::decode(scroll).unwrap());
            assert_eq!(
                (d.mp, d.casting_ticks, d.recast_ticks, d.effect),
                (mp, cast, recast, effect)
            );
            assert!(d.eligible(Job::BlackMage, level));
            assert!(!d.eligible(Job::BlackMage, level - 1));
            assert!(!d.eligible(Job::RedMage, 75));
            assert!(spell.elemental_attack() && spell.area_damage() && !spell.friendly());
            assert_eq!(spell.index(), 107 + i);
            assert!(fingerprint(spell) != 0);
        }
        assert_eq!(Spell::ParalyzeII.index(), 106);
        assert_eq!(catalog().len(), 18);
    }
}
