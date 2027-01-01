//! re757: an effect-type NPC model (a Home Point crystal, a Survival Guide's
//! book): a model file whose look is built from type-5 generators instead of
//! a skinned mesh, resolved with the same owned generator graph the emotes
//! use. The file's own type-7 `bind` program (the model's binding routine)
//! is flattened (`routine_timeline`) and every generator it launches is
//! baked with the file's folder-scoped lookup (and the resident system
//! effect bank for names the file does not hold) over a root-only point
//! table: the model has no skeleton, so every semantic point is its root.
use super::{routine_timeline, ParticleBake, Scoped};
use crate::original_emote_particle::{Launch, Particles, Schedule};

/// The resident system effect bank (`SYSTEM_EFFECTS`, checked).
pub(crate) fn system(root: &std::path::Path) -> Result<Vec<u8>, String> {
    crate::rig_probe::read_source(root, super::SYSTEM_EFFECTS)
}

/// Every semantic point is the model's root.
fn root_points() -> formats::skeleton::SemanticTable {
    use formats::skeleton::{SemanticPoint, SemanticTable, StateBox};
    SemanticTable {
        points: vec![
            SemanticPoint {
                bone: 0,
                rotation: [0.; 3],
                offset: [0.; 3]
            };
            128
        ],
        boxes: [StateBox {
            top_y: 0.,
            bottom_y: 0.,
            pos_x: 0.,
            neg_x: 0.,
            pos_z: 0.,
            neg_z: 0.,
        }; 3],
        trailing: [[0.; 3]; 3],
        remaining_bytes: 0,
    }
}

/// One resolved effect model: its particle set, the launches of its
/// binding routine and the routine's length in ticks, plus every launch
/// left out (name and reason).
pub struct Resolved {
    pub particles: Particles,
    pub schedule: Schedule,
    pub length: u16,
    pub skipped: Vec<String>,
}

/// Resolve routines `routines` of effect model file `bytes` into one set:
/// their launches merged in time order (each from tick 0), the longest
/// routine's length.
///
/// `skeleton`: the file is a creature's, so its generators stand on the
/// points of its own skeleton (an elemental's orbs circle on its bones).
pub fn resolve(
    bytes: &[u8],
    system: Option<Vec<u8>>,
    routines: &[[u8; 4]],
    skeleton: bool,
) -> Result<Resolved, String> {
    let scoped = Scoped::new(bytes)?;
    let points = if skeleton {
        super::semantic_points(bytes)?
    } else {
        root_points()
    };
    let mut bake = ParticleBake {
        system: system.map(std::rc::Rc::new),
        ..ParticleBake::default()
    };
    let mut schedule = Schedule::default();
    let mut skipped = Vec::new();
    let mut length = 0;
    for &routine in routines {
        let timeline = routine_timeline(bytes, routine)?;
        length = length.max(timeline.length);
        for &(at, name, caller, duration) in &timeline.generators {
            let label = String::from_utf8_lossy(&name).into_owned();
            let Some(generator) = scoped.find(5, name, &scoped.folders[caller]) else {
                skipped.push(format!("{label}@{at}: no generator"));
                continue;
            };
            match bake.generator(&scoped, 0, generator, &points, 0) {
                Ok(g) => schedule.launches.push(Launch {
                    at,
                    duration,
                    generator: g,
                }),
                Err(e) => skipped.push(format!("{label}@{at}: {e}")),
            }
        }
        for &(at, name, caller) in &timeline.generator_stops {
            let Some(generator) = scoped.find(5, name, &scoped.folders[caller]) else {
                continue;
            };
            if let Some((_, Ok(g))) = bake.generators.iter().find(|(k, _)| *k == (0, generator)) {
                if schedule
                    .launches
                    .iter()
                    .any(|l| l.generator == *g && l.at < at)
                {
                    schedule.stops.push((at, *g));
                }
            }
        }
    }
    schedule.launches.sort_by_key(|l| l.at);
    schedule.stops.sort_by_key(|s| s.0);
    finish(bake, schedule, length, skipped)
}

/// How long a generator runs that starts by itself: for good.
pub const ENDLESS: u16 = u16::MAX;

/// Resolve a creature whose look is made of effects: the generators of its
/// file that start by themselves (payload +0x68 bit 12, as a zone's torches
/// and weather do) run for as long as the creature is there, each on the
/// points of its own skeleton. Its routines only add what passes: an arrival,
/// a hit, a cast.
pub fn resolve_standing(bytes: &[u8], system: Option<Vec<u8>>) -> Result<Resolved, String> {
    let scoped = Scoped::new(bytes)?;
    let points = super::semantic_points(bytes)?;
    let mut bake = ParticleBake {
        system: system.map(std::rc::Rc::new),
        ..ParticleBake::default()
    };
    let mut schedule = Schedule::default();
    let mut skipped = Vec::new();
    for (i, record) in scoped.records.iter().enumerate() {
        if record.declared & 0x7f != 5 {
            continue;
        }
        let program =
            formats::effect::parse_type5_program(scoped.payload(i)?).map_err(|e| e.to_string())?;
        let flags = u32::from_le_bytes(program.header[0x68..0x6c].try_into().unwrap());
        if flags & (1 << 12) == 0 {
            continue;
        }
        match bake.generator(&scoped, 0, i, &points, 0) {
            Ok(generator) => schedule.launches.push(Launch {
                at: 0,
                duration: ENDLESS,
                generator,
            }),
            Err(e) => skipped.push(format!("{}: {e}", String::from_utf8_lossy(&record.tag))),
        }
    }
    finish(bake, schedule, 0, skipped)
}

fn finish(
    bake: ParticleBake,
    schedule: Schedule,
    length: u16,
    skipped: Vec<String>,
) -> Result<Resolved, String> {
    if schedule.launches.is_empty() {
        return Err(format!(
            "effect model routine presents nothing ({skipped:?})"
        ));
    }
    bake.set.validate(256)?;
    Ok(Resolved {
        particles: bake.set,
        schedule,
        length,
        skipped,
    })
}
