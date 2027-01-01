//! Candidate-only admission checks for future player White-cast restoration.
//! This does not publish a simulation or mint a fresh actor-life identity.
use asset_cache::action_effects::{Cache, CastFamily};
use world_core::WorldSelection;
use world_host::{identity::Profile, presentation::Capsule, save::Snapshot};

/// Metadata to be framed alongside, but never inside, authoritative gameplay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Candidate {
    pub profile: u64,
    pub world: WorldSelection,
    pub area_identity: u64,
    pub tick: u64,
    pub gameplay_digest: u64,
    pub revision: u64,
    pub rig: u64,
    pub action_cache: u64,
    pub spell: u16,
    pub start: u64,
    pub free: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Facts {
    profile: u64,
    world: WorldSelection,
    area_identity: u64,
    tick: u64,
    gameplay_digest: u64,
    revision: u64,
    rig: u64,
    action_cache: u64,
    spell: u16,
    start: u64,
    free: bool,
    white: bool,
    self_target: bool,
    alive: bool,
}
/// A match is not permission to rebind: saved gameplay lacks a persistent
/// renderer lifetime generation and the component/cursors are not joined.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PendingLifeProof;
const CURSOR_MAGIC: &[u8; 8] = b"CASTCUR1";
const CURSOR_BYTES: usize = 52;
const PACKAGE_MAGIC: &[u8; 8] = b"CASTPK01";
const MAX_TRACKS: usize = 16;

/// Renderer-side cursors only. Scheduler tasks are pre-evaluated; these are
/// consumed event counts plus the particle simulation's next service tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Cursor {
    pub simulation_tick: u32,
    pub next_sound: u16,
    pub next_reaction: u16,
}

pub(super) fn encode_candidate(candidate: Candidate, cursor: Cursor) -> Result<Vec<u8>, String> {
    if candidate.profile == 0
        || candidate.rig == 0
        || candidate.action_cache == 0
        || candidate.start > candidate.tick
        || candidate.tick - candidate.start >= u64::from(u32::MAX)
        || u64::from(cursor.simulation_tick) != candidate.tick - candidate.start + 1
    {
        return Err("invalid cast cursor identity or clock".into());
    }
    let mut bytes = Vec::with_capacity(CURSOR_BYTES);
    bytes.extend(CURSOR_MAGIC);
    for n in [
        candidate.profile,
        candidate.rig,
        candidate.action_cache,
        candidate.start,
    ] {
        bytes.extend(n.to_le_bytes());
    }
    bytes.extend(candidate.spell.to_le_bytes());
    bytes.push(u8::from(candidate.free));
    bytes.push(0);
    bytes.extend(cursor.simulation_tick.to_le_bytes());
    bytes.extend(cursor.next_sound.to_le_bytes());
    bytes.extend(cursor.next_reaction.to_le_bytes());
    Ok(bytes)
}

/// Frame every selected track together under one aggregate bound. Track order
/// is the selected program's evaluation order; no partial package is valid.
pub(super) fn encode_package(cursor: &[u8], tracks: &[(u64, Vec<u8>)]) -> Result<Vec<u8>, String> {
    if cursor.len() != CURSOR_BYTES
        || &cursor[..8] != CURSOR_MAGIC
        || tracks.is_empty()
        || tracks.len() > MAX_TRACKS
    {
        return Err("invalid cast track package header".into());
    }
    let mut size = 8usize + CURSOR_BYTES + 4;
    for (binding, track) in tracks {
        if *binding == 0 {
            return Err("missing cast track binding".into());
        }
        if track.is_empty() {
            return Err("empty cast track".into());
        }
        size = size
            .checked_add(12)
            .and_then(|n| n.checked_add(track.len()))
            .ok_or("cast package length overflow")?;
    }
    if size > crate::presentation_checkpoint::MAX_CAST_CANDIDATE {
        return Err("cast track package exceeds aggregate bound".into());
    }
    let mut out = Vec::with_capacity(size);
    out.extend(PACKAGE_MAGIC);
    out.extend(cursor);
    out.extend((tracks.len() as u16).to_le_bytes());
    out.extend([0; 2]);
    for (binding, track) in tracks {
        out.extend(binding.to_le_bytes());
        out.extend((track.len() as u32).to_le_bytes());
        out.extend(track);
    }
    Ok(out)
}
type TrackPayload<'a> = (u64, &'a [u8]);
type DecodedPackage<'a> = (&'a [u8], Vec<TrackPayload<'a>>);

