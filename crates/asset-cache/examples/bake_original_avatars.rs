//! Exclusive combined optional-avatar producer for all seven optional bodies.
//! Hume female and both Elvaan caches are copied byte-exact from a fully
//! decoded existing registry; Tarutaru male/female, Mithra and Galka are
//! baked from the owned install as original-clip bodies. Source assets,
//! existing caches, profiles and terrain packages are read-only.
//!
//! `bake_original_avatars --identities <owned-root>` prints the original
//! clip digests and parameters without writing anything.
//!
//! `bake_original_avatars --v4 <owned-root> <existing-v3-or-v4-registry> <output>`
//! writes registry version 4: Hume female and Elvaan copied byte-exact;
//! Tarutaru, Mithra and Galka rebaked from the owned install, either equal
//! to the existing caches byte for byte or differing only in their armory
//! (same identities, the bare presentation exact against the existing
//! cache, every existing armed case exact, the new armory exact against its
//! source); plus one head cache per race with its sixteen creation heads.
//!
//! `bake_original_avatars --v6 <owned-root> <existing-v4-or-v5-registry> <output>`
//! writes registry version 5 (`avatars-v6`): every body and head cache copied
//! byte-exact from the existing registry (identities, calibrations and
//! capability encodings unchanged), plus the original-clip presentations of
//! Hume male, Hume female and Elvaan male/female (`original_presentation`),
//! each over its frozen body's assembly with exact source/cache parity.
//! Stage S3l: the four original-clip bodies are rebaked from the owned
//! install; a body or presentation equal to the existing cache is kept byte
//! for byte, and one whose armory gained the ranged routines (third armory
//! format, body cache version 6 / presentation version 7) must bump its
//! cache version, stay exact against the existing cache (bare presentation
//! and every existing armed case) and be exact against its source,
//! including the ranged shot samples (`avatars-v7`). Stage S3n: the same
//! path caches every bank's op 0x05 clip commands (D, blend-in, blend-out)
//! and the ranged routines' op 0x75 visibility (fourth armory format; body
//! cache version 8, presentation version 9; `avatars-v8`). Stage S3o: the
//! same path caches the body-state routines (rest `res0`/`res2`, death
//! `dead`, cast `cast`, release `ssbk`) with their clips, the reaction
//! commands (`damg`, `gurd`, `pary`), the movement + 3 overlay poses and
//! every bank's part-2 companion overlays (fifth armory format; body cache
//! version 10, presentation version 11; `avatars-v9`). Stage S3p: the
//! standing emotes (sixth format; 12 / 13; `avatars-v10`). Stage S3q: each
//! emote routine's resolved sounds (op 0x0a/0x60 plays and op 0x57 hooks to
//! same-file `SeSep` chunks) with their pinned owned waves (seventh format;
//! 14 / 15; `avatars-v11`). Stage S3r: the routine emotes (salute, dances,
//! chair, job emotes, aim; eighth format; 16 / 17; `avatars-v12`). Stage
//! S3s: every routine's folder-scoped sounds, hooks and length, the rest of
//! the job emotes, /bell, gathering and id 39 (ninth format; 18 / 19;
//! `avatars-v13`). Stage S3t: with the external `ffmpeg` present at bake,
//! the ten ATRAC3 emote waves are decoded to mono PCM16 and stored with
//! their source sha256, and their cues play (tenth format; 20 / 21;
//! `avatars-v14`); without it the bake is the S3s one.
//!
//! `bake_original_avatars --wardrobe <owned-root> <existing-v5-registry> <output>`
//! (Gate S4a) writes registry version 6 (`avatars-v18`): every body,
//! presentation and head cache copied byte-exact from the existing registry,
//! plus one wardrobe cache per body (`original_outfit`): the owned model
//! files the engine's item → model table names for that body, and the
//! battle banks, shield movement and ranged routines its weapons need, with
//! the models of the gear outside that table (a model the install lacks is
//! left out with a printed line). Each
//! is proven: canonical round trip, the bare outfit keeps the body exactly,
//! every armor model dresses the body, every weapon joins its armory.
//!
//! `bake_original_avatars --wardrobe-sources <owned-root>` prints the
//! research rows the closed wardrobe manifest pins.
use asset_cache::{
    avatar,
    character::{AnimatedCharacter, Gesture, Locomotion},
    original_armory::{Armament, Stance},
    original_avatar, original_heads,
    original_ranged::{Phase as ShotPhase, Shot},
    original_states::{Act, Reaction},
    proof_output::Output,
};
use std::{
    error::Error,
    ffi::OsString,
    path::{Path, PathBuf},
};
use world_core::appearance::{assembly_for, motion_identity, Appearance, BodyKey};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
const USAGE: &str = "bake_original_avatars <owned-root> <existing-v2-registry> <exclusive-output-directory> | --v4 <owned-root> <existing-v3-registry> <exclusive-output-directory> | --v6 <owned-root> <existing-v4-registry> <exclusive-output-directory> | --wardrobe <owned-root> <existing-v5-registry> <exclusive-output-directory> | --wardrobe-sources <owned-root> | --identities <owned-root>";
const COPIED: [(Appearance, &str); 3] = [
    (Appearance::HumeFemale, "hume-female"),
    (Appearance::ElvaanMale, "elvaan-male"),
    (Appearance::ElvaanFemale, "elvaan-female"),
];
const BAKED: [(Appearance, &str); 4] = [
    (Appearance::TarutaruMale, "tarutaru-male"),
    (Appearance::TarutaruFemale, "tarutaru-female"),
    (Appearance::Mithra, "mithra"),
    (Appearance::Galka, "galka"),
];
const STATES: [Locomotion; 5] = [
    Locomotion::Idle,
    Locomotion::Walk,
    Locomotion::Run,
    Locomotion::Rest,
    Locomotion::Downed,
];

fn arguments(mut args: impl Iterator<Item = OsString>) -> Result<(PathBuf, PathBuf, PathBuf)> {
    let owned = PathBuf::from(args.next().ok_or(USAGE)?);
    let registry = PathBuf::from(args.next().ok_or(USAGE)?);
    let output = PathBuf::from(args.next().ok_or(USAGE)?);
    if args.next().is_some()
        || [&owned, &registry, &output]
            .iter()
            .any(|p| !p.is_absolute())
    {
        return Err("All three paths must be explicit absolute paths; no extra arguments".into());
    }
    Ok((owned, registry, output))
}

fn frames(period: f32) -> Result<[f32; 4]> {
    if !period.is_finite() || period <= 0. {
        return Err("Invalid animation period".into());
    }
    let frames = [0., period * 0.19, period * 0.47, period * 0.83];
    if frames.windows(2).any(|p| p[0] >= p[1]) {
        return Err("Animation samples alias".into());
    }
    Ok(frames)
}

/// Exact source/cache parity over every state, gesture and the held prop.
fn parity(
    appearance: Appearance,
    source: &AnimatedCharacter,
    cached: &AnimatedCharacter,
) -> Result<usize> {
    let expected = assembly_for(appearance).ok_or("Optional body required")?;
    exact_parity((expected, motion_identity(appearance)), source, cached)
}

fn exact_parity(
    ids: (u64, u64),
    source: &AnimatedCharacter,
    cached: &AnimatedCharacter,
) -> Result<usize> {
    exact_parity_scope(ids, source, cached, true)
}

/// Stage S3n: a pre-S3n cache against its rebake. The bare Strike is timed
/// by the newly cached swing command, so it is left out (60 samples).
fn kept_parity(
    ids: (u64, u64),
    previous: &AnimatedCharacter,
    cached: &AnimatedCharacter,
) -> Result<usize> {
    let timed = |c: &AnimatedCharacter| c.armory().is_some_and(|a| a.timed());
    let all = timed(previous) == timed(cached);
    let samples = exact_parity_scope(ids, previous, cached, all)?;
    if samples != if all { 80 } else { 60 } {
        return Err("Incomplete kept parity samples".into());
    }
    Ok(samples)
}

fn exact_parity_scope(
    (_key, motion): (u64, u64),
    source: &AnimatedCharacter,
    cached: &AnimatedCharacter,
    strike: bool,
) -> Result<usize> {
    // The cache carries the committed key (`avatar`); a client that revised
    // the body gives other content under it, checked here against the source.
    if source.identity()? != cached.identity()?
        || source.calibration_identity()? != motion
        || cached.calibration_identity()? != motion
        || source.surface()? != cached.surface()?
    {
        return Err("Source/cache assembly, motion identity or surface differs".into());
    }
    let mut samples = 0;
    for state in STATES {
        let period = source.period(state)?;
        if period.to_bits() != cached.period(state)?.to_bits() {
            return Err("Source/cache animation period differs".into());
        }
        for frame in frames(period)? {
            for gesture in [
                None,
                Some((Gesture::Wave, 0.37)),
                Some((Gesture::Bow, 0.61)),
                Some((Gesture::Strike, 0.73)),
            ] {
                if !strike && matches!(gesture, Some((Gesture::Strike, _))) {
                    continue;
                }
                if source.mesh_with_gesture(state, frame, gesture)?
                    != cached.mesh_with_gesture(state, frame, gesture)?
                    || source.hand_attachment(state, frame, gesture)?
                        != cached.hand_attachment(state, frame, gesture)?
                {
                    return Err("Source/cache exact posed mesh or hand differs".into());
                }
                samples += 1;
            }
        }
    }
    let end = source.period(Locomotion::Downed)?;
    if source.mesh(Locomotion::Downed, end)? != cached.mesh(Locomotion::Downed, end + 100.)? {
        return Err("Downed terminal differs or fails to clamp".into());
    }
    Ok(samples)
}

