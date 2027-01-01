//! Versioned single-weapon melee cadence. Observed client delay units map to
//! 60-Hz host ticks; swing pose/impact timing and unarmed/training timing remain
//! authored. Dual wield and ranged timing are not modeled.
use crate::{inventory::Bag, jobs::Career};
pub fn identity(upgrades: bool) -> u64 {
    static IDS: std::sync::OnceLock<[u64; 2]> = std::sync::OnceLock::new();
    IDS.get_or_init(|| [false,true].map(|upgrades| {
        let mut bytes = b"single-weapon-cadence-v1:delay-ticks:pose30:impact15:unarmed60:ws60:retain-recovery-on-equip".to_vec();
        bytes.extend(if upgrades { crate::equipment_upgrades::identity() } else { crate::equipment::identity() }.to_le_bytes());
        bytes.iter().fold(0xcbf29ce484222325, |h,b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3))
    }))[usize::from(upgrades)]
}
pub fn cycle(career: Career, bag: Bag) -> u16 {
    crate::equipment_mods::hasted_cycle(base_cycle(career, bag), bag)
}
fn base_cycle(career: Career, bag: Bag) -> u16 {
    if !career.weapon_timing_enabled() {
        return 60;
    }
    if let Some(cycle) = crate::dual_wield::cycle(career, bag) {
        return cycle;
    }
    if crate::campaign_timing::enabled(career) {
        crate::campaign_timing::cycle(career, bag).unwrap_or(60)
    } else if let Some(cycle) = crate::hand_to_hand::cycle(career, bag) {
        cycle
    } else {
        bag.weapon
            .and_then(crate::equipment::definition)
            .map_or(60, |w| w.client_delay)
    }
}
pub(crate) fn valid_cycle(cycle: u16) -> bool {
    // Fists may add no delay of their own; no interval is that short.
    if cycle == 0 {
        return false;
    }
    ranger_registered(cycle)
        || legacy_cycle(cycle)
        || special_cycle(cycle)
        || hasted_registered(cycle)
        || dark_knight_registered(cycle)
        || (30..=1000).contains(&cycle)
            && ((cycle.is_multiple_of(2) && hasted_registered(cycle / 2))
                || (0..4).any(|extra| unslowed_cycle(cycle * 2 + extra)))
        || samurai_registered(cycle)
        || dragoon_registered(cycle)
}
/// The registered interval nearest to `cycle` (the shorter of two as near).
/// ENGINE: worn haste gives any percent, while a round and a save hold the
/// registered intervals only; a gear-hasted swing takes the nearest one.
pub(crate) fn nearest_registered(cycle: u16, hands: u16) -> u16 {
    use std::{collections::HashMap, sync::Mutex};
    static NEAREST: Mutex<Option<HashMap<(u16, bool), u16>>> = Mutex::new(None);
    let pair = hands == 2;
    // A pair interval must fit a save without the Puppetmaster's toolkit.
    let fits = |c: u16| valid_cycle(c) && (!pair || crate::hand_to_hand::legacy_pair_cycle(c));
    let mut known = NEAREST.lock().unwrap_or_else(|e| e.into_inner());
    *known
        .get_or_insert_with(HashMap::new)
        .entry((cycle, pair))
        .or_insert_with(|| {
            (0..=1000)
                .flat_map(|d| [cycle.checked_sub(d), cycle.checked_add(d)])
                .flatten()
                .find(|c| *c >= 30 && fits(*c))
                .unwrap_or(cycle)
        })
}
/// Effects needed for the final job-haste cadence transform. Existing validator
/// APIs retain their exact behavior; Dragoon adds its own contextual proof.
#[derive(Clone, Copy, Debug, Default)]
pub struct JobEffects {
    pub dark_knight: crate::dark_knight::State,
    pub merits: crate::dark_knight::Merits,
    pub ranger: crate::ranger::State,
    pub samurai: crate::samurai::State,
    pub dragoon: crate::dragoon::State,
}
fn surge_cycle(base: u16) -> u16 {
    (u32::from(base) * 75 / 100).max(30) as u16
}
fn surge_preimages(cycle: u16) -> std::ops::Range<u32> {
    match cycle {
        0..=29 => 0..0,
        30 => 30..42,
        _ => {
            let n = u32::from(cycle);
            (n * 4).div_ceil(3)..((n + 1) * 4).div_ceil(3)
        }
    }
}
fn slow_cycle(base: u16) -> u16 {
    (u32::from(base) * 115)
        .div_ceil(100)
        .min(u32::from(u16::MAX)) as u16
}
fn slow_preimages(cycle: u16) -> std::ops::Range<u32> {
    if cycle < 35 {
        return 0..0;
    }
    let n = u32::from(cycle);
    ((n - 1) * 100 / 115 + 1)..(n * 100 / 115 + 1)
}
/// Exact inverse transforms: at most twelve bases for the minimum, two for any
/// ordinary output. No additional global table or full-domain cold scan.
fn dragoon_registered(cycle: u16) -> bool {
    let admits = |output| {
        surge_preimages(output).any(|base| {
            if !(30..=2000).contains(&base) {
                return false;
            }
            let base = base as u16;
            legacy_cycle(base)
                || special_cycle(base)
                || hasted_registered(base)
                || dark_knight_registered(base)
                || ranger_registered(base)
        })
    };
    let with_slow =
        |output| admits(output) || slow_preimages(output).any(|base| admits(base as u16));
    with_slow(cycle) || cycle.is_multiple_of(2) && with_slow(cycle / 2)
}
/// Hasso and Surge compete on the same pre-stance base, so Surge is never
/// composed with Hasso. PFX Slow follows job haste; Gravity is applied last.
/// An already-admitted swing can finish during the thirty-tick paid-expiry
/// grace. Recovery without a pending swing retains the old registered policy.
pub fn validate_with_dragoon(
    round: &crate::practice::Round,
    career: Career,
    bag: Bag,
    special: crate::special_abilities::State,
    support_magic_enabled: bool,
    effects: JobEffects,
) -> Result<(), String> {
    if validate_with_samurai(
        round,
        career,
        bag,
        special,
        support_magic_enabled,
        effects.dark_knight,
        effects.merits,
        effects.ranger,
        effects.samurai,
    )
    .is_ok()
    {
        return Ok(());
    }
    if round.player_swing.is_none()
        || career.main() != Some(crate::jobs::Job::Dragoon)
        || !effects.dragoon.surge_pending_proof()
    {
        return Err("Saved Surge cadence lacks its actual paid Dragoon effect".into());
    }
    let mut bases = pending_before_gravity(career, bag, special, support_magic_enabled);
    // Preserve the preexisting family validator as the authority for any
    // previous paid DRK/RNG interval instead of inventing another eligibility.
    if (1..=5).contains(&effects.merits.desperate_blows) {
        let extra = bases
            .iter()
            .map(|base| {
                (u32::from(*base) * (100 - u32::from(effects.merits.desperate_blows) * 5) / 100)
                    .max(30) as u16
            })
            .collect::<Vec<_>>();
        bases.extend(extra);
    }
    let velocity = bases
        .iter()
        .map(|base| (u32::from(*base) * 115 / 100).max(30) as u16)
        .collect::<Vec<_>>();
    bases.extend(velocity);
    for base in bases {
        let hasted = surge_cycle(base);
        for interval in [hasted, slow_cycle(hasted)] {
            for gravity in [1, 2] {
                if interval.saturating_mul(gravity) != round.cycle_ticks {
                    continue;
                }
                let mut ordinary = *round;
                ordinary.cycle_ticks = base.saturating_mul(gravity);
                if validate_with_ranger(
                    &ordinary,
                    career,
                    bag,
                    special,
                    support_magic_enabled,
                    effects.dark_knight,
                    effects.merits,
                    effects.ranger,
                )
                .is_ok()
                {
                    return Ok(());
                }
            }
        }
    }
    Err("Saved Surge cadence conflicts with its current weapon or haste order".into())
}

