//! Screen-overlay particles: create flags bit 2 + bit 3 (SPEC-effects-4).
//!
//! A 2D particle is placed by its raw particle position, read as (right,
//! down, distance in front), with no generator frame or camera view. It is
//! drawn in camera space (right-handed, x right, y up, looking down −z) with
//! its own projection: a constant vertical field of 2·atan(192/350), the
//! target's aspect and the camera's near/far planes.
use glam::{Mat4, Vec3};

/// Create-flag bits 2 and 3: both set selects the 2D placement.
pub const FLAGS_2D: u32 = 0xc;
/// The native vertical field of every 2D item: 2·atan(192 / 350).
pub fn fovy() -> f32 {
    2. * (192f32 / 350.).atan()
}
/// The camera's near and far planes in play (SPEC-event-mmb-light-intensity-
/// depth-offset §2.1); the 2D projection uses them as they are.
pub const NEAR: f32 = 0.1;
pub const FAR: f32 = 65535.;
/// The near push depth shared with billboards.
const PUSH: f32 = 0.2;

/// Whether `flags` take the 2D path (bits 2 and 3 both set).
pub fn is_2d(flags: u32) -> bool {
    flags & FLAGS_2D == FLAGS_2D
}

/// Whether `flags` are the specified 2D combination drawn with the 2D
/// projection: bits 2+3 with bit 0 (billboard) and orientation mode 0.
pub fn projected(flags: u32) -> bool {
    is_2d(flags) && flags & 1 != 0 && (flags >> 6) & 7 == 0
}

/// The camera-space draw matrix of a 2D item from its raw placement
/// `T(raw position) · L` (SPEC-effects-4 §2): the local y is negated before
/// L, the translation (x, y, z) becomes (x, −y, −z), and an item nearer than
/// 0.2 is pushed to depth 0.2 with its x/y translation and its two diagonal
/// x/y entries scaled by 0.2 / z, so its screen position and size stay.
pub fn view_matrix(raw: Mat4) -> Mat4 {
    let t = raw.w_axis.truncate();
    let mut m = raw * Mat4::from_scale(Vec3::new(1., -1., 1.));
    let z = t.z;
    let translation = if z.abs() >= PUSH {
        Vec3::new(t.x, -t.y, -z)
    } else if z != 0. {
        let f = PUSH / z;
        m.x_axis.x *= f;
        m.y_axis.y *= f;
        Vec3::new(f * t.x, -f * t.y, -PUSH)
    } else {
        t
    };
    m.w_axis = translation.extend(1.);
    m
}

/// The 2D projection for a target of `aspect` (width / height).
pub fn projection(aspect: f32) -> Mat4 {
    Mat4::perspective_rh(fovy(), aspect, NEAR, FAR)
}

