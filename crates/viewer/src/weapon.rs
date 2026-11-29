//! Independently authored weapon placeholders; retail equipment model mapping is open.
use engine::mesh::MeshData;
use glam::{Mat4, Vec3};
/// Authored grip in the calibrated wrist frame. Long props stand upright in
/// neutral idle; the wrist still supplies all locomotion and gesture motion.
pub fn grip(item: world_core::inventory::Item) -> Mat4 {
    if world_core::midgame::staff(item)
        || world_core::midgame::club(item)
        || world_core::family_weapons::definition(item).is_some()
    {
        Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2)
    } else {
        Mat4::IDENTITY
    }
}
pub fn training_blade() -> MeshData {
    let mut mesh = MeshData::new();
    crate::play::add_box(
        &mut mesh,
        Vec3::new(0., 0., -0.06),
        Vec3::new(0.025, 0.025, 0.10),
        [0.24, 0.12, 0.05],
    );
    crate::play::add_box(
        &mut mesh,
        Vec3::new(0., 0., 0.06),
        Vec3::new(0.13, 0.025, 0.025),
        [0.6, 0.44, 0.16],
    );
    let base = [
        Vec3::new(0.055, 0., 0.09),
        Vec3::new(0., 0.018, 0.09),
        Vec3::new(-0.055, 0., 0.09),
        Vec3::new(0., -0.018, 0.09),
    ];
    let tip = Vec3::new(0., 0., 0.82);
    for i in 0..4 {
        let a = base[i];
        let b = base[(i + 1) % 4];
        let n = (b - a).cross(tip - a).normalize();
        mesh.push_triangle(
            a.to_array(),
            b.to_array(),
            tip.to_array(),
            n.to_array(),
            [0.8, 0.83, 0.86],
        );
    }
    for t in [[0, 2, 1], [0, 3, 2]] {
        mesh.push_triangle(
            base[t[0]].to_array(),
            base[t[1]].to_array(),
            base[t[2]].to_array(),
            [0., 0., -1.],
            [0.55; 3],
        );
    }
    mesh
}
/// Temporary presentation by weapon kind; these are not decoded retail models.
pub fn placeholder(item: world_core::inventory::Item) -> MeshData {
    use world_core::inventory::Item;
    if world_core::midgame::is_hand_to_hand(item) {
        let mut mesh = MeshData::new();
        crate::play::add_box(
            &mut mesh,
            Vec3::new(0., 0., 0.02),
            Vec3::new(0.045, 0.035, 0.06),
            [0.32, 0.18, 0.08],
        );
        return mesh;
    }
    if world_core::midgame::staff(item) || world_core::midgame::club(item) {
        let mut mesh = MeshData::new();
        let length = if world_core::midgame::staff(item) {
            1.35
        } else {
            0.6
        };
        // A long staff is held within its shaft rather than at its bottom.
        let hold = if length > 1. { 0.55 } else { 0.12 };
        crate::play::add_box(
            &mut mesh,
            Vec3::new(0., 0., length * 0.5 - hold),
            Vec3::new(0.025, 0.025, length * 0.5),
            [0.35, 0.19, 0.07],
        );
        crate::play::add_box(
            &mut mesh,
            Vec3::new(0., 0., length - hold),
            Vec3::splat(0.065),
            [0.62, 0.46, 0.18],
        );
        return mesh;
    }
    // Distinct temporary silhouettes for the newly admitted families. These
    // remain authored props; owned model/pose/second-hand mapping is unfinished.
    if let Some(family) = world_core::family_weapons::family(item) {
        use world_core::melee_skills::Skill;
        if family == Skill::GreatSword {
            let mut mesh = training_blade();
            for v in &mut mesh.vertices {
                v.position[2] *= 1.55;
                let n = Vec3::from(v.normal);
                v.normal = Vec3::new(n.x, n.y, n.z / 1.55).normalize().to_array();
            }
            return mesh;
        }
        let mut mesh = MeshData::new();
        let (length, hold) = match family {
            Skill::Axe => (0.75, 0.10),
            Skill::GreatAxe => (1.45, 0.55),
            Skill::Scythe => (1.65, 0.60),
            Skill::Polearm => (1.70, 0.60),
            _ => unreachable!("validated family weapon"),
        };
        crate::play::add_box(
            &mut mesh,
            Vec3::new(0., 0., length * 0.5 - hold),
            Vec3::new(0.025, 0.025, length * 0.5),
            [0.35, 0.19, 0.07],
        );
        let top = length - hold;
        match family {
            Skill::Axe | Skill::GreatAxe => {
                let width = if family == Skill::Axe { 0.13 } else { 0.23 };
                crate::play::add_box(
                    &mut mesh,
                    Vec3::new(width, 0., top - 0.08),
                    Vec3::new(width, 0.018, 0.12),
                    [0.64, 0.68, 0.72],
                );
                if family == Skill::GreatAxe {
                    crate::play::add_box(
                        &mut mesh,
                        Vec3::new(-width, 0., top - 0.08),
                        Vec3::new(width, 0.018, 0.12),
                        [0.64, 0.68, 0.72],
                    );
                }
            }
            Skill::Scythe => {
                crate::play::add_box(
                    &mut mesh,
                    Vec3::new(0.23, 0., top - 0.03),
                    Vec3::new(0.25, 0.016, 0.055),
                    [0.64, 0.68, 0.72],
                );
                crate::play::add_box(
                    &mut mesh,
                    Vec3::new(0.45, 0., top - 0.13),
                    Vec3::new(0.035, 0.016, 0.10),
                    [0.64, 0.68, 0.72],
                );
            }
            Skill::Polearm => {
                let mut tip = training_blade();
                for v in &mut tip.vertices {
                    v.position = (Vec3::from(v.position) * Vec3::new(0.65, 0.75, 0.5)
                        + Vec3::new(0., 0., top))
                    .to_array();
                    v.normal = (Vec3::from(v.normal) / Vec3::new(0.65, 0.75, 0.5))
                        .normalize()
                        .to_array();
                }
                mesh.append(&tip);
            }
            _ => unreachable!("validated family weapon"),
        }
        return mesh;
    }
    let mut mesh = training_blade();
    for vertex in &mut mesh.vertices {
        if world_core::midgame::dagger(item) {
            vertex.position[2] *= 0.5;
            let n = Vec3::from(vertex.normal);
            vertex.normal = Vec3::new(n.x, n.y, n.z * 2.).normalize().to_array();
        }
        if matches!(item, Item::BronzeKnife | Item::BronzeSword) {
            vertex.color = [0.7, 0.43, 0.19];
        }
    }
    mesh
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn owned_staff_grips_follow_wrist_and_remain_visible() {
        use asset_cache::character::{AnimatedCharacter, Gesture, Locomotion};
        use world_core::inventory::Item;
        let root = std::env::var("FFXI_DATA_DIR").ok();
        let registry = std::env::var_os("FFXI_WEAPON_PROOF_REGISTRY");
        if root.is_none() && registry.is_none() {
            return;
        }
        let body = match std::env::var("FFXI_WEAPON_PROOF_BODY") {
            Err(std::env::VarError::NotPresent) => None,
            Ok(value) if matches!(value.as_str(), "hf_s97" | "em_s99" | "ef_s99") => Some(value),
            _ => panic!("FFXI_WEAPON_PROOF_BODY accepts only hf_s97, em_s99 or ef_s99"),
        };
        let candidate = body.is_some();
        let elvaan = matches!(body.as_deref(), Some("em_s99" | "ef_s99"));
        let c = if let Some(path) = registry {
            use world_core::appearance::Appearance;
            let appearance = match body.as_deref() {
                Some("hf_s97") => Appearance::HumeFemale,
                Some("em_s99") => Appearance::ElvaanMale,
                Some("ef_s99") => Appearance::ElvaanFemale,
                _ => panic!("Cached prop proof requires an explicit closed body key"),
            };
            let registry =
                asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap();
            registry.character(appearance).unwrap()
        } else {
            let root = root.expect("owned source or explicit cache registry");
            std::sync::Arc::new(match body.as_deref() {
                None => AnimatedCharacter::load_hume(std::path::Path::new(&root)).unwrap(),
                Some("hf_s97") => {
                    asset_cache::body_probe::load_candidate(std::path::Path::new(&root)).unwrap()
                }
                Some(key) => asset_cache::rig_probe::load_owned(
                    std::path::Path::new(&root),
                    asset_cache::rig_probe::Candidate::parse(key).unwrap(),
                )
                .unwrap(),
            })
        };
        let output = std::env::var_os("FFXI_WEAPON_PROOF_DIR").map(std::path::PathBuf::from);
        let gpu = output
            .as_ref()
            .map(|_| renderer::Headless::new().expect("weapon proof requires GPU"));
        if let Some(output) = &output {
            std::fs::create_dir(output).unwrap();
        }
        for (label, state, gesture) in [
            ("idle", Locomotion::Idle, None),
            ("walk", Locomotion::Walk, None),
            ("run", Locomotion::Run, None),
            ("strike", Locomotion::Idle, Some((Gesture::Strike, 0.5))),
            ("wave", Locomotion::Idle, Some((Gesture::Wave, 0.5))),
            ("bow", Locomotion::Idle, Some((Gesture::Bow, 0.5))),
            ("rest", Locomotion::Rest, None),
            ("downed", Locomotion::Downed, None),
        ] {
            let frame = c.period(state).unwrap()
                * if matches!(state, Locomotion::Rest | Locomotion::Downed) {
                    1.
                } else {
                    0.3
                };
            let hand = c.hand_attachment(state, frame, gesture).unwrap();
            for item in [
                Item::BronzeSword,
                Item::OnionRod,
                Item::OnionStaff,
                Item::AshStaff,
                Item::Claymore,
                Item::BronzeAxe,
                Item::ButterflyAxe,
                Item::BronzeZaghnal,
                Item::Harpoon,
            ] {
                let model = hand * grip(item);
                assert!(model.is_finite());
                assert!(
                    model
                        .transform_point3(Vec3::ZERO)
                        .distance(hand.transform_point3(Vec3::ZERO))
                        < 1e-6
                );
                if item != Item::BronzeSword {
                    // Long props follow the sampled wrist's up axis. Each
                    // owned body has its own wrist inclination.
                    assert!(
                        model
                            .transform_vector3(Vec3::Z)
                            .distance(hand.transform_vector3(Vec3::Y))
                            < 1e-6
                    );
                    if !candidate && state == Locomotion::Idle && gesture.is_none() {
                        assert!(model.transform_vector3(Vec3::Z).dot(Vec3::Y) > 0.98);
                    }
                }
                let Some(gpu) = &gpu else {
                    continue;
                };
                let mesh = c.mesh_with_gesture(state, frame, gesture).unwrap();
                let format = wgpu::TextureFormat::Rgba8UnormSrgb;
                let mut scene = renderer::mesh::MeshRenderer::new(&gpu.device, format);
                let mut actor = renderer::mesh::MeshRenderer::new(&gpu.device, format);
                actor.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
                actor
                    .attach_surface(&gpu.device, &gpu.queue, &mesh, &c.surface().unwrap())
                    .unwrap();
                let mut prop = renderer::mesh::MeshRenderer::new(&gpu.device, format);
                let prop_mesh = placeholder(item);
                prop.upload(&gpu.device, &gpu.queue, &prop_mesh);
                prop.set_model(model);
                let mut proof_bounds = mesh.bounds().unwrap();
                for vertex in &prop_mesh.vertices {
                    proof_bounds.extend(
                        model
                            .transform_point3(Vec3::from(vertex.position))
                            .to_array(),
                    );
                }
                for (view, eye) in [
                    ("back", Vec3::new(0., 2., -4.)),
                    ("front", Vec3::new(0., 2., 4.)),
                    ("side", Vec3::new(4., 2., 0.)),
                ] {
                    let (vp, eye) = if elvaan {
                        // New cohorts frame the complete body and transformed prop,
                        // including raised gestures. Existing Hume captures stay exact.
                        renderer::mesh::frame_bounds_dir(
                            &proof_bounds,
                            1.,
                            Vec3::new(eye.x, 0.32, eye.z),
                        )
                    } else {
                        (
                            Mat4::perspective_rh(0.7, 1., 0.05, 100.)
                                * Mat4::look_at_rh(eye, Vec3::new(0., 0.85, 0.), Vec3::Y),
                            eye,
                        )
                    };
                    let sizes: &[u32] = if candidate { &[384, 768] } else { &[512] };
                    for &side in sizes {
                        let without = scene.render_offscreen_with_actors(
                            &gpu.device,
                            &gpu.queue,
                            (vp, eye),
                            (side, side),
                            &mut [&mut actor],
                            None,
                        );
                        let with = scene.render_offscreen_with_actors(
                            &gpu.device,
                            &gpu.queue,
                            (vp, eye),
                            (side, side),
                            &mut [&mut actor, &mut prop],
                            None,
                        );
                        let changed = with
                            .pixels
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .zip(without.pixels.as_chunks::<4>().0.iter())
                            .filter(|(a, b)| a != b)
                            .count();
                        println!("{item:?} {label} {view} {side}: {changed} visible pixels");
                        if label == "idle" && item != Item::BronzeSword {
                            assert!(changed > 50, "{item:?} missing in settled idle {view}");
                        }
                        let suffix = if candidate {
                            format!("-{side}")
                        } else {
                            String::new()
                        };
                        if item == Item::AshStaff {
                            with.write_png(
                                &output
                                    .as_ref()
                                    .unwrap()
                                    .join(format!("{label}-{view}{suffix}.png")),
                            )
                            .unwrap();
                        } else if (world_core::family_weapons::definition(item).is_some()
                            || (candidate && item == Item::BronzeSword))
                            && matches!(label, "idle" | "strike")
                        {
                            with.write_png(
                                &output
                                    .as_ref()
                                    .unwrap()
                                    .join(format!("{item:?}-{label}-{view}{suffix}.png")),
                            )
                            .unwrap();
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn family_props_are_finite_distinct_and_follow_the_existing_wrist_frame() {
        use world_core::melee_skills::Skill;
        let mut meshes = Vec::new();
        for family in [
            Skill::GreatSword,
            Skill::Axe,
            Skill::GreatAxe,
            Skill::Scythe,
            Skill::Polearm,
        ] {
            let item = world_core::family_weapons::weapons()
                .unwrap()
                .iter()
                .find(|w| world_core::family_weapons::family(w.item) == Some(family))
                .unwrap()
                .item;
            let mesh = placeholder(item);
            assert!(!mesh.is_empty() && mesh.triangle_count() < 300);
            for v in &mesh.vertices {
                assert!(Vec3::from(v.position).is_finite());
                assert!(Vec3::from(v.normal).is_normalized());
            }
            assert!(grip(item).is_finite());
            assert!(grip(item).transform_vector3(Vec3::Z).dot(Vec3::Y) > 0.98);
            assert!(meshes.iter().all(|old| old != &mesh));
            meshes.push(mesh);
        }
    }
    #[test]
    fn blade_is_closed_finite_and_has_outward_winding() {
        let mesh = training_blade();
        assert_eq!(mesh.triangle_count(), 30);
        for t in mesh.indices.as_chunks::<3>().0 {
            let v = t.map(|i| mesh.vertices[i as usize]);
            let [a, b, c] = v.map(|v| Vec3::from(v.position));
            assert!((b - a).cross(c - a).dot(Vec3::from(v[0].normal)) > 0.);
            assert!(a.is_finite() && Vec3::from(v[0].normal).is_normalized());
        }
    }
}
