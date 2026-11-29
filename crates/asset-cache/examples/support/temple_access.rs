//! The Temple of Uggalepih's collision and visual edits for the
//! Lightbringer route (shared by `bake_jungle_access` and
//! `bake_temple_access`): the two door apertures closed with collision
//! panels (`lightbringer::access::DOORS`), and the western stairwell and
//! the steep western descent replaced by stone inclines the motor walks.
use asset_cache::bundle::ExplorationBundle;
use glam::Vec3;

/// Closes both door apertures in the baked collision
/// (`access::Door::panels`); the owned static visual panel stays visible.
pub fn close_temple_doors(bundle: &mut ExplorationBundle) {
    use world_core::nation_mission::finale::lightbringer::access;
    for door in access::DOORS {
        for triangle in door.panels() {
            let base = bundle.terrain.vertices.len() as u32;
            bundle
                .terrain
                .vertices
                .extend(triangle.map(|p| engine::mesh::MeshVertex::new(p, [1., 0., 0.], [1.; 3])));
            bundle.terrain.indices.extend([base, base + 1, base + 2]);
        }
    }
}

fn clear_temple_stairwell(mesh: &mut engine::mesh::MeshData) -> usize {
    let mut kept = Vec::with_capacity(mesh.indices.len());
    let mut removed = 0;
    for tri in mesh.indices.as_chunks::<3>().0 {
        let points = tri.map(|i| Vec3::from(mesh.vertices[i as usize].position));
        let stairwell = points.iter().all(|p| {
            (25.0..=29.0).contains(&p.x)
                && (-0.25..=2.25).contains(&p.y)
                && (-144.0..=-138.0).contains(&p.z)
        });
        if stairwell {
            removed += 1;
        } else {
            kept.extend_from_slice(tri);
        }
    }
    mesh.indices = kept;
    removed
}
fn clear_temple_west_descent(mesh: &mut engine::mesh::MeshData) -> usize {
    let mut kept = Vec::with_capacity(mesh.indices.len());
    let mut removed = 0;
    for tri in mesh.indices.as_chunks::<3>().0 {
        let points = tri.map(|i| Vec3::from(mesh.vertices[i as usize].position));
        let descent = points.iter().all(|p| {
            (8.0..=15.0).contains(&p.x)
                && (-0.25..=2.5).contains(&p.y)
                && (-146.0..=-134.0).contains(&p.z)
        });
        if descent {
            removed += 1;
        } else {
            kept.extend_from_slice(tri);
        }
    }
    mesh.indices = kept;
    removed
}
pub fn append_temple_stairs(bundle: &mut ExplorationBundle) -> Result<(), String> {
    let (visual_mesh, visual_surface) = bundle
        .visual
        .as_mut()
        .ok_or("Temple needs an owned visual mesh for the authored stair connector")?;
    if visual_surface.images.len() <= 12 || !visual_surface.repeat {
        return Err("Temple stone texture layer 12 is unavailable for stair connector".into());
    }
    let collision_removed = clear_temple_stairwell(&mut bundle.terrain);
    let visual_removed = clear_temple_stairwell(visual_mesh);
    if collision_removed < 2 || visual_removed < 2 {
        return Err(format!(
            "Temple stairwell cut failed: removed {collision_removed} collision and {visual_removed} visual faces"
        ));
    }
    println!(
        "PASS Temple stairwell cut: {collision_removed} collision and {visual_removed} visual faces replaced; preserve adjacent landings"
    );
    let descent_collision_removed = clear_temple_west_descent(&mut bundle.terrain);
    let descent_visual_removed = clear_temple_west_descent(visual_mesh);
    if descent_collision_removed < 2 || descent_visual_removed < 2 {
        return Err(format!("Temple western descent cut failed: removed {descent_collision_removed} collision and {descent_visual_removed} visual faces"));
    }
    let mut append = |points: [Vec3; 3]| {
        let normal = (points[1] - points[0])
            .cross(points[2] - points[0])
            .normalize_or_zero();
        for p in points {
            let index = bundle.terrain.vertices.len() as u32;
            let vertex = engine::mesh::MeshVertex::new(p.to_array(), normal.to_array(), [1.; 3]);
            bundle.terrain.vertices.push(vertex);
            bundle.terrain.indices.push(index);

            let visual_index = visual_mesh.vertices.len() as u32;
            visual_mesh.vertices.push(vertex);
            visual_mesh.indices.push(visual_index);
            visual_surface
                .vertices
                .push(engine::surface::SurfaceVertex {
                    uv: [p.x * 0.125, (p.y + p.z) * 0.125],
                    layer: 12,
                    alpha_cutoff: 0.,
                    alpha_mode: engine::surface::AlphaMode::OPAQUE,
                    opacity: 1.,
                });
        }
    };
    // A four-metre stone incline bridges the measured y=0 lower floor and y=2
    // western landing without putting the player beneath the upper-floor slab.
    let z0 = -144.;
    let z1 = -138.;
    let high_near = Vec3::new(25., 2., z0);
    let low_near = Vec3::new(29., 0., z0);
    let high_far = Vec3::new(25., 2., z1);
    let low_far = Vec3::new(29., 0., z1);
    append([high_near, low_far, low_near]);
    append([high_near, high_far, low_far]);
    // Replace the steep, collision-heavy western descent with a continuous
    // broad ramp from the y=2 landing to the y=.75 lower floor.
    let high_near = Vec3::new(15., 2., -146.);
    let low_near = Vec3::new(8., 0.5, -146.);
    let high_far = Vec3::new(15., 2., -134.);
    let low_far = Vec3::new(8., 0.5, -134.);
    append([high_near, low_near, low_far]);
    append([high_near, low_far, high_far]);
    println!("PASS Temple western descent cut: {descent_collision_removed} collision and {descent_visual_removed} visual faces replaced by a seven-metre stone ramp");
    Ok(())
}
