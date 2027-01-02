//! Authored, collision-checked access staging. Coordinates are not decoded
//! retail positions; a named NPC service is used for the actual sewer descent.
use glam::Vec3;
pub const SOURCE: &str = include_str!("../../../content/campaign/rank-seven-world.txt");
pub const CASTLE_ARRIVAL: Vec3 = Vec3::new(43., -3.75, 21.);
pub const PRISON_ARRIVAL: Vec3 = Vec3::new(100., 31., 110.);
pub const LID_HOME: Vec3 = Vec3::new(-18., 18., 18.);
pub const ATTENDANT_HOME: Vec3 = Vec3::new(-14., 18., 20.);
pub const LOWER_ARRIVAL: Vec3 = Vec3::new(-20., -1.133, 20.);
pub const LEDGE_ARRIVAL: Vec3 = Vec3::new(-738., 38.54738, 20.);
pub const CACHE_HOME: Vec3 = Vec3::new(-740., 38.361, 20.);
pub const MARAUDER_HOME: Vec3 = Vec3::new(-728., 38., 20.);

pub fn sewer_destination(scene: u64, actor: u32) -> Option<Vec3> {
    (scene == super::BOSTAUNIEUX && [super::SEWER_ATTENDANT, super::SEWER_LID].contains(&actor))
        .then_some(LOWER_ARRIVAL)
}
pub fn service_arrivals(scene: u64, actor: u32) -> Vec<Vec3> {
    sewer_destination(scene, actor).into_iter().collect()
}
/// Authored encounter/cache boundary, not a decoded map-grid transform.
pub fn on_ledge(p: Vec3) -> bool {
    p.is_finite()
        && (-745. ..=-688.).contains(&p.x)
        && (12. ..=28.).contains(&p.z)
        && (37.5..=43.).contains(&p.y)
}
pub fn validate_definition() -> Result<(), String> {
    let expected = [
        "FFXI_RANK7_WORLD 1",
        "policy authored-poses source-owned-identities normal-walking-loads sewer-npc-descent one-way-ledge no-remote-travel no-refill",
        "castle-arrival 43 -3.75 21",
        "prison-arrival 100 31 110",
        "sewer-lid -18 18 18",
        "sewer-attendant -14 18 20",
        "lower-arrival -20 -1.133 20",
        "ledge-arrival -738 38.54738 20",
        "cache-home -740 38.361 20",
        "marauder-home -728 38 20",
        "ledge-bounds -745 -688 12 28 37.5 43",
    ];
    if !SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq(expected)
    {
        return Err("Unknown rank 7 world staging".into());
    }
    Ok(())
}
