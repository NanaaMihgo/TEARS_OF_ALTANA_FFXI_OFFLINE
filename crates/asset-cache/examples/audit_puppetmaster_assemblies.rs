//! Closed, diagnostic phase-A inventory. Never writes owned assets or follows
//! a public table lead, decoded dependency or arbitrary candidate path.
use asset_cache::puppetmaster_asset_probe::{audit, parse_arguments};

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let (cohort, root) = parse_arguments(&args)?;
    let report = audit(&root, cohort)?;
    print!("{}", report.text());
    if report.failures() != 0 {
        return Err(format!(
            "{} of {} literal files have observation errors; complete diagnostic rows printed",
            report.failures(),
            report.files()
        ));
    }
    Ok(())
}