/// Exact source/cache parity of the armory: every bound weapon, every bank,
/// each stance (sheathed, drawing, engaged, stowing), standing and running,
/// with and without each of the class's swings.
fn armed_parity(source: &AnimatedCharacter, cached: &AnimatedCharacter) -> Result<usize> {
    let (Some(armory), Some(copy)) = (source.armory(), cached.armory()) else {
        return Err("Original body lacks its armory".into());
    };
    // The cache keeps no source record offsets; compare the decoded contents
    // through their presentation instead of the raw source structures.
    if armory_summary(source)? != armory_summary(cached)?
        || armory.weapons().len() != copy.weapons().len()
    {
        return Err("Source/cache armory differs".into());
    }
    armed_compare(source, cached, &armed_cases(source)?)
}

/// Every bound main weapon (with its paired sub) and every sidearm (shield or
/// ranged model) on its own, plus the bare hands.
/// An armament and the real models it presents.
type Case = (Armament, Vec<(u8, u16)>);

fn armed_cases(character: &AnimatedCharacter) -> Result<Vec<Case>> {
    let armory = character.armory().ok_or("Original body lacks its armory")?;
    let mut cases: Vec<Case> = vec![(Armament::UNARMED, Vec::new())];
    for weapon in armory.weapons() {
        let models = match weapon.slot() {
            6 => {
                let mut models = vec![(6, weapon.model())];
                if armory.weapon(7, weapon.model()).is_some() {
                    models.push((7, weapon.model()));
                }
                models
            }
            7 if !weapon.is_shield() => continue,
            slot => vec![(slot, weapon.model())],
        };
        let armament = armory
            .armament(&models)
            .ok_or("Bound weapon lacks a bank")?;
        cases.push((armament, models));
    }
    Ok(cases)
}

fn armed_compare(
    source: &AnimatedCharacter,
    cached: &AnimatedCharacter,
    cases: &[Case],
) -> Result<usize> {
    armed_compare_scope(source, cached, cases, true)
}

/// An existing cache against its rebake. Stage S3n retimes the one-shots
/// from the newly cached clip commands (draw/stow stretched over D, swings
/// and their blends), so a pre-S3n cache is compared on every sample those
/// commands cannot touch: sheathed and engaged poses without a gesture,
/// plus every ranged shot sample.
fn kept_compare(
    previous: &AnimatedCharacter,
    cached: &AnimatedCharacter,
    cases: &[Case],
) -> Result<usize> {
    let timed = |c: &AnimatedCharacter| c.armory().is_some_and(|a| a.timed());
    armed_compare_scope(previous, cached, cases, timed(previous) == timed(cached))
}

fn armed_compare_scope(
    source: &AnimatedCharacter,
    cached: &AnimatedCharacter,
    cases: &[Case],
    all: bool,
) -> Result<usize> {
    let armory = source.armory().ok_or("Original body lacks its armory")?;
    let mut samples = 0;
    for (armament, models) in cases {
        let (armament, models) = (*armament, models.as_slice());
        let swings = armory
            .bank(armament.class)
            .ok_or("Bound weapon lacks a bank")?
            .swings()
            .len() as u8;
        let draw = source.stance_ticks(armament, true);
        let stow = source.stance_ticks(armament, false);
        let battle = source.battle_ticks(armament)?;
        let mut stances = vec![Stance::Sheathed, Stance::Engaged];
        if all {
            stances.extend(draw.map(|t| Stance::Drawing(t * 0.47)));
            stances.extend(stow.map(|t| Stance::Stowing(t * 0.61)));
        }
        for stance in stances {
            for state in [Locomotion::Idle, Locomotion::Run] {
                let frame = source.period(state)? * 0.37;
                let a = source.sample_armed(state, frame, armament, stance, battle * 0.29)?;
                let b = cached.sample_armed(state, frame, armament, stance, battle * 0.29)?;
                for swing in 0..swings {
                    let armament = armament.with_swing(swing);
                    let gestures = match (swing, all) {
                        (0, true) => vec![None, Some((Gesture::Strike, 0.53))],
                        (0, false) => vec![None],
                        (_, true) => vec![Some((Gesture::Strike, 0.53))],
                        (_, false) => Vec::new(),
                    };
                    for gesture in gestures {
                        if source.armed_mesh_from_local(&a, gesture, armament)?
                            != cached.armed_mesh_from_local(&b, gesture, armament)?
                            || source.armed_weapons(&a, gesture, armament, models)?
                                != cached.armed_weapons(&b, gesture, armament, models)?
                        {
                            return Err("Source/cache armed mesh differs".into());
                        }
                        samples += 1;
                    }
                }
            }
        }
        if source.armed_weapon_surface(models)? != cached.armed_weapon_surface(models)? {
            return Err("Source/cache weapon surface differs".into());
        }
        // Stage S3l: a ranged model's routine (draw, hold, release).
        if let Some(routine) = armory.shot_routine(models) {
            // Clips are compared through the sampled shots below.
            if cached
                .armory()
                .and_then(|a| a.shot_routine(models))
                .is_none()
                || ranged_summary(source) != ranged_summary(cached)
            {
                return Err("Source/cache ranged routine differs".into());
            }
            let hold = f32::from(routine.aim()[routine.aim().len() - 1].start());
            for (phase, ticks) in [
                (ShotPhase::Aim, 0.),
                (ShotPhase::Aim, 9.),
                (ShotPhase::Aim, 26.),
                (ShotPhase::Aim, 61.),
                (ShotPhase::Aim, hold + 37.),
                (ShotPhase::Aim, hold + 400.),
                (ShotPhase::Release, 3.),
                (ShotPhase::Release, 41.),
                (ShotPhase::Release, f32::from(routine.release_length()) - 2.),
            ] {
                let shot = Some(Shot {
                    class: routine.class(),
                    phase,
                    ticks,
                });
                for (state, stance) in [
                    (Locomotion::Idle, Stance::Sheathed),
                    (Locomotion::Idle, Stance::Engaged),
                    (Locomotion::Run, Stance::Sheathed),
                ] {
                    let frame = source.period(state)? * 0.37;
                    let battle = source.battle_ticks(armament)? * 0.29;
                    let a =
                        source.sample_armed_shot(state, frame, armament, stance, battle, shot)?;
                    let b =
                        cached.sample_armed_shot(state, frame, armament, stance, battle, shot)?;
                    if source.armed_mesh_from_local(&a, None, armament)?
                        != cached.armed_mesh_from_local(&b, None, armament)?
                        || source.armed_weapons(&a, None, armament, models)?
                            != cached.armed_weapons(&b, None, armament, models)?
                    {
                        return Err("Source/cache ranged shot differs".into());
                    }
                    samples += 1;
                }
            }
            if armory.sounds() != cached.armory().map_or(&[][..], |a| a.sounds()) {
                return Err("Source/cache ranged sounds differ".into());
            }
        }
    }
    Ok(samples)
}

/// Stage S3o: exact source/cache parity of the body-state routines and
/// reactions: equal routines, reactions and overlays, and every step of
/// every routine sampled standing and running (each step at its start, a
/// third in and past its end), every reaction front and back, from
/// movement + 3 and from each bank, at four times.
fn state_parity(source: &AnimatedCharacter, cached: &AnimatedCharacter) -> Result<usize> {
    let (Some(a), Some(b)) = (source.armory(), cached.armory()) else {
        return Err("Original body lacks its armory".into());
    };
    let (Some(states), Some(_)) = (a.states(), b.states()) else {
        return Err("Original body lacks its state routines".into());
    };
    // The cache keeps no source track references; the contents are
    // compared through their summary and sampled poses.
    let tags = |c: &[formats::motion::Motion]| c.iter().map(|m| m.tag).collect::<Vec<_>>();
    if state_summary(source) != state_summary(cached)
        || a.banks().len() != b.banks().len()
        || a.banks()
            .iter()
            .zip(b.banks())
            .any(|(x, y)| tags(x.overlays()) != tags(y.overlays()))
    {
        return Err("Source/cache state routines differ".into());
    }
    let mut samples = 0;
    fn mesh(
        c: &AnimatedCharacter,
        local: &asset_cache::character::LocalPose,
    ) -> std::result::Result<engine::mesh::MeshData, asset_cache::character::CharacterError> {
        c.armed_mesh_from_local(local, None, Armament::UNARMED)
    }
    for state in [Locomotion::Idle, Locomotion::Run] {
        let frame = source.period(state)? * 0.37;
        let base = source.sample_locomotion(state, frame)?;
        if base != cached.sample_locomotion(state, frame)? {
            return Err("Source/cache base pose differs".into());
        }
        for act in Act::ALL {
            for (index, step) in states.routine(act).steps().iter().enumerate() {
                let start = f32::from(step.start());
                for ticks in [
                    start,
                    start + f32::from(step.duration()) / 3.,
                    start + f32::from(step.duration()) * 2.5,
                ] {
                    let x = source.sample_act(&base, state, act, index, ticks)?;
                    let y = cached.sample_act(&base, state, act, index, ticks)?;
                    if x != y || mesh(source, &x)? != mesh(cached, &y)? {
                        return Err("Source/cache state routine sample differs".into());
                    }
                    samples += 1;
                }
            }
        }
        let mut classes = vec![None];
        classes.extend(a.banks().iter().map(|b| Some(b.class())));
        for reaction in Reaction::ALL {
            for front in [true, false] {
                for &class in &classes {
                    if !source.has_reaction(reaction, front, class) {
                        if cached.has_reaction(reaction, front, class) {
                            return Err("Source/cache reaction availability differs".into());
                        }
                        continue;
                    }
                    for ticks in [0., 1., 3., 9.] {
                        let x = source.reaction_target(&base, reaction, front, class, ticks)?;
                        let y = cached.reaction_target(&base, reaction, front, class, ticks)?;
                        if x != y {
                            return Err("Source/cache reaction sample differs".into());
                        }
                        samples += 1;
                    }
                }
            }
        }
    }
    Ok(samples)
}