/// The exact integer preimages of max(30, floor(base * 90 / 100)).
/// Ordinary outputs have at most two preimages; the minimum has five.
fn hasso_preimages(cycle: u16) -> std::ops::Range<u32> {
    match cycle {
        0..=29 => 0..0,
        30 => 30..35,
        _ => {
            let n = u32::from(cycle);
            (n * 10).div_ceil(9)..((n + 1) * 10).div_ceil(9)
        }
    }
}
/// Additive Hasso cadence registration. Contextual validation below still
/// requires the current weapon and an earned, paid pending effect. Inverting
/// the integer transform avoids initializing a global table on a host request.
fn samurai_registered(cycle: u16) -> bool {
    let admits = |output| {
        hasso_preimages(output).any(|base| {
            if !(30..=2000).contains(&base) {
                return false;
            }
            let base = u16::try_from(base).expect("bounded Hasso cadence");
            legacy_cycle(base)
                || special_cycle(base)
                || hasted_registered(base)
                || dark_knight_registered(base)
                || ranger_registered(base)
        })
    };
    admits(cycle) || (cycle.is_multiple_of(2) && admits(cycle / 2))
}

#[allow(clippy::too_many_arguments)]
pub fn validate_with_samurai(
    round: &crate::practice::Round,
    career: Career,
    bag: Bag,
    special: crate::special_abilities::State,
    support_magic_enabled: bool,
    dark_knight: crate::dark_knight::State,
    merits: crate::dark_knight::Merits,
    ranger: crate::ranger::State,
    samurai: crate::samurai::State,
) -> Result<(), String> {
    if validate_with_ranger(
        round,
        career,
        bag,
        special,
        support_magic_enabled,
        dark_knight,
        merits,
        ranger,
    )
    .is_ok()
    {
        return Ok(());
    }
    if !crate::loadout::two_handed_weapon(bag.weapon)
        || !samurai.hasso_pending_proof()
        || !crate::samurai::eligible(
            career,
            crate::samurai::Ability::Hasso,
            crate::samurai::Merits::default(),
        )
    {
        return Err("Saved Hasso cadence requires an earned paid two-handed stance".into());
    }
    let mut bases = pending_before_gravity(career, bag, special, support_magic_enabled);
    if merits.desperate_blows > 0 && merits.desperate_blows <= 5 {
        let extra = bases
            .iter()
            .map(|base| {
                (u32::from(*base) * (100 - u32::from(merits.desperate_blows) * 5) / 100).max(30)
                    as u16
            })
            .collect::<Vec<_>>();
        bases.extend(extra);
    }
    let velocity = bases
        .iter()
        .map(|base| (u32::from(*base) * 115 / 100).max(30) as u16)
        .collect::<Vec<_>>();
    bases.extend(velocity);
    for base in bases {
        let hasted = (u32::from(base) * 90 / 100).max(30) as u16;
        for gravity in [1, 2] {
            if hasted.saturating_mul(gravity) != round.cycle_ticks {
                continue;
            }
            let mut ordinary = *round;
            ordinary.cycle_ticks = base.saturating_mul(gravity);
            if validate_with_ranger(
                &ordinary,
                career,
                bag,
                special,
                support_magic_enabled,
                dark_knight,
                merits,
                ranger,
            )
            .is_ok()
            {
                return Ok(());
            }
        }
    }
    Err("Saved Hasso cadence conflicts with current weapon or haste order".into())
}

/// Velocity Shot slows melee after the other haste rules, before Gravity.
/// Register the exact composed intervals so already-paid recovery remains valid.
fn ranger_registered(cycle: u16) -> bool {
    static CYCLES: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
    CYCLES
        .get_or_init(|| {
            let mut cycles = Vec::new();
            for base in 30..=1000 {
                if !legacy_cycle(base) && !special_cycle(base) {
                    continue;
                }
                let hasted = crate::equipment_mods::hasted_cycle_value(base, 15);
                let combined = crate::equipment_mods::hasted_cycle_value(hasted, 15);
                for interval in [base, hasted, combined] {
                    for rank in 0..=5 {
                        let adjusted = (u32::from(interval) * (100 - rank * 5) / 100).max(30);
                        let slowed = (adjusted * 115 / 100).max(30) as u16;
                        cycles.extend([slowed, slowed.saturating_mul(2)]);
                    }
                }
            }
            cycles.sort_unstable();
            cycles.dedup();
            cycles
        })
        .binary_search(&cycle)
        .is_ok()
}

/// A Velocity Shot swing may finish after the two-hour effect expires, when
/// its five-minute paid recast can already be zero. Only an earned Ranger tier
/// admits this pending penalty; restore still checks the exact current weapon.
#[allow(clippy::too_many_arguments)]
pub fn validate_with_ranger(
    round: &crate::practice::Round,
    career: Career,
    bag: Bag,
    special: crate::special_abilities::State,
    support_magic_enabled: bool,
    dark_knight: crate::dark_knight::State,
    merits: crate::dark_knight::Merits,
    ranger: crate::ranger::State,
) -> Result<(), String> {
    if validate_with_dark_knight(
        round,
        career,
        bag,
        special,
        support_magic_enabled,
        dark_knight,
        merits,
    )
    .is_ok()
    {
        return Ok(());
    }
    if !crate::ranger::eligible(
        career,
        crate::ranger::Ability::VelocityShot,
        crate::ranger::Merits::default(),
    ) || (round.player_swing.is_none() && !ranger.active(crate::ranger::Ability::VelocityShot))
    {
        return Err("Saved Velocity Shot cadence requires its earned Ranger tier".into());
    }
    for base in pending_before_gravity(career, bag, special, support_magic_enabled) {
        let slowed = (u32::from(base) * 115 / 100).max(30) as u16;
        for gravity in [1, 2] {
            if slowed.saturating_mul(gravity) != round.cycle_ticks {
                continue;
            }
            let mut ordinary = *round;
            ordinary.cycle_ticks = base.saturating_mul(gravity);
            if validate_with_dark_knight(
                &ordinary,
                career,
                bag,
                special,
                support_magic_enabled,
                dark_knight,
                merits,
            )
            .is_ok()
            {
                return Ok(());
            }
        }
    }
    Err("Saved Ranger cadence conflicts with its current weapon".into())
}

/// Desperate Blows composes with the existing equipment/spell cadence. Keeping
/// this registered set permits paid recovery to finish after the effect ends.
fn dark_knight_registered(cycle: u16) -> bool {
    static CYCLES: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
    CYCLES
        .get_or_init(|| {
            let mut cycles = Vec::new();
            for base in 30..=1000 {
                if !legacy_cycle(base) && !special_cycle(base) {
                    continue;
                }
                let hasted = crate::equipment_mods::hasted_cycle_value(base, 15);
                let combined = crate::equipment_mods::hasted_cycle_value(hasted, 15);
                for interval in [base, hasted, combined] {
                    for rank in 1..=5 {
                        let reduced =
                            ((u32::from(interval) * (100 - rank * 5)) / 100).max(30) as u16;
                        cycles.extend([reduced, reduced.saturating_mul(2)]);
                    }
                }
            }
            cycles.sort_unstable();
            cycles.dedup();
            cycles
        })
        .binary_search(&cycle)
        .is_ok()
}

