use super::*;
impl WeatherSimulation {
    /// Admission for the decoded direct outdoor subset, not a claim that the
    /// original folder's common scheduler/audio/indoor behavior is complete.
    pub(crate) fn normal_precipitation(
        source: Arc<Particles>,
        direct: &[u16],
    ) -> Result<(), String> {
        if direct.is_empty() {
            return Err("no direct precipitation generators".into());
        }
        let _checked = Self::new(source.clone(), direct, 0)?;
        let mut parent_bound = 0usize;
        let mut mesh_vertices = 0usize;
        for id in direct {
            let g = &source.generators[usize::from(*id)];
            let visual = g
                .visual
                .and_then(|i| source.visuals.get(usize::from(i)))
                .ok_or("normal precipitation root has no supported visual")?;
            // re738: a lens flare / glare (kind 0x39) is one screen-space
            // particle at the sun or moon; it adds no retained geometry.
            if visual.kind == VisualKind::Flare
                && g.keep_one()
                && matches!(anchor_type(g.anchor), 14 | 15)
            {
                continue;
            }
            let mesh = g.create.kind == 0x0b
                && visual.kind == VisualKind::Mesh
                && visual.frame_count() == 1
                // re731: sky meshes (clouds, stars, sun/moon) the weather
                // MMB contract admits draw beside the precipitation.
                && ((g.create.flags == 0 && g.create.life > 0)
                    || g.create.life == 0 && mmb::create_supported(&g.create, g.anchor))
                && !g.single_file()
                && !g.ops[1]
                    .iter()
                    .any(|op| matches!(op.code, 0x4e | 0x4f | 0x56));
            let mmb =
                visual.kind.is_mmb() && mmb::certify(&g.create, g.anchor, g.flags, &g.ops).is_ok();
            if (g.create.kind != 0x0e && !mesh && !mmb)
                || !matches!(anchor_type(g.anchor), 0 | 14 | 15)
            {
                return Err(
                    "normal precipitation requires certified root quads or fixed outdoor meshes"
                        .into(),
                );
            }
            let life = i32::from(g.create.life) + i32::from(g.create.life_random);
            let cohorts = if g.keep_one() {
                1
            } else {
                (life.max(1) as usize).div_ceil(g.interval[0] as usize + 1) + 1
            };
            let parents = if g.single_file() {
                1
            } else {
                g.batch() as usize
            } * cohorts;
            parent_bound = parent_bound
                .checked_add(parents)
                .ok_or("weather parent budget overflow")?;
            if mesh || mmb {
                mesh_vertices = mesh_vertices
                    .checked_add(
                        parents
                            .checked_mul(visual.layer.mesh.vertices.len())
                            .ok_or("weather mesh geometry budget overflow")?,
                    )
                    .ok_or("weather mesh geometry budget overflow")?;
            }
            if parent_bound > MAX_PARTICLES || mesh_vertices > MAX_WEATHER_QUADS * 6 {
                return Err("normal precipitation exceeds retained parent/mesh geometry capacity; no population was reduced".into());
            }
            for (section, ops) in g.ops.iter().enumerate() {
                let section = [
                    Section::Emitter,
                    Section::Init,
                    Section::Update,
                    Section::Death,
                ][section];
                if ops.iter().any(|op| {
                    matches!(reference(section, op.code), Reference::Generator)
                        || section == Section::Death && op.code == 0x05
                }) {
                    return Err(
                        "normal precipitation child/burst/restart population is not certified"
                            .into(),
                    );
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mesh() -> Particles {
        let mut set = (*super::super::tests::rain()).clone();
        let g = &mut set.generators[0];
        g.flags = (1 << 12) | 99;
        g.create.kind = 0x0b;
        g.create.flags = 0;
        g.create.life = 20;
        g.ops[1].retain(|op| op.code != 0x56);
        set.visuals[0].kind = VisualKind::Mesh;
        set.visuals[0].frames = vec![0, set.visuals[0].layer.mesh.vertices.len() as u32];
        set
    }
    #[test]
    fn weather_normal_mesh_admission_preserves_full_batches_and_rejects_unproven_modes() {
        let set = mesh();
        WeatherSimulation::normal_precipitation(Arc::new(set.clone()), &[0]).unwrap();
        let mut sim = WeatherSimulation::new(Arc::new(set.clone()), &[0], 1).unwrap();
        let camera = Camera {
            view: Mat4::IDENTITY,
            distance: 100.,
        };
        sim.advance_to(1, camera, None).unwrap();
        assert_eq!(sim.live_particles(), 100);
        assert_eq!(sim.retained_quads(), 100);
        assert_eq!(sim.draws(camera, 1.).unwrap().len(), 100);
        for flag in [FLAG_BILLBOARD, FLAG_WORLD, 4, 12] {
            let mut bad = set.clone();
            bad.generators[0].create.flags = flag;
            assert!(WeatherSimulation::normal_precipitation(Arc::new(bad), &[0]).is_err());
        }
        let mut bad = set.clone();
        bad.generators[0].create.kind = 0x0c;
        assert!(WeatherSimulation::normal_precipitation(Arc::new(bad), &[0]).is_err());
        let mut bad = set.clone();
        bad.generators[0].ops[3].push(Op {
            code: 0x05,
            reg: 0,
            args: vec![],
        });
        assert!(WeatherSimulation::normal_precipitation(Arc::new(bad), &[0]).is_err());
        let mut bad = set.clone();
        bad.generators[0].ops[1].push(Op {
            code: 0x53,
            reg: 0,
            args: vec![0, 1],
        });
        assert!(WeatherSimulation::normal_precipitation(Arc::new(bad), &[0]).is_err());
        // Quad-count admission alone would allow4800 ordinary parents and
        // silently hit the shared4096-particle limit. Refuse before birth.
        let mut dense = set;
        dense.generators[0].flags = (1 << 12) | 299;
        dense.generators = vec![dense.generators[0].clone(); 8];
        WeatherSimulation::new(Arc::new(dense.clone()), &(0..8).collect::<Vec<_>>(), 1).unwrap();
        assert!(WeatherSimulation::normal_precipitation(
            Arc::new(dense),
            &(0..8).collect::<Vec<_>>()
        )
        .is_err());
    }
    #[test]
    fn weather_normal_owned_mesh_roots_preserve_fixed_placement_culling_and_source_blend() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let cache = crate::weather::bake(std::path::Path::new(&root), &[102, 110, 121]).unwrap();
        for area in [102, 110, 121] {
            assert!(crate::weather::normal::Profile::build(&cache, area)
                .unwrap()
                .precipitation
                .contains(&6));
            let effect = &cache.effects[&area][b"rain"];
            let source = Arc::new(effect.particles.clone());
            // Select a fixed outdoor mesh root, not merely the first kind0B.
            // Since the import admitted the type1F `cld2` cloud (also kind0B,
            // an MMB at the origin), area110 lists it ahead of its ~1h meshes;
            // a camera at the cloud's origin is beyond every ~1h far cull.
            let root = &source.generators[effect
                .direct
                .iter()
                .copied()
                .find(|i| {
                    let g = &source.generators[usize::from(*i)];
                    g.create.kind == 0x0b
                        && g.visual.is_some_and(|v| {
                            source.visuals[usize::from(v)].kind == VisualKind::Mesh
                        })
                })
                .unwrap() as usize];
            let pos = Vec3::from(root.create.position);
            let near = Camera {
                view: Mat4::from_translation(-pos),
                distance: 100.,
            };
            let mut sim = WeatherSimulation::new(source.clone(), &effect.direct, 1).unwrap();
            sim.advance_to(122, near, None).unwrap();
            let meshes = |camera, opacity| {
                sim.draws(camera, opacity)
                    .unwrap()
                    .into_iter()
                    .filter(|d| source.visuals[d.visual].kind == VisualKind::Mesh)
                    .collect::<Vec<_>>()
            };
            let full = meshes(near, 1.);
            assert!(
                !full.is_empty(),
                "near camera must exercise actual kind0B draws, area{area}"
            );
            let half = meshes(near, 0.5);
            assert_eq!(full.len(), half.len());
            for (a, b) in full.iter().zip(&half) {
                assert_eq!(
                    b.tint[3],
                    if area == 121 {
                        a.tint[3] * 0.5
                    } else {
                        a.tint[3]
                    },
                    "update50 is applied only where present"
                );
            }
            assert_eq!(
                meshes(near, 0.).len(),
                if area == 121 { 0 } else { full.len() }
            );
            let moved = Camera {
                view: Mat4::from_translation(-(pos + Vec3::X * 5.)),
                ..near
            };
            let moved_draws = meshes(moved, 1.);
            assert_eq!(full.len(), moved_draws.len());
            for (a, b) in full.iter().zip(moved_draws) {
                assert!(
                    a.matrix.abs_diff_eq(b.matrix, 0.0001),
                    "fixed mesh cannot follow current camera"
                );
            }
            let far = Camera {
                view: Mat4::from_translation(-(pos + Vec3::splat(10000.))),
                ..near
            };
            sim.advance_to(143, far, None).unwrap();
            assert!(
                sim.draws(far, 1.)
                    .unwrap()
                    .iter()
                    .all(|d| source.visuals[d.visual].kind != VisualKind::Mesh),
                "culling stops new mesh births while existing20-tick tails retire"
            );
            sim.advance_to(164, near, None).unwrap();
            assert!(
                sim.draws(near, 1.)
                    .unwrap()
                    .iter()
                    .any(|d| source.visuals[d.visual].kind == VisualKind::Mesh),
                "returning near resumes the retained emitters"
            );
        }
    }
}
