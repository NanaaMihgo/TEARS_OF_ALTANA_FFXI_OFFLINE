//! re714: the body clips that owned action programs ask their actor to play
//! (op 0x05 "play clip family", SPEC-motion-blend §2.1), per race, from the
//! owned files a PC has loaded while the action runs (SPEC-pc-bodies §4.1).
//!
//! - A job-ability bank's `main` names `cm0?` then `cm1?` (and for some
//!   banks `mw?`, `mb?`, `mi?`, `rx0?`, the ranged `yu`/`gu` families); the
//!   bank names the clip and the body supplies it (SPEC-job-ability-fx §2):
//!   the clips are in the race's movement file (MOVE parts 0 and 1), with
//!   the battle file's part 1 (BATTLE[race] + main class: the weapon held)
//!   while engaged.
//! - A weapon skill's per-race bank carries its own clips (`b10?`, `b12?`,
//!   `b02?` …) next to its `main`.
//! - The client searches every loaded motion resource for the tag and the
//!   first found wins; the priority between resources is not recovered
//!   (SPEC-pc-bodies §7). Engine order, per part: the action's own file,
//!   then (engaged) the battle file of the main class, then (part 1) the
//!   movement part-1 file (MOVE+1, or MOVE+2 with a shield), then MOVE.
//! - Parts 0 (legs) and 1 (upper body and weapon bones) are kept; part 2
//!   (garments) is not, as for every other original-clip routine here (the
//!   packaged outfits have no garment bones driven).
//! - Spells (category 4) are left out: their cast start/loop and their
//!   `ss??` release are the cast motions' (`original_cast`,
//!   `FFXI_CAST_MOTIONS`), which the body already plays from the world's
//!   casting state.
//! - re720: monster TP moves (category 11, keyed as race 1) are left out of
//!   the bake: their op 0x05 clips are the monster's own (the monster skill
//!   motions, `FFXI_MONSTER_SKILL_MOTIONS`), bound to its family skeleton,
//!   never a PC race's.
//!
//! The cache (`FFXIACMO`) is private; it holds only owned clip records.
use crate::{action_effects, original_cast, original_states};
use formats::{
    ftable::FileTables,
    motion::Motion,
    pc_tables::{self, LookRace, MotionCategory},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::Path,
};
use world_core::area::fingerprint;

type Result<T> = std::result::Result<T, String>;

const MAGIC: &[u8; 8] = b"FFXIACMO";
const VERSION: u32 = 1;
// re784: 128 MiB (was 64): the clips of every retail weapon-skill bank.
// re791: 192 MiB: the 28 banks of the skill 290-357 weapon skills.
// The dances', wards' and effusions' own clips: 256 MiB.
pub const MAX_BYTES: usize = 256 * 1024 * 1024;
/// Battle-bank classes searched (the owned bank's slot count).
const BATTLE_CLASSES: u16 = 128;
/// Part slots kept (0 legs, 1 upper body and weapon bones).
pub const PARTS: [u8; 2] = *b"01";
fn rules() -> u64 {
    fingerprint(
        b"engine-action-motions-v1:op05-families:own-file,battle-class-part1,move-part1,move:parts01:no-spells",
    )
}

/// Every race's action clips.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActionMotions {
    pub races: Vec<RaceMotions>,
}

/// One race's clips, by the resource that supplies them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RaceMotions {
    pub race: u8,
    /// Bones of the race's skeleton; every clip fits it.
    pub bones: u16,
    /// The op 0x05 families the baked programs request (sorted).
    pub families: Vec<[u8; 3]>,
    /// MOVE (skeleton file): parts 0 and 1.
    pub movement: Vec<Motion>,
    /// Part 1 of MOVE+1 (no shield) and MOVE+2 (shield).
    pub plain: Vec<Motion>,
    pub shield: Vec<Motion>,
    /// BATTLE[race] + class: (class, index into `battle_sets`), sorted by
    /// class. Most classes share one file's content, kept once.
    pub battle: Vec<(u8, u16)>,
    pub battle_sets: Vec<Vec<Motion>>,
    /// An action's own effect file: (file id, clips), sorted by id.
    pub files: Vec<(u32, Vec<Motion>)>,
}

/// Where a body's action clip lookup stands: the action file, the main
/// class while engaged, and whether a shield is carried.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lookup {
    pub file: u32,
    pub engaged_class: Option<u8>,
    pub shield: bool,
}

