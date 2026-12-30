//! The generators behind `crate::zone_flames`: which ones a zone file starts
//! with the area and draws as camera-facing images, built with the shared
//! generator code.
use super::{weather, ParticleBake, Scoped};
use crate::original_emote_particle::{self as px, Blend};
use crate::zone_flames::{Set, NEAR_LIGHT};
use glam::Vec3;

/// Generators one set may start before the next begins (a generator can
/// bring children; the set's own bound is [`px::MAX_GENERATORS`]).
const SET: usize = 256;
/// Images one set may hold before the next begins.
const VISUALS: usize = 160;

/// The model a create command draws.
fn model(data: &[u8]) -> &[u8] {
    data.get(8..12).unwrap_or_default()
}

/// The folders that draw a magic circle on the ground (a Burning Circle, the
/// circles of the crags): those with a generator whose model is a circle's
/// face (`?_mj`).
fn circles(scoped: &Scoped<'_>) -> Result<std::collections::BTreeSet<usize>, String> {
    let mut out = std::collections::BTreeSet::new();
    for (i, record) in scoped.records.iter().enumerate() {
        if record.declared & 0x7f != 5 {
            continue;
        }
        let Ok(program) = formats::effect::parse_type5_program(scoped.payload(i)?) else {
            continue;
        };
        if program.sections[1]
            .commands
            .first()
            .is_some_and(|c| c.opcode() == 1 && model(c.data).ends_with(b"_mj"))
        {
            out.extend(scoped.folders[i].last());
        }
    }
    Ok(out)
}

struct Candidate {
    record: usize,
    position: Vec3,
    circle: bool,
}

/// The auto-start generators of a zone file that are the flames and glows
/// of its lamps, fires and sparkles, in file order, split into sets the
/// particle code can run, and the reasons of those left out.
pub(crate) fn sets(
    zone: u16,
    bytes: &[u8],
    decoder: Option<std::rc::Rc<formats::mmb_encoded::Decoder>>,
    system: Option<std::rc::Rc<Vec<u8>>>,
) -> Result<(Vec<Set>, Vec<String>), String> {
    let scoped = Scoped::new(bytes)?;
    let points = weather::root_points();
    let circle_folders = circles(&scoped)?;
    let mut lights = Vec::new();
    let mut sprites = Vec::new();
    let mut meshes = Vec::new();
    for (i, record) in scoped.records.iter().enumerate() {
        if record.declared & 0x7f != 5 || weather::elsewhere(&scoped, i) {
            continue;
        }
        let Ok(program) = formats::effect::parse_type5_program(scoped.payload(i)?) else {
            continue;
        };
        let init = &program.sections[1].commands;
        let Some(Ok((create, _))) = init
            .first()
            .filter(|c| c.opcode() == 1)
            .map(|c| px::create(c.data))
        else {
            continue;
        };
        let position = Vec3::from(create.position());
        if create.kind() == px::KIND_LIGHT {
            lights.push(position);
            continue;
        }
        let word = |at: usize| u32::from_le_bytes(program.header[at..at + 4].try_into().unwrap());
        // The blend letter is init op 0x1E's low byte; additive without one.
        let blend = init
            .iter()
            .rev()
            .find(|c| c.opcode() == 0x1e)
            .and_then(|c| c.data.first())
            .map_or(Blend::Additive, |b| Blend::of_letter(*b));
        if word(0x68) & (1 << 12) == 0
            || px::anchor_type(word(0)) != 0
            || create.flags() & (px::FLAG_WORLD | 12) != 0
        {
            continue;
        }
        let circle = create.kind() == 0x0b
            && scoped.folders[i]
                .last()
                .is_some_and(|f| circle_folders.contains(f));
        if create.flags() & px::FLAG_BILLBOARD == 0 && !circle {
            continue;
        }
        let candidate = Candidate {
            record: i,
            position,
            circle,
        };
        if circle || px::KIND_SPRITE.contains(&create.kind()) {
            sprites.push(candidate);
        } else if create.kind() == 0x0b && blend == Blend::Additive {
            meshes.push(candidate);
        }
    }
    meshes.retain(|m| {
        lights
            .iter()
            .any(|l| l.distance_squared(m.position) <= NEAR_LIGHT * NEAR_LIGHT)
    });
    let mut wanted = sprites;
    wanted.extend(meshes);
    wanted.sort_by_key(|c| (!c.circle, c.record));

    let mut out: Vec<Set> = Vec::new();
    let mut notes = Vec::new();
    let fresh = || ParticleBake {
        weather: true,
        system: system.clone(),
        ..Default::default()
    };
    // The circles' models are encoded ones, in sets of their own.
    let circle_bake = || ParticleBake {
        ground_circle: true,
        weather_area: Some(zone),
        weather_mmb: decoder.clone(),
        ..fresh()
    };
    let mut bake = circle_bake();
    let mut in_circles = true;
    let mut direct: Vec<u16> = Vec::new();
    let mut finish = |bake: ParticleBake, mut direct: Vec<u16>| -> Result<(), String> {
        direct.sort_unstable();
        direct.dedup();
        if !direct.is_empty() {
            bake.set.validate_weather(1)?;
            out.push(Set {
                particles: bake.set.into(),
                direct,
            });
        }
        Ok(())
    };
    for c in wanted {
        if bake.set.generators().len() >= SET
            || bake.set.visuals().len() >= VISUALS
            || in_circles != c.circle
        {
            in_circles = c.circle;
            finish(
                std::mem::replace(&mut bake, if c.circle { circle_bake() } else { fresh() }),
                std::mem::take(&mut direct),
            )?;
        }
        let program = formats::effect::parse_type5_program(scoped.payload(c.record)?)
            .map_err(|e| e.to_string())?;
        let built = match weather::issue(&program)? {
            Some(reason) => Err(reason.to_owned()),
            None => bake.generator(&scoped, 0, c.record, &points, 0),
        };
        match built {
            Ok(index) => direct.push(index),
            Err(error) => notes.push(format!(
                "{}: {error}",
                String::from_utf8_lossy(&scoped.records[c.record].tag)
            )),
        }
    }
    finish(bake, direct)?;
    Ok((out, notes))
}