/// Stage S3p: exact source/cache parity of the standing emotes: equal
/// summaries and every emote sampled idle at six phases of its world window,
/// differing from the plain idle pose inside the window.
fn emote_parity(source: &AnimatedCharacter, cached: &AnimatedCharacter) -> Result<usize> {
    if emote_summary(source) != emote_summary(cached) {
        return Err("Source/cache emotes differ".into());
    }
    let Some(emotes) = source.armory().and_then(|a| a.emotes()) else {
        return Err("Original body lacks its emotes".into());
    };
    // Stage S3q: the cached waves are the owned bytes, decodable and mono.
    let cached_waves = cached.armory().and_then(|a| a.emotes()).map(|e| e.waves());
    if !emotes.voiced() || cached_waves != Some(emotes.waves()) {
        return Err("Source/cache emote sounds differ".into());
    }
    // Stage S3u: the effect models and every routine's effects exact.
    let cached_emotes = cached.armory().and_then(|a| a.emotes());
    // Stage S3v: and the particle data.
    if !emotes.effected()
        || cached_emotes.map(|e| e.models()) != Some(emotes.models())
        || cached_emotes.map(|e| e.particles()) != Some(emotes.particles())
        || emotes.routines().iter().any(|r| {
            cached_emotes
                .and_then(|e| e.routines().iter().find(|c| c.kind() == r.kind()))
                .map(|c| c.effects())
                != Some(r.effects())
        })
    {
        return Err("Source/cache emote effects differ".into());
    }
    // Stage S3s: two routine waves are stereo (mixed to mono on play).
    for wave in emotes.waves() {
        if !(1..=2).contains(&wave.pcm()?.channels) {
            return Err("Emote wave is not mono or stereo".into());
        }
    }
    let frame = source.period(Locomotion::Idle)? * 0.37;
    let base = source.sample_locomotion(Locomotion::Idle, frame)?;
    let idle = source.armed_mesh_from_local(&base, None, Armament::UNARMED)?;
    let mut samples = 0;
    for kind in asset_cache::original_emote::extra_kinds() {
        if emotes.entry(kind.command_id()).is_none() {
            return Err("Original emote missing".into());
        }
        for phase in [0., 0.1, 0.33, 0.5, 0.8, 1.] {
            let gesture = Some((Gesture::Emote(kind), phase));
            let x = source.armed_mesh_from_local(&base, gesture, Armament::UNARMED)?;
            let y = cached.armed_mesh_from_local(&base, gesture, Armament::UNARMED)?;
            if x != y {
                return Err("Source/cache emote sample differs".into());
            }
            if phase == 0.5 && x == idle {
                return Err("Original emote does not move the body".into());
            }
            samples += 1;
        }
    }
    // Stage S3r: every routine emote at seven points of its world window
    // (the chair hold and stand start seated, so their first sample moves).
    if !emotes.routed() {
        return Err("Original body lacks its routine emotes".into());
    }
    for kind in asset_cache::original_emote::routine_kinds() {
        let Some(routine) = emotes.routine(kind) else {
            return Err("Original routine emote missing".into());
        };
        // The motion check samples 45% into the routine's steps: a window
        // longer than its steps (the Rune Fencer's, whose effects outlast
        // its one step) is idle by 45% of the world window.
        let ticks = f32::from(kind.ticks());
        let moving = routine
            .window()
            .map_or(0.45, |w| 0.45 * (w as f32).min(ticks) / ticks);
        for phase in [0., 0.05, 0.2, moving, 0.6, 0.9, 1.] {
            let gesture = Some((Gesture::Emote(kind), phase));
            let x = source.armed_mesh_from_local(&base, gesture, Armament::UNARMED)?;
            let y = cached.armed_mesh_from_local(&base, gesture, Armament::UNARMED)?;
            if x != y {
                return Err("Source/cache routine emote sample differs".into());
            }
            // Stage S3s: an effect-only job emote keeps the idle body.
            if phase == moving && (x == idle) != kind.effect_only() {
                return Err("Original routine emote motion differs from its kind".into());
            }
            samples += 1;
        }
    }
    Ok(samples)
}

/// Stage S3r: the previous cache's standing emotes stay exact (Wave, Bow
/// and the S3p set at six phases each); Stage S3s: and every routine emote
/// the previous cache holds, at seven phases, with its steps unchanged.
fn kept_emotes(previous: &AnimatedCharacter, cached: &AnimatedCharacter) -> Result<usize> {
    let frame = previous.period(Locomotion::Idle)? * 0.37;
    let base = previous.sample_locomotion(Locomotion::Idle, frame)?;
    let mut samples = 0;
    let kinds = [world_core::emote::Kind::Wave, world_core::emote::Kind::Bow];
    for kind in kinds
        .into_iter()
        .chain(asset_cache::original_emote::extra_kinds())
    {
        for phase in [0., 0.1, 0.33, 0.5, 0.8, 1.] {
            let gesture = Some((
                match kind {
                    world_core::emote::Kind::Wave => Gesture::Wave,
                    world_core::emote::Kind::Bow => Gesture::Bow,
                    kind => Gesture::Emote(kind),
                },
                phase,
            ));
            if previous.armed_mesh_from_local(&base, gesture, Armament::UNARMED)?
                != cached.armed_mesh_from_local(&base, gesture, Armament::UNARMED)?
            {
                return Err("Previous/cache emote sample differs".into());
            }
            samples += 1;
        }
    }
    for kind in asset_cache::original_emote::routine_kinds() {
        let Some(before) = previous.original_emote_routine(kind) else {
            continue;
        };
        let after = cached
            .original_emote_routine(kind)
            .ok_or("Previous routine emote missing")?;
        if before.steps() != after.steps() || before.code() != after.code() {
            return Err("Previous/cache routine emote differs".into());
        }
        for phase in [0., 0.05, 0.2, 0.45, 0.6, 0.9, 1.] {
            let gesture = Some((Gesture::Emote(kind), phase));
            if previous.armed_mesh_from_local(&base, gesture, Armament::UNARMED)?
                != cached.armed_mesh_from_local(&base, gesture, Armament::UNARMED)?
            {
                return Err("Previous/cache routine emote sample differs".into());
            }
            samples += 1;
        }
    }
    Ok(samples)
}

