//! re917: clustered culling of the scene's point lights (Settings >
//! Graphics > Dynamic lighting).
//!
//! The view is cut into [`CLUSTER_X`] x [`CLUSTER_Y`] screen tiles and
//! [`CLUSTER_Z`] slices of view depth (exponential between
//! [`CLUSTER_NEAR`] and [`CLUSTER_FAR`], the first and last open-ended). For
//! the lights the large draws take (the zone's lights nearest the camera,
//! at most [`crate::lighting::MAX_POINT_LIGHTS`] <= 32), each cluster keeps
//! a bitmask of the lights whose sphere can reach it; a fragment of such a
//! draw evaluates only the lights of its own cluster (`mesh.wgsl`,
//! `point_mask`), in the same ascending order as before.
//!
//! The picture does not change: a light left out of a cluster is one whose
//! (slightly widened) range sphere cannot contain any point of that
//! cluster, and the shader already skipped every light out of range. Every
//! bound comes from the same view-projection the shader uses: a light's
//! cluster range is the screen box and `w` (view depth) range of the eight
//! corners of its sphere's bounding cube, which contain the projection of
//! the whole sphere while all of them lie in front of the eye; a light whose
//! cube reaches behind the eye covers every tile.
use crate::lighting::DynamicLight;
use glam::{Mat4, Vec3, Vec4};

/// Screen tiles across and down, and view-depth slices.
pub const CLUSTER_X: usize = 16;
pub const CLUSTER_Y: usize = 9;
pub const CLUSTER_Z: usize = 24;
/// Clusters in all.
pub const CLUSTERS: usize = CLUSTER_X * CLUSTER_Y * CLUSTER_Z;
/// View depth (world units) where the second slice starts, and where the
/// last starts.
pub const CLUSTER_NEAR: f32 = 1.;
pub const CLUSTER_FAR: f32 = 400.;
/// A light's range is widened by this share plus [`CLUSTER_PAD`] before it
/// is binned, so rounding at a cluster edge never drops a lit point.
pub const CLUSTER_MARGIN: f32 = 0.02;
pub const CLUSTER_PAD: f32 = 0.05;
/// `w` at or below this counts as at or behind the eye.
const BEHIND: f32 = 1e-4;

/// Slices per unit of `ln(w / CLUSTER_NEAR)`.
pub fn slice_scale() -> f32 {
    (CLUSTER_Z - 1) as f32 / (CLUSTER_FAR / CLUSTER_NEAR).ln()
}

/// The depth slice of view depth `w` (the shader's formula).
pub fn slice(w: f32) -> usize {
    let k = ((w / CLUSTER_NEAR).ln() * slice_scale()).floor();
    if k.is_nan() {
        return 0;
    }
    k.clamp(0., (CLUSTER_Z - 1) as f32) as usize
}

/// The tile of normalised device coordinate `ndc` along an axis of `tiles`.
fn tile(ndc: f32, tiles: usize) -> usize {
    ((ndc * 0.5 + 0.5) * tiles as f32)
        .floor()
        .clamp(0., (tiles - 1) as f32) as usize
}

/// The flat index of cluster (`x`, `y`, `z`).
pub fn index(x: usize, y: usize, z: usize) -> usize {
    (z * CLUSTER_Y + y) * CLUSTER_X + x
}

/// The cluster of world `point` under `view_proj` (the shader's
/// `point_mask` lookup), `None` at or behind the eye.
pub fn cluster_of(view_proj: Mat4, point: Vec3) -> Option<usize> {
    let clip = view_proj * point.extend(1.);
    if clip.w.is_nan() || clip.w <= BEHIND {
        return None;
    }
    let (x, y) = (clip.x / clip.w, clip.y / clip.w);
    Some(index(tile(x, CLUSTER_X), tile(y, CLUSTER_Y), slice(clip.w)))
}

/// The clusters a light can reach: inclusive tile ranges across, down and
/// in depth. `None` when it cannot reach the screen.
pub fn light_bounds(
    view_proj: Mat4,
    light: &DynamicLight,
) -> Option<([usize; 2], [usize; 2], [usize; 2])> {
    let centre = Vec3::from(light.position);
    let r = light.range * (1. + CLUSTER_MARGIN) + CLUSTER_PAD;
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    let mut behind = false;
    for corner in 0..8 {
        let sign = |bit: usize| if corner & bit == 0 { -1. } else { 1. };
        let p = centre + Vec3::new(sign(1), sign(2), sign(4)) * r;
        let clip: Vec4 = view_proj * p.extend(1.);
        if clip.w.is_nan() || clip.w <= BEHIND {
            behind = true;
            hi.z = hi.z.max(clip.w);
            continue;
        }
        let ndc = Vec3::new(clip.x / clip.w, clip.y / clip.w, clip.w);
        lo = lo.min(ndc);
        hi = hi.max(ndc);
    }
    if !hi.z.is_finite() || hi.z <= BEHIND {
        // Wholly behind the eye (or not a number): no fragment is lit.
        return None;
    }
    if behind {
        return Some(([0, CLUSTER_X - 1], [0, CLUSTER_Y - 1], [0, slice(hi.z)]));
    }
    if hi.x < -1. || lo.x > 1. || hi.y < -1. || lo.y > 1. {
        return None;
    }
    Some((
        [tile(lo.x, CLUSTER_X), tile(hi.x, CLUSTER_X)],
        [tile(lo.y, CLUSTER_Y), tile(hi.y, CLUSTER_Y)],
        [slice(lo.z), slice(hi.z)],
    ))
}