fn decode_package(bytes: &[u8]) -> Result<DecodedPackage<'_>, String> {
    let header = 8 + CURSOR_BYTES + 4;
    if bytes.len() < header
        || bytes.len() > crate::presentation_checkpoint::MAX_CAST_CANDIDATE
        || &bytes[..8] != PACKAGE_MAGIC
        || &bytes[8..16] != CURSOR_MAGIC
        || bytes[header - 2..header] != [0; 2]
    {
        return Err("invalid cast track package framing".into());
    }
    let count = usize::from(u16::from_le_bytes(
        bytes[header - 4..header - 2].try_into().unwrap(),
    ));
    if count == 0 || count > MAX_TRACKS {
        return Err("invalid cast track count".into());
    }
    let mut at = header;
    let mut tracks = Vec::with_capacity(count);
    for _ in 0..count {
        let end = at.checked_add(8).ok_or("cast track binding overflow")?;
        let binding = u64::from_le_bytes(
            bytes
                .get(at..end)
                .ok_or("truncated cast track binding")?
                .try_into()
                .unwrap(),
        );
        if binding == 0 {
            return Err("missing cast track binding".into());
        }
        at = end;
        let end = at.checked_add(4).ok_or("cast track length overflow")?;
        let length = u32::from_le_bytes(
            bytes
                .get(at..end)
                .ok_or("truncated cast track length")?
                .try_into()
                .unwrap(),
        ) as usize;
        if length == 0 {
            return Err("empty cast track".into());
        }
        at = end;
        let end = at.checked_add(length).ok_or("cast track extent overflow")?;
        tracks.push((binding, bytes.get(at..end).ok_or("truncated cast track")?));
        at = end;
    }
    if at != bytes.len() {
        return Err("trailing cast package bytes".into());
    }
    Ok((&bytes[8..8 + CURSOR_BYTES], tracks))
}
fn track_binding(
    index: usize,
    track: &asset_cache::action_effects::scheduler::Track,
) -> Result<u64, String> {
    use asset_cache::original_emote_particle::ActionOp;
    if track.target != 0
        || track.commands.len() > 4096
        || track.commands.windows(2).any(|w| w[0].at > w[1].at)
    {
        return Err("unsupported cast track command stream".into());
    }
    let mut bytes = Vec::with_capacity(16 + track.commands.len() * 7);
    bytes.extend((index as u32).to_le_bytes());
    bytes.push(u8::from(track.swapped));
    bytes.extend((track.commands.len() as u32).to_le_bytes());
    for command in &track.commands {
        bytes.extend(command.at.to_le_bytes());
        let (kind, generator, duration) = match command.op {
            ActionOp::Launch {
                generator,
                duration,
            } => (0u8, generator, duration),
            ActionOp::SoftStop(generator) => (1, generator, 0),
            ActionOp::HardStop(generator) => (2, generator, 0),
        };
        bytes.push(kind);
        bytes.extend(generator.to_le_bytes());
        bytes.extend(duration.to_le_bytes());
    }
    let fingerprint = world_core::area::fingerprint(&bytes);
    if fingerprint == 0 {
        return Err("invalid cast track binding".into());
    }
    Ok(fingerprint)
}

