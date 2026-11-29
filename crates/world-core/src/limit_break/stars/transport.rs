//! Additive, host-selected Maat service. No character progress or costs change
//! until circle admission; loading failure/cancellation can safely retry.
pub const SOURCE: &str = include_str!("../../../content/campaign/stars-transport.txt");
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.lines().filter(|s| !s.is_empty() && !s.starts_with('#')).eq([
        "FFXI_STARS_TRANSPORT 1", "service 1 stars.maat.first-transport",
        "policy ru-lude-maat-dialogue invited-main66 matching-testimony first-uncompleted-trial only",
        "policy host-chosen-arena-lobby loading-screen no-testimony-payment no-refill retain-cooldowns",
        "policy solo-restrictions-begin-at-circle admission-still-pays-testimony no-replay-transport",
    ]) { return Err("Unknown Maat transport policy".into()); }
    Ok(())
}
pub fn destination(
    progress: super::Progress,
    career: crate::jobs::Career,
    bag: crate::inventory::Bag,
) -> Option<&'static super::world::Arena> {
    let job = progress.job()?;
    (progress.enabled()
        && progress.first_transport()
        && career.main() == Some(job)
        && crate::melee_skills::career_level(career) >= 66
        && bag.count(super::trial(job).testimony) == 1)
        .then(|| super::world::for_job(job))
}