/// The queue key of a 2D item (SPEC-effects-4 §4): with sort bias `bias`
/// and raw depth `z`, (|B| > 0.03 ? 1 − B : B) − z. Bit 22 keys by B alone
/// and bit 27 adds 400 to B − z, as for every item.
pub fn sort_key(flags: u32, bias: f32, z: f32) -> f32 {
    if flags & (1 << 22) != 0 {
        bias
    } else if flags & (1 << 27) != 0 {
        bias - z + 400.
    } else if bias.abs() > 0.03 {
        1. - bias - z
    } else {
        bias - z
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec4;

    fn clip(raw: Mat4, aspect: f32, local: Vec3) -> Vec3 {
        let c = projection(aspect) * view_matrix(raw) * local.extend(1.);
        c.truncate() / c.w
    }

    #[test]
    fn the_2d_field_is_the_native_constant() {
        assert!((fovy().to_degrees() - 57.4958).abs() < 1e-3);
        assert!(is_2d(0x0d) && is_2d(0x0c) && !is_2d(0x04) && !is_2d(0x08));
        assert!(projected(0x0d) && !projected(0x0c) && !projected(0x4d));
    }

    #[test]
    fn a_2d_item_reads_its_raw_position_as_right_down_forward() {
        // 3 mm right, 2 mm down, 0.021 in front, scale 0.001.
        let raw = Mat4::from_translation(Vec3::new(0.003, 0.002, 0.021))
            * Mat4::from_scale(Vec3::splat(0.001));
        let centre = clip(raw, 16. / 9., Vec3::ZERO);
        let half_height = 0.021 * 192. / 350.;
        assert!((centre.y - -0.002 / half_height).abs() < 1e-4, "{centre}");
        assert!((centre.x - 0.003 / half_height / (16. / 9.)).abs() < 1e-4);
        // Pushed to depth 0.2: native depth of 0.2 with near 0.1.
        let depth = FAR / (FAR - NEAR) * (1. - NEAR / 0.2);
        assert!((centre.z - depth).abs() < 1e-5, "{}", centre.z);
        // The mesh's local −y (up in a y-down model) is up on screen.
        let top = clip(raw, 16. / 9., Vec3::new(0., -1., 0.));
        assert!(top.y > centre.y);
        // Local +x stays to the right.
        assert!(clip(raw, 16. / 9., Vec3::X).x > centre.x);
    }

    #[test]
    fn the_push_keeps_the_projection_and_a_far_item_is_not_pushed() {
        let unpushed = |raw: Mat4, v: Vec3| {
            // The same item with the push replaced by plain (x, −y, −z).
            let t = raw.w_axis.truncate();
            let mut m = raw * Mat4::from_scale(Vec3::new(1., -1., 1.));
            m.w_axis = Vec4::new(t.x, -t.y, -t.z, 1.);
            let c = projection(1.5) * m * v.extend(1.);
            c.truncate() / c.w
        };
        let raw = Mat4::from_translation(Vec3::new(0.004, -0.001, 0.021))
            * Mat4::from_scale(Vec3::splat(0.001));
        for v in [Vec3::ZERO, Vec3::new(5., 7., 0.), Vec3::new(-3., 2., 0.)] {
            let (a, b) = (clip(raw, 1.5, v), unpushed(raw, v));
            assert!((a.truncate() - b.truncate()).length() < 1e-4, "{a} {b}");
        }
        let far = Mat4::from_translation(Vec3::new(0.1, 0.2, 0.5));
        assert_eq!(view_matrix(far).w_axis, Vec4::new(0.1, -0.2, -0.5, 1.));
        // z = 0 is left on the eye plane.
        let eye = Mat4::from_translation(Vec3::new(0.1, 0.2, 0.));
        assert_eq!(view_matrix(eye).w_axis, Vec4::new(0.1, 0.2, 0., 1.));
    }

    #[test]
    fn the_push_scales_only_the_diagonal_of_a_rolled_item() {
        let raw = Mat4::from_translation(Vec3::new(0., 0., 0.05)) * Mat4::from_rotation_z(0.5);
        let m = view_matrix(raw);
        let f = 0.2 / 0.05;
        assert!((m.x_axis.x - 0.5f32.cos() * f).abs() < 1e-5);
        assert!((m.y_axis.y - -(0.5f32.cos()) * f).abs() < 1e-5);
        assert!(
            (m.x_axis.y - 0.5f32.sin()).abs() < 1e-6,
            "off-diagonal unscaled"
        );
    }

    #[test]
    fn the_height_is_a_fixed_fraction_of_the_screen_at_every_aspect() {
        let raw = Mat4::from_translation(Vec3::new(0.002, 0.003, 0.021))
            * Mat4::from_scale(Vec3::splat(0.001));
        let (narrow, wide) = (
            clip(raw, 4. / 3., Vec3::ZERO),
            clip(raw, 21. / 9., Vec3::ZERO),
        );
        assert!((narrow.y - wide.y).abs() < 1e-6);
        // x in height units is unchanged: ndc_x · aspect.
        assert!((narrow.x * 4. / 3. - wide.x * 21. / 9.).abs() < 1e-5);
    }

    #[test]
    fn the_2d_key_follows_the_bias_rule() {
        assert_eq!(sort_key(0x0d, 0., 0.021), -0.021);
        assert_eq!(sort_key(0x0d, 0.02, 0.021), 0.02 - 0.021);
        assert!((sort_key(0x0d, 0.5, 0.021) - (1. - 0.5 - 0.021)).abs() < 1e-7);
        assert_eq!(sort_key(0x0d | 1 << 22, 0.5, 0.021), 0.5);
        assert_eq!(sort_key(0x0d | 1 << 27, 0., 0.021), 400. - 0.021);
    }
}