fn find(clips: &[Motion], tag: [u8; 4]) -> Option<&Motion> {
    clips.iter().find(|c| c.tag == tag)
}

impl RaceMotions {
    pub fn race(&self) -> Option<LookRace> {
        LookRace::ALL.into_iter().find(|r| *r as u8 == self.race)
    }
    /// One part of a family under the engine search order.
    pub fn part(&self, lookup: Lookup, family: [u8; 3], part: u8) -> Option<&Motion> {
        let tag = [family[0], family[1], family[2], part];
        let own = self
            .files
            .iter()
            .find(|(id, _)| *id == lookup.file)
            .and_then(|(_, clips)| find(clips, tag));
        let battle = || {
            let class = lookup.engaged_class?;
            let (_, set) = self.battle.iter().find(|(c, _)| *c == class)?;
            find(self.battle_sets.get(usize::from(*set))?, tag)
        };
        let part1 = || {
            (part == b'1')
                .then(|| {
                    find(
                        if lookup.shield {
                            &self.shield
                        } else {
                            &self.plain
                        },
                        tag,
                    )
                })
                .flatten()
        };
        own.or_else(battle)
            .or_else(part1)
            .or_else(|| find(&self.movement, tag))
    }
    /// Parts 0 and 1 of a family; `None` unless both are found.
    pub fn parts(&self, lookup: Lookup, family: [u8; 3]) -> Option<[&Motion; 2]> {
        Some([
            self.part(lookup, family, PARTS[0])?,
            self.part(lookup, family, PARTS[1])?,
        ])
    }
}

impl ActionMotions {
    pub fn race(&self, race: LookRace) -> Option<&RaceMotions> {
        self.races.iter().find(|r| r.race == race as u8)
    }
}

/// Whether an action entry's op 0x05 requests are the action-motion
/// consumer's: every owned action category except spells (category 4),
/// whose casting body motion is the cast motions'.
pub fn presents(category: u8) -> bool {
    category != 4
        && category != action_effects::CAST_CATEGORY
        && category < action_effects::ACTOR_CATEGORY
}

/// re720: whether a cache entry's PC-body clips are baked here: the
/// categories [`presents`] except monster TP moves, whose clips are the
/// monster skill motions' (so a combined actions cache bakes the same PC
/// clips as one without monster moves).
pub fn baked(category: u8) -> bool {
    presents(category) && category != world_core::monster_skills::CATEGORY
}

/// The op 0x05 tags a cache entry's programs request (any program).
pub fn requested(entry: &action_effects::Entry) -> BTreeSet<[u8; 4]> {
    let mut out = BTreeSet::new();
    if let Some(set) = &entry.program {
        for p in &set.programs {
            for i in &p.commands {
                if let Some((tag, ..)) = action_effects::scheduler::MotionRequest::decode(i) {
                    out.insert(tag);
                }
            }
        }
    }
    out
}

fn read_file(root: &Path, files: &FileTables, id: u32) -> Option<Vec<u8>> {
    let path = root.join(files.resolve(id as usize)?.relative_path());
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(64 << 20)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(bytes)
}

/// The clips of `bytes` whose family is in `families` and part in `parts`,
/// fitted to `bones` (no source offsets kept). A duplicate tag is refused.
fn pick(
    bytes: &[u8],
    families: &BTreeSet<[u8; 3]>,
    parts: &[u8],
    bones: usize,
) -> Result<Vec<Motion>> {
    let mut out: BTreeMap<[u8; 4], Motion> = BTreeMap::new();
    for clip in formats::motion::collect(bytes).map_err(|e| e.to_string())? {
        let family = [clip.tag[0], clip.tag[1], clip.tag[2]];
        if !families.contains(&family) || !parts.contains(&clip.tag[3]) {
            continue;
        }
        crate::original_armory::valid_clip(&clip, bones)?;
        let clip = Motion {
            record_offset: 0,
            header_word: 0,
            ..clip
        };
        if out.insert(clip.tag, clip).is_some() {
            return Err("Duplicate original action clip tag".into());
        }
    }
    Ok(out.into_values().collect())
}