/// Validate the exact candidate bytes carried by a host capsule and the
/// pre-evaluated cue schedules. Success remains unresolved life proof, never
/// permission to attach or play anything.
pub(super) struct Admission<'a> {
    pub capsule: &'a Capsule,
    pub snapshot: &'a Snapshot,
    pub revision: u64,
    pub profile: &'a Profile,
    pub rig: u64,
    pub cache: &'a Cache,
    pub sounds: &'a [u16],
    pub reactions: &'a [u16],
}
/// Production-path candidate validation: cue times come only from the
/// selected cache entry evaluated with the live cast context.
pub(super) struct OwnedAdmission<'a> {
    pub capsule: &'a Capsule,
    pub snapshot: &'a Snapshot,
    pub revision: u64,
    pub profile: &'a Profile,
    pub rig: u64,
    pub owned: &'a super::owned::Owned,
    pub poses: &'a [super::owned::ActorPose],
}
pub(super) fn admit_owned_record(
    input: OwnedAdmission<'_>,
) -> Result<(PendingLifeProof, Cursor), String> {
    input.capsule.validate(input.snapshot, input.revision)?;
    let cast = input
        .snapshot
        .real_magic
        .cast()
        .ok_or("no active player cast")?;
    let start = input
        .snapshot
        .clock
        .ticks()
        .checked_sub(u64::from(cast.elapsed))
        .ok_or("invalid cast clock")?;
    let (sounds, reactions) = input.owned.white_cast_candidate_cues(start, input.poses)?;
    admit_record(Admission {
        capsule: input.capsule,
        snapshot: input.snapshot,
        revision: input.revision,
        profile: input.profile,
        rig: input.rig,
        cache: input.owned.candidate_cache(),
        sounds: &sounds,
        reactions: &reactions,
    })
}
/// Validate a complete capsule-carried package and drop all decoded track
/// candidates on return. No simulation is ever attached to a live actor.
pub(super) fn admit_owned_package(
    input: OwnedAdmission<'_>,
) -> Result<(PendingLifeProof, Cursor, usize), String> {
    input.capsule.validate(input.snapshot, input.revision)?;
    let package = crate::presentation_checkpoint::decode(input.capsule.payload())?
        .cast_candidate
        .ok_or("no cast track package")?;
    let (cursor_bytes, tracks) = decode_package(package)?;
    let cast = input
        .snapshot
        .real_magic
        .cast()
        .ok_or("no active player cast")?;
    let start = input
        .snapshot
        .clock
        .ticks()
        .checked_sub(u64::from(cast.elapsed))
        .ok_or("invalid cast clock")?;
    let (entry, evaluation) = input
        .owned
        .white_cast_candidate_program(start, input.poses)?;
    if !within_window(
        input.snapshot.clock.ticks() - start,
        input.owned.candidate_cache().entries[entry].window,
    ) {
        return Err("cast candidate exceeds its live presentation window".into());
    }
    if evaluation.tracks.len() != tracks.len()
        || evaluation.tracks.len() > MAX_TRACKS
        || evaluation.tracks.iter().any(|track| track.target != 0)
    {
        return Err("cast track census differs from selected program".into());
    }
    let payload = crate::presentation_checkpoint::encode_with_cast(None, &[], cursor_bytes)?;
    let cursor_capsule = Capsule::new(input.snapshot, input.revision, payload)?;
    let sounds: Vec<_> = evaluation.sounds.iter().map(|s| s.at).collect();
    let reactions: Vec<_> = evaluation.reactions.iter().map(|r| r.at).collect();
    let (proof, cursor) = admit_record(Admission {
        capsule: &cursor_capsule,
        snapshot: input.snapshot,
        revision: input.revision,
        profile: input.profile,
        rig: input.rig,
        cache: input.owned.candidate_cache(),
        sounds: &sounds,
        reactions: &reactions,
    })?;
    let expected_scope = asset_cache::original_emote_particle::ActorScope {
        source: Some(0),
        target: Some(0),
        local: Some(0),
    };
    for (index, (binding, bytes)) in tracks.iter().enumerate() {
        if *binding != track_binding(index, &evaluation.tracks[index])? {
            return Err("cast track binding differs from selected program".into());
        }
        let decoded = asset_cache::original_emote_particle::cast_checkpoint::decode(
            bytes,
            input.owned.candidate_cache(),
            entry,
        )?;
        if decoded.simulation.tick() != cursor.simulation_tick
            || decoded.simulation.actor_scope() != Some(expected_scope)
        {
            return Err("cast track clock or actor scope differs from its owner".into());
        }
    }
    Ok((proof, cursor, tracks.len()))
}
fn within_window(age: u64, window: u16) -> bool {
    age < u64::from(window)
}
fn valid_cursor(times: &[u16], cursor: u16, age: u64) -> bool {
    times.len() <= 4096
        && times.windows(2).all(|w| w[0] <= w[1])
        && times.partition_point(|t| u64::from(*t) <= age) == usize::from(cursor)
}
pub(super) fn admit_record(input: Admission<'_>) -> Result<(PendingLifeProof, Cursor), String> {
    input.capsule.validate(input.snapshot, input.revision)?;
    let envelope = crate::presentation_checkpoint::decode(input.capsule.payload())?;
    let bytes = envelope.cast_candidate.ok_or("no cast cursor candidate")?;
    if bytes.len() != CURSOR_BYTES || &bytes[..8] != CURSOR_MAGIC || bytes[43] != 0 || bytes[42] > 1
    {
        return Err("invalid cast cursor framing".into());
    }
    let u64_at = |i| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
    let candidate = Candidate {
        profile: u64_at(8),
        rig: u64_at(16),
        action_cache: u64_at(24),
        start: u64_at(32),
        spell: u16::from_le_bytes(bytes[40..42].try_into().unwrap()),
        free: bytes[42] != 0,
        world: input.capsule.selection(),
        area_identity: input.capsule.area_identity(),
        tick: input.capsule.tick(),
        gameplay_digest: input.capsule.gameplay_digest(),
        revision: input.capsule.revision(),
    };
    let cursor = Cursor {
        simulation_tick: u32::from_le_bytes(bytes[44..48].try_into().unwrap()),
        next_sound: u16::from_le_bytes(bytes[48..50].try_into().unwrap()),
        next_reaction: u16::from_le_bytes(bytes[50..52].try_into().unwrap()),
    };
    if encode_candidate(candidate, cursor)? != bytes {
        return Err("noncanonical cast cursor".into());
    }
    let proof = check_candidate(
        candidate,
        input.capsule,
        input.snapshot,
        input.revision,
        input.profile,
        input.rig,
        input.cache,
    )?;
    let age = candidate.tick - candidate.start;
    if !valid_cursor(input.sounds, cursor.next_sound, age)
        || !valid_cursor(input.reactions, cursor.next_reaction, age)
    {
        return Err("cast event cursor differs from evaluated schedule".into());
    }
    Ok((proof, cursor))
}
fn compare(candidate: Candidate, observed: Facts) -> Result<PendingLifeProof, String> {
    if !observed.alive
        || !observed.white
        || !observed.self_target
        || [
            candidate.profile,
            candidate.area_identity,
            candidate.rig,
            candidate.action_cache,
        ]
        .contains(&0)
        || candidate.profile != observed.profile
        || candidate.world != observed.world
        || candidate.area_identity != observed.area_identity
        || candidate.tick != observed.tick
        || candidate.gameplay_digest != observed.gameplay_digest
        || candidate.revision != observed.revision
        || candidate.rig != observed.rig
        || candidate.action_cache != observed.action_cache
        || candidate.spell != observed.spell
        || candidate.start != observed.start
        || candidate.free != observed.free
        || candidate.start > candidate.tick
    {
        return Err(
            "cast presentation candidate does not match active player/self-target White cast"
                .into(),
        );
    }
    Ok(PendingLifeProof)
}
/// Check the actual host capsule, authoritative gameplay and immutable selected
/// profile. `rig` must come from the loaded player's verified rig identity;
/// successful comparison still returns only an unresolved life-proof marker.
pub(super) fn check_candidate(
    candidate: Candidate,
    capsule: &Capsule,
    snapshot: &Snapshot,
    revision: u64,
    profile: &Profile,
    rig: u64,
    cache: &Cache,
) -> Result<PendingLifeProof, String> {
    capsule.validate(snapshot, revision)?;
    snapshot.validate_profile(profile)?;
    let cast = snapshot.real_magic.cast().ok_or("no active player cast")?;
    let tick = snapshot.clock.ticks();
    let start = tick
        .checked_sub(u64::from(cast.elapsed))
        .ok_or("invalid player cast clock")?;
    let cache_digest = world_core::area::fingerprint(&cache.encode()?);
    compare(
        candidate,
        Facts {
            profile: profile.identity(),
            world: snapshot.world_selection()?,
            area_identity: snapshot.area_identity,
            tick,
            gameplay_digest: capsule.gameplay_digest(),
            revision,
            rig,
            action_cache: cache_digest,
            spell: cast.spell as u16,
            start,
            free: cast.free,
            white: CastFamily::spell(cast.spell as u16) == Some(CastFamily::White),
            self_target: cast.friendly() && cast.target.is_none() && cast.friend.is_none(),
            alive: snapshot.health.hp > 0,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pair() -> (Candidate, Facts) {
        let c = Candidate {
            profile: 1,
            world: WorldSelection::ordinary(2),
            area_identity: 3,
            tick: 100,
            gameplay_digest: 4,
            revision: 5,
            rig: 6,
            action_cache: 7,
            spell: 8,
            start: 90,
            free: false,
        };
        let f = Facts {
            profile: c.profile,
            world: c.world,
            area_identity: c.area_identity,
            tick: c.tick,
            gameplay_digest: c.gameplay_digest,
            revision: c.revision,
            rig: c.rig,
            action_cache: c.action_cache,
            spell: c.spell,
            start: c.start,
            free: c.free,
            white: true,
            self_target: true,
            alive: true,
        };
        (c, f)
    }
    #[test]
    fn candidate_requires_matching_frozen_character_world_resources_and_cast() {
        let (c, f) = pair();
        assert_eq!(compare(c, f), Ok(PendingLifeProof));
        macro_rules! mismatch {
            ($field:ident, $value:expr) => {{
                let mut bad = f;
                bad.$field = $value;
                assert!(compare(c, bad).is_err(), stringify!($field));
            }};
        }
        mismatch!(profile, 9);
        mismatch!(world, WorldSelection::ordinary(9));
        mismatch!(area_identity, 9);
        mismatch!(tick, 101);
        mismatch!(gameplay_digest, 9);
        mismatch!(revision, 6);
        mismatch!(rig, 9);
        mismatch!(action_cache, 9);
        mismatch!(spell, 9);
        mismatch!(start, 91);
        mismatch!(free, true);
        mismatch!(white, false);
        mismatch!(self_target, false);
        mismatch!(alive, false);
        let mut invalid = c;
        invalid.rig = 0;
        assert!(compare(invalid, f).is_err());
        let mut invalid = c;
        invalid.start = 101;
        assert!(compare(invalid, f).is_err());
    }
    #[test]
    fn cast_track_package_bounds_and_framing_are_all_or_nothing() {
        assert!(within_window(3599, 3600));
        assert!(!within_window(3600, 3600));
        assert!(!within_window(0, 0));
        let (candidate, _) = pair();
        let cursor = Cursor {
            simulation_tick: 11,
            next_sound: 0,
            next_reaction: 0,
        };
        let record = encode_candidate(candidate, cursor).unwrap();
        let tracks = vec![(1, vec![4, 5]), (2, vec![6])];
        let bytes = encode_package(&record, &tracks).unwrap();
        let (decoded, blobs) = decode_package(&bytes).unwrap();
        assert_eq!(decoded, record);
        assert_eq!(blobs, vec![(1, &[4, 5][..]), (2, &[6][..])]);
        for end in 0..bytes.len() {
            assert!(decode_package(&bytes[..end]).is_err());
        }
        let mut trailing = bytes.clone();
        trailing.push(0);
        assert!(decode_package(&trailing).is_err());
        let mut bad = bytes;
        bad[8 + CURSOR_BYTES] = (MAX_TRACKS + 1) as u8;
        assert!(decode_package(&bad).is_err());
        assert!(encode_package(
            &record,
            &[(
                1,
                vec![0; crate::presentation_checkpoint::MAX_CAST_CANDIDATE]
            )]
        )
        .is_err());
    }
    #[test]
    fn host_capsule_revision_is_checked_before_any_cast_candidate() {
        use engine::mesh::{MeshData, MeshVertex};
        let terrain = MeshData {
            vertices: [
                [-30., 0., -30.],
                [30., 0., -30.],
                [30., 0., 30.],
                [-30., 0., 30.],
            ]
            .into_iter()
            .map(|p| MeshVertex::new(p, [0., 1., 0.], [1.; 3]))
            .collect(),
            indices: vec![0, 2, 1, 0, 3, 2],
        };
        let play = crate::play::PlayState::new(&terrain).unwrap();
        let snapshot = play.snapshot(42);
        let capsule = Capsule::new(&snapshot, 5, vec![1]).unwrap();
        let profile = Profile::new("Castproof".into()).unwrap();
        let (candidate, _) = pair();
        let cache = Cache::default();
        let error =
            check_candidate(candidate, &capsule, &snapshot, 6, &profile, 6, &cache).unwrap_err();
        assert!(error.contains("capsule"));
        let error =
            check_candidate(candidate, &capsule, &snapshot, 5, &profile, 6, &cache).unwrap_err();
        assert!(error.contains("no active player cast"));
    }
    #[test]
    fn host_cast_cursor_payload_roundtrips_but_inactive_cast_cannot_admit() {
        use engine::mesh::{MeshData, MeshVertex};
        let terrain = MeshData {
            vertices: [
                [-30., 0., -30.],
                [30., 0., -30.],
                [30., 0., 30.],
                [-30., 0., 30.],
            ]
            .into_iter()
            .map(|p| MeshVertex::new(p, [0., 1., 0.], [1.; 3]))
            .collect(),
            indices: vec![0, 2, 1, 0, 3, 2],
        };
        let snapshot = crate::play::PlayState::new(&terrain).unwrap().snapshot(42);
        let profile = Profile::new("Castproof".into()).unwrap();
        let cache = Cache::default();
        let base = Capsule::new(&snapshot, 0, vec![1]).unwrap();
        let candidate = Candidate {
            profile: profile.identity(),
            world: base.selection(),
            area_identity: base.area_identity(),
            tick: base.tick(),
            gameplay_digest: base.gameplay_digest(),
            revision: 0,
            rig: 7,
            action_cache: world_core::area::fingerprint(&cache.encode().unwrap()),
            spell: 1,
            start: base.tick(),
            free: false,
        };
        let cursor = Cursor {
            simulation_tick: 1,
            next_sound: 1,
            next_reaction: 0,
        };
        let record = encode_candidate(candidate, cursor).unwrap();
        let payload =
            crate::presentation_checkpoint::encode_with_cast(Some(b"weather"), &[], &record)
                .unwrap();
        let capsule = Capsule::new(&snapshot, 0, payload).unwrap();
        let bundle = world_host::presentation::SavedBundle {
            gameplay: snapshot.clone(),
            presentation: Some(capsule),
        };
        let root = std::env::temp_dir().join(format!(
            "cast-cursor-host-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let store = world_host::save::SaveStore::new(&root, snapshot.zone);
        store.write_bundle(&bundle).unwrap();
        let restored = store.read_bundle().unwrap();
        assert_eq!(restored, bundle);
        let restored_capsule = restored.presentation.as_ref().unwrap();
        assert_eq!(
            crate::presentation_checkpoint::decode(restored_capsule.payload())
                .unwrap()
                .cast_candidate,
            Some(record.as_slice())
        );
        let admission = |revision| Admission {
            capsule: restored_capsule,
            snapshot: &restored.gameplay,
            revision,
            profile: &profile,
            rig: 7,
            cache: &cache,
            sounds: &[0, 1],
            reactions: &[],
        };
        assert!(admit_record(admission(1)).unwrap_err().contains("capsule"));
        assert!(admit_record(admission(0))
            .unwrap_err()
            .contains("no active player cast"));
        assert!(valid_cursor(&[0, 0, 1], 2, 0));
        assert!(!valid_cursor(&[0, 0, 1], 1, 0));
        assert!(!valid_cursor(&[1, 0], 1, 0));
        assert!(!valid_cursor(&vec![0; 4097], 0, 0));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn host_active_cure_cursor_disk_admission_is_only_pending_life_proof() {
        use engine::mesh::{MeshData, MeshVertex};
        use world_core::authority::{Command, Request};
        use world_core::jobs::{Career, Job, SpellId};
        use world_core::spellbook::Spell;
        let terrain = MeshData {
            vertices: [
                [-30., 0., -30.],
                [30., 0., -30.],
                [30., 0., 30.],
                [-30., 0., 30.],
            ]
            .into_iter()
            .map(|p| MeshVertex::new(p, [0., 1., 0.], [1.; 3]))
            .collect(),
            indices: vec![0, 2, 1, 0, 3, 2],
        };
        // Controlled area and capability setup; the paid Cure is a host request.
        let area = std::sync::Arc::new(
            world_core::area::Definition::new_with_spawn(
                world_core::area::Binding {
                    scene: 42,
                    area_ordinal: 1,
                    entity_slot: 1,
                    entity_source: 2,
                    area_source: 3,
                },
                vec![],
                glam::Vec3::ZERO,
            )
            .unwrap(),
        );
        let (collision, center) = viewer::scene_authority::world(&terrain).unwrap();
        let mut host =
            world_core::authority::Authority::new_area(collision, center, 42, area).unwrap();
        let mut setup = host.checkpoint();
        setup.career = Career::start_real_cast(Job::WhiteMage).unwrap();
        setup
            .career
            .learn(
                SpellId::new(1).unwrap(),
                world_core::job_content::real_spell_rules().unwrap(),
            )
            .unwrap();
        let caps = world_core::authority::checkpoint_resource_caps(&setup);
        setup.magic.mana = caps.mp;
        setup.health.hp = caps.hp / 2;
        host.restore(setup).unwrap();
        assert!(host
            .request(Request {
                sequence: host.next_sequence(),
                command: Command::CastReal(Spell::Cure)
            })
            .unwrap());
        let snapshot = crate::play::PlayState::snapshot_authority_fixture(host, 42).unwrap();
        snapshot.validate().unwrap();
        let profile = Profile::new("Castproof".into()).unwrap();
        let cache = Cache::default();
        let base = Capsule::new(&snapshot, 0, vec![1]).unwrap();
        let candidate = Candidate {
            profile: profile.identity(),
            world: base.selection(),
            area_identity: base.area_identity(),
            tick: base.tick(),
            gameplay_digest: base.gameplay_digest(),
            revision: 0,
            rig: 7,
            action_cache: world_core::area::fingerprint(&cache.encode().unwrap()),
            spell: Spell::Cure as u16,
            start: base.tick(),
            free: false,
        };
        let cursor = Cursor {
            simulation_tick: 1,
            next_sound: 1,
            next_reaction: 0,
        };
        let record = encode_candidate(candidate, cursor).unwrap();
        let payload = crate::presentation_checkpoint::encode_with_cast(None, &[], &record).unwrap();
        let bundle = world_host::presentation::SavedBundle {
            gameplay: snapshot.clone(),
            presentation: Some(Capsule::new(&snapshot, 0, payload).unwrap()),
        };
        let root = std::env::temp_dir().join(format!(
            "cast-cursor-active-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let store = world_host::save::SaveStore::new(&root, snapshot.zone);
        store.write_bundle(&bundle).unwrap();
        let restored = store.read_bundle().unwrap();
        assert_eq!(restored, bundle);
        let capsule = restored.presentation.as_ref().unwrap();
        let admission = |rig, sounds: &'static [u16]| Admission {
            capsule,
            snapshot: &restored.gameplay,
            revision: 0,
            profile: &profile,
            rig,
            cache: &cache,
            sounds,
            reactions: &[],
        };
        assert_eq!(
            admit_record(admission(7, &[0, 1])).unwrap(),
            (PendingLifeProof, cursor)
        );
        assert!(admit_record(admission(8, &[0, 1])).is_err());
        assert!(admit_record(admission(7, &[0, 0])).is_err());
        if std::env::var_os("FFXI_ACTION_EFFECTS").is_some() {
            use super::super::owned::{ActorId, ActorPose, Owned};
            use asset_cache::original_emote_particle as px;
            let mut owned = Owned::load().unwrap();
            let bones = vec![glam::Mat4::IDENTITY; 256];
            let poses = vec![ActorPose {
                semantics: None,
                body_points: None,
                authored_stone_ordinary: false,
                reaction_state: None,
                reaction_control_holds: None,
                head_model: None,
                ranged: Default::default(),
                id: ActorId::Player,
                race: 1,
                world: glam::Mat4::IDENTITY,
                bones: bones.clone(),
                size: 1.,
                generation: 1,
            }];
            owned.reconcile_lives(&poses);
            let (entry_index, program) = owned
                .white_cast_candidate_program(base.tick(), &poses)
                .unwrap();
            let entry = &owned.candidate_cache().entries[entry_index];
            let source = px::Pose {
                world: glam::Mat4::IDENTITY,
                bones: &bones,
                size: 1.,
                light: None,
                ground: None,
            };
            let mut tracks = Vec::new();
            for (i, track) in program.tracks.iter().enumerate() {
                assert_eq!(track.target, 0);
                let mut simulation = px::Simulation::new(base.tick() ^ ((i as u64) << 32));
                simulation.set_actor_scope(Some(px::ActorScope {
                    source: Some(0),
                    target: Some(0),
                    local: Some(0),
                }));
                simulation
                    .advance_actions_between_points(
                        &entry.particles,
                        &track.commands,
                        1,
                        &source,
                        &source,
                        &entry.points,
                        &entry.points,
                    )
                    .unwrap();
                simulation.drain_haptic_requests();
                for sound in simulation.drain_sound_events() {
                    if let px::SoundEvent::Start { particle, .. } = sound {
                        simulation.finish_sound_particle(particle);
                    }
                }
                simulation.drain_sounds();
                tracks.push((
                    track_binding(i, track).unwrap(),
                    px::cast_checkpoint::encode(
                        &simulation,
                        owned.candidate_cache(),
                        entry_index,
                        &source,
                    )
                    .unwrap(),
                ));
            }
            let owned_cursor = Cursor {
                simulation_tick: 1,
                next_sound: program.sounds.iter().filter(|s| s.at == 0).count() as u16,
                next_reaction: program.reactions.iter().filter(|r| r.at == 0).count() as u16,
            };
            let mut owned_candidate = candidate;
            owned_candidate.action_cache =
                world_core::area::fingerprint(&owned.candidate_cache().encode().unwrap());
            let owned_record = encode_candidate(owned_candidate, owned_cursor).unwrap();
            let package = encode_package(&owned_record, &tracks).unwrap();
            let packed =
                crate::presentation_checkpoint::encode_with_cast(None, &[], &package).unwrap();
            let bundle = world_host::presentation::SavedBundle {
                gameplay: snapshot.clone(),
                presentation: Some(Capsule::new(&snapshot, 0, packed).unwrap()),
            };
            store.write_bundle(&bundle).unwrap();
            let cold = store.read_bundle().unwrap();
            macro_rules! input {
                ($capsule:expr) => {
                    OwnedAdmission {
                        capsule: $capsule,
                        snapshot: &cold.gameplay,
                        revision: 0,
                        profile: &profile,
                        rig: 7,
                        owned: &owned,
                        poses: &poses,
                    }
                };
            }
            assert_eq!(
                admit_owned_package(input!(cold.presentation.as_ref().unwrap())).unwrap(),
                (PendingLifeProof, owned_cursor, tracks.len())
            );
            let mut truncated = package.clone();
            truncated.pop();
            assert!(decode_package(&truncated).is_err());
            let oversized = vec![(
                1,
                vec![0; crate::presentation_checkpoint::MAX_CAST_CANDIDATE],
            )];
            assert!(encode_package(&owned_record, &oversized).is_err());
            assert!(encode_package(&owned_record, &vec![(1, vec![1]); MAX_TRACKS + 1]).is_err());
            let mut wrong_tick = tracks.clone();
            // A canonical track from another service tick is rejected even if
            // the encompassing host capsule is otherwise valid.
            let mut zero = px::Simulation::new(0);
            zero.set_actor_scope(Some(px::ActorScope {
                source: Some(0),
                target: Some(0),
                local: Some(0),
            }));
            zero.advance_actions_between_points(
                &entry.particles,
                &program.tracks[0].commands,
                2,
                &source,
                &source,
                &entry.points,
                &entry.points,
            )
            .unwrap();
            zero.drain_haptic_requests();
            for sound in zero.drain_sound_events() {
                if let px::SoundEvent::Start { particle, .. } = sound {
                    zero.finish_sound_particle(particle);
                }
            }
            zero.drain_sounds();
            wrong_tick[0].1 =
                px::cast_checkpoint::encode(&zero, owned.candidate_cache(), entry_index, &source)
                    .unwrap();
            let invalid = encode_package(&owned_record, &wrong_tick).unwrap();
            let invalid =
                crate::presentation_checkpoint::encode_with_cast(None, &[], &invalid).unwrap();
            let invalid = Capsule::new(&snapshot, 0, invalid).unwrap();
            assert!(admit_owned_package(input!(&invalid)).is_err());
            macro_rules! rejects_tracks {
                ($value:expr) => {{
                    let bytes = encode_package(&owned_record, &$value).unwrap();
                    let bytes = crate::presentation_checkpoint::encode_with_cast(None, &[], &bytes)
                        .unwrap();
                    let capsule = Capsule::new(&snapshot, 0, bytes).unwrap();
                    assert!(admit_owned_package(input!(&capsule)).is_err());
                }};
            }
            let mut wrong_binding = tracks.clone();
            wrong_binding[0].0 = if wrong_binding[0].0 == 1 {
                2
            } else {
                wrong_binding[0].0 ^ 1
            };
            rejects_tracks!(wrong_binding);
            let mut corrupted = tracks.clone();
            corrupted[0].1[0] ^= 1;
            rejects_tracks!(corrupted);
            let mut wrong_scope = tracks.clone();
            let mut foreign = px::Simulation::new(0);
            foreign.set_actor_scope(Some(px::ActorScope {
                source: Some(123),
                target: Some(0),
                local: Some(0),
            }));
            foreign
                .advance_actions_between_points(
                    &entry.particles,
                    &program.tracks[0].commands,
                    1,
                    &source,
                    &source,
                    &entry.points,
                    &entry.points,
                )
                .unwrap();
            foreign.drain_haptic_requests();
            for sound in foreign.drain_sound_events() {
                if let px::SoundEvent::Start { particle, .. } = sound {
                    foreign.finish_sound_particle(particle);
                }
            }
            foreign.drain_sounds();
            wrong_scope[0].1 = px::cast_checkpoint::encode(
                &foreign,
                owned.candidate_cache(),
                entry_index,
                &source,
            )
            .unwrap();
            rejects_tracks!(wrong_scope);
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