/// The armory's standing emotes, for the proof.
fn emote_summary(character: &AnimatedCharacter) -> String {
    let Some(emotes) = character.armory().and_then(|a| a.emotes()) else {
        return "emotes=-".into();
    };
    let list: Vec<_> = emotes
        .entries()
        .iter()
        .map(|e| {
            let c = e.command();
            let cues: String = e
                .cues()
                .iter()
                .map(|q| {
                    format!(
                        "+{}@{}=wave{}",
                        String::from_utf8_lossy(&q.name()),
                        q.at(),
                        q.wave()
                    )
                })
                .collect();
            format!(
                "{}:c{}/{}?/D{}/in{}/out{}{cues}",
                e.id(),
                e.code(),
                String::from_utf8_lossy(&e.family()),
                c.duration,
                c.blend_in,
                c.blend_out
            )
        })
        .collect();
    let waves: Vec<_> = emotes
        .waves()
        .iter()
        .map(|w| match w.decoded_source() {
            // Stage S3t: decoded at bake by the external tool (source sha256).
            Some(sha) => format!(
                "{}[decoded:{}]",
                w.id(),
                sha.iter().map(|b| format!("{b:02x}")).collect::<String>()
            ),
            None => format!("{}", w.id()),
        })
        .collect();
    let routines: Vec<_> = emotes
        .routines()
        .iter()
        .map(|r| {
            let steps: Vec<_> = r
                .steps()
                .iter()
                .map(|s| {
                    let c = s.command();
                    format!(
                        "{}?@{}/D{}/in{}/out{}/L{}",
                        String::from_utf8_lossy(&s.family()),
                        s.start(),
                        c.duration,
                        c.blend_in,
                        c.blend_out,
                        s.loops()
                    )
                })
                .collect();
            // Stage S3s: the length, sounds (+name=wave@tick[-stop]) and
            // op 0x57 hooks (^name@tick).
            let cues: String = r
                .cues()
                .iter()
                .map(|q| {
                    format!(
                        "+{}={}@{}{}",
                        String::from_utf8_lossy(&q.name()),
                        q.wave(),
                        q.at(),
                        q.until().map_or(String::new(), |u| format!("-{u}"))
                    )
                })
                .collect();
            let hooks: String = r
                .hooks()
                .iter()
                .map(|(t, n)| format!("^{}@{t}", String::from_utf8_lossy(n)))
                .collect();
            // Stage S3u: props (*name@start/life=model/anchor) and colour
            // drives (~at/D=colour).
            let fx = r.effects();
            let props: String = fx
                .props()
                .iter()
                .map(|p| {
                    format!(
                        "*{}@{}/{}={}/p{}m{}b{}",
                        String::from_utf8_lossy(&p.name()),
                        p.start(),
                        p.life(),
                        p.model(),
                        p.anchor().point(),
                        p.anchor().mode(),
                        p.anchor().bone()
                    )
                })
                .collect();
            let fades: String = fx
                .fades()
                .iter()
                .map(|f| format!("~{}/{}={:08x}", f.at(), f.ticks(), f.colour()))
                .collect();
            // Stage S3v: generator launches (&generator@at/D) and stops
            // (!generator@at).
            let launches: String = fx
                .schedule()
                .launches()
                .iter()
                .map(|l| format!("&g{}@{}/{}", l.generator(), l.at(), l.duration()))
                .chain(
                    fx.schedule()
                        .stops()
                        .iter()
                        .map(|(at, g)| format!("!g{g}@{at}")),
                )
                // Stage S3w: op 0x3F hand-offs (>gfrom>gto@at).
                .chain(
                    fx.schedule()
                        .handoffs()
                        .iter()
                        .map(|h| format!(">g{}>g{}@{}", h.from(), h.to(), h.at())),
                )
                .collect();
            format!(
                "{:x}:c{}/{}/len{}{cues}{hooks}{props}{fades}{launches}",
                r.kind(),
                r.code(),
                steps.join("+"),
                r.length()
            )
        })
        .collect();
    // Stage S3u: the effect models (name/triangles/image size/digest).
    let models: Vec<_> = emotes
        .models()
        .iter()
        .map(|m| {
            let l = m.layer();
            let mut bytes = Vec::new();
            for v in &l.mesh.vertices {
                for f in v.position.iter().chain(&v.color) {
                    bytes.extend(f.to_le_bytes());
                }
            }
            for image in &l.surface.images {
                bytes.extend(&image.pixels);
            }
            format!(
                "{}/{}t/{}x{}/{:016x}",
                String::from_utf8_lossy(&m.name()),
                l.mesh.indices.len() / 3,
                l.surface.images[0].width,
                l.surface.images[0].height,
                world_core::area::fingerprint(&bytes)
            )
        })
        .collect();
    // Stage S3v: the particle generators (name/kind/visual/anchor) and
    // visuals (name/kind/frames/triangles/digest).
    let particles = emotes.particles().map_or("-".to_string(), |set| {
        let generators: Vec<_> = set
            .generators()
            .iter()
            .enumerate()
            .map(|(i, g)| {
                // Stage S3w: with the actor-size factors when set.
                let [kf, kp] = g.scale_factors();
                let size = if [kf, kp] == [0.; 2] {
                    String::new()
                } else {
                    format!("/s{kf}:{kp}")
                };
                format!(
                    "g{i}={}/k{:02x}/v{}/a{}p{}{size}",
                    String::from_utf8_lossy(&g.name()),
                    g.create().kind(),
                    g.visual().map_or("-".into(), |v| v.to_string()),
                    g.anchor_type(),
                    g.caster().index()
                )
            })
            .collect();
        let visuals: Vec<_> = set
            .visuals()
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let l = v.layer();
                let mut bytes = Vec::new();
                for x in &l.mesh.vertices {
                    for f in x.position.iter().chain(&x.color) {
                        bytes.extend(f.to_le_bytes());
                    }
                }
                for image in &l.surface.images {
                    bytes.extend(&image.pixels);
                }
                // Stage S3w: a morph visual's targets.
                for target in v.targets() {
                    for p in target {
                        for f in p {
                            bytes.extend(f.to_le_bytes());
                        }
                    }
                }
                format!(
                    "v{i}={}/{:?}/{}f/{}t/{:016x}",
                    String::from_utf8_lossy(&v.name()),
                    v.kind(),
                    v.frame_count(),
                    l.mesh.indices.len() / 3,
                    world_core::area::fingerprint(&bytes)
                )
            })
            .collect();
        format!(
            "{};curves={};{}",
            generators.join(","),
            set.curve_count(),
            visuals.join(",")
        )
    });
    format!(
        "emotes={} emote_waves={} emote_routines={} emote_models={} emote_particles={particles}",
        list.join(","),
        if emotes.voiced() {
            waves.join(",")
        } else {
            "-".into()
        },
        if emotes.routed() {
            routines.join(",")
        } else {
            "-".into()
        },
        if emotes.effected() {
            models.join(",")
        } else {
            "-".into()
        }
    )
}

/// The armory's body-state routines, for the proof.
fn state_summary(character: &AnimatedCharacter) -> String {
    let Some(states) = character.armory().and_then(|a| a.states()) else {
        return "states=-".into();
    };
    let routines: Vec<_> = Act::ALL
        .iter()
        .map(|act| {
            let r = states.routine(*act);
            let steps: Vec<_> = r
                .steps()
                .iter()
                .map(|s| {
                    format!(
                        "{}?@{}/D{}/in{}/x{}/out{}",
                        String::from_utf8_lossy(&s.family()),
                        s.start(),
                        s.duration(),
                        s.blend_in(),
                        s.loops(),
                        s.blend_out()
                    )
                })
                .collect();
            format!(
                "{}[{} end{}]",
                String::from_utf8_lossy(&act.routine()),
                steps.join(" "),
                r.length()
            )
        })
        .collect();
    let reactions: Vec<_> = Reaction::ALL
        .iter()
        .map(|r| {
            let c = states.reaction(*r);
            format!(
                "{r:?}:amp{}/in{}/x{}/out{}",
                c.amplitude(),
                c.blend_in(),
                c.loops(),
                c.blend_out()
            )
        })
        .collect();
    format!(
        "states={} reactions={}",
        routines.join(","),
        reactions.join(",")
    )
}

/// The armory's ranged routines and sounds, for the proof.
fn ranged_summary(character: &AnimatedCharacter) -> String {
    let Some(armory) = character.armory() else {
        return "ranged=-".into();
    };
    let routines: Vec<_> = armory
        .routines()
        .iter()
        .map(|r| {
            let steps = |phase: ShotPhase, steps: &[asset_cache::original_ranged::Step]| {
                let mut parts: Vec<_> = steps
                    .iter()
                    .map(|s| {
                        format!(
                            "{}?@{}/D{}",
                            String::from_utf8_lossy(&s.family()),
                            s.start(),
                            s.duration()
                        )
                    })
                    .collect();
                parts.extend(
                    r.hooks(phase)
                        .iter()
                        .map(|(t, n)| format!("{}@{t}", String::from_utf8_lossy(n))),
                );
                parts.join(" ")
            };
            format!(
                "lc{:02}[{} end{}] ls{:02}[{} end{}]",
                r.class(),
                steps(ShotPhase::Aim, r.aim()),
                r.aim_length(),
                r.class(),
                steps(ShotPhase::Release, r.release()),
                r.release_length()
            )
        })
        .collect();
    let sounds: Vec<_> = armory
        .sounds()
        .iter()
        .map(|s| {
            format!(
                "{}:{}:{}=wave{}",
                s.model().0,
                s.model().1,
                String::from_utf8_lossy(&s.name()),
                s.wave()
            )
        })
        .collect();
    format!("ranged={} sounds={}", routines.join(","), sounds.join(","))
}

fn cache_version(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[8..12].try_into().unwrap())
}

fn armory_summary(character: &AnimatedCharacter) -> Result<String> {
    let armory = character.armory().ok_or("Original body lacks its armory")?;
    let banks: Vec<_> = armory
        .banks()
        .iter()
        .map(|b| {
            let draws: Vec<_> = b
                .draws()
                .iter()
                .map(|(v, d, s)| {
                    format!(
                        "{v}:{}/{}",
                        String::from_utf8_lossy(d),
                        String::from_utf8_lossy(s)
                    )
                })
                .collect();
            format!("{}[{}]", b.class(), draws.join(" "))
        })
        .collect();
    let weapons: Vec<_> = armory
        .weapons()
        .iter()
        .map(|w| {
            let class = w
                .motion_class()
                .map_or("-".into(), |(c, v)| format!("{c}/{v}"));
            format!("{}:{}@{class}", w.slot(), w.model())
        })
        .collect();
    Ok(format!(
        "banks={} weapons={}",
        banks.join(","),
        weapons.join(",")
    ))
}

fn registry_text() -> String {
    let mut text = String::from("FFXI_AVATARS_V3\n");
    for (appearance, key) in COPIED.into_iter().chain(BAKED) {
        text.push_str(&format!(
            "{key}\t{key}.avatar\t{:016x}\t{:016x}\n",
            assembly_for(appearance).expect("closed optional body"),
            motion_identity(appearance)
        ));
    }
    text
}

fn identities(owned: &Path) -> Result<()> {
    for (appearance, key) in BAKED {
        let body = original_avatar::load(owned, appearance)?;
        let (scale, bone, class) = body.original_parameters().ok_or("Not original")?;
        println!(
            "{key} assembly={:016x} clips={:016x} scale={scale} weapon_bone={bone} strike_animation={class} motion={:?}",
            body.identity()?,
            body.original_clip_digest()?,
            body.calibration_identity().map(|v| format!("{v:016x}"))
        );
        println!("{key} {}", armory_summary(&body)?);
    }
    Ok(())
}

