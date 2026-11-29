//! Collision-checked authored poses, not decoded retail NPC/gate coordinates.
//! Importing these assets does not enable the incomplete finale campaign.
use glam::Vec3;
pub const SOURCE: &str = include_str!("../../../content/campaign/nation-finale-world.txt");
pub const QUICKSAND: u64 = 0x4573d0275e174fe5;
pub const SPAWN: Vec3 = Vec3::new(616., 8., -380.);
pub const FOUNTAIN: Vec3 = Vec3::new(566., -18.1374, -940.);
pub const VALOR: Vec3 = Vec3::new(544., -17.864159, -940.);
pub const HONOR: Vec3 = Vec3::new(559., -18.25, -940.);
pub const EAST_RETURN: Vec3 = Vec3::new(20., -10.19922, -258.);
pub const WEST_OUTWARD: Vec3 = Vec3::new(-174., -10.398439, -342.);
pub const SINKHOLE_START: Vec3 = Vec3::new(672., 0., -580.);
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.lines().filter(|l|!l.is_empty()&&!l.starts_with('#')).eq([
        "FFXI_FINALE_WORLD 1",
        "policy ordinary-loading-exits no-remote-travel no-refill quicksand-sinkhole west-outward-only",
        "quicksand-entry 616 8 -380",
        "fountain 566 -18.1374 -940",
        "valor 544 -17.864159 -940",
        "honor 559 -18.25 -940",
        "east-return 20 -10.19922 -258",
        "west-outward -174 -10.398439 -342",
        "sinkhole-start 672 0 -580",
        "gate east-to-quicksand Z -263 -1 16 24 -12 -8",
        "gate quicksand-to-east X 610 -1 -383 -377 6 10",
        "gate quicksand-to-west Z -914 -1 380 385 14 18",
    ]){return Err("Unknown finale world staging; preserve saves".into());}
    Ok(())
}
