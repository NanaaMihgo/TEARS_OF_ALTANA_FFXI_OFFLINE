//! Horizontal display convention: east is +X, north is +Z, screen down is south.
//! Calibrated against owned Rolanberry/Pashhow road geometry and neighboring-area
//! surveys; baking reflects only Y. See docs/research/steam-client-layout.md.
use glam::{Vec2, Vec3};

pub fn map_offset(delta: Vec3) -> Vec2 {
    Vec2::new(delta.x, -delta.z)
}

pub fn compass(delta: Vec3) -> &'static str {
    let sector = ((delta.x.atan2(delta.z).to_degrees() + 360. + 22.5) / 45.).floor() as usize % 8;
    [
        "north",
        "northeast",
        "east",
        "southeast",
        "south",
        "southwest",
        "west",
        "northwest",
    ][sector]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scene_road_bearings_and_cardinals_agree() {
        // Owned road approaches relative to their scene centers, compared with
        // the field-survey maps. Height must not change the horizontal bearing.
        assert_eq!(compass(Vec3::new(-90., 0.64, -912.)), "south");
        assert_eq!(compass(Vec3::new(548., -21., 690.)), "northeast");
        for (delta, word) in [
            (Vec3::Z, "north"),
            (Vec3::X + Vec3::Z, "northeast"),
            (Vec3::X, "east"),
            (Vec3::X - Vec3::Z, "southeast"),
            (-Vec3::Z, "south"),
            (-Vec3::X - Vec3::Z, "southwest"),
            (-Vec3::X, "west"),
            (-Vec3::X + Vec3::Z, "northwest"),
        ] {
            assert_eq!(compass(delta + Vec3::Y * 200.), word);
        }
        assert_eq!(map_offset(Vec3::Z), -Vec2::Y);
        assert_eq!(map_offset(Vec3::X), Vec2::X);
    }
}