fn run(owned: &Path, existing: &Path, output: &Path) -> Result<()> {
    let old = avatar::Registry::read(existing)?;
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut proof = String::from("Combined optional-avatar cache proof v3\nHume female and Elvaan male/female caches copied byte-exact from the fully decoded existing registry.\nTarutaru male/female, Mithra and Galka: pinned source assemblies (unchanged identity) with original-clip presentation: movement clips composed motion*bind with inherited scale, advanced in source ticks; Wave/Bow from the original emote bank (em02/em00); Strike from the unarmed battle bank's first swing (ati0); prop at the right weapon-hand bone (semantic point 127); medium size root scale.\nArmory (cache version 3, outside both identities): the real models of the authored weapon bindings skinned to the free weapon bones and posed by the body's own clips; battle banks by main info byte 3 (stance btl, engaged wlk1/run1, swings ati0-2, draw `in N`/stow `outN` by info byte 4).\nSamples: frames=period*[0,0.19,0.47,0.83]; gestures=None,Wave@0.37,Bow@0.61,Strike@0.73; five locomotion states.\n");
    for (appearance, key) in COPIED {
        let bytes = old.cache_bytes(appearance)?.to_vec();
        proof.push_str(&format!("{key} copied bytes={}\n", bytes.len()));
        files.push((format!("{key}.avatar"), bytes));
    }
    for (appearance, key) in BAKED {
        let source = original_avatar::load(owned, appearance)?;
        let bytes = avatar::encode_for(appearance, &source)?;
        let cached = avatar::decode(&bytes)?;
        let count = parity(appearance, &source, &cached)?;
        if count != 80 {
            return Err("Incomplete exact cache parity samples".into());
        }
        let armed = armed_parity(&source, &cached)?;
        let (scale, bone, class) = source.original_parameters().ok_or("Not original")?;
        proof.push_str(&format!(
            "{key} assembly={:016x} motion={:016x} clips={:016x} scale={scale} weapon_bone={bone} strike_animation={class} bytes={} exact_samples={count} armed_samples={armed} {}\n",
            source.identity()?,
            source.calibration_identity()?,
            source.original_clip_digest()?,
            bytes.len(),
            armory_summary(&source)?
        ));
        files.push((format!("{key}.avatar"), bytes));
    }
    let registry = registry_text();
    files.push(("avatars.registry".into(), registry.into_bytes()));
    files.push(("proof.txt".into(), proof.into_bytes()));
    let allowed = output.parent().ok_or("Missing output parent")?;
    let writer = Output::create(output, allowed, owned)?;
    for (name, bytes) in &files {
        writer.write(name, bytes)?;
    }
    writer.verify()?;
    let path = writer.path().join("avatars.registry");
    avatar::check_metadata(&path)?;
    let published = avatar::Registry::read(&path)?;
    for (appearance, key) in COPIED.into_iter().chain(BAKED) {
        let name = format!("{key}.avatar");
        let expected = &files.iter().find(|(n, _)| *n == name).ok_or("missing")?.1;
        if published.cache_bytes(appearance)? != expected.as_slice() {
            return Err("Published cache bytes differ from the proven artifacts".into());
        }
    }
    println!(
        "PASS optional avatar registry v3={:016x}; 3 byte-exact copies; 4 original-clip bodies with 80 exact samples each plus exact armed samples; output={}",
        published.identity(),
        writer.path().display()
    );
    Ok(())
}

fn registry_text_v4(heads: &[(BodyKey, u64)]) -> String {
    let mut text = registry_text().replacen("FFXI_AVATARS_V3", "FFXI_AVATARS_V4", 1);
    for (body, identity) in heads {
        let key = avatar::heads_key(*body);
        text.push_str(&format!(
            "{key}\t{}.heads\t{identity:016x}\t{:016x}\n",
            key.trim_start_matches("heads-"),
            original_heads::rules_identity()
        ));
    }
    text
}

/// One race's face pairs as the reader spec checks them: parts and vertex
/// counts of models 2f / 2f+1 (equal), and of k / k+8 for comparison.
fn pairing(set: &original_heads::HeadSet) -> Result<String> {
    let counts: Vec<String> = set
        .heads()
        .iter()
        .map(|h| {
            h.parts()
                .iter()
                .map(|p| format!("{}:{}", String::from_utf8_lossy(&p.tag), p.vertices.len()))
                .collect::<Vec<_>>()
                .join("+")
        })
        .collect();
    let mut line = String::new();
    for face in 0..8 {
        let (a, b) = (&set.heads()[2 * face], &set.heads()[2 * face + 1]);
        if counts[2 * face] != counts[2 * face + 1] {
            return Err(format!("{:?} face {} pair differs", set.body(), face + 1).into());
        }
        line.push_str(&format!(
            " F{}=[{}/{} {}]",
            face + 1,
            a.file_id(),
            b.file_id(),
            counts[2 * face]
        ));
    }
    let k8 = (0..8).filter(|k| counts[*k] == counts[k + 8]).count();
    Ok(format!("{line} k/k+8-equal={k8}/8"))
}

fn run_v4(owned: &Path, existing: &Path, output: &Path) -> Result<()> {
    let old = avatar::Registry::read(existing)?;
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut proof = String::from("Combined optional-avatar cache proof v4\nBodies: Hume female and Elvaan male/female copied byte-exact; Tarutaru male/female, Mithra and Galka rebaked from the owned install with the same assembly and motion identities, either byte-identical to the existing caches or differing only in the armory (outside both identities). Armory format 2 (cache version 4) adds ranged models (the authored ranged reward, model 33, skinned to the ranged bone group) and, when a shield is bound, the shield movement part-1 clips (movement + 2); armed Strikes rotate over the bank's swing routines ati0-2. A changed body is checked against the existing cache: bare presentation exact (80 samples), every existing armed case exact, and the new armory exact against its source.\nHeads: per race the face-slot models 0-15 under the client lookup; model = 2*face + hair, hair A = even member (LIKELY); every pair shares parts, vertex and triangle counts; S/M/L root scales equal the skeleton info bytes 10-12. A body only ever swaps the head its implied look names (verified on every registered body and the frozen Hume male heads).\n");
    for (appearance, key) in COPIED {
        let bytes = old.cache_bytes(appearance)?.to_vec();
        proof.push_str(&format!("{key} copied bytes={}\n", bytes.len()));
        files.push((format!("{key}.avatar"), bytes));
    }
    for (appearance, key) in BAKED {
        let source = original_avatar::load(owned, appearance)?;
        let bytes = avatar::encode_for(appearance, &source)?;
        let previous_bytes = old.cache_bytes(appearance)?;
        if bytes == previous_bytes {
            proof.push_str(&format!(
                "{key} rebaked byte-identical bytes={} assembly={:016x}\n",
                bytes.len(),
                source.identity()?
            ));
        } else {
            let cached = avatar::decode(&bytes)?;
            let previous = old.character(appearance)?;
            let version = |b: &[u8]| u32::from_le_bytes(b[8..12].try_into().unwrap());
            if version(&bytes) <= version(previous_bytes) {
                return Err(format!("{key} changed without a cache version bump").into());
            }
            let bare = parity(appearance, &previous, &cached)?;
            let kept = kept_compare(&previous, &cached, &armed_cases(&previous)?)?;
            let armed = armed_parity(&source, &cached)?;
            if bare != 80 {
                return Err("Incomplete exact cache parity samples".into());
            }
            proof.push_str(&format!(
                "{key} rebaked armory-only change cache_version={}->{} bytes={}->{} assembly={:016x} motion={:016x} bare_samples={bare} kept_armed_samples={kept} armed_samples={armed} {}\n",
                version(previous_bytes),
                version(&bytes),
                previous_bytes.len(),
                bytes.len(),
                source.identity()?,
                source.calibration_identity()?,
                armory_summary(&source)?
            ));
        }
        files.push((format!("{key}.avatar"), bytes));
    }
    // The frozen Hume male heads (world-bundle body) are Face 7 hair B / A.
    let hume = AnimatedCharacter::load_hume(owned)?;
    let hume_alternate =
        AnimatedCharacter::load_hume_with_head(owned, asset_cache::character::HumeHead::Alternate)?;
    let mut heads = Vec::new();
    for body in BodyKey::ALL {
        let set = original_heads::HeadSet::load(owned, body)?;
        let bytes = set.encode()?;
        if original_heads::HeadSet::decode(&bytes)? != set {
            return Err("Head cache does not round-trip".into());
        }
        let mut implied = Vec::new();
        for appearance in Appearance::ALL.into_iter().filter(|a| a.body() == body) {
            let look = appearance.implied_look();
            let base = match appearance {
                Appearance::Default => &hume,
                Appearance::Alternate => &hume_alternate,
                _ => &*old.character(appearance)?,
            };
            set.present(base, look, look)?;
            implied.push(format!(
                "{appearance:?}=face{}{}(model {} file {})",
                look.face() + 1,
                ["A", "B"][look.hair() as usize],
                look.face_model(),
                set.head(look).file_id()
            ));
        }
        // An existing v4 registry's heads must be reproduced byte for byte.
        let existing = match old.heads(body) {
            Some(previous) if previous.encode()? != bytes => {
                return Err(format!("{body:?} heads differ from the existing registry").into())
            }
            Some(_) => " existing=byte-identical",
            None => "",
        };
        let identity = world_core::area::fingerprint(&bytes);
        proof.push_str(&format!(
            "{} bytes={} identity={identity:016x} sizes={:?} implied={}{}{existing}\n",
            avatar::heads_key(body),
            bytes.len(),
            body.size_percent(),
            implied.join(","),
            pairing(&set)?
        ));
        let key = avatar::heads_key(body).trim_start_matches("heads-");
        files.push((format!("{key}.heads"), bytes));
        heads.push((body, identity));
    }
    let registry = registry_text_v4(&heads);
    files.push(("avatars.registry".into(), registry.into_bytes()));
    files.push(("proof.txt".into(), proof.into_bytes()));
    let allowed = output.parent().ok_or("Missing output parent")?;
    let writer = Output::create(output, allowed, owned)?;
    for (name, bytes) in &files {
        writer.write(name, bytes)?;
    }
    writer.verify()?;
    let path = writer.path().join("avatars.registry");
    avatar::check_metadata(&path)?;
    let published = avatar::Registry::read(&path)?;
    for (appearance, key) in COPIED.into_iter().chain(BAKED) {
        let name = format!("{key}.avatar");
        let expected = &files.iter().find(|(n, _)| *n == name).ok_or("missing")?.1;
        if published.cache_bytes(appearance)? != expected.as_slice() {
            return Err(format!("{key} published cache differs from the proven artifact").into());
        }
    }
    if published.head_bodies() != BodyKey::ALL.to_vec() {
        return Err("Published registry lacks a race's heads".into());
    }
    println!(
        "PASS optional avatar registry v4={:016x}; 7 bodies (identities unchanged); 8 races x 16 heads; output={}",
        published.identity(),
        writer.path().display()
    );
    Ok(())
}

