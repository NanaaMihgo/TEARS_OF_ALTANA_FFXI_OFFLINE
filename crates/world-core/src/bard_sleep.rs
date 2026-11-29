//! Independent optional live sleep policy; frozen song records own duration.
pub const SOURCE: &str = include_str!("../content/campaign/bard-sleep.txt");
pub const FOE: u16 = 463;
/// Horde Lullaby: the same Lullaby mechanics over the anchor's radius/LOS set.
pub const HORDE: u16 = 376;
/// Live Lullaby songs this policy resolves.
pub fn lullaby(native: u16) -> bool {
    native == FOE || native == HORDE
}
pub fn validate_definition() -> Result<(), String> {
    crate::bard_hostile::validate_definition()?;
    if SOURCE.lines().ne([
        "FFXI_BARD_SLEEP 1",
        "scope player-Foe-Lullaby463 native-current-life hostilepet-exact-owner-generation no-Horde376-no-native-Bard-no-job-admission",
        "requires seven-Bard-primitives hostile-Requiem-v1 independent-enfeebling-and-tempo no-adoption-or-grants",
        "policy existing-captured-Light-quote duration-divisor1-2-4 range-LOS one-resistance-draw paid-recast watermark-no-refresh",
        "policy any-Control-or-PET-Sleep-refuses-Lullaby Lullaby-refuses-Sleep-Sleepga-and-unnamed-Sleep successful-SleepII-SleepgaII-Repose-replaces-Lullaby",
        "policy BFX-only-song-duration no-PET-potency-grade-inference no-dual-active-sleep-stores no-weaker-resumption",
        "policy sleep-stops-movement-melee-new-actions interrupts-native-swing-cast-aim-and-PET-pending preserves-paid-costs-recasts-recovery",
        "policy independent-world-status-resource-and-recast-clocks-continue no-whole-frame-pause",
        "policy positive-actual-HP-damage-or-direct-restoration-wakes zero-absorbed-costs-Regen-Favor-Paeon-do-not-wake",
        "policy HP-baseline-origin-guard earlier-same-frame-damage-cannot-wake-new-Lullaby later-damage-can",
        "policy Charm-of-BFX-slept-native-refused-before-cost until-authenticated-friendly-sleep-transfer-lease-expiry-return-departure-consumers no-implicit-cleanse",
        "record existing-BRU1-BFX1-unchanged no-new-envelope active-pending-requires-capability inert-history-compatible",
        "scope Horde-mixed-ownership-full-release-census-atomic-admission-sleep-native-Bard-and-complete-earned-job-remain-required",
    ]) { return Err("Unknown Bard sleep policy; preserve saves".into()); }
    Ok(())
}
