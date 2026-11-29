//! re757: the warp sites' effect-type models (`asset_cache::effect_models`):
//! bake from the owned install into a private cache, or check one. Both
//! print each model's generators, visuals and launches and run its
//! presenter (the emotes' particle simulation) to show what it draws.
//!
//! `effect_models bake <FINAL FANTASY XI> <exclusive-private-output>` |
//! `effect_models check <cache>`
use asset_cache::effect_models::{self as em, Presenter};
use std::path::Path;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let cache = match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["bake", root, out] => {
            let out = Path::new(out);
            if out.exists() {
                return Err(format!("{} exists", out.display()));
            }
            let (cache, skipped) = em::bake(Path::new(root))?;
            for (site, s) in skipped {
                println!("{site:?}: {} launches left out {s:?}", s.len());
            }
            em::write(out, &cache)?;
            em::read(out)?
        }
        ["check", path] => em::read(Path::new(path))?,
        ["survey", root] => {
            for site in em::Site::ALL {
                for r in [*b"bind", *b"aper", *b"main", *b"tse1", *b"tgt1"] {
                    println!(
                        "{site:?} {}: {:?}",
                        String::from_utf8_lossy(&r),
                        em::survey(Path::new(root), site, r)
                    );
                }
            }
            return Ok(());
        }
        // re763 research: `survey-file <root> <ROM path> <routine>...`:
        // what an NPC look without a rig record draws with its own routines.
        ["survey-file", root, path, ref routines @ ..] => {
            let routines: Vec<[u8; 4]> = routines
                .iter()
                .filter_map(|r| r.as_bytes().try_into().ok())
                .collect();
            let (m, skipped) = em::survey_file(Path::new(root), path, &routines)?;
            let mut p = Presenter::new(m.clone(), 1);
            let mut live = Vec::new();
            for t in [30u32, 120, 600, 3600] {
                p.advance_to(t, glam::Mat4::IDENTITY);
                let draws = p.draws();
                let mut seen = std::collections::BTreeMap::<String, usize>::new();
                for d in &draws {
                    let v = &m.particles.visuals()[d.visual];
                    let (scale, _, _) = d.matrix.to_scale_rotation_translation();
                    let b = v.layer().mesh.bounds().map(|b| {
                        let e = glam::Vec3::from(b.max) - glam::Vec3::from(b.min);
                        e * scale
                    });
                    *seen
                        .entry(format!(
                            "{}{:.2?}",
                            String::from_utf8_lossy(&v.name()),
                            b.map(|e| e.max_element())
                        ))
                        .or_default() += 1;
                }
                println!("  tick {t}: {seen:?}");
                live.push(draws.len());
            }
            let names: Vec<String> = m
                .particles
                .visuals()
                .iter()
                .map(|v| {
                    format!(
                        "{}:{:?}:{}",
                        String::from_utf8_lossy(&v.name()),
                        v.kind(),
                        v.layer().mesh.vertices.len()
                    )
                })
                .collect();
            println!(
                "SURVEY\t{path}\tgenerators={}\tvisuals={}\tlaunches={}\tlength={}\tdraws={live:?}\tskipped={}\t{names:?}\t{skipped:?}",
                m.particles.generators().len(),
                m.particles.visuals().len(),
                m.schedule.launches().len(),
                m.length,
                skipped.len()
            );
            return Ok(());
        }
        _ => return Err("effect_models bake <FINAL FANTASY XI> <out> | check <cache>".into()),
    };
    for m in &cache.models {
        println!(
            "{:?} look {}: {} generators, {} visuals, {} launches, {} stops, length {}",
            m.site,
            m.site.look(),
            m.particles.generators().len(),
            m.particles.visuals().len(),
            m.schedule.launches().len(),
            m.schedule.stops().len(),
            m.length
        );
        for v in m.particles.visuals() {
            println!(
                "  visual {} {:?}: {} vertices",
                String::from_utf8_lossy(&v.name()),
                v.kind(),
                v.layer().mesh.vertices.len()
            );
        }
        let mut p = Presenter::new(m.clone(), 1);
        for t in [1u32, 30, 120, 600, 3600, 30_001] {
            p.advance_to(t, glam::Mat4::IDENTITY);
            let draws = p.draws();
            let mut kinds = std::collections::BTreeMap::<String, usize>::new();
            for d in &draws {
                let v = &m.particles.visuals()[d.visual];
                *kinds
                    .entry(format!(
                        "{}:{:?}",
                        String::from_utf8_lossy(&v.name()),
                        d.blend
                    ))
                    .or_default() += 1;
            }
            println!(
                "  tick {t}: {} live, {} draws {kinds:?}",
                p.live_particles(),
                draws.len()
            );
            if t == 600 {
                for d in &draws {
                    let (scale, _, at) = d.matrix.to_scale_rotation_translation();
                    let v = &m.particles.visuals()[d.visual];
                    let b = v.layer().mesh.bounds().map(|b| (b.min, b.max));
                    println!(
                        "    {} at {at:.2} scale {scale:.2} facing {:?} tint {:.2?} bounds {b:.2?}",
                        String::from_utf8_lossy(&v.name()),
                        d.facing,
                        d.tint
                    );
                }
            }
        }
    }
    println!("PASS effect models: {}", cache.models.len());
    Ok(())
}