const PRESENTED: [(Appearance, &str); 4] = [
    (Appearance::Default, "hume-male"),
    (Appearance::HumeFemale, "hume-female"),
    (Appearance::ElvaanMale, "elvaan-male"),
    (Appearance::ElvaanFemale, "elvaan-female"),
];

fn registry_text_v5(heads: &[(BodyKey, u64)], presentations: &[(BodyKey, u64, u64)]) -> String {
    let v4 = registry_text_v4(heads).replacen("FFXI_AVATARS_V4", "FFXI_AVATARS_V5", 1);
    let split = v4.find("heads-").unwrap_or(v4.len());
    let mut text = v4[..split].to_owned();
    for (body, assembly, motion) in presentations {
        let key = avatar::presentation_key(*body).expect("calibrated body");
        text.push_str(&format!(
            "{key}\t{key}.avatar\t{assembly:016x}\t{motion:016x}\n"
        ));
    }
    text.push_str(&v4[split..]);
    text
}

fn run_v6(owned: &Path, existing: &Path, output: &Path) -> Result<()> {
    let old = avatar::Registry::read(existing)?;
    let dir = existing.parent().ok_or("Missing registry directory")?;
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut proof = String::from("Combined optional-avatar cache proof v5 (avatars-v6 path; S3l ranged routines)\nBodies and heads: Hume female, Elvaan male/female and every head cache copied byte-exact from the fully decoded existing registry; Tarutaru male/female, Mithra and Galka rebaked from the owned install (identities unchanged), byte-identical or an armory-only change with a version bump. Assembly, calibration and motion identities, descriptors and capability encodings unchanged.\nS3l ranged routines (third armory format; body cache version 6, presentation version 7): the bound ranged model's class (info byte 14) selects the movement file's lc##/ls## routines (calg/shlg); each clip family plays both parts stretched over its D ticks, the lc hold loops with period D, ls plays once to its nominal end; the ranged bone scale in these clips shows the weapon only during the shot. Op 0x57 hooks resolve through the ranged model file's same-named routine to its SeSep chunk and a pinned owned .spw wave. Shot samples: aim 0/9/26/61/hold+37/hold+400, release 3/41/end-2; idle sheathed, idle engaged, run.\nS3n clip commands (fourth armory format; body cache version 8, presentation version 9): every battle bank caches the op 0x05 D, blend-in (word 6) and blend-out (word 7 bits 0-15) of each draw/stow and swing routine, and each ranged routine its op 0x75 visibility (none for lc06/ls06); clips play in 60 Hz ticks (cycle = 2 x frames / timing).\nS3o body-state routines (fifth armory format; body cache version 10, presentation version 11): the movement file's res0/res2 (rest), dead (death then corpse loop), cast (generic cast start) and ssbk (release) op 0x05 steps (start, D, blend-in, loops, blend-out) with both clip parts, the damg/gurd/pary reaction words, the movement + 3 (k = 0) overlay poses dbi6/dfi6/gdi6, and every battle bank's part-2 companion (k = 0) overlays dbi6/dfi6/gdi6/pyi6; each checked source/cache exact (state_samples).\nS3p standing emotes (sixth armory format; body cache version 12, presentation version 13): each command id's code from the owned standing table (0x103504A8; /bow 1 -> 0, /wave 8 -> 10 checked), file EMOTE[race] + (code >> 3) (Tarutaru female its own banks), routine em0 + (code & 7) with its single op 0x05 clip step (D, blend-in, blend-out) and clip parts 0/1; part 2 not loaded (no default outfit has body byte 9 != 0); each emote sampled source/cache exact at six phases (emote_samples).\nS3q emote sounds (seventh armory format; body cache version 14, presentation version 15): each emote routine's section-1 sound plays (op 0x0a/0x60 by name; op 0x57 hooks through the same file's same-named routine) resolve to the same file's type-0x3D SeSep chunk and a pinned owned .spw wave (se004001-se004007, mono), cached with their routine tick (+name@tick=wave); a name without a SeSep chunk plays nothing. Only /clap and /praise (clp0) have one on the eight bodies; source/cache waves byte-exact.\nS3r routine emotes (eighth armory format; body cache version 16, presentation version 17): /salute (0x7F -> 2 + nation, sl1/sl2/sl3), /dance1-4 (ids 65-68, dc0-dc3), the chair sit/hold/stand (ids 45-47, rx0/rs0/rx2; Tarutaru rh0/rh1), /jobemote (0x7B -> 0x88 + 8(j >> 1) + (j & 1), j = job - 1; WAR MNK WHM BLM RDM THF DRK RNG NIN COR) and /aim (0x7A -> 0xE0 + variant: yu bow, gu gun, na throwing): every op 0x05 step reachable through op 0x03 launches of a unique same-file routine (start, D, blend-in, blend-out, loops), with parts 0/1 from the emote file or else the body's movement file; each sampled source/cache exact at seven phases (emote_samples) and every earlier emote kept exact against the previous cache (kept_emote_samples).\nS3s routine sounds (ninth armory format; body cache version 18, presentation version 19): every routine flattened with the client's folder-scoped name lookup (a launch resolves inside the caller's folder, then its parents; op 0x01's delay counts; a random branch runs only effect launches and continues with its end's delay): numeric op 0x02 generators and ops 0x0a/0xb3 play the scoped SeSep's pinned owned wave at their tick, op 0x1e on a numeric name stops the latest such sound (-stop), op 0x57 hooks are kept by name (/aim lgin@14, played from the bound ranged model's own sound), and the routine length is the latest task end. New routine kinds: every remaining engine job (BRD jba, SMN ms1+ms2, BLU ma1+ma2; PLD BST SAM DRG PUP DNC SCH effect-only: no step, the idle body for the routine length), /bell (0x7C -> 0x68 + note - 6, bel 192, be0N@92), gathering ids 40-42 (def/dig/mow 180 + 16108/16109/16110) and id 39 (rx0/rs0/rx2 crouch, silent). ATRAC3 waves (5051 35168 39162 39170 41004 41005 41014 41035 41057 153001) are not decoded: their cues are left out. Effect generators (props, particles) are not played. Every routine sampled source/cache exact (emote_samples); the previous cache's routines kept exact with equal steps (kept_emote_samples).\nS3t decoded waves (tenth armory format; body cache version 20, presentation version 21): with the external ffmpeg binary present at bake, each ATRAC3 wave's payload is unmasked (per-file mask = first frame XOR the encoder's silent unit), wrapped in RIFF/WAVE (tag 0x0270, 0xC0 bytes per channel per 1024-sample frame), decoded by the tool, checked (duration = header length, <= 1% full scale, RMS below half scale), mixed to mono and stored as a PCM16 .spw image with its source sha256 and the note 'decoded by external tool at bake' (emote_waves id[decoded:sha256]); their cues are kept. The runtime never runs the tool; without it the bake is the S3s one.\nS3u routine effects (eleventh armory format; body cache version 22, presentation version 23): every op 0x02 generator launch of the job and gathering routines (folder-scoped lookup from the launching routine) whose type-5 program is a single mesh particle (kind 0x0B; emitter op 0x11 only; init ops 01/09/0F/16/1E 'D'/27/28/29/2D, updates 0E/15/16/17/1B; ops 24/25/72/91 and updates 12/13/69 not played) referencing a type-0x1F model in the generator's scope is cached as a prop (start tick, particle life, create offset, rotation, scale, op 0x16 colour, bound type-0x19 alpha/scale curves) with the model's single textured group as an alpha-blended unlit effect layer in source coordinates (vertex colour and texel alpha with 0x80 = 1.0) (*name@start/life=model/p<point>m<mode>b<bone>); the generator header's first byte is read as anchor semantic point (high nibble; tools and pom-poms 10/11 = hands, wings and banner 7, toad 0) and mode (low nibble, not interpreted): the prop follows that point of the body's own semantic table (bone, offset, rotation) in the drawn pose, without the root scale. Op 0x29 actor colour drives of the job emotes (~at/D=colour; alpha 0x80 = 1.0, applied as the actor's layer opacity) are cached; op 0xB4 is not (the Ninja's clip already stands the body on the toad); anything at or after the world window is left out. Every other launch is left out (moving, spinning, emitting or sound particles).\nS3v routine particles (twelfth armory format; body cache version 24, presentation version 25): the S3u props are replaced by every resolvable op 0x02 launch of the job and gathering routines (D = word 1 high half; the first alternative of a random branch included; op 0x1e stops after a launch) as a particle schedule (&g<generator>@at/D, !g<generator>@at) over the body's particle set: each type-5 generator (anchor word, caster/target semantic points, emission interval F/R at payload +0x66/+0x64, flags +0x68, create op, emitter/init/update/death op lists with registers, curve and child-generator names resolved folder-scoped to indices) with its visual (type-0x1F model with every group and image, type-0x21 quad set with one flip-book frame per group, or the op 0x3A disc of a kind-0x24 ring; repeat for UV-scrolled ones) and the wave of a kind-0x3D sound particle (41079 newly pinned); morph meshes (kind 0x1D) carry no visual. Played at runtime by the deterministic simulation of original_emote_particle; generators not resolvable (the global quad set hit6 of SMN/BLU tub0/tub1) are left out.\nS3w morph meshes, system quad set and hand-offs (thirteenth armory format; body cache version 26, presentation version 27): a kind-0x1D particle draws its type-0x25 morph mesh (target count low 7 bits of byte 2, position/normal/triangle counts, per-corner 0xAABBGGRR colours doubled and clamped on the CPU and UVs, position and normal index lists; every corner's position per target cached, blended each frame with the particle's weights normalised to sum 1: BLM win , BST mil0); a name the emote file does not hold resolves in the pinned system effect bank ROM/0/0.DAT (520768 bytes, sha256 f10cf891...b952) folder syst/effe (quad set hit6 with header bytes 0/7 = 1, its texture found by the internal name 'hit3    hit31   ': SMN tub0, BLU tub0/tub1); routine op 0x3F (generator A at +0x08, B at +0x10) is cached as a hand-off (>gA>gB@at: COR coi0>coi1@125) replacing every live A particle by one batch of B born at its place (init 0x45); each generator's payload +0x10/+0x14 frame/particle actor-size factors are cached for the anchor word's bits 20-27 size modes (/skF:kP). Particle images of block-compressed textures keep their full-range texel alpha (palette images keep the doubled alpha).\nPresentations (cache version 5 or 7, outside admission): the original-clip presentation of Hume male (over its Default-head assembly from the owned install), Hume female and Elvaan male/female (over their frozen caches' own assemblies): locomotion composed the original way in source ticks, Wave/Bow from the original emote bank (em02/em00), Strike from the unarmed bank's first swing (ati0), prop at the right weapon-hand bone (semantic point 127), medium size root scale, and the armory (bound weapon models on the free weapon bones with their battle banks). Each is checked source/cache exact (80 bare samples plus every armed case).\n");
    for (appearance, key) in COPIED.into_iter().chain(BAKED) {
        let bytes = old.cache_bytes(appearance)?.to_vec();
        if std::fs::read(dir.join(format!("{key}.avatar")))? != bytes {
            return Err(format!("{key} file differs from the proven registry bytes").into());
        }
        if !BAKED.iter().any(|(a, _)| *a == appearance) {
            proof.push_str(&format!("{key} copied bytes={}\n", bytes.len()));
            files.push((format!("{key}.avatar"), bytes));
            continue;
        }
        // Stage S3l: rebaked; kept byte-exact unless the armory changed.
        let source = original_avatar::load(owned, appearance)?;
        let rebaked = avatar::encode_for(appearance, &source)?;
        if rebaked == bytes {
            proof.push_str(&format!(
                "{key} rebaked byte-identical bytes={}\n",
                bytes.len()
            ));
        } else {
            if cache_version(&rebaked) <= cache_version(&bytes) {
                return Err(format!("{key} changed without a cache version bump").into());
            }
            let cached = avatar::decode(&rebaked)?;
            let previous = old.character(appearance)?;
            let ids = (
                assembly_for(appearance).ok_or("Optional body required")?,
                motion_identity(appearance),
            );
            let bare = kept_parity(ids, &previous, &cached)?;
            let kept = kept_compare(&previous, &cached, &armed_cases(&previous)?)?;
            let armed = armed_parity(&source, &cached)?;
            if parity(appearance, &source, &cached)? != 80 {
                return Err("Incomplete exact cache parity samples".into());
            }
            let states = state_parity(&source, &cached)?;
            let emotes = emote_parity(&source, &cached)?;
            let kept_emotes = kept_emotes(&previous, &cached)?;
            proof.push_str(&format!(
                "{key} rebaked armory-only change cache_version={}->{} bytes={}->{} assembly={:016x} motion={:016x} bare_samples={bare} kept_armed_samples={kept} kept_emote_samples={kept_emotes} armed_samples={armed} state_samples={states} emote_samples={emotes} {} {} {} {}\n",
                cache_version(&bytes),
                cache_version(&rebaked),
                bytes.len(),
                rebaked.len(),
                source.identity()?,
                source.calibration_identity()?,
                armory_summary(&source)?,
                ranged_summary(&source),
                state_summary(&source),
                emote_summary(&source)
            ));
        }
        files.push((format!("{key}.avatar"), rebaked));
    }
    let mut presentations = Vec::new();
    for (appearance, key) in PRESENTED {
        let body = appearance.body();
        let base = if appearance.is_legacy() {
            std::sync::Arc::new(AnimatedCharacter::load_hume(owned)?)
        } else {
            old.character(appearance)?
        };
        let source = asset_cache::original_presentation::load(owned, body, &base)?;
        let bytes = avatar::encode_presentation(body, &source)?;
        let (decoded, cached) = avatar::decode_presentation(&bytes)?;
        if decoded != body {
            return Err("Presentation body mismatch".into());
        }
        let expected = (
            world_core::appearance::presentation_assembly(body).ok_or("No assembly")?,
            world_core::appearance::presentation_identity(body),
        );
        let bare = exact_parity(expected, &source, &cached)?;
        if bare != 80 {
            return Err("Incomplete exact presentation parity samples".into());
        }
        let armed = armed_parity(&source, &cached)?;
        let states = state_parity(&source, &cached)?;
        let emotes = emote_parity(&source, &cached)?;
        let (scale, bone, class) = source.original_parameters().ok_or("Not original")?;
        let name = avatar::presentation_key(body).ok_or("Not calibrated")?;
        // Stage S3l: an existing presentation is kept byte-exact, or the
        // change bumps its version and keeps every existing case exact.
        let existing = match old.presentation_bytes(body) {
            Some(previous) if previous == bytes.as_slice() => " existing=byte-identical".into(),
            Some(previous_bytes) => {
                if cache_version(&bytes) <= cache_version(previous_bytes) {
                    return Err(format!("{name} changed without a cache version bump").into());
                }
                let previous = old.presentation(body).ok_or("Existing presentation")?;
                let kept_bare = kept_parity(expected, &previous, &cached)?;
                let kept = kept_compare(&previous, &cached, &armed_cases(&previous)?)?;
                let kept_emotes = kept_emotes(&previous, &cached)?;
                format!(
                    " existing=armory-only-change cache_version={}->{} bytes={}->{} kept_bare_samples={kept_bare} kept_armed_samples={kept} kept_emote_samples={kept_emotes}",
                    cache_version(previous_bytes),
                    cache_version(&bytes),
                    previous_bytes.len(),
                    bytes.len()
                )
            }
            None => String::new(),
        };
        proof.push_str(&format!(
            "{name} over {key} assembly={:016x} motion={:016x} clips={:016x} scale={scale} weapon_bone={bone} strike_animation={class} bytes={} exact_samples={bare} armed_samples={armed} state_samples={states} emote_samples={emotes} {} {} {} {}{existing}\n",
            expected.0,
            expected.1,
            source.original_clip_digest()?,
            bytes.len(),
            armory_summary(&source)?,
            ranged_summary(&source),
            state_summary(&source),
            emote_summary(&source)
        ));
        files.push((format!("{name}.avatar"), bytes));
        presentations.push((body, expected.0, expected.1));
    }
    let mut heads = Vec::new();
    for body in BodyKey::ALL {
        let key = avatar::heads_key(body).trim_start_matches("heads-");
        let bytes = std::fs::read(dir.join(format!("{key}.heads")))?;
        let set = old
            .heads(body)
            .ok_or("Existing registry lacks a race's heads")?;
        if set.encode()? != bytes {
            return Err(format!("{key} heads file differs from the proven registry").into());
        }
        let identity = world_core::area::fingerprint(&bytes);
        proof.push_str(&format!(
            "heads-{key} copied bytes={} identity={identity:016x}\n",
            bytes.len()
        ));
        files.push((format!("{key}.heads"), bytes));
        heads.push((body, identity));
    }
    let registry = registry_text_v5(&heads, &presentations);
    files.push(("avatars.registry".into(), registry.into_bytes()));
    files.push(("proof.txt".into(), proof.into_bytes()));
    let allowed = output.parent().ok_or("Missing output parent")?;
    let writer = Output::create(output, allowed, owned)?;
    for (name, bytes) in &files {
        writer.write(name, bytes)?;
    }
    writer.verify()?;
    let path = writer.path().join("avatars.registry");
    avatar::check_metadata(&path)?;
    let published = avatar::Registry::read(&path)?;
    for (appearance, key) in COPIED.into_iter().chain(BAKED) {
        let name = format!("{key}.avatar");
        let expected = &files.iter().find(|(n, _)| *n == name).ok_or("missing")?.1;
        if published.cache_bytes(appearance)? != expected.as_slice() {
            return Err(format!("{key} published cache differs from the proven artifact").into());
        }
    }
    for (body, _, _) in &presentations {
        let name = format!("{}.avatar", avatar::presentation_key(*body).unwrap());
        let expected = &files.iter().find(|(n, _)| *n == name).ok_or("missing")?.1;
        if published.presentation_bytes(*body) != Some(expected.as_slice()) {
            return Err(format!("{name} published presentation differs").into());
        }
    }
    if published.head_bodies() != BodyKey::ALL.to_vec() {
        return Err("Published registry lacks a race's heads".into());
    }
    println!(
        "PASS optional avatar registry v5={:016x}; 3 frozen bodies and 8 head sets byte-exact; 4 original-clip bodies and 4 presentations proven; output={}",
        published.identity(),
        writer.path().display()
    );
    Ok(())
}

