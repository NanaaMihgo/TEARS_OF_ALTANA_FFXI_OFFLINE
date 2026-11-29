//! Explicit player-to-party support rules. Partial offline healing/recovery policy.
use crate::{
    jobs::Career,
    party::Member,
    spellbook::{Definition, Spell},
};
pub const SOURCE: &str = include_str!("../content/campaign/party-magic.txt");
pub const RECORD_SIZE: usize = 112;
pub const RECOVERY_SIZE: usize = 32;
pub const WEAKNESS_TICKS: u16 = 18_000;
pub const CAST_RANGE: f32 = 20.;
pub const AREA_RADIUS: f32 = 10.;
pub fn catalog() -> &'static [crate::campaign_magic::Entry] {
    static DATA: std::sync::OnceLock<Vec<crate::campaign_magic::Entry>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        crate::campaign_magic::parse_source(
            SOURCE,
            &[
                Spell::Raise,
                Spell::RaiseII,
                Spell::Curaga,
                Spell::CuragaII,
                Spell::CuragaIII,
                Spell::CuragaIV,
                Spell::Cura,
            ],
        )
        .expect("immutable party spell catalog")
    })
}
pub fn definition(s: Spell) -> &'static Definition {
    if let Some(e) = catalog().iter().find(|e| e.definition.spell == s) {
        &e.definition
    } else {
        crate::campaign_magic::definition(s)
    }
}
pub fn potency(s: Spell) -> u16 {
    catalog()
        .iter()
        .chain(crate::campaign_magic::catalog())
        .find(|e| e.definition.spell == s)
        .expect("known spell")
        .potency
}
pub fn eligible(c: Career, s: Spell, support: bool) -> bool {
    let Ok(r) = crate::job_content::rules_for(c) else {
        return false;
    };
    let d = definition(s);
    c.main()
        .is_some_and(|j| c.progress(j, r).is_ok_and(|p| d.eligible(j, p.level)))
        || support
            && c.support_level_for_selected(r)
                .is_ok_and(|s| s.is_some_and(|(j, l)| d.eligible(j, l)))
}
pub fn identity() -> u64 {
    crate::area::fingerprint(&[b"own-party-magic-v4:36spells:60Hz:range20:aoe10:los:actual-healing-hate-half:wake-sleep:raise-companions-ranked-1hp-or-quarter-hp-mp:weakness300s-quarter-hp-mp:no-exp:shared-Cure-Stone-baseline:paid-start:cura-self-centered-misery-bonus".as_slice(),SOURCE.as_bytes(),&crate::campaign_magic::identity().to_le_bytes()].concat())
}
/// PGM1 revision3 before Raise II added its one-byte quarter-second timer.
pub(crate) fn previous_identity() -> u64 {
    const OLD_SOURCE: &str = "# Immutable party-magic revision3. Client timing and authored recovery potency/supply.\nspell.raise|1|12|4620|Raise|150|900|3600|0,0,25,0,38,0|Raise|1|5000\nspell.curaga|1|7|4615|Curaga|60|270|600|0,0,16,0,0,0|RestorePartyHp|90|2400\nspell.curaga2|1|8|4616|Curaga II|120|285|615|0,0,31,0,0,0|RestorePartyHp|180|6000\nspell.curaga3|1|9|4617|Curaga III|180|300|630|0,0,51,0,0,0|RestorePartyHp|360|12000\nspell.curaga4|1|10|4618|Curaga IV|260|315|645|0,0,71,0,0,0|RestorePartyHp|650|20000\nspell.cura|1|93|4701|Cura|30|180|1800|0,0,40,0,0,0|RestorePartyHp|120|6000|windower-resource\n";
    crate::area::fingerprint(&[b"own-party-magic-v3:35spells:60Hz:range20:aoe10:los:actual-healing-hate-half:wake-sleep:raise-companions-1hp-0mp-0tp:weakness300s-quarter-hp-mp:no-exp:shared-Cure-Stone-baseline:paid-start:cura-self-centered-misery-bonus".as_slice(),OLD_SOURCE.as_bytes(),&crate::campaign_magic::identity().to_le_bytes()].concat())
}
pub(crate) fn older_identity() -> u64 {
    const OLD_SOURCE: &str = "# Immutable party-magic revision2. Curaga I-IV client metadata; recovery potency/supply authored offline.\nspell.raise|1|12|4620|Raise|150|900|3600|0,0,25,0,38,0|Raise|1|5000\nspell.curaga|1|7|4615|Curaga|60|270|600|0,0,16,0,0,0|RestorePartyHp|90|2400\nspell.curaga2|1|8|4616|Curaga II|120|285|615|0,0,31,0,0,0|RestorePartyHp|180|6000\nspell.curaga3|1|9|4617|Curaga III|180|300|630|0,0,51,0,0,0|RestorePartyHp|360|12000\nspell.curaga4|1|10|4618|Curaga IV|260|315|645|0,0,71,0,0,0|RestorePartyHp|650|20000\n";
    crate::area::fingerprint(&[b"own-party-magic-v2:34spells:60Hz:range20:aoe10:los:actual-healing-hate-half:wake-sleep:raise-companions-1hp-0mp-0tp:weakness300s-quarter-hp-mp:no-exp:shared-Cure-Stone-baseline:paid-start".as_slice(), OLD_SOURCE.as_bytes(), &crate::campaign_magic::identity().to_le_bytes()].concat())
}
/// Pre-Curaga-II/III/IV save identity. The old record has no cooldown slots for
/// the added spells; decode retains its existing 31 cooldowns and defaults the
/// new timers to zero.
pub(crate) fn legacy_identity() -> u64 {
    const OLD_SOURCE: &str = "# Immutable party-magic revision1. Source-owned spell metadata; authored potency/prices.\nspell.raise|1|12|4620|Raise|150|900|3600|0,0,25,0,38,0|Raise|1|5000\nspell.curaga|1|7|4615|Curaga|60|270|600|0,0,16,0,0,0|RestorePartyHp|90|2400\n";
    crate::area::fingerprint(&[b"own-party-magic-v1:31spells:60Hz:range20:aoe10:los:actual-healing-hate-half:wake-sleep:raise-companions-1hp-0mp-0tp:weakness300s-quarter-hp-mp:no-exp:shared-Cure-Stone-baseline:paid-start".as_slice(),OLD_SOURCE.as_bytes(),&crate::campaign_magic::identity().to_le_bytes()].concat())
}
pub fn validate_cast(
    magic: crate::real_magic::State,
    career: Career,
    party: crate::party_battle::State,
) -> Result<(), String> {
    if !magic.party_enabled()
        && (party.recovery_used() || party.shared_spells() || party.tiered_magic())
    {
        return Err("Companion recovery requires party magic rules".into());
    }
    if let Some(cast) = magic.cast() {
        if let Some(m) = cast.friend {
            if !magic.party_enabled()
                || !party.used()
                || !career.party().is_active(m)
                || !party.actor(m).placed
            {
                return Err("Saved friendly cast lacks its active party member".into());
            }
        }
    }
    Ok(())
}
pub fn label(target: Option<Member>) -> &'static str {
    target.map_or("you", crate::party_battle::label)
}
pub fn weak_caps(mut cap: crate::resources::Caps, ticks: u16) -> crate::resources::Caps {
    if ticks > 0 {
        cap.hp = (cap.hp / 4).max(1);
        cap.mp /= 4;
    }
    cap
}
pub fn validate_sources(shops: &[&crate::area_shop::Definition]) -> Result<bool, String> {
    let supplier = shops
        .iter()
        .copied()
        .find(|s| s.actor() == crate::support_magic::SUPPLIER);
    let Some(supplier) = supplier else {
        return Ok(false);
    };
    let legacy_pre_cura = supplier
        .offer(crate::spellbook::Scroll::Repose.item())
        .is_some()
        && supplier
            .offer(crate::spellbook::Scroll::Cura.item())
            .is_none();
    let legacy_pre_raise2 = supplier
        .offer(crate::spellbook::Scroll::Repose.item())
        .is_some()
        && supplier
            .offer(crate::spellbook::Scroll::RaiseII.item())
            .is_none();
    for e in catalog().iter().filter(|e| {
        !(legacy_pre_cura && e.definition.spell == Spell::Cura)
            && !(legacy_pre_raise2 && e.definition.spell == Spell::RaiseII)
    }) {
        if supplier.offer(e.definition.scroll.item())
            != Some(crate::area_shop::Offer {
                item: e.definition.scroll.item(),
                buy: e.buy,
                sell: 0,
            })
        {
            return Err(format!(
                "Missing/conflicting ordinary Celestina scroll source: {}",
                e.definition.label
            ));
        }
    }
    if shops
        .iter()
        .filter(|s| s.actor() == crate::support_magic::SUPPLIER)
        .count()
        != 1
    {
        return Err("Duplicate ordinary party spell supplier".into());
    }
    Ok(true)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::jobs::Job;
    #[test]
    fn owned_baseline_and_recovery_policy_are_explicit() {
        assert_eq!(catalog().len(), 7);
        assert_eq!(
            (
                definition(Spell::Raise).mp,
                definition(Spell::Raise).casting_ticks,
                definition(Spell::Raise).recast_ticks
            ),
            (150, 900, 3600)
        );
        assert_eq!(
            definition(Spell::Raise).required_level(Job::RedMage),
            Some(38)
        );
        assert_eq!(
            definition(Spell::Curaga).required_level(Job::WhiteMage),
            Some(16)
        );
        assert_eq!(
            definition(Spell::CuragaII).required_level(Job::WhiteMage),
            Some(31)
        );
        assert_eq!(
            definition(Spell::CuragaIII).required_level(Job::WhiteMage),
            Some(51)
        );
        assert_eq!(
            definition(Spell::CuragaIV).required_level(Job::WhiteMage),
            Some(71)
        );
        assert_eq!(
            definition(Spell::Cura).required_level(Job::WhiteMage),
            Some(40)
        );
        assert_eq!(
            definition(Spell::RaiseII).required_level(Job::WhiteMage),
            Some(56)
        );
        assert_eq!(
            (
                definition(Spell::RaiseII).mp,
                definition(Spell::RaiseII).casting_ticks,
                definition(Spell::RaiseII).recast_ticks,
                potency(Spell::RaiseII)
            ),
            (150, 840, 3600, 25)
        );
        assert_eq!(
            (
                definition(Spell::Cura).scroll,
                definition(Spell::Cura).mp,
                definition(Spell::Cura).casting_ticks,
                definition(Spell::Cura).recast_ticks,
                potency(Spell::Cura)
            ),
            (crate::spellbook::Scroll::Cura, 30, 180, 1800, 120)
        );
        for (spell, scroll, mp, cast, recast, heal) in [
            (
                Spell::CuragaII,
                crate::spellbook::Scroll::CuragaII,
                120,
                285,
                615,
                180,
            ),
            (
                Spell::CuragaIII,
                crate::spellbook::Scroll::CuragaIII,
                180,
                300,
                630,
                360,
            ),
            (
                Spell::CuragaIV,
                crate::spellbook::Scroll::CuragaIV,
                260,
                315,
                645,
                650,
            ),
        ] {
            let d = definition(spell);
            assert_eq!(
                (d.scroll, d.mp, d.casting_ticks, d.recast_ticks),
                (scroll, mp, cast, recast)
            );
            assert_eq!(potency(spell), heal);
        }
        assert_eq!(
            [Spell::CuragaII, Spell::CuragaIII, Spell::CuragaIV].map(|s| s as u16),
            [8, 9, 10]
        );
        assert_eq!(WEAKNESS_TICKS, 300 * 60);
    }
}
