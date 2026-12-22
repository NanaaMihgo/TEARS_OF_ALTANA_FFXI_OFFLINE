//! Authored offline companion spell selection over the owned, frozen 29-spell batch.
use crate::{
    jobs::Job,
    spellbook::{Definition, Spell},
};
pub const RECORD_SIZE: usize = 352;
pub const EXTRA_SPELLS: usize = 27;
pub const SOURCE: &str = include_str!("../content/campaign/companion-magic.txt");
pub fn validate_definition() -> Result<(), String> {
    let rows: Vec<_> = SOURCE
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .collect();
    if rows != [
        "FFXI_COMPANION_MAGIC 1",
        "catalog magic75-revision1-29spells",
        "policy heal-threshold65 sleep-first cheapest-sufficient-cure strongest-affordable-fallback",
        "policy offense cheapest-sufficient-kill strongest-affordable-fallback support-reserve-largest-cure-half-mp",
        "policy independent-recasts paid-start order-interrupt incoming-interrupt leveldrop-interrupt no-free-resources",
        "policy support-ai protect-shell-regen-refresh-haste party-maintenance one-support-recast-per-caster reserve-largest-cure",
    ] || Spell::SUPPORTED.len()!=EXTRA_SPELLS+2 || Spell::SUPPORTED.iter().any(|s|*s as u16>u8::MAX as u16) {
        return Err("Unknown companion magic definition revision".into());
    }
    Ok(())
}
pub fn identity() -> u64 {
    crate::area::fingerprint(
        &[
            SOURCE.as_bytes(),
            &crate::party_magic::legacy_identity().to_le_bytes(),
            &crate::support_magic::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
/// NPC1 revision2 identity emitted before Haste entered companion upkeep. The
/// saved shared support recasts remain valid because their slots are unchanged.
pub(crate) fn previous_identity() -> u64 {
    const PRE_HASTE_POLICY: &str =
        "policy support-ai protect-shell-regen-refresh party-maintenance one-support-recast-per-caster reserve-largest-cure";
    const HASTE_POLICY: &str =
        "policy support-ai protect-shell-regen-refresh-haste party-maintenance one-support-recast-per-caster reserve-largest-cure";
    let previous_source = SOURCE.replace(HASTE_POLICY, PRE_HASTE_POLICY);
    crate::area::fingerprint(
        &[
            previous_source.as_bytes(),
            &crate::party_magic::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn legacy_identity() -> u64 {
    crate::area::fingerprint(
        &[
            &b"FFXI_COMPANION_MAGIC 1\ncatalog magic75-revision1-29spells\npolicy heal-threshold65 sleep-first cheapest-sufficient-cure strongest-affordable-fallback\npolicy offense cheapest-sufficient-kill strongest-affordable-fallback support-reserve-largest-cure-half-mp\npolicy independent-recasts paid-start order-interrupt incoming-interrupt leveldrop-interrupt no-free-resources\n"[..],
            &crate::party_magic::legacy_identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub fn definition(s: Spell) -> &'static Definition {
    if s.support() {
        crate::support_magic::definition(s)
    } else {
        crate::party_magic::definition(s)
    }
}
pub fn potency(s: Spell) -> u16 {
    crate::party_magic::potency(s)
}
pub fn choose_cure(
    job: Job,
    level: u8,
    mp: u16,
    missing: u16,
    ready: impl Fn(Spell) -> bool,
) -> Option<Spell> {
    let available: Vec<_> = Spell::SUPPORTED
        .into_iter()
        .filter(|s| {
            s.healing()
                && definition(*s).eligible(job, level)
                && definition(*s).mp <= mp
                && ready(*s)
        })
        .collect();
    // Use the cheapest sufficient heal; otherwise use the largest affordable one.
    available
        .iter()
        .copied()
        .filter(|s| potency(*s) >= missing)
        .min_by_key(|s| definition(*s).mp)
        .or_else(|| available.into_iter().max_by_key(|s| potency(*s)))
}
pub fn reserve(job: Job, level: u8, cap: u16) -> u16 {
    if !matches!(job, Job::WhiteMage | Job::RedMage) {
        return 0;
    }
    // A support caster retains enough for its largest cure, bounded by half MP.
    Spell::SUPPORTED
        .into_iter()
        .filter(|s| s.healing() && definition(*s).eligible(job, level))
        .map(|s| definition(s).mp)
        .max()
        .unwrap_or(0)
        .min(cap / 2)
}
pub fn choose_damage(
    job: Job,
    level: u8,
    mp: u16,
    hp: u16,
    ready: impl Fn(Spell) -> bool,
) -> Option<Spell> {
    let available: Vec<_> = Spell::SUPPORTED
        .into_iter()
        .filter(|s| {
            !s.friendly()
                && definition(*s).eligible(job, level)
                && definition(*s).mp <= mp
                && ready(*s)
        })
        .collect();
    available
        .iter()
        .copied()
        .filter(|s| potency(*s) >= hp)
        .min_by_key(|s| definition(*s).mp)
        .or_else(|| available.into_iter().max_by_key(|s| potency(*s)))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_obeys_level_mp_readiness_and_avoids_overhealing_and_overkill() {
        validate_definition().unwrap();
        assert_eq!(
            choose_cure(Job::WhiteMage, 50, 200, 80, |_| true),
            Some(Spell::CureII)
        );
        assert_eq!(
            choose_cure(Job::WhiteMage, 50, 200, 300, |_| true),
            Some(Spell::CureIV)
        );
        assert_eq!(
            choose_cure(Job::WhiteMage, 50, 24, 500, |_| true),
            Some(Spell::CureII)
        );
        assert_eq!(
            choose_cure(Job::WhiteMage, 5, 200, 500, |_| true),
            Some(Spell::Cure)
        );
        assert_eq!(
            choose_cure(Job::WhiteMage, 50, 200, 80, |s| s != Spell::CureII),
            Some(Spell::CureIII)
        );
        assert_eq!(choose_cure(Job::Warrior, 50, 200, 80, |_| true), None);
        assert_eq!(
            choose_damage(Job::BlackMage, 50, 200, 1, |_| true),
            Some(Spell::Stone)
        );
        assert_eq!(
            choose_damage(Job::BlackMage, 50, 200, 1000, |_| true),
            Some(Spell::ThunderII)
        );
        assert_eq!(choose_damage(Job::BlackMage, 50, 3, 1000, |_| true), None);
        assert_eq!(reserve(Job::RedMage, 50, 100), 50);
    }
}