/// Fill `masks` (one per cluster) with bit `i` set where `lights[i]` can
/// reach. Lights past the 32nd are never binned (the draws take at most
/// [`crate::lighting::MAX_POINT_LIGHTS`]).
pub fn build(view_proj: Mat4, lights: &[DynamicLight], masks: &mut [u32; CLUSTERS]) {
    masks.fill(0);
    for (i, light) in lights.iter().enumerate().take(32) {
        let Some((xs, ys, zs)) = light_bounds(view_proj, light) else {
            continue;
        };
        let bit = 1u32 << i;
        for z in zs[0]..=zs[1] {
            for y in ys[0]..=ys[1] {
                let row = index(0, y, z);
                for mask in &mut masks[row + xs[0]..=row + xs[1]] {
                    *mask |= bit;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lighting::LightKind;

    fn camera() -> Mat4 {
        Mat4::perspective_rh(50f32.to_radians(), 16. / 9., 0.05, 2500.)
            * Mat4::look_at_rh(Vec3::new(0., 2., 10.), Vec3::new(0., 1., 0.), Vec3::Y)
    }

    fn lamp(position: [f32; 3], range: f32) -> DynamicLight {
        DynamicLight {
            position,
            range,
            color: [1.5, 1., 0.3],
            strength: 8.,
            kind: LightKind::Local,
        }
    }

    /// A small deterministic generator (no external crates).
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> f32 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 40) as f32 / (1u64 << 24) as f32
        }
        fn range(&mut self, lo: f32, hi: f32) -> f32 {
            lo + (hi - lo) * self.next()
        }
    }

    #[test]
    fn slices_grow_with_depth_and_clamp_at_both_ends() {
        assert_eq!(slice(0.06), 0);
        assert_eq!(slice(CLUSTER_NEAR * 0.99), 0);
        assert_eq!(slice(CLUSTER_FAR * 1.01), CLUSTER_Z - 1);
        assert_eq!(slice(1e9), CLUSTER_Z - 1);
        assert_eq!(slice(f32::NAN), 0);
        let mut last = 0;
        for i in 0..2000 {
            let k = slice(0.05 + i as f32 * 0.25);
            assert!(k >= last, "monotonic");
            last = k;
        }
        assert_eq!(last, CLUSTER_Z - 1);
        // Exponential: equal ratios of depth span equal numbers of slices.
        assert_eq!(slice(4.) - slice(2.), slice(40.) - slice(20.));
    }

    #[test]
    fn the_cluster_index_covers_the_grid_once() {
        let mut seen = vec![false; CLUSTERS];
        for z in 0..CLUSTER_Z {
            for y in 0..CLUSTER_Y {
                for x in 0..CLUSTER_X {
                    let i = index(x, y, z);
                    assert!(!seen[i]);
                    seen[i] = true;
                }
            }
        }
        assert!(seen.into_iter().all(|s| s));
        // Screen corners map to corner tiles, never out of the grid.
        assert_eq!(tile(-1., CLUSTER_X), 0);
        assert_eq!(tile(1., CLUSTER_X), CLUSTER_X - 1);
        assert_eq!(tile(-5., CLUSTER_Y), 0);
        assert_eq!(tile(0., CLUSTER_Y), CLUSTER_Y / 2);
    }

    #[test]
    fn a_point_behind_the_eye_has_no_cluster() {
        let vp = camera();
        assert!(cluster_of(vp, Vec3::new(0., 2., 20.)).is_none());
        let ahead = cluster_of(vp, Vec3::new(0., 1., 0.)).unwrap();
        assert!(ahead < CLUSTERS);
    }

    /// Every lit point (inside a light's range) on screen lies in a
    /// cluster whose mask carries that light: culling never changes the
    /// shaded sum.
    #[test]
    fn every_lit_point_finds_its_light_in_its_cluster() {
        let vp = camera();
        let mut rng = Lcg(917);
        let lights: Vec<DynamicLight> = (0..24)
            .map(|_| {
                lamp(
                    [
                        rng.range(-60., 60.),
                        rng.range(-2., 12.),
                        rng.range(-120., 14.),
                    ],
                    rng.range(2., 20.),
                )
            })
            .collect();
        let mut masks = Box::new([0u32; CLUSTERS]);
        build(vp, &lights, &mut masks);
        let mut checked = 0;
        for (i, light) in lights.iter().enumerate() {
            let centre = Vec3::from(light.position);
            for _ in 0..4000 {
                let d = Vec3::new(rng.range(-1., 1.), rng.range(-1., 1.), rng.range(-1., 1.));
                if d.length_squared() > 1. {
                    continue;
                }
                let p = centre + d * light.range;
                let clip = vp * p.extend(1.);
                // Only points the camera can draw (inside the frustum).
                if clip.w <= 0.05 || (clip.x / clip.w).abs() > 1. || (clip.y / clip.w).abs() > 1. {
                    continue;
                }
                let cluster = cluster_of(vp, p).unwrap();
                assert!(
                    masks[cluster] & (1 << i) != 0,
                    "light {i} missing at {p:?} (cluster {cluster})"
                );
                checked += 1;
            }
        }
        assert!(checked > 10_000, "{checked} points checked");
    }

    /// Lights straddling the eye plane, at the screen edge and exactly at
    /// tile and slice boundaries keep every lit point.
    #[test]
    fn edge_cases_stay_conservative() {
        let vp = camera();
        let lights = [
            // Around the eye itself.
            lamp([0., 2., 10.], 6.),
            // Behind the eye, reaching forward past it.
            lamp([0., 2., 14.], 8.),
            // Off the left edge of the screen, reaching in.
            lamp([-14., 1., 0.], 7.),
            // Far beyond the last slice start.
            lamp([0., 1., -600.], 40.),
        ];
        let mut masks = Box::new([0u32; CLUSTERS]);
        build(vp, &lights, &mut masks);
        let mut rng = Lcg(5);
        for (i, light) in lights.iter().enumerate() {
            let centre = Vec3::from(light.position);
            for _ in 0..20_000 {
                let d = Vec3::new(rng.range(-1., 1.), rng.range(-1., 1.), rng.range(-1., 1.));
                if d.length_squared() > 1. {
                    continue;
                }
                let p = centre + d * light.range;
                let clip = vp * p.extend(1.);
                if clip.w <= 0.05 || (clip.x / clip.w).abs() > 1. || (clip.y / clip.w).abs() > 1. {
                    continue;
                }
                let cluster = cluster_of(vp, p).unwrap();
                assert!(masks[cluster] & (1 << i) != 0, "light {i} at {p:?}");
            }
        }
    }

    #[test]
    fn culling_leaves_far_and_hidden_lights_out() {
        let vp = camera();
        let lights = [
            // Small, near and in the middle of the view.
            lamp([0., 1., 0.], 2.),
            // Wholly behind the eye.
            lamp([0., 2., 40.], 5.),
            // Far off to the side, outside the view.
            lamp([200., 1., 0.], 5.),
        ];
        let mut masks = Box::new([0u32; CLUSTERS]);
        build(vp, &lights, &mut masks);
        let with = |bit: u32| masks.iter().filter(|m| *m & bit != 0).count();
        let near = with(1);
        assert!(near > 0 && near < CLUSTERS / 20, "{near} clusters");
        assert_eq!(with(2), 0, "behind the eye");
        assert_eq!(with(4), 0, "outside the view");
        // The light's own centre is binned.
        let at = cluster_of(vp, Vec3::new(0., 1., 0.)).unwrap();
        assert_eq!(masks[at] & 1, 1);
        // A cluster in the far distance has none of them.
        let far = cluster_of(vp, Vec3::new(0., 1., -300.)).unwrap();
        assert_eq!(masks[far], 0);
    }

    #[test]
    fn only_the_first_32_lights_are_binned() {
        let vp = camera();
        let lights: Vec<DynamicLight> = (0..40).map(|_| lamp([0., 1., 0.], 3.)).collect();
        let mut masks = Box::new([0u32; CLUSTERS]);
        build(vp, &lights, &mut masks);
        let at = cluster_of(vp, Vec3::new(0., 1., 0.)).unwrap();
        assert_eq!(masks[at], u32::MAX);
        build(vp, &lights[..3], &mut masks);
        assert_eq!(masks[at], 0b111);
        build(vp, &[], &mut masks);
        assert!(masks.iter().all(|m| *m == 0));
    }

    /// The shader's constants are these.
    #[test]
    fn the_shader_uses_the_same_grid() {
        let shader = include_str!("../shaders/mesh.wgsl");
        for line in [
            format!("const CLUSTER_X: u32 = {CLUSTER_X}u;"),
            format!("const CLUSTER_Y: u32 = {CLUSTER_Y}u;"),
            format!("const CLUSTER_Z: u32 = {CLUSTER_Z}u;"),
            format!("array<vec4<u32>, {}>", CLUSTERS / 4),
        ] {
            assert!(shader.contains(&line), "mesh.wgsl lacks `{line}`");
        }
        let near = shader
            .lines()
            .find_map(|l| l.trim().strip_prefix("const CLUSTER_NEAR: f32 = "))
            .and_then(|v| v.trim_end_matches(';').parse::<f32>().ok())
            .unwrap();
        let scale = shader
            .lines()
            .find_map(|l| l.trim().strip_prefix("const CLUSTER_SCALE: f32 = "))
            .and_then(|v| v.trim_end_matches(';').parse::<f32>().ok())
            .unwrap();
        assert_eq!(near, CLUSTER_NEAR);
        assert!(
            (scale - slice_scale()).abs() < 1e-6,
            "{scale} vs {}",
            slice_scale()
        );
    }
}
