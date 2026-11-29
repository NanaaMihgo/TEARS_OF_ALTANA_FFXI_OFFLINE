//! Explicit typed resistance matching for adopted Bard hostile consumers.
use crate::{bard_catalog::Element, spellbook::Spell};
pub const SOURCE: &str = include_str!("../content/campaign/bard-enfeebling.txt");

const POLICY: [&str; 12] = [
    "FFXI_BARD_ENFEEBLING 1",
    "scope player-Threnody454-461-Finale462 existing-hostile-life-native-and-PET no-Lullaby-Elegy-native-Bard-AI-or-job-admission",
    "requires exact-Bard-seven-primitives exact-Requiem-hostile-v1 independent-session-capability no-record-identity-layout-version-or-earned-grant",
    "policy quote-caster-capture release-bound-target-level-and-casting-element-affinity native-Dark-affinity0 authored-existing-Requiem-accuracy-plus-matching-Threnody one-BFX-percentile replay-even-no-effect",
    "policy Threnody-matching-affected-element positive-existing-success-threshold-bonus once-before-clamp no-damage-potency-bonus actual-target-world-life-generation legacy-rolls-signs-immunity-Seal-unchanged",
    "policy typed-elements damage-Enspell-and-elemental-debuffs Light-Dia-Repose-Flash Dark-Bio-Drain-Aspir-Sleep-Blind-Dispel Ice-Bind-Paralyze Earth-Slow Wind-Silence-Gravity Lightning-Stun Dark-hostile-DarkKnight",
    "policy pact-status-Sleep-Nightmare-StatDrain-Dispel-LunarCry-Dark Slow-Earth Somnolence-Gravity-Dark magical-and-Odin-summon-element unchanged-representative-roll-key",
    "policy guaranteed-companion-spells-and-reflected-spikes-unchanged no-new-baseline-roll-on-weakening no-claim-new-resistance-consumer",
    "policy Finale-one-buff nonzero-divisor-success no-extra-removal no-buff-no-training ready-consumed-once actual-pools-preserved",
    "policy native-dispel-priority-Maat-supplied-roll then-BFX-song no-fabricated-complete-native-buff-row exclude-Reraise-enfeebles-traits-phase-barriers-SP",
    "policy PET-dispel-lowest-Protect-Shell-Haste-Stoneskin-Regen clear-only-selected-pool-or-Regen-phase no-survivor-reapply no-HP-MP-TP-status-pending-clock-shadow-lease-generation-change",
    "policy capability-gates-new-shared-player-and-Avatar-Dispel legacy-selectors-absent-exact shared-Dispel-hostile-classification-repair legacy-friendly-paid-receipts-preserved-no-retarget cold-Continue-active-work-needs-policy finished-marks-recasts-removals-inert",
];

pub fn validate_definition() -> Result<(), String> {
    crate::bard_hostile::validate_definition()?;
    if SOURCE.lines().ne(POLICY) {
        return Err("Unknown Bard enfeebling consumer policy".into());
    }
    Ok(())
}

pub fn chain_element(element: crate::skillchains::Element) -> Element {
    use crate::skillchains::Element as E;
    match element {
        E::Fire => Element::Fire,
        E::Ice => Element::Ice,
        E::Wind => Element::Wind,
        E::Earth => Element::Earth,
        E::Lightning => Element::Lightning,
        E::Water => Element::Water,
        E::Light => Element::Light,
        E::Darkness => Element::Dark,
    }
}

/// This is a resistance-element adapter, not the older damage/burst classifier.
/// Status spells remain typed; their elements are never inferred from labels.
pub fn spell_element(spell: Spell) -> Option<Element> {
    use Element::*;
    let explicit = match spell {
        Spell::Sleep
        | Spell::SleepII
        | Spell::Sleepga
        | Spell::SleepgaII
        | Spell::Blind
        | Spell::BlindII
        | Spell::Dispel => Some(Dark),
        Spell::Bind | Spell::Paralyze | Spell::ParalyzeII | Spell::Frost => Some(Ice),
        Spell::Slow | Spell::SlowII | Spell::Rasp => Some(Earth),
        Spell::Silence | Spell::Gravity | Spell::Choke => Some(Wind),
        Spell::Poison | Spell::PoisonII | Spell::Poisonga | Spell::Drown => Some(Water),
        Spell::Repose | Spell::Flash => Some(Light),
        Spell::Burn => Some(Fire),
        Spell::Shock => Some(Lightning),
        _ => None,
    };
    explicit.or_else(|| match crate::puppetmaster_damage_catalog::spell(spell) {
        crate::puppetmaster_damage::DamageFlavor::Magical(Some(element)) => {
            Some(chain_element(element))
        }
        _ => None,
    })
}

pub fn pact_element(d: crate::summoner_pacts::Definition) -> Option<Element> {
    use crate::summoner_pacts::Effect;
    match d.effect {
        Effect::Sleep
        | Effect::Nightmare
        | Effect::StatDrain
        | Effect::Dispel
        | Effect::EnemyAccuracyEvasion => Some(Element::Dark),
        Effect::Slow => Some(Element::Earth),
        // Somnolence is Diabolos' Dark action, unlike the Wind Gravity spell.
        Effect::Gravity => Some(Element::Dark),
        Effect::Magical | Effect::Odin => Some(chain_element(d.summon.element())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bard_enfeebling_typed_elements_separate_status_payloads_from_damage_aliases() {
        validate_definition().unwrap();
        for (s, e) in [
            (Spell::Fire, Element::Fire),
            (Spell::Sleep, Element::Dark),
            (Spell::Drain, Element::Dark),
            (Spell::Aspir, Element::Dark),
            (Spell::BlindII, Element::Dark),
            (Spell::Poison, Element::Water),
            (Spell::SlowII, Element::Earth),
            (Spell::Silence, Element::Wind),
            (Spell::Bind, Element::Ice),
            (Spell::Stun, Element::Lightning),
            (Spell::Repose, Element::Light),
        ] {
            assert_eq!(spell_element(s), Some(e));
        }
        assert_eq!(spell_element(Spell::Cure), None);
        let sleep = *crate::summoner_pacts::Id(611).definition();
        assert_eq!(sleep.summon, crate::summoner::Summon::Shiva);
        assert_eq!(pact_element(sleep), Some(Element::Dark));
        let slow = *crate::summoner_pacts::Id(580).definition();
        assert_eq!(slow.summon, crate::summoner::Summon::Leviathan);
        assert_eq!(pact_element(slow), Some(Element::Earth));
        assert_eq!(
            pact_element(*crate::summoner_pacts::Id(657).definition()),
            Some(Element::Dark)
        );
        assert_eq!(
            crate::skillchains::Element::EVERY.map(chain_element),
            Element::ALL
        );
    }
}