#[allow(clippy::too_many_arguments)]
pub fn validate_with_dark_knight(
    round: &crate::practice::Round,
    career: Career,
    bag: Bag,
    special: crate::special_abilities::State,
    support_magic_enabled: bool,
    dark_knight: crate::dark_knight::State,
    merits: crate::dark_knight::Merits,
) -> Result<(), String> {
    if validate_with_support(round, career, bag, special, support_magic_enabled).is_ok() {
        return Ok(());
    }
    merits.validate()?;
    let last_resort = crate::dark_knight::Ability::LastResort;
    let paid_window = dark_knight.recast(last_resort)
        >= last_resort.definition().recast - u32::from(last_resort.definition().duration) - 30
            // Its recast merits, five of ten seconds.
            - 3000;
    if round.player_swing.is_none()
        || !paid_window
        || merits.desperate_blows == 0
        || career.main() != Some(crate::jobs::Job::DarkKnight)
        || crate::melee_skills::career_level(career) < 75
        || !crate::loadout::two_handed(bag.weapon)
    {
        return Err("Saved accelerated Dark Knight swing lacks its earned paid effect".into());
    }
    let expected = cycle(career, bag);
    let haste = crate::equipment_mods::hasted_cycle_value(expected, 15);
    for base in [expected, haste] {
        if base == haste && !support_magic_enabled {
            continue;
        }
        let reduced =
            (u32::from(base) * (100 - u32::from(merits.desperate_blows) * 5) / 100).max(30) as u16;
        if [reduced, reduced.saturating_mul(2)].contains(&round.cycle_ticks) {
            let mut ordinary = *round;
            ordinary.cycle_ticks = base;
            return validate_with_support(&ordinary, career, bag, special, support_magic_enabled);
        }
    }
    Err("Saved Dark Knight cadence conflicts with its current weapon".into())
}
/// A saved cadence may retain one equipment and one spell Haste reduction after
/// either buff expires during the in-flight recovery.
fn hasted_registered(cycle: u16) -> bool {
    (30..=1000).any(|base| {
        if !legacy_cycle(base) && !special_cycle(base) {
            return false;
        }
        let equipment = crate::equipment_mods::hasted_cycle_value(base, 15);
        let spell_only = crate::equipment_mods::hasted_cycle_value(base, 15);
        let both = crate::equipment_mods::hasted_cycle_value(equipment, 15);
        cycle == equipment || cycle == spell_only || cycle == both
    })
}
pub(crate) fn special_cycle(cycle: u16) -> bool {
    (30..=1000).contains(&cycle) && (0..4).any(|extra| unslowed_cycle(cycle * 4 + extra))
}
/// A registered interval at its own speed: Footwork's slower hand-to-hand cycle
/// is a stance, so the special interval test above never composes it.
fn unslowed_cycle(cycle: u16) -> bool {
    cycle == 60
        || crate::campaign_timing::valid_cycle(cycle)
        || cycle == crate::hand_to_hand::BASE_PAIR_TICKS
        || cycle == crate::hand_to_hand::BASE_PAIR_TICKS + crate::hand_to_hand::CESTI.client_delay
        || crate::equipment::legacy_timing_weapons()
            .filter(|w| w.item != crate::inventory::Item::Cesti)
            .any(|w| w.client_delay == cycle)
        || crate::artifact_gear::FORMER_CYCLES.contains(&cycle)
}
/// The registered set plus the slower hand-to-hand cycle Footwork authors.
fn legacy_cycle(cycle: u16) -> bool {
    unslowed_cycle(cycle) || crate::hand_to_hand::footwork_cycle(cycle)
}
/// Saved recovery can retain the previous weapon's interval after a legal swap.
/// A pending strike must still match the current loadout.
pub fn validate(round: &crate::practice::Round, career: Career, bag: Bag) -> Result<(), String> {
    validate_with_special(
        round,
        career,
        bag,
        crate::special_abilities::State::default(),
    )
}
pub fn validate_with_special(
    round: &crate::practice::Round,
    career: Career,
    bag: Bag,
    special: crate::special_abilities::State,
) -> Result<(), String> {
    validate_with_support(round, career, bag, special, false)
}
fn pending_before_gravity(
    career: Career,
    bag: Bag,
    special: crate::special_abilities::State,
    support_magic_enabled: bool,
) -> Vec<u16> {
    let actor = special.actor(0);
    let expected = cycle(career, bag);
    // Footwork holds its authored slower hand-to-hand cycle while the stance is
    // up, and a saved swing in flight must still match the loadout.
    let footwork = crate::mnk_toolkit::footwork_delay(expected);
    let mut legal_pending = vec![expected, footwork];
    if support_magic_enabled {
        legal_pending.extend([
            crate::equipment_mods::hasted_cycle_value(expected, 15),
            crate::equipment_mods::hasted_cycle_value(footwork, 15),
        ]);
    }
    if special.enabled()
        && actor.last() == Some(crate::special_abilities::Ability::HundredFists)
        && actor.recast()
            >= crate::special_abilities::RECAST
                - u32::from(crate::special_abilities::Ability::HundredFists.duration())
                - 30
    {
        let accelerated = (expected / 4).max(30);
        let accelerated_footwork = crate::mnk_toolkit::footwork_delay(accelerated);
        legal_pending.extend([accelerated, accelerated_footwork]);
        if support_magic_enabled {
            legal_pending.extend([
                crate::equipment_mods::hasted_cycle_value(accelerated, 15),
                crate::equipment_mods::hasted_cycle_value(accelerated_footwork, 15),
            ]);
        }
    }
    legal_pending
}

pub fn validate_with_support(
    round: &crate::practice::Round,
    career: Career,
    bag: Bag,
    special: crate::special_abilities::State,
    support_magic_enabled: bool,
) -> Result<(), String> {
    let mut legal_pending = pending_before_gravity(career, bag, special, support_magic_enabled);
    // Gravity doubles the resulting interval. Effects can expire while a swing
    // is recovering, so validation accepts both live and just-expired variants.
    let slowed = legal_pending
        .iter()
        .copied()
        .map(|value| value.saturating_mul(2))
        .collect::<Vec<_>>();
    legal_pending.extend(slowed);
    let legal_legacy_pairs = [
        crate::hand_to_hand::BASE_PAIR_TICKS,
        crate::hand_to_hand::BASE_PAIR_TICKS + crate::hand_to_hand::CESTI.client_delay,
    ]
    .into_iter()
    .flat_map(|base| {
        let hasted = crate::equipment_mods::hasted_cycle_value(base, 15);
        let mut values = vec![base, hasted, hasted.saturating_mul(2)];
        if support_magic_enabled {
            let spell_hasted = crate::equipment_mods::hasted_cycle_value(base, 15);
            let combined = crate::equipment_mods::hasted_cycle_value(hasted, 15);
            values.extend([spell_hasted, combined, combined.saturating_mul(2)]);
        }
        values
    })
    .collect::<Vec<_>>();
    if (!career.weapon_timing_enabled() && round.cycle_ticks != 60)
        || (!special.enabled() && !valid_cycle(round.cycle_ticks))
        || (round.player_swing.is_some() && !legal_pending.contains(&round.cycle_ticks))
        || (career.hand_to_hand_enabled()
            && !crate::campaign_timing::enabled(career)
            && round.hands() == 2
            && !legal_legacy_pairs.contains(&round.cycle_ticks))
        || (!career.hand_to_hand_enabled()
            && !crate::campaign_timing::enabled(career)
            && (round.hands() == 2
                || [
                    crate::hand_to_hand::BASE_PAIR_TICKS,
                    crate::hand_to_hand::BASE_PAIR_TICKS + crate::hand_to_hand::CESTI.client_delay,
                ]
                .contains(&round.cycle_ticks)))
        || (round.player_swing.is_some()
            && round.hands() != crate::campaign_timing::hands(career, bag))
    {
        return Err("Saved melee timing conflicts with career/loadout.".into());
    }
    Ok(())
}