/// Gate S4a: the original-clip character each body's wardrobe dresses.
fn wardrobe_base(
    old: &avatar::Registry,
    body: BodyKey,
) -> Result<std::sync::Arc<AnimatedCharacter>> {
    if let Some(p) = old.presentation(body) {
        return Ok(p);
    }
    let appearance = BAKED
        .iter()
        .map(|(a, _)| *a)
        .find(|a| a.body() == body)
        .ok_or("No original-clip body")?;
    Ok(old.character(appearance)?)
}

fn registry_text_v6(existing: &str, wardrobes: &[(BodyKey, u64)]) -> Result<String> {
    // A version-6 registry is rebased: its wardrobe rows are replaced.
    let rest = match existing.strip_prefix("FFXI_AVATARS_V6\n") {
        Some(rest) => rest
            .lines()
            .filter(|l| !l.starts_with("wardrobe-"))
            .map(|l| format!("{l}\n"))
            .collect(),
        None => existing
            .strip_prefix("FFXI_AVATARS_V5\n")
            .ok_or("Existing registry must be version 5 or 6")?
            .to_owned(),
    };
    let mut text = format!("FFXI_AVATARS_V6\n{rest}");
    for (body, identity) in wardrobes {
        let key = avatar::wardrobe_key(*body);
        let file = key.trim_start_matches("wardrobe-");
        text.push_str(&format!(
            "{key}\t{file}.wardrobe\t{identity:016x}\t{:016x}\n",
            asset_cache::original_outfit::rules_identity()
        ));
    }
    Ok(text)
}