/// Bake every race's clips for the op 0x05 requests of `cache`'s entries
/// that [`baked`] (each entry's own file, the movement and battle
/// files). Returns the motions and a report of every requested family that
/// does not resolve sheathed (both parts) for a race.
pub fn bake(root: &Path, cache: &action_effects::Cache) -> Result<(ActionMotions, Vec<String>)> {
    let dll = crate::original_body::read_client(root).map(|(dll, _)| dll)?;
    let movement = pc_tables::motion_table(&dll, MotionCategory::Movement)
        .map_err(|e| e.to_string())?
        .bases;
    let battle = pc_tables::motion_bank(&dll, MotionCategory::Battle).map_err(|e| e.to_string())?;
    let files = FileTables::open(root).map_err(|e| e.to_string())?;
    let mut out = ActionMotions::default();
    let mut report = Vec::new();
    for race in LookRace::ALL {
        let entries: Vec<_> = cache
            .entries
            .iter()
            .filter(|e| e.key.race == race as u8 && baked(e.key.category))
            .collect();
        let mut families = BTreeSet::new();
        let mut by_file: BTreeMap<u32, BTreeSet<[u8; 3]>> = BTreeMap::new();
        // An ability kept once (for race 1) asks every race's body: the
        // movement files' clips, a dance's or ward's own file of the race.
        for e in cache.entries.iter().filter(|e| {
            e.key.race == 1
                && race as u8 != 1
                && e.key.category != world_core::monster_skills::CATEGORY
                && action_effects::shared_by_races(e.key.category)
        }) {
            let file = e.motion_file(race as u8);
            for tag in requested(e) {
                let family = [tag[0], tag[1], tag[2]];
                families.insert(family);
                if file != e.slot {
                    by_file.entry(file).or_default().insert(family);
                }
            }
        }
        for e in &entries {
            for tag in requested(e) {
                let family = [tag[0], tag[1], tag[2]];
                families.insert(family);
                by_file.entry(e.slot).or_default().insert(family);
            }
        }
        let base = u32::from(movement[race as usize - 1]);
        let skeleton_file = read_file(root, &files, base).ok_or("Unowned movement file")?;
        let bones = formats::skeleton::collect(&skeleton_file)
            .map_err(|e| e.to_string())?
            .first()
            .ok_or("Movement file lacks a skeleton")?
            .bones
            .len();
        let mut motions = RaceMotions {
            race: race as u8,
            bones: u16::try_from(bones).map_err(|_| "Skeleton too large")?,
            families: families.iter().copied().collect(),
            movement: pick(&skeleton_file, &families, &PARTS, bones)?,
            ..Default::default()
        };
        for (offset, slot) in [(1, &mut motions.plain), (2, &mut motions.shield)] {
            let bytes =
                read_file(root, &files, base + offset).ok_or("Unowned movement part file")?;
            *slot = pick(&bytes, &families, b"1", bones)?;
        }
        for class in 0..BATTLE_CLASSES {
            let id = battle.resources(race, class).map_err(|e| e.to_string())?[0];
            let Some(bytes) = read_file(root, &files, u32::from(id)) else {
                continue;
            };
            let Ok(clips) = pick(&bytes, &families, &PARTS, bones) else {
                continue;
            };
            if clips.is_empty() {
                continue;
            }
            let set = match motions.battle_sets.iter().position(|s| *s == clips) {
                Some(set) => set,
                None => {
                    motions.battle_sets.push(clips);
                    motions.battle_sets.len() - 1
                }
            };
            motions.battle.push((class as u8, set as u16));
        }
        for (id, wanted) in &by_file {
            let bytes = read_file(root, &files, *id).ok_or("Unowned action file")?;
            let clips = pick(&bytes, wanted, &PARTS, bones)?;
            if !clips.is_empty() {
                motions.files.push((*id, clips));
            }
        }
        for (id, wanted) in &by_file {
            for family in wanted {
                let lookup = |engaged_class| Lookup {
                    file: *id,
                    engaged_class,
                    shield: false,
                };
                let engaged = motions
                    .battle
                    .iter()
                    .any(|(class, _)| motions.parts(lookup(Some(*class)), *family).is_some());
                if motions.parts(lookup(None), *family).is_none() && !engaged {
                    report.push(format!(
                        "race {race:?} file {id}: family {} has no parts 0/1",
                        String::from_utf8_lossy(family)
                    ));
                }
            }
        }
        out.races.push(motions);
    }
    out.validate()?;
    Ok((out, report))
}

