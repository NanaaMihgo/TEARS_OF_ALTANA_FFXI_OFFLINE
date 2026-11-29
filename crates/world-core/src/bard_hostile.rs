//! Authored player-hostile consumer policy. Revision1 admits only Requiem;
//! additional named consumers require their own verified capability revision.
use crate::bard_music::Capture;

pub const SOURCE: &str = include_str!("../content/campaign/bard-hostile.txt");
const POLICY: [&str; 9] = [
    "FFXI_BARD_HOSTILE 1",
    "scope player-Requiem368-373 only native-living-represented-or-new-ordinary-encounter hostilepet-exact-owner-generation no-native-caster no-other-hostile-family no-job-admission",
    "requires complete-Bard-primitive-policies no-new-adoption no-earned-grants no-new-record-layout no-new-save-version",
    "policy admitted-world-life-key actual-scene-population monotonic-BFX-epoch retire-death-reset-retreat-rearm-body-generation-change no-life-reuse",
    "policy captured-quote release-current-target-level-and-Light-affinity range20m-line-of-sight invalid-life-interrupt paid-recast-retained no-ordinary-damage-interrupt",
    "policy authored-accuracy clamp5-95 of70-plus2-times-level-difference-plus-floor-combined-skills-div20-plus-trunc-CHR-minus50-div10-minus-target-Light-resistance",
    "policy one-BFX-SplitMix-percentile-per-fresh-valid-release full-half-quarter-resist-existing-tier-table no-clock-derived-roll no-roll-on-invalid-life replay-watermark-even-no-effect",
    "policy Requiem-relative180tick actual-HP-debit native-magic-barrier PET-absorption no-spell-packet no-TP wake-positive-damage actual-enmity fatal-award-once",
    "policy pause-no-tick Continue-exact-phase-and-draw travel-interrupt-pending-retain-paid-clocks world-local-lifetimes character-merge-unchanged",
];

pub fn validate_definition() -> Result<(), String> {
    crate::bard_context::validate_definition()?;
    if SOURCE.lines().ne(POLICY) {
        return Err("Unknown Bard hostile consumer policy".into());
    }
    Ok(())
}

/// Explicit candidate-only combat departure. Character songs, counters and
/// paid runtime clocks survive; world/PET lives and pending player work end.
pub fn depart(
    effects: &mut crate::bard_effects::Field,
    runtime: &mut crate::bard_runtime::Runtime,
) {
    let keys: Vec<_> = effects
        .keys()
        .filter(|k| {
            matches!(
                k.target,
                crate::pets::Target::Enemy(_)
                    | crate::pets::Target::Friendly(crate::pets::Recipient::HostilePet { .. })
            )
        })
        .collect();
    for key in keys {
        effects.retire(key);
    }
    runtime.depart_player();
    // An enemy singer's hostile song (the driver's consumed work) departs with
    // its scene, with no refund. Other inert enemy channel state is kept.
    if let Some(key) = runtime.enemy_key() {
        let source = crate::bard_music::Source::Enemy(key);
        if runtime
            .pending(source)
            .is_some_and(|p| matches!(p.aim, crate::bard_music::Aim::Hostile(_)))
        {
            runtime.interrupt(source);
        }
    }
}

/// Explicit offline accuracy policy, not a decoded retail coefficient. Only
/// release-time target inputs vary; the paid caster capture never changes.
pub fn threshold(capture: Capture, target_level: u8, light_resistance: i16) -> u8 {
    (70 + 2 * (i32::from(capture.level) - i32::from(target_level))
        + (i32::from(capture.singing) + i32::from(capture.instrument_skill)) / 20
        + (i32::from(capture.charisma) - 50) / 10
        - i32::from(light_resistance))
    .clamp(5, 95) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bard_hostile_accuracy_uses_captured_skills_chr_level_and_signed_resistance() {
        validate_definition().unwrap();
        let c = Capture {
            main_bard: true,
            level: 50,
            singing: 200,
            instrument_skill: 100,
            instrument: None,
            charisma: 80,
            ranks: [0; 9],
            magic_haste: 0,
            soul_voice: false,
            nightingale: false,
            troubadour: false,
            pianissimo: false,
        };
        assert_eq!(threshold(c, 50, 0), 88);
        assert_eq!(threshold(c, 50, 20), 68);
        assert_eq!(threshold(c, 50, -20), 95);
        assert_eq!(threshold(c, 99, 100), 5);
        let weak = Capture {
            singing: 0,
            instrument_skill: 0,
            charisma: 40,
            ..c
        };
        assert_eq!(threshold(weak, 50, 0), 69);
        let roll = 75;
        assert_eq!(
            crate::control_magic::resist_divisor(roll, threshold(c, 50, 0)),
            1
        );
        assert_ne!(
            crate::control_magic::resist_divisor(roll, threshold(c, 50, 20)),
            1
        );
    }
}
