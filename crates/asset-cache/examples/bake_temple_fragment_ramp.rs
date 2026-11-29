//! Experimental private connector for testing the upper Temple fragment walk.
//! Reads the v21 candidate and writes one new bundle; it never edits a package.
use asset_cache::bundle::ExplorationBundle;
use engine::{
    mesh::{MeshData, MeshVertex},
    surface::{AlphaMode, SurfaceVertex},
};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::path::Path;

const START: Vec3 = Vec3::new(-52.0, 0.0, -124.0);
const APPROACH: Vec3 = Vec3::new(-52.0, 0.0, -132.0);
const SLOPE_START: Vec3 = Vec3::new(-52.0, 0.0, -135.0);
// Stop beside the western fragment actor so the route check does not target its body.
const END: Vec3 = Vec3::new(-67.5, 17.0, -150.0);
const HALF_WIDTH: f32 = 1.5;

fn ramp_height(point: Vec2) -> (f32, f32) {
    let delta = END.xz() - SLOPE_START.xz();
    let t = ((point - SLOPE_START.xz()).dot(delta) / delta.length_squared()).clamp(0.0, 1.0);
    let center = SLOPE_START.xz() + delta * t;
    (
        t,
        SLOPE_START.y + (END.y - SLOPE_START.y) * t + (point - center).length(),
    )
}

fn clear_headroom(mesh: &mut MeshData) -> usize {
    let mut kept = Vec::with_capacity(mesh.indices.len());
    let mut removed = 0;
    for tri in mesh.indices.as_chunks::<3>().0 {
        let points = tri.map(|i| Vec3::from(mesh.vertices[i as usize].position));
        let center = (points[0] + points[1] + points[2]) / 3.0;
        let approach_stair = (0.5..3.0).contains(&center.y)
            && (-54.0..=-50.0).contains(&center.x)
            && (-136.0..=-131.0).contains(&center.z);
        let (t, _) = ramp_height(center.xz());
        let along = (center.xz() - SLOPE_START.xz()).dot((END.xz() - SLOPE_START.xz()).normalize());
        let lateral = (center.xz() - SLOPE_START.xz())
            .perp_dot((END.xz() - SLOPE_START.xz()).normalize())
            .abs();
        // Only open the upper landing where the player's head would meet its floor.
        let ramp_y = SLOPE_START.y + (END.y - SLOPE_START.y) * t;
        // Clear any old stair/landing face intersecting the player's body
        // clearance around the connector, including the upper slab at y=17.
        let ceiling = t >= 0.68
            && lateral <= HALF_WIDTH + 0.8
            && center.y >= ramp_y - 0.5
            && center.y <= ramp_y + 2.2;
        let bounded = (0.0..=END.xz().distance(SLOPE_START.xz()) + 0.01).contains(&along);
        if approach_stair || ceiling && bounded {
            removed += 1;
        } else {
            kept.extend_from_slice(tri);
        }
    }
    mesh.indices = kept;
    removed
}

fn append_ramp(bundle: &mut ExplorationBundle) -> Result<(), String> {
    let (visual, surface) = bundle.visual.as_mut().ok_or("Temple visual mesh missing")?;
    if !surface.repeat || surface.images.len() <= 12 {
        return Err("Temple stone texture layer 12 missing".into());
    }
    let collision_cut = clear_headroom(&mut bundle.terrain);
    let visual_cut = clear_headroom(visual);
    if collision_cut == 0 || visual_cut == 0 {
        return Err(format!(
            "No measurable landing headroom to clear: {collision_cut}/{visual_cut}"
        ));
    }
    let delta = END.xz() - SLOPE_START.xz();
    let horizontal = delta.length();
    let normal_y = horizontal / horizontal.hypot(END.y - SLOPE_START.y);
    if normal_y < 0.65 {
        return Err("Connector exceeds ordinary motor continuous-slope threshold".into());
    }
    fn strip(bundle: &mut ExplorationBundle, start: Vec3, end: Vec3) {
        let (visual, surface) = bundle.visual.as_mut().unwrap();
        let delta = end.xz() - start.xz();
        let horizontal = delta.length();
        let direction = delta / horizontal;
        let side = Vec2::new(-direction.y, direction.x) * HALF_WIDTH;
        let steps = (horizontal / 1.0).ceil() as usize;
        for i in 0..steps {
            let t0 = i as f32 / steps as f32;
            let t1 = (i + 1) as f32 / steps as f32;
            let center = |t: f32| start.lerp(end, t);
            let a = center(t0);
            let b = center(t1);
            let a_left = a + Vec3::new(side.x, 0.0, side.y);
            let a_right = a - Vec3::new(side.x, 0.0, side.y);
            let b_left = b + Vec3::new(side.x, 0.0, side.y);
            let b_right = b - Vec3::new(side.x, 0.0, side.y);
            for mut tri in [[a_left, a_right, b_right], [a_left, b_right, b_left]] {
                if (tri[1] - tri[0]).cross(tri[2] - tri[0]).y < 0.0 {
                    tri.swap(1, 2);
                }
                let normal = (tri[1] - tri[0]).cross(tri[2] - tri[0]).normalize_or_zero();
                for point in tri {
                    let vertex = MeshVertex::new(point.to_array(), normal.to_array(), [1.0; 3]);
                    bundle.terrain.vertices.push(vertex);
                    let collision_index = bundle.terrain.vertices.len() as u32 - 1;
                    bundle.terrain.indices.push(collision_index);
                    visual.vertices.push(vertex);
                    let visual_index = visual.vertices.len() as u32 - 1;
                    visual.indices.push(visual_index);
                    surface.vertices.push(SurfaceVertex {
                        uv: [point.x * 0.125, (point.y + point.z) * 0.125],
                        layer: 12,
                        alpha_cutoff: 0.0,
                        alpha_mode: AlphaMode::OPAQUE,
                        opacity: 1.,
                    });
                }
            }
        }
    }
    strip(bundle, START, APPROACH);
    strip(bundle, APPROACH, SLOPE_START);
    strip(bundle, SLOPE_START, END);
    println!("PASS experimental ramp slope={:.3}, clear upper collision/visual faces={collision_cut}/{visual_cut}; bundle remains private", (END.y - SLOPE_START.y) / horizontal);
    Ok(())
}

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err("bake_temple_fragment_ramp V21_TEMPLE_BUNDLE NEW_PRIVATE_BUNDLE".into());
    }
    let output = Path::new(&args[1]);
    if output.exists() {
        return Err("Refusing to overwrite an existing candidate bundle".into());
    }
    let parent = output
        .parent()
        .ok_or("Output needs parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&repo) && !parent.starts_with(repo.join("target")) {
        return Err("Experimental output must stay under target/".into());
    }
    let mut bundle = ExplorationBundle::read(Path::new(&args[0]))?;
    if bundle.zone != world_core::nation_mission::finale::lightbringer::TEMPLE {
        return Err("Input is not the verified Temple scene".into());
    }
    append_ramp(&mut bundle)?;
    bundle.write(output)?;
    println!("WROTE private route experiment {}", output.display());
    Ok(())
}