impl ActionMotions {
    fn validate(&self) -> Result<()> {
        let sorted = |clips: &[Motion]| clips.windows(2).all(|p| p[0].tag < p[1].tag);
        for r in &self.races {
            r.race().ok_or("Unknown action motion race")?;
            let all: Vec<&Vec<Motion>> = [&r.movement, &r.plain, &r.shield]
                .into_iter()
                .chain(&r.battle_sets)
                .chain(r.files.iter().map(|(_, c)| c))
                .collect();
            for clips in all {
                if !sorted(clips) {
                    return Err("Unsorted action motion clips".into());
                }
                for clip in clips.iter() {
                    crate::original_armory::valid_clip(clip, usize::from(r.bones))?;
                    if !PARTS.contains(&clip.tag[3])
                        || !r
                            .families
                            .contains(&[clip.tag[0], clip.tag[1], clip.tag[2]])
                    {
                        return Err("Action motion clip outside its families".into());
                    }
                }
            }
            if r.battle.windows(2).any(|p| p[0].0 >= p[1].0)
                || r.battle
                    .iter()
                    .any(|(_, set)| usize::from(*set) >= r.battle_sets.len())
                || r.files.windows(2).any(|p| p[0].0 >= p[1].0)
                || r.families.windows(2).any(|p| p[0] >= p[1])
            {
                return Err("Unsorted action motion resources".into());
            }
        }
        if self.races.windows(2).any(|p| p[0].race >= p[1].race) {
            return Err("Unsorted action motion races".into());
        }
        Ok(())
    }
    pub fn encode(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let mut w = original_cast::W(Vec::new());
        w.0.extend(MAGIC);
        w.u32(VERSION);
        w.0.extend(rules().to_le_bytes());
        w.u32(self.races.len() as u32);
        let clips = |w: &mut original_cast::W, clips: &[Motion]| {
            w.u32(clips.len() as u32);
            for c in clips {
                w.clip(c);
            }
        };
        for r in &self.races {
            w.u8(r.race);
            w.u16(r.bones);
            w.u32(r.families.len() as u32);
            for f in &r.families {
                w.0.extend(f);
            }
            clips(&mut w, &r.movement);
            clips(&mut w, &r.plain);
            clips(&mut w, &r.shield);
            w.u32(r.battle_sets.len() as u32);
            for c in &r.battle_sets {
                clips(&mut w, c);
            }
            w.u32(r.battle.len() as u32);
            for (class, set) in &r.battle {
                w.u8(*class);
                w.u16(*set);
            }
            w.u32(r.files.len() as u32);
            for (id, c) in &r.files {
                w.u32(*id);
                clips(&mut w, c);
            }
        }
        let sum = fingerprint(&w.0);
        w.0.extend(sum.to_le_bytes());
        if w.0.len() > MAX_BYTES {
            return Err("Action motion cache exceeds its bound".into());
        }
        Ok(w.0)
    }
    pub fn decode(b: &[u8]) -> Result<Self> {
        let bad = || "Invalid action motion cache header/rules/checksum.".to_string();
        if b.len() > MAX_BYTES || b.len() < 32 {
            return Err(bad());
        }
        let (body, sum) = b.split_at(b.len() - 8);
        if fingerprint(body).to_le_bytes() != sum {
            return Err(bad());
        }
        let mut r = original_cast::R(body, 0);
        if r.take(8)? != MAGIC || r.u32()? != VERSION || r.take(8)? != rules().to_le_bytes() {
            return Err(bad());
        }
        fn clips(r: &mut original_cast::R<'_>) -> Result<Vec<Motion>> {
            let n = r.count(4096)?;
            (0..n).map(|_| r.clip()).collect()
        }
        let n = r.count(8)?;
        let mut races = Vec::with_capacity(n);
        for _ in 0..n {
            let race = r.u8()?;
            let bones = r.u16()?;
            let count = r.count(4096)?;
            let families = (0..count)
                .map(|_| Ok(r.take(3)?.try_into().unwrap()))
                .collect::<Result<_>>()?;
            let movement = clips(&mut r)?;
            let plain = clips(&mut r)?;
            let shield = clips(&mut r)?;
            let count = r.count(u32::from(BATTLE_CLASSES))?;
            let battle_sets = (0..count)
                .map(|_| clips(&mut r))
                .collect::<Result<Vec<_>>>()?;
            let count = r.count(u32::from(BATTLE_CLASSES))?;
            let mut battle = Vec::with_capacity(count);
            for _ in 0..count {
                battle.push((r.u8()?, r.u16()?));
            }
            let count = r.count(4096)?;
            let mut files = Vec::with_capacity(count);
            for _ in 0..count {
                let id = r.u32()?;
                files.push((id, clips(&mut r)?));
            }
            races.push(RaceMotions {
                race,
                bones,
                families,
                movement,
                plain,
                shield,
                battle,
                battle_sets,
                files,
            });
        }
        if r.1 != body.len() {
            return Err(bad());
        }
        let out = Self { races };
        out.validate().map_err(|_| bad())?;
        Ok(out)
    }
}