pub fn cycle_with_puppetmaster(career: Career, bag: Bag, adopted: bool) -> u16 {
    crate::puppetmaster_toolkit_master::melee_timing(adopted, career, bag).map_or_else(
        || cycle(career, bag),
        |t| crate::equipment_mods::hasted_cycle(t.cycle, bag),
    )
}

/// Closed structural PTK pair vocabulary. This does not authenticate a job,
/// adoption, equipment or a paid effect; contextual restore below does that.
/// Keep it separate from old valid_cycle/special_cycle so older policy records
/// cannot acquire new pair recovery merely from generic registration.
pub(crate) fn puppetmaster_pair_cycle(cycle: u16) -> bool {
    static CYCLES: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
    CYCLES
        .get_or_init(|| {
            let mut delays = vec![0];
            delays.extend(
                crate::equipment::all_weapons()
                    .filter(|w| crate::midgame::is_hand_to_hand(w.item))
                    .map(|w| w.client_delay),
            );
            delays.sort_unstable();
            delays.dedup();
            let mut reductions = vec![0];
            reductions
                .extend(crate::puppetmaster_toolkit_master::MARTIAL_ARTS_TIERS.map(|(_, n)| n));
            reductions.extend(
                (1..=75).map(crate::campaign_timing::martial_arts_delay_reduction_at_level),
            );
            reductions.sort_unstable();
            reductions.dedup();
            let gear_haste =
                crate::equipment_mods::row(crate::equipment_mods::Kind::Haste).magnitude;
            let mut intervals = Vec::new();
            for delay in delays {
                for reduction in &reductions {
                    let raw = (480 + delay).saturating_sub(*reduction);
                    for gear in [0, gear_haste] {
                        for hundred in [false, true] {
                            for footwork in [false, true] {
                                for spell in [false, true] {
                                    for job_percent in [100, 115, 75] {
                                        // MNK special/stance and the RNG/DRG main
                                        // job modifiers cannot be active together.
                                        if job_percent != 100 && (hundred || footwork) {
                                            continue;
                                        }
                                        intervals.extend(puppetmaster_pair_intervals(
                                            raw,
                                            gear,
                                            hundred,
                                            footwork,
                                            spell,
                                            job_percent,
                                        ));
                                    }
                                }
                            }
                        }
                    }
                }
            }
            intervals.sort_unstable();
            intervals.dedup();
            intervals
        })
        .binary_search(&cycle)
        .is_ok()
}
/// Match State::attack_cycle's order: equipment, special, Footwork, spell,
/// eligible job modifier, strongest finite PCT/PFX Slow, then Gravity.
fn puppetmaster_pair_intervals(
    raw: u16,
    gear: u16,
    hundred: bool,
    footwork: bool,
    spell: bool,
    job_percent: u32,
) -> [u16; 12] {
    let base = crate::equipment_mods::hasted_cycle_value(raw, gear);
    let base = if hundred { (base / 4).max(30) } else { base };
    let base = if footwork {
        crate::mnk_toolkit::footwork_delay(base)
    } else {
        base
    };
    let base = crate::equipment_mods::hasted_cycle_value(base, if spell { 15 } else { 0 });
    let base = (u32::from(base) * job_percent / 100).max(30);
    std::array::from_fn(|i| {
        let slow = [0, 15, 20, 25, 30, 40][i / 2];
        let interval = (base * (100 + slow)).div_ceil(100).min(u32::from(u16::MAX)) as u16;
        interval.saturating_mul(if i.is_multiple_of(2) { 1 } else { 2 })
    })
}
/// Whether a swing is under way at an interval the engine registers.
pub(crate) fn registered_swing(round: &crate::practice::Round) -> bool {
    round.player_swing.is_some()
        && valid_cycle(round.cycle_ticks)
        && (round.hands() != 2 || crate::hand_to_hand::pair_cycle(round.cycle_ticks))
}