fn run_wardrobe(owned: &Path, existing: &Path, output: &Path) -> Result<()> {
    use asset_cache::original_outfit::{Outfit, Wardrobe};
    let text = String::from_utf8(std::fs::read(existing)?)?;
    // Gate S4c: rebaking from a version-6 registry keeps its bodies,
    // presentations and heads (fully proven) and replaces its wardrobes,
    // which are bound to the earlier item table.
    let old = if text.starts_with("FFXI_AVATARS_V6\n") {
        avatar::Registry::read_without_wardrobes(existing)?
    } else {
        avatar::Registry::read(existing)?
    };
    let dir = existing.parent().ok_or("Missing registry directory")?;
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut proof = String::from("Gate S4a/S4c wardrobe caches (registry version 6)\nEvery body, presentation and head cache copied byte-exact from the fully decoded existing registry. One wardrobe per body: the owned model files the engine's authored item -> model table (world-core content/wardrobe/item-models.tsv) names for the body (model 0 of every armor slot, every table model, the review alternates), pinned by the closed manifest original_outfit_sources.tsv, and the models of the gear outside that table (the pieces monsters drop among it), found through the install's own gear tables, stored unchanged and decoded on use; the battle banks of weapon classes the body's armory lacks, the shield movement clips and the ranged routines of new classes with their hook sounds. Proofs: canonical decode/re-encode, the bare outfit keeps the body's parts exactly, every armor model dresses the body (composed surface/mesh agree), every weapon joins the armory.\n");
    for (appearance, key) in COPIED.into_iter().chain(BAKED) {
        let bytes = old.cache_bytes(appearance)?.to_vec();
        if std::fs::read(dir.join(format!("{key}.avatar")))? != bytes {
            return Err(format!("{key} file differs from the proven registry bytes").into());
        }
        proof.push_str(&format!("{key} copied bytes={}\n", bytes.len()));
        files.push((format!("{key}.avatar"), bytes));
    }
    for (body, _) in PRESENTED.iter().map(|(a, k)| (a.body(), k)) {
        let name = avatar::presentation_key(body).ok_or("Not calibrated")?;
        let bytes = old
            .presentation_bytes(body)
            .ok_or("Existing registry lacks a presentation")?
            .to_vec();
        if std::fs::read(dir.join(format!("{name}.avatar")))? != bytes {
            return Err(format!("{name} file differs from the proven registry bytes").into());
        }
        proof.push_str(&format!("{name} copied bytes={}\n", bytes.len()));
        files.push((format!("{name}.avatar"), bytes));
    }
    for body in BodyKey::ALL {
        let key = avatar::heads_key(body).trim_start_matches("heads-");
        let bytes = std::fs::read(dir.join(format!("{key}.heads")))?;
        let set = old
            .heads(body)
            .ok_or("Existing registry lacks a race's heads")?;
        if set.encode()? != bytes {
            return Err(format!("{key} heads file differs from the proven registry").into());
        }
        proof.push_str(&format!("heads-{key} copied bytes={}\n", bytes.len()));
        files.push((format!("{key}.heads"), bytes));
    }
    let mut wardrobes = Vec::new();
    for body in BodyKey::ALL {
        let base = wardrobe_base(&old, body)?;
        let wardrobe = Wardrobe::bake(owned, body, &base)?;
        let bytes = wardrobe.encode()?;
        let decoded = Wardrobe::decode(&bytes, base.bone_count())?;
        if decoded.encode()? != bytes {
            return Err("Wardrobe round trip differs".into());
        }
        let bare = decoded.dress(&base, &Outfit::default())?;
        if bare.surface()? != base.surface()?
            || bare.mesh(Locomotion::Idle, 0.)? != base.mesh(Locomotion::Idle, 0.)?
        {
            return Err("Bare outfit changes the body".into());
        }
        let mut dressed = 0;
        for (slot, model) in decoded.models() {
            if slot > 5 || model == 0 {
                continue;
            }
            let mut outfit = Outfit::default();
            outfit.armor[usize::from(slot) - 1] = model;
            decoded.dress(&base, &outfit)?;
            dressed += 1;
        }
        let key = avatar::wardrobe_key(body);
        let identity = world_core::area::fingerprint(&bytes);
        proof.push_str(&format!(
            "{key} bytes={} sources={} gear_models={} source_bytes={} base_slots={:?} banks_added={:?} ranged_added={:?} armor_models_dressed={dressed} weapons_joined={} identity={identity:016x}\n",
            bytes.len(),
            decoded.models().len(),
            decoded.gear_models(),
            decoded.source_bytes(),
            decoded.base_slots(),
            decoded.bank_classes(),
            decoded.ranged_classes(),
            decoded.models().iter().filter(|(s, _)| *s >= 6).count(),
        ));
        files.push((
            format!("{}.wardrobe", key.trim_start_matches("wardrobe-")),
            bytes,
        ));
        wardrobes.push((body, identity));
    }
    let registry = registry_text_v6(&text, &wardrobes)?;
    files.push(("avatars.registry".into(), registry.into_bytes()));
    files.push(("proof.txt".into(), proof.into_bytes()));
    let allowed = output.parent().ok_or("Missing output parent")?;
    let writer = Output::create(output, allowed, owned)?;
    for (name, bytes) in &files {
        writer.write(name, bytes)?;
    }
    writer.verify()?;
    let path = writer.path().join("avatars.registry");
    avatar::check_metadata(&path)?;
    let published = avatar::Registry::read(&path)?;
    for (appearance, _) in COPIED.into_iter().chain(BAKED) {
        if published.cache_bytes(appearance)? != old.cache_bytes(appearance)? {
            return Err("Published body cache differs".into());
        }
    }
    if published.wardrobe_bodies() != BodyKey::ALL.to_vec() {
        return Err("Published registry lacks a body's wardrobe".into());
    }
    println!(
        "PASS avatar registry v6={:016x}; bodies, presentations and heads byte-exact; 8 wardrobes proven; output={}",
        published.identity(),
        writer.path().display()
    );
    Ok(())
}

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1).peekable();
    if args.peek().is_some_and(|a| a == "--identities") {
        args.next();
        let owned = PathBuf::from(args.next().ok_or(USAGE)?);
        return identities(&owned);
    }
    if args.peek().is_some_and(|a| a == "--wardrobe-sources") {
        args.next();
        let owned = PathBuf::from(args.next().ok_or(USAGE)?);
        print!("{}", asset_cache::original_outfit::source_manifest(&owned)?);
        return Ok(());
    }
    // Every bake below decodes the ATRAC3 emote waves with the external tool
    // (Stage S3t); a missing decoder would silently bake the older S3s bodies.
    asset_cache::external_decode::require_ffmpeg()?;
    if args.peek().is_some_and(|a| a == "--wardrobe") {
        args.next();
        let (owned, existing, output) = arguments(args)?;
        return run_wardrobe(&owned, &existing, &output);
    }
    if args.peek().is_some_and(|a| a == "--v6") {
        args.next();
        let (owned, existing, output) = arguments(args)?;
        return run_v6(&owned, &existing, &output);
    }
    if args.peek().is_some_and(|a| a == "--v4") {
        args.next();
        let (owned, existing, output) = arguments(args)?;
        return run_v4(&owned, &existing, &output);
    }
    let (owned, existing, output) = arguments(args)?;
    run(&owned, &existing, &output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_baker_arguments_and_registry_are_closed() {
        let parse = |args: &[&str]| arguments(args.iter().map(|s| OsString::from(*s)));
        assert!(parse(&["/owned", "/cache/avatars.registry", "/out/new"]).is_ok());
        for args in [
            &[][..],
            &["/owned", "/registry"][..],
            &["owned", "/registry", "/out"][..],
            &["/owned", "/registry", "/out", "extra"][..],
        ] {
            assert!(parse(args).is_err());
        }
        let text = registry_text();
        assert!(text.starts_with("FFXI_AVATARS_V3\nhume-female\thume-female.avatar\t7d70a0043a0ccf8b\t9f735a55a4aa90d3\n"));
        assert_eq!(text.lines().count(), 8);
        let v4 = registry_text_v4(&BodyKey::ALL.map(|b| (b, b as u64)));
        assert!(v4.starts_with("FFXI_AVATARS_V4\nhume-female\t"));
        assert_eq!(v4.lines().count(), 16);
        assert!(v4.contains("\nheads-galka\tgalka.heads\t0000000000000008\t"));
        let v5 = registry_text_v5(
            &BodyKey::ALL.map(|b| (b, b as u64)),
            &[(BodyKey::HumeMale, 1, 2), (BodyKey::ElvaanFemale, 3, 4)],
        );
        assert!(v5.starts_with("FFXI_AVATARS_V5\nhume-female\t"));
        assert_eq!(v5.lines().count(), 18);
        assert!(v5.contains("\ngalka\tgalka.avatar\t5c69ed06946494df\tc89ec4d841534c6b\noriginal-hume-male\toriginal-hume-male.avatar\t0000000000000001\t0000000000000002\noriginal-elvaan-female\t"));
        assert!(v5.contains("\t0000000000000004\nheads-hume-male\t"));
    }
}