pub fn read(path: &Path) -> Result<ActionMotions> {
    let mut b = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("Open action motion cache: {e}"))?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    ActionMotions::decode(&b)
}

pub fn write(path: &Path, motions: &ActionMotions) -> Result<()> {
    crate::area::write_payload(path, &motions.encode()?)
}

/// A clip that loops forever plays until its actor's next clip replaces it:
/// give it as many loops as reach that one (`requests` in the order they are
/// due). One that nothing follows is left as it is.
pub fn loop_until_next(requests: &mut [action_effects::scheduler::MotionRequest]) {
    for n in 0..requests.len() {
        let r = requests[n];
        if r.loops != 0 || r.duration == 0 {
            continue;
        }
        if let Some(next) = requests[n + 1..].iter().find(|m| m.actor == r.actor) {
            let loops = (next.at - r.at).div_ceil(r.duration);
            requests[n].loops = loops.clamp(1, u16::from(u8::MAX)) as u8;
        }
    }
}

/// One clip family request as the body plays it: the step of
/// `original_states` (start 0) for its D, blend words and loops.
pub fn step(request: &action_effects::scheduler::MotionRequest) -> Option<original_states::Step> {
    (request.duration > 0 && request.half == 0).then(|| original_states::Step {
        family: request.family(),
        start: 0,
        duration: request.duration,
        blend_in: request.blend_in,
        blend_out: request.blend_out,
        loops: request.loops,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::original_states::tests::clip;

    #[test]
    fn a_forever_clip_loops_until_the_next_one() {
        let clip = |at, actor, duration, loops| action_effects::scheduler::MotionRequest {
            at,
            actor,
            life: None,
            swapped: false,
            program: *b"mot0",
            resource: 0,
            tag: *b"b31?",
            duration,
            blend_in: 0,
            blend_out: 0,
            loops,
            half: 0,
        };
        let mut r = [
            clip(0, 0, 40, 1),
            clip(40, 0, 3, 0),
            clip(41, 7, 20, 1),
            clip(50, 0, 2, 0),
        ];
        loop_until_next(&mut r);
        assert_eq!(r.map(|m| m.loops), [1, 4, 1, 0]);
    }

    fn sample() -> ActionMotions {
        let c = |tag: &[u8; 4]| clip(*tag, 3, 30.);
        ActionMotions {
            races: vec![RaceMotions {
                race: LookRace::HumeMale as u8,
                bones: 8,
                families: vec![*b"b10", *b"cm0"],
                movement: vec![c(b"cm00"), c(b"cm01")],
                plain: vec![],
                shield: vec![],
                battle: vec![(3, 0)],
                battle_sets: vec![vec![c(b"cm01")]],
                files: vec![(33259, vec![c(b"b100"), c(b"b101")])],
            }],
        }
    }

    #[test]
    fn lookup_takes_the_action_file_then_battle_then_movement() {
        let mut set = sample();
        // Tell the battle part apart from the movement one.
        set.races[0].battle_sets[0][0].frame_count = 4;
        let hume = set.race(LookRace::HumeMale).unwrap();
        let sheathed = Lookup {
            file: 4412,
            ..Default::default()
        };
        let [legs, upper] = hume.parts(sheathed, *b"cm0").unwrap();
        assert_eq!(
            (legs.tag, upper.tag, upper.frame_count),
            (*b"cm00", *b"cm01", 3)
        );
        let engaged = Lookup {
            engaged_class: Some(3),
            ..sheathed
        };
        assert_eq!(hume.parts(engaged, *b"cm0").unwrap()[1].frame_count, 4);
        let other = Lookup {
            engaged_class: Some(4),
            ..sheathed
        };
        assert_eq!(hume.parts(other, *b"cm0").unwrap()[1].frame_count, 3);
        let ws = Lookup {
            file: 33259,
            ..Default::default()
        };
        assert!(hume.parts(ws, *b"b10").is_some());
        assert!(
            hume.parts(sheathed, *b"b10").is_none(),
            "another bank's clips"
        );
        assert!(set.race(LookRace::Galka).is_none());
    }

    #[test]
    fn the_action_motion_cache_round_trips_and_rejects_tampering() {
        let set = sample();
        let bytes = set.encode().unwrap();
        assert_eq!(ActionMotions::decode(&bytes).unwrap(), set);
        let mut bad = bytes.clone();
        bad[24] ^= 1;
        assert!(ActionMotions::decode(&bad).is_err());
        assert!(ActionMotions::decode(&bytes[..bytes.len() - 1]).is_err());
        let mut outside = sample();
        outside.races[0].movement.push(clip(*b"zz00", 3, 30.));
        assert!(
            outside.encode().is_err(),
            "clips stay within their families"
        );
        let mut wide = sample();
        wide.races[0].bones = 1;
        assert!(wide.encode().is_err(), "clips fit the skeleton");
    }

    #[test]
    fn spells_are_the_cast_motions_and_not_presented_here() {
        assert!(presents(6) && presents(3) && presents(7));
        assert!(!presents(4));
        assert!(!presents(action_effects::CAST_CATEGORY));
        assert!(!presents(action_effects::BATTLE_CATEGORY));
    }

    #[test]
    fn monster_moves_present_but_are_not_baked_into_pc_clips() {
        let monster = world_core::monster_skills::CATEGORY;
        assert!(
            presents(monster),
            "the viewer still passes a move's clips to the monster"
        );
        assert!(!baked(monster));
        assert!(baked(6) && baked(3) && baked(7));
        assert!(!baked(4));
    }

    #[test]
    fn owned_action_clips_resolve_for_every_race() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let root = Path::new(&root);
        let mut cache = action_effects::Cache::default();
        for race in LookRace::ALL {
            for (category, action, animation) in [(6, 31, 0), (3, 32, 32)] {
                cache.entries.push(
                    action_effects::bake(root, race, category, action, animation)
                        .unwrap()
                        .0,
                );
            }
        }
        // Berserk's `main` asks its user for `cm0?`, then `cm1?` 60 ticks on.
        let berserk = cache.entries.iter().find(|e| e.key.category == 6).unwrap();
        let context = action_effects::scheduler::Context {
            source: action_effects::scheduler::Actor {
                entity: 1,
                ..Default::default()
            },
            enabled_content: 1,
            ..Default::default()
        };
        let out = berserk
            .program
            .as_ref()
            .unwrap()
            .evaluate(&context, berserk.window);
        let got: Vec<_> = out.motions.iter().map(|m| (m.at, m.actor, m.tag)).collect();
        assert_eq!(got, [(0, 1, *b"cm0?"), (60, 1, *b"cm1?")]);
        let (set, report) = bake(root, &cache).unwrap();
        assert!(report.is_empty(), "{report:?}");
        assert_eq!(set.races.len(), 8);
        for r in &set.races {
            assert!(r.families.contains(b"cm0") && r.families.contains(b"cm1"));
            let ja = Lookup {
                file: 4412,
                ..Default::default()
            };
            assert!(r.parts(ja, *b"cm0").is_some(), "{:?} Berserk cm0", r.race());
            assert!(
                !r.files.is_empty(),
                "the weapon-skill bank carries its clips"
            );
        }
        // The engaged battle files hold the weapon's own upper body for
        // most bodies (owned data: Galka's battle files carry no `cm?1`).
        let engaged: Vec<_> = set
            .races
            .iter()
            .filter(|r| r.battle_sets.iter().any(|c| find(c, *b"cm01").is_some()))
            .filter_map(RaceMotions::race)
            .collect();
        assert!(engaged.len() >= 7, "{engaged:?}");
        assert_eq!(ActionMotions::decode(&set.encode().unwrap()).unwrap(), set);
    }
}