/// Additive PTK hand-pair validation. The predecessor remains authoritative for
/// every structurally legal old interval it already accepts. Newly registered
/// pairs always require this context, including no-pending recovery. A new
/// pending pair must use the current
/// earned PUP tier, legal owned weapon and equipment haste. Recovery can retain
/// a prior eligible owned H2H weapon or unarmed interval, as the old validator
/// retains registered prior-weapon recovery; it does not grant another attack.
///
/// PTK requires PCT. Its finite Slow15/20/25/30/40 policies (and expired-effect
/// grace) follow job haste, then Gravity. Spell Haste retains the existing
/// adopted-support expiry allowance. Pending Surge needs its real paid proof;
/// no-pending RNG/DRG history only retains eligible finite intervals and does
/// not assert that either buff is still active. Hasso/Desperate Blows cannot
/// accelerate this H2H branch. The existing Footwork pending/recovery stance
/// allowance is retained only for its earned main-MNK tier.
#[allow(clippy::too_many_arguments)]
pub fn validate_with_puppetmaster(
    round: &crate::practice::Round,
    career: Career,
    bag: Bag,
    special: crate::special_abilities::State,
    support_magic_enabled: bool,
    effects: JobEffects,
    adopted: bool,
) -> Result<(), String> {
    // A swing under worn haste gear: its percent may have moved with a latent
    // condition since it began, so any registered interval stands. The main
    // save file never holds such a bag (`inventory::Bag::split_beside`).
    if crate::gear_mods::wears_haste(bag) && registered_swing(round) {
        return Ok(());
    }
    if (round.hands() != 2 || crate::hand_to_hand::legacy_pair_cycle(round.cycle_ticks))
        && validate_with_dragoon(round, career, bag, special, support_magic_enabled, effects)
            .is_ok()
    {
        return Ok(());
    }
    if !adopted || !crate::campaign::nation_play(career.campaign()) {
        return Err("Saved PUP cadence requires its adopted campaign toolkit".into());
    }
    career.validate(crate::job_content::rules_for(career)?)?;
    bag.loadout.validate(bag, career)?;
    if bag
        .weapon
        .is_some_and(|item| bag.count(item) == 0 || !crate::equipment::allowed(career, item))
    {
        return Err("Saved PUP cadence has an unowned or ineligible current weapon".into());
    }
    let pending = round.player_swing.is_some();
    let mut unarmed = bag;
    unarmed.weapon = None;
    let timing = crate::puppetmaster_toolkit_master::melee_timing(
        true,
        career,
        if pending { bag } else { unarmed },
    )
    .ok_or("Saved paired cadence lacks an eligible PUP H2H source")?;
    if round.hands() != timing.hands {
        return Err("Saved PUP cadence requires its actual paired hands".into());
    }

    let mut bases = vec![timing.cycle];
    let mut equipment_haste = vec![crate::equipment_mods::haste_percent(bag)];
    if !pending {
        let reduction = crate::puppetmaster_toolkit_master::martial_arts_reduction(true, career);
        bases.extend(
            crate::equipment::all_weapons()
                .filter(|w| {
                    crate::midgame::is_hand_to_hand(w.item)
                        && bag.count(w.item) > 0
                        && crate::equipment::allowed(career, w.item)
                })
                .map(|w| (480 + w.client_delay).saturating_sub(reduction)),
        );
        // A legal unequip can leave recovery at either the former mantle's
        // cadence or the unmodified cadence. Possession/level are still checked.
        equipment_haste.push(0);
        let haste = crate::equipment_mods::row(crate::equipment_mods::Kind::Haste);
        if bag.count(haste.item) > 0 && crate::loadout::allowed(career, haste.slot, haste.item) {
            equipment_haste.push(haste.magnitude);
        }
    }
    let hundred = special.enabled()
        && career.main() == Some(crate::jobs::Job::Monk)
        && (!pending
            || special.actor(0).last() == Some(crate::special_abilities::Ability::HundredFists)
                && special.actor(0).recast()
                    >= crate::special_abilities::RECAST
                        - u32::from(crate::special_abilities::Ability::HundredFists.duration())
                        - 30);
    let velocity = crate::ranger::eligible(
        career,
        crate::ranger::Ability::VelocityShot,
        crate::ranger::Merits::default(),
    );
    let surge = career.main() == Some(crate::jobs::Job::Dragoon)
        && crate::dragoon::eligible(
            career,
            crate::dragoon::Ability::SpiritSurge,
            crate::dragoon::Merits::default(),
        )
        && (!pending || effects.dragoon.surge_pending_proof());
    let footwork =
        crate::mnk_toolkit::earned_ability(career, crate::mnk_toolkit::Ability::Footwork);
    let mut jobs = vec![100];
    if velocity {
        jobs.push(115);
    }
    if surge {
        jobs.push(75);
    }
    for raw in bases {
        for gear in &equipment_haste {
            for fast in [false, true] {
                if fast && !hundred {
                    continue;
                }
                for stance in [false, true] {
                    if stance && !footwork {
                        continue;
                    }
                    for spell in [false, true] {
                        if spell && !support_magic_enabled {
                            continue;
                        }
                        for job in &jobs {
                            if puppetmaster_pair_intervals(raw, *gear, fast, stance, spell, *job)
                                .contains(&round.cycle_ticks)
                            {
                                return Ok(());
                            }
                        }
                    }
                }
            }
        }
    }
    Err("Saved PUP cadence conflicts with its earned pair, weapon or haste order".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::Item;
    #[test]
    fn registered_intervals_and_frozen_identities_are_distinct() {
        assert_ne!(identity(false), crate::equipment::identity());
        assert_ne!(identity(true), identity(false));
        for item in [
            Item::OnionDagger,
            Item::OnionSword,
            Item::OnionRod,
            Item::OnionStaff,
        ] {
            assert!(valid_cycle(
                crate::equipment::definition(item).unwrap().client_delay
            ));
        }
        assert!(!valid_cycle(0));
        assert_eq!(crate::equipment_mods::hasted_cycle_value(71, 15), 61);
        assert!(valid_cycle(61));
        assert!(!valid_cycle(u16::MAX));
    }

    #[test]
    fn player_haste_variants_are_registered_for_pending_recovery() {
        for base in [60, 240, 480, crate::hand_to_hand::BASE_PAIR_TICKS] {
            let hasted = crate::equipment_mods::hasted_cycle_value(base, 15);
            assert!(valid_cycle(hasted), "base={base}, hasted={hasted}");
            assert!(valid_cycle(hasted.saturating_mul(2)));
        }
    }

    #[test]
    fn pending_spell_haste_requires_the_adopted_support_rules() {
        let career = Career::start_campaign(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let mut round =
            crate::practice::Round::for_career(crate::practice::Opponent::Scout, 100, career)
                .unwrap();
        let base = cycle(career, Bag::default());
        let hasted = crate::equipment_mods::hasted_cycle_value(base, 15);
        round.cycle_ticks = hasted;
        round.player_swing = Some(14);
        validate_with_support(
            &round,
            career,
            Bag::default(),
            crate::special_abilities::State::default(),
            true,
        )
        .unwrap();
        assert!(validate_with_special(
            &round,
            career,
            Bag::default(),
            crate::special_abilities::State::default(),
        )
        .is_err());
    }
    #[test]
    fn ranger_pending_velocity_survives_expiry_but_requires_native_tier_and_weapon() {
        let mut career = Career::start_campaign(
            crate::jobs::Job::Ranger,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let rules = crate::job_content::rules_for(career).unwrap();
        career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(45)
                    .unwrap(),
                rules,
            )
            .unwrap();
        let mut round =
            crate::practice::Round::for_career(crate::practice::Opponent::Scout, 100, career)
                .unwrap();
        round.player_swing = Some(14);
        let base = cycle(career, Bag::default());
        round.cycle_ticks = (u32::from(base) * 115 / 100) as u16;
        let validate = |round: &crate::practice::Round, career: Career| {
            validate_with_ranger(
                round,
                career,
                Bag::default(),
                crate::special_abilities::State::default(),
                false,
                crate::dark_knight::State::default(),
                crate::dark_knight::Merits::default(),
                crate::ranger::State::default(),
            )
        };
        assert!(valid_cycle(round.cycle_ticks));
        validate(&round, career).unwrap();
        let mut changed_weapon = Bag::default();
        assert!(changed_weapon.add(Item::BronzeKnife, 1));
        changed_weapon.weapon = Some(Item::BronzeKnife);
        assert!(validate_with_ranger(
            &round,
            career,
            changed_weapon,
            crate::special_abilities::State::default(),
            false,
            crate::dark_knight::State::default(),
            crate::dark_knight::Merits::default(),
            crate::ranger::State::default()
        )
        .is_err());
        let unearned = Career::start_campaign(
            crate::jobs::Job::Ranger,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        assert!(validate(&round, unearned).is_err());
        round.cycle_ticks += 1;
        assert!(validate(&round, career).is_err());
        let mut dagger = Bag::default();
        assert!(dagger.add(Item::OnionDagger, 1));
        dagger.weapon = Some(Item::OnionDagger);
        let base = cycle(career, dagger);
        let velocity_then_gravity = ((u32::from(base) * 115 / 100) as u16) * 2;
        let gravity_then_velocity = (u32::from(base) * 2 * 115 / 100) as u16;
        assert_ne!(velocity_then_gravity, gravity_then_velocity);
        let mut paid =
            crate::practice::Round::for_career(crate::practice::Opponent::Scout, 100, career)
                .unwrap();
        assert!(paid.attack_with_hands(3, velocity_then_gravity, 1));
        let check = |r: &crate::practice::Round| {
            validate_with_ranger(
                r,
                career,
                dagger,
                crate::special_abilities::State::default(),
                false,
                crate::dark_knight::State::default(),
                crate::dark_knight::Merits::default(),
                crate::ranger::State::default(),
            )
        };
        check(&paid).unwrap();
        paid.cycle_ticks = gravity_then_velocity;
        assert!(check(&paid).is_err());
    }
    #[test]
    fn samurai_hasso_registration_has_exact_bounded_integer_preimages() {
        assert!(hasso_preimages(29).is_empty());
        assert_eq!(hasso_preimages(30), 30..35);
        assert_eq!(hasso_preimages(31), 35..36);
        assert_eq!(hasso_preimages(36), 40..42);
        for base in 30u32..=2000 {
            let output = (base * 90 / 100).max(30) as u16;
            assert!(hasso_preimages(output).contains(&base));
        }
        for output in 30u16..=1800 {
            let candidates = hasso_preimages(output);
            assert!(candidates.len() <= if output == 30 { 5 } else { 2 });
            for base in candidates {
                assert_eq!((base * 90 / 100).max(30), u32::from(output));
            }
        }
        for output in [54, 108, 475, 950] {
            assert!(samurai_registered(output));
        }
        assert!(!samurai_registered(29));
        assert!(!samurai_registered(3601));
    }
    #[test]
    fn samurai_hasso_paid_recovery_proof_weapon_and_gravity_order_survive_expiry() {
        use crate::samurai::{Ability, Merits, State, UseContext};
        let mut c = Career::start_campaign(
            crate::jobs::Job::Samurai,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(50)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        let mut bag = Bag::default();
        assert!(bag.add(Item::InitiateGreatKatana, 1));
        bag.weapon = Some(Item::InitiateGreatKatana);
        let mut state = State::default();
        assert!(state
            .begin(
                c,
                Ability::Hasso,
                UseContext {
                    ready: true,
                    two_handed: true,
                    great_katana: true,
                    tp: 0,
                    enemy: None,
                    ally_space: 0,
                    scene: 1,
                    shared_special_recast: 0
                },
                Merits::default()
            )
            .is_some());
        let base = cycle(c, bag);
        let mut round =
            crate::practice::Round::for_career(crate::practice::Opponent::Scout, 100, c).unwrap();
        assert!(round.attack_with_hands(7, (u32::from(base) * 90 / 100) as u16, 1));
        let check = |r: &crate::practice::Round, b: Bag, s: State, support| {
            validate_with_samurai(
                r,
                c,
                b,
                crate::special_abilities::State::default(),
                support,
                crate::dark_knight::State::default(),
                crate::dark_knight::Merits::default(),
                crate::ranger::State::default(),
                s,
            )
        };
        check(&round, bag, state, false).unwrap();
        assert!(check(&round, bag, State::default(), false).is_err());
        for _ in 0..Ability::Hasso.definition().duration {
            state.tick(c, true);
        }
        assert_eq!(state.recast(Ability::Hasso), 0);
        assert!(!state.active(Ability::Hasso));
        assert!(state.hasso_pending_proof());
        check(&round, bag, state, false).unwrap();
        let mut changed = bag;
        changed.weapon = None;
        assert!(check(&round, changed, state, false).is_err());
        let spell = crate::equipment_mods::hasted_cycle_value(base, 15);
        let correct = ((u32::from(spell) * 90 / 100) as u16) * 2;
        let wrong = (u32::from(spell) * 2 * 90 / 100) as u16;
        assert_ne!(correct, wrong);
        round.cycle_ticks = correct;
        check(&round, bag, state, true).unwrap();
        round.cycle_ticks = wrong;
        assert!(check(&round, bag, state, true).is_err());
        for _ in 0..31 {
            state.tick(c, true);
        }
        round.cycle_ticks = (u32::from(base) * 90 / 100) as u16;
        assert!(check(&round, bag, state, false).is_err());
    }
    fn paid_dragoon_surge() -> (Career, Bag, crate::dragoon::State, crate::pets::State) {
        use crate::dragoon::{Ability, Merits, UseContext};
        let mut c = Career::start_campaign(
            crate::jobs::Job::Dragoon,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(50)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        let mut bag = Bag::default();
        let spear = Item::decode(16832).unwrap();
        assert!(bag.add(spear, 1));
        bag.weapon = Some(spear);
        let mut state = crate::dragoon::State::default();
        let context = |pet| UseContext {
            scene: 1,
            population: 2,
            pet,
            player_hp: 500,
            player_max_hp: 500,
            pet_strength: 80,
            ..UseContext::default()
        };
        state
            .begin(
                c,
                Ability::CallWyvern,
                context(crate::pets::State::default()),
                Merits::default(),
            )
            .unwrap();
        let mut pet = crate::pets::State::default();
        pet.admit(crate::pets::Admission::called(crate::pets::Owner::Player, 3, 50, 1, 2).unwrap())
            .unwrap();
        pet.place(1, 2, glam::Vec3::ZERO, 0.);
        assert!(state.bind_wyvern(pet));
        state
            .begin(c, Ability::SpiritSurge, context(pet), Merits::default())
            .unwrap();
        pet.retire();
        (c, bag, state, pet)
    }
    #[test]
    fn dragoon_surge_inverse_registration_is_bounded_and_preserves_slow_gravity_order() {
        assert!(surge_preimages(29).is_empty());
        assert_eq!(surge_preimages(30), 30..42);
        for base in 30u32..=2000 {
            let output = (base * 75 / 100).max(30) as u16;
            assert!(surge_preimages(output).contains(&base));
        }
        for output in 30..=1500 {
            let candidates = surge_preimages(output);
            assert!(candidates.len() <= if output == 30 { 12 } else { 2 });
            for base in candidates {
                assert_eq!((base * 75 / 100).max(30), u32::from(output));
            }
        }
        for base in [60, 240, 492] {
            let fast = surge_cycle(base);
            assert!(dragoon_registered(fast));
            assert!(dragoon_registered(fast * 2));
            assert!(dragoon_registered(slow_cycle(fast)));
            assert!(dragoon_registered(slow_cycle(fast) * 2));
        }
        assert!(!dragoon_registered(29));
        assert!(!dragoon_registered(u16::MAX));
    }
    #[test]
    fn dragoon_surge_pending_cadence_requires_paid_source_correct_weapon_and_exact_expiry_grace() {
        let (c, bag, mut paid, pet) = paid_dragoon_surge();
        let base = cycle(c, bag);
        let fast = surge_cycle(base);
        let mut round =
            crate::practice::Round::for_career(crate::practice::Opponent::Scout, 100, c).unwrap();
        assert!(round.attack_with_hands(7, fast, 1));
        let check = |r: &crate::practice::Round, b: Bag, state| {
            validate_with_dragoon(
                r,
                c,
                b,
                crate::special_abilities::State::default(),
                false,
                JobEffects {
                    dragoon: state,
                    ..JobEffects::default()
                },
            )
        };
        check(&round, bag, paid).unwrap();
        assert!(check(&round, bag, crate::dragoon::State::default()).is_err());
        let mut changed = bag;
        changed.weapon = None;
        assert!(check(&round, changed, paid).is_err());
        let mut slow = round;
        slow.cycle_ticks = slow_cycle(fast) * 2;
        check(&slow, bag, paid).unwrap();
        let mut bad = round;
        bad.cycle_ticks = (u32::from(fast) * 90 / 100).max(30) as u16;
        assert!(
            check(&bad, bag, paid).is_err(),
            "Surge and Hasso cannot multiply"
        );
        for _ in 0..3599 {
            paid.tick(c, true, crate::dragoon::Merits::default(), pet);
        }
        assert_eq!(paid.surge_remaining(), 1);
        check(&round, bag, paid).unwrap();
        paid.tick(c, true, crate::dragoon::Merits::default(), pet);
        assert_eq!((paid.surge_remaining(), paid.surge_grace()), (0, 30));
        let mut restored = crate::dragoon::State::decode(&paid.encode()).unwrap();
        check(&round, bag, restored).unwrap();
        for _ in 0..29 {
            paid.tick(c, true, crate::dragoon::Merits::default(), pet);
            restored.tick(c, true, crate::dragoon::Merits::default(), pet);
        }
        assert_eq!(paid, restored);
        assert_eq!(paid.surge_grace(), 1);
        check(&round, bag, paid).unwrap();
        paid.tick(c, true, crate::dragoon::Merits::default(), pet);
        assert!(!paid.surge_pending_proof());
        assert!(check(&round, bag, paid).is_err());
    }

    /// Pure earned-career fixture; this neither admits gated PUP nor claims a
    /// quest playthrough. Actual authority/disk admission has separate tests.
    fn timing_career(job: crate::jobs::Job, level: u8) -> Career {
        let mut c =
            Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
        if level > 50 {
            c.unlock_first_limit_break().unwrap();
        }
        if level > 55 {
            c.unlock_mountains().unwrap();
        }
        if level > 60 {
            c.unlock_crests().unwrap();
        }
        if level > 65 {
            c.unlock_clouds().unwrap();
        }
        if level > 70 {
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
    fn pair(c: Career, interval: u16) -> crate::practice::Round {
        let mut r = crate::practice::Round::for_career(
            if c.encounters_enabled() {
                crate::practice::Opponent::Area(0x01064007)
            } else {
                crate::practice::Opponent::Scout
            },
            1,
            c,
        )
        .unwrap();
        assert!(r.attack_with_hands(20, interval, 2));
        // Structural representability is deliberately separate from contextual
        // adoption/job/loadout authentication, including negative fixtures.
        r.validate_career(c).unwrap();
        r
    }
    fn check_pup(
        r: &crate::practice::Round,
        c: Career,
        b: Bag,
        support: bool,
        adopted: bool,
    ) -> Result<(), String> {
        validate_with_puppetmaster(
            r,
            c,
            b,
            crate::special_abilities::State::default(),
            support,
            JobEffects::default(),
            adopted,
        )
    }
    #[test]
    fn puppetmaster_contextual_pending_pair_requires_current_earned_tier_and_toolkit() {
        use crate::jobs::Job;
        for (level, interval) in [
            (1, 480),
            (24, 480),
            (25, 400),
            (49, 400),
            (50, 380),
            (74, 380),
            (75, 360),
        ] {
            let c = timing_career(Job::Puppetmaster, level);
            let r = pair(c, interval);
            r.validate_career(c).unwrap();
            check_pup(&r, c, Bag::default(), false, true).unwrap();
            assert_eq!(r.hands(), 2);
            assert!(check_pup(&r, c, Bag::default(), false, false).is_err());
        }
        let c = timing_career(Job::Puppetmaster, 75);
        for interval in [359, 361, 324, 270, 90] {
            assert!(
                check_pup(&pair(c, interval), c, Bag::default(), false, true).is_err(),
                "forged cadence{interval}"
            );
        }
        let future_tier = pair(timing_career(Job::Puppetmaster, 24), 360);
        assert!(check_pup(
            &future_tier,
            timing_career(Job::Puppetmaster, 24),
            Bag::default(),
            false,
            true
        )
        .is_err());
        let war = timing_career(Job::Warrior, 75);
        assert!(check_pup(&pair(war, 360), war, Bag::default(), false, true).is_err());
        let unsupported = Career::start_timed(Job::Monk).unwrap();
        let r = pair(unsupported, 360);
        assert!(check_pup(&r, unsupported, Bag::default(), false, true).is_err());
        let mut one_hand = crate::practice::Round::for_career(
            if c.encounters_enabled() {
                crate::practice::Opponent::Area(0x01064007)
            } else {
                crate::practice::Opponent::Scout
            },
            1,
            c,
        )
        .unwrap();
        assert!(one_hand.attack_with_hands(20, 360, 1));
        assert!(check_pup(&one_hand, c, Bag::default(), false, true).is_err());
    }
    #[test]
    fn puppetmaster_stringing_weapon_keeps_legacy_vocabulary_and_contextual_cadence() {
        let c = timing_career(crate::jobs::Job::Puppetmaster, 75);
        let mut bag = Bag::default();
        bag.enable_loadout(c, crate::journey::Journey::Available)
            .unwrap();
        assert!(bag.add(Item::InfernoClaws, 1));
        assert!(bag.equip_slot(crate::loadout::Slot::Main, Some(Item::InfernoClaws), c));
        assert_eq!(cycle_with_puppetmaster(c, bag, true), 409);
        check_pup(&pair(c, 409), c, bag, false, true).unwrap();
        assert!(check_pup(&pair(c, 409), c, bag, false, false).is_err());
        assert!(crate::equipment::all_weapons().any(|w| w.item == Item::InfernoClaws));
        assert!(!crate::equipment::legacy_timing_weapons().any(|w| w.item == Item::InfernoClaws));
    }
    #[test]
    fn puppetmaster_contextual_weapon_haste_slow_and_gravity_keep_exact_integer_order() {
        use crate::{jobs::Job, loadout::Slot};
        let c = timing_career(Job::Puppetmaster, 75);
        let mut bag = Bag::default();
        bag.enable_loadout(c, crate::journey::Journey::Available)
            .unwrap();
        assert!(bag.add(Item::MythrilClaws, 1));
        assert!(bag.equip_slot(Slot::Main, Some(Item::MythrilClaws), c));
        let haste = crate::equipment_mods::row(crate::equipment_mods::Kind::Haste);
        assert!(bag.add(haste.item, 1));
        assert!(bag.equip_slot(haste.slot, Some(haste.item), c));
        let raw = crate::puppetmaster_toolkit_master::melee_timing(true, c, bag)
            .unwrap()
            .cycle;
        assert_eq!(raw, 426);
        let equipped = cycle_with_puppetmaster(c, bag, true);
        assert_eq!(equipped, 370);
        let spell = crate::equipment_mods::hasted_cycle_value(equipped, 15);
        assert_eq!(spell, 321);
        check_pup(&pair(c, spell), c, bag, true, true).unwrap();
        assert!(check_pup(&pair(c, spell), c, bag, false, true).is_err());
        for slow in [15u32, 20, 25, 30, 40] {
            let after_slow = (u32::from(equipped) * (100 + slow)).div_ceil(100) as u16;
            check_pup(&pair(c, after_slow * 2), c, bag, false, true).unwrap();
        }
        let correct = (u32::from(equipped) * 125).div_ceil(100) as u16 * 2;
        let reordered = (u32::from(equipped) * 2 * 125).div_ceil(100) as u16;
        assert_ne!(correct, reordered);
        check_pup(&pair(c, correct), c, bag, false, true).unwrap();
        let mut wrong_order = pair(c, correct);
        wrong_order.cycle_ticks = reordered;
        wrong_order.cooldown = reordered;
        // Deliberately malformed transform order need not itself be a registered
        // structural pair; authenticate its unchanged earned context directly.
        assert!(check_pup(&wrong_order, c, bag, false, true).is_err());
        assert_eq!(correct, 926);
        assert!(valid_cycle(926));
        assert!(puppetmaster_pair_cycle(926));
        let mut newly_structural_history = pair(c, 926);
        newly_structural_history.player_swing = None;
        newly_structural_history.cooldown = newly_structural_history.cycle_ticks.saturating_sub(30);
        // A dropped hand-to-hand weapon now has this interval as its own, so
        // the wrapper takes it with and without the Puppetmaster rules.
        validate_with_dragoon(
            &newly_structural_history,
            c,
            bag,
            crate::special_abilities::State::default(),
            false,
            JobEffects::default(),
        )
        .unwrap();
        check_pup(&newly_structural_history, c, bag, false, false).unwrap();
        check_pup(&newly_structural_history, c, bag, false, true).unwrap();
        let war = timing_career(Job::Warrior, 75);
        assert!(check_pup(&pair(war, 926), war, Bag::default(), false, true).is_err());
        let mut unowned = Bag::default();
        unowned.weapon = Some(Item::MythrilClaws);
        assert!(check_pup(&pair(c, 426), c, unowned, false, true).is_err());
        let mut changed = bag;
        assert!(changed.add(Item::BronzeKnife, 1));
        assert!(changed.equip_slot(Slot::Main, Some(Item::BronzeKnife), c));
        assert!(check_pup(&pair(c, equipped), c, changed, false, true).is_err());
        let mut recovery = pair(c, equipped);
        recovery.player_swing = None;
        recovery.cooldown = recovery.cycle_ticks.saturating_sub(30);
        recovery.validate_career(c).unwrap();
        check_pup(&recovery, c, changed, false, true).unwrap();
    }
    fn with_pup_support(mut c: Career) -> Career {
        let main = c.main().unwrap();
        let context = crate::jobs::ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..Default::default()
        };
        if !c.encounters_enabled() {
            assert!(c.adopt_encounters(context).unwrap());
        }
        assert!(c
            .change_main(
                crate::jobs::Job::Puppetmaster,
                context,
                crate::job_content::rules_for(c).unwrap()
            )
            .unwrap());
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(37)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        assert!(c
            .change_main(main, context, crate::job_content::rules_for(c).unwrap())
            .unwrap());
        if !c.support().ready() {
            assert!(c.accept_elder_memories().unwrap());
            let mut items = Bag::default();
            for item in crate::support_job::ITEMS {
                assert!(items.add(item, 1));
                assert_eq!(c.trade_elder_memories(&mut items), Some(item));
            }
            assert!(c.observe_support_zone());
        }
        if c.support().selected().is_some() {
            assert!(c.select_support(None, context).unwrap());
        }
        let mut extension = c.encode_support_extension();
        extension[16] = crate::jobs::Job::Puppetmaster as u8;
        c.restore_support_extension(&extension).unwrap();
        c
    }
    #[test]
    fn puppetmaster_contextual_supported_ranger_penalty_and_paid_surge_preserve_old_proofs() {
        use crate::jobs::Job;
        let rng = with_pup_support(timing_career(Job::Ranger, 75));
        assert_eq!(cycle_with_puppetmaster(rng, Bag::default(), true), 400);
        // Existing RNG pending expiry policy is native eligibility, even when
        // the long-lived buff and its shorter recast have both expired.
        check_pup(&pair(rng, 460), rng, Bag::default(), false, true).unwrap();
        let whm = with_pup_support(timing_career(Job::WhiteMage, 75));
        // At base400 the RNG penalty numerically equals legitimate Slow15.
        // That number alone cannot establish a wrong-job refusal.
        check_pup(&pair(whm, 460), whm, Bag::default(), false, true).unwrap();
        let rdm = with_pup_support(timing_career(Job::RedMage, 75));
        let mut fists = Bag::default();
        fists
            .enable_loadout(rng, crate::journey::Journey::Available)
            .unwrap();
        assert!(fists.add(Item::Cesti, 1));
        assert!(fists.equip_slot(crate::loadout::Slot::Main, Some(Item::Cesti), rng));
        let raw = crate::puppetmaster_toolkit_master::melee_timing(true, rng, fists)
            .unwrap()
            .cycle;
        assert_eq!(raw, 448);
        let velocity = (u32::from(raw) * 115 / 100) as u16;
        assert_eq!(velocity, 515);
        assert_ne!(velocity, (u32::from(raw) * 115).div_ceil(100) as u16);
        check_pup(&pair(rng, velocity), rng, fists, false, true).unwrap();
        fists.loadout.validate(fists, rdm).unwrap();
        assert!(check_pup(&pair(rdm, velocity), rdm, fists, false, true).is_err());
        let (drg, _, mut paid, pet) = paid_dragoon_surge();
        let drg = with_pup_support(drg);
        let r = pair(drg, 300);
        let check = |r: &crate::practice::Round, state| {
            validate_with_puppetmaster(
                r,
                drg,
                Bag::default(),
                crate::special_abilities::State::default(),
                false,
                JobEffects {
                    dragoon: state,
                    ..Default::default()
                },
                true,
            )
        };
        check(&r, paid).unwrap();
        assert!(check(&r, crate::dragoon::State::default()).is_err());
        for _ in 0..3629 {
            paid.tick(drg, true, crate::dragoon::Merits::default(), pet);
        }
        assert_eq!(paid.surge_grace(), 1);
        check(&r, paid).unwrap();
        paid.tick(drg, true, crate::dragoon::Merits::default(), pet);
        assert!(!paid.surge_pending_proof());
        assert!(check(&r, paid).is_err());
        let mut history = r;
        history.player_swing = None;
        history.cooldown = history.cycle_ticks.saturating_sub(30);
        check(&history, crate::dragoon::State::default()).unwrap();
    }
    #[test]
    fn puppetmaster_contextual_wrapper_preserves_legacy_validation_and_cannot_borrow_wrong_special()
    {
        use crate::{
            jobs::Job,
            special_abilities::{Ability, State},
        };
        let war = timing_career(Job::Warrior, 1);
        let mut old = crate::practice::Round::for_career(
            if war.encounters_enabled() {
                crate::practice::Opponent::Area(0x01064007)
            } else {
                crate::practice::Opponent::Scout
            },
            1,
            war,
        )
        .unwrap();
        assert!(old.attack_with_hands(20, cycle(war, Bag::default()), 1));
        validate_with_dragoon(
            &old,
            war,
            Bag::default(),
            State::default(),
            false,
            JobEffects::default(),
        )
        .unwrap();
        check_pup(&old, war, Bag::default(), false, false).unwrap();
        check_pup(&old, war, Bag::default(), false, true).unwrap();
        let c = timing_career(Job::Puppetmaster, 75);
        let mut other_job_special = State::default();
        other_job_special.adopt(c, true).unwrap();
        assert!(other_job_special.begin(0, Ability::HundredFists, Job::Monk, true));
        assert!(validate_with_puppetmaster(
            &pair(c, 90),
            c,
            Bag::default(),
            other_job_special,
            false,
            JobEffects::default(),
            true
        )
        .is_err());
    }
    #[test]
    fn puppetmaster_contextual_monk_support_footwork_and_special_compositions_are_structural_but_earned(
    ) {
        use crate::{
            jobs::Job,
            special_abilities::{Ability, State},
        };
        let mnk = with_pup_support(timing_career(Job::Monk, 75));
        assert_eq!(cycle_with_puppetmaster(mnk, Bag::default(), true), 300);
        // Actual Footwork adds96 before Slow25%, then Gravity: 300+96=396,
        // ceil396*1.25=495, doubled to990.
        assert!(puppetmaster_pair_cycle(990));
        check_pup(&pair(mnk, 990), mnk, Bag::default(), false, true).unwrap();
        assert!(check_pup(&pair(mnk, 990), mnk, Bag::default(), false, false).is_err());
        let pup = timing_career(Job::Puppetmaster, 75);
        assert!(
            check_pup(&pair(pup, 456), pup, Bag::default(), false, true).is_err(),
            "main PUP cannot borrow Footwork"
        );
        let mut special = State::default();
        special.adopt(mnk, true).unwrap();
        assert!(special.begin(0, Ability::HundredFists, Job::Monk, true));
        // 300/4=75; Footwork96=>171; Haste=>148; Slow40=>208;
        // Gravity=>416. The paid special precedes the stance and spell.
        let r = pair(mnk, 416);
        let check = |s| {
            validate_with_puppetmaster(
                &r,
                mnk,
                Bag::default(),
                s,
                true,
                JobEffects::default(),
                true,
            )
        };
        check(special).unwrap();
        assert!(check(State::default()).is_err());
        for _ in 0..u32::from(Ability::HundredFists.duration()) + 30 {
            special.tick();
        }
        check(special).unwrap();
        special.tick();
        assert!(check(special).is_err());
    }
}
