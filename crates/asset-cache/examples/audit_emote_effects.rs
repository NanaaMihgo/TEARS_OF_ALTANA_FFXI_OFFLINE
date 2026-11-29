//! Stage S3u/S3v research: every body's particle data (visuals, generators)
//! and its job and gathering routines' generator launches, stops and actor
//! colour drives, and the launches left out, with the reason. Prints only.
use formats::pc_tables::LookRace;

fn main() -> Result<(), String> {
    let root: std::path::PathBuf = std::env::args_os()
        .nth(1)
        .ok_or("audit_emote_effects <owned-root>")?
        .into();
    for race in LookRace::ALL {
        let (routines, particles, skipped) =
            asset_cache::original_emote::effect_audit(&root, race)?;
        println!(
            "BODY\t{race:?}\tvisuals={}\tgenerators={}\tcurves={}",
            particles.visuals().len(),
            particles.generators().len(),
            particles.curve_count()
        );
        for (i, v) in particles.visuals().iter().enumerate() {
            let image = &v.layer().surface.images[0];
            println!(
                "VISUAL\t{race:?}\t{i}\t{}\t{:?}\tframes={}\ttriangles={}\timages={}\tfirst={}x{}",
                String::from_utf8_lossy(&v.name()),
                v.kind(),
                v.frame_count(),
                v.layer().mesh.indices.len() / 3,
                v.layer().surface.images.len(),
                image.width,
                image.height
            );
        }
        for (i, g) in particles.generators().iter().enumerate() {
            println!(
                "GEN\t{race:?}\t{i}\t{}\tkind={:02x}\tvisual={:?}\tanchor={}/pt{}/to{}\tinterval={:?}\tbatch={}\tlife={}+{}\tflags={:08x}\twave={:?}\tsize={:?}",
                String::from_utf8_lossy(&g.name()),
                g.create().kind(),
                g.visual(),
                g.anchor_type(),
                g.caster().index(),
                g.target().index(),
                g.interval(),
                g.batch(),
                g.create().life(),
                g.create().life_random(),
                g.create().flags(),
                g.wave(),
                g.scale_factors()
            );
            // Every op of the generator (section/code/register/argument words).
            if std::env::var_os("AUDIT_OPS").is_some() {
                for (s, section) in [
                    asset_cache::original_emote_particle::Section::Emitter,
                    asset_cache::original_emote_particle::Section::Init,
                    asset_cache::original_emote_particle::Section::Update,
                    asset_cache::original_emote_particle::Section::Death,
                ]
                .into_iter()
                .enumerate()
                {
                    for op in g.ops(section) {
                        let words: Vec<String> =
                            op.args().iter().map(|w| format!("{w:08x}")).collect();
                        println!(
                            "OP\t{race:?}\t{i}\t{}\t{s}\t{:02x}\tr{}\t{}",
                            String::from_utf8_lossy(&g.name()),
                            op.code(),
                            op.reg(),
                            words.join(" ")
                        );
                    }
                }
            }
        }
        for r in &routines {
            let kind = world_core::emote::Kind::decode(r.kind()).map_err(|e| e.to_string())?;
            let fx = r.effects();
            if fx.is_empty() {
                continue;
            }
            for p in fx.props() {
                println!(
                    "PROP\t{race:?}\t{kind:?}\t{}\t@{}\tlife={}\tmodel={}\tpoint={}/mode={}/bone={}\tcurves={}",
                    String::from_utf8_lossy(&p.name()),
                    p.start(),
                    p.life(),
                    p.model(),
                    p.anchor().point(),
                    p.anchor().mode(),
                    p.anchor().bone(),
                    p.curves().len()
                );
            }
            for l in fx.schedule().launches() {
                println!(
                    "LAUNCH\t{race:?}\t{kind:?}\t{}\t@{}\tD={}",
                    String::from_utf8_lossy(&particles.generators()[l.generator()].name()),
                    l.at(),
                    l.duration()
                );
            }
            for (at, g) in fx.schedule().stops() {
                println!(
                    "STOP\t{race:?}\t{kind:?}\t{}\t@{at}",
                    String::from_utf8_lossy(&particles.generators()[usize::from(*g)].name())
                );
            }
            for h in fx.schedule().handoffs() {
                println!(
                    "HANDOFF\t{race:?}\t{kind:?}\t{}>{}\t@{}",
                    String::from_utf8_lossy(&particles.generators()[h.from()].name()),
                    String::from_utf8_lossy(&particles.generators()[h.to()].name()),
                    h.at()
                );
            }
            for f in fx.fades() {
                println!(
                    "FADE\t{race:?}\t{kind:?}\t@{}\tD={}\t{:08x}",
                    f.at(),
                    f.ticks(),
                    f.colour()
                );
            }
        }
        for (kind, s) in skipped {
            println!(
                "SKIP\t{race:?}\t{kind:?}\t{}\t@{}\t{}",
                String::from_utf8_lossy(&s.name),
                s.at,
                s.reason
            );
        }
    }
    Ok(())
}
