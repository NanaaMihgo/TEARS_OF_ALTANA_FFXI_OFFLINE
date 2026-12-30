//! Melee battle presentation routines (re704, SPEC-battle-fx). A melee result
//! is a chain of named schedulers, each run on one actor and found in that
//! actor's own resources: the attacker's swing (`ati0..2`, with its weapon's
//! `skaz`), the target's reaction (`damg` hit, `sway` evade), the attacker's
//! hit spark and sound (`chit`, with a PC weapon's `se h` / `ef h`) and a
//! dying actor's `dead`. One baked entry holds one owner's one routine; the
//! op 0x09 actor swap is a hand-off between owners at its dispatch tick.
//! Raw DATs are read only here, by the baker.
use super::{bake_sound, owned_mmb_calibration, Entry, Key, BATTLE_CATEGORY};
use crate::original_emote_effect::Skipped;
use formats::pc_tables::{self, LookRace, ModelSlot, MotionCategory};
use std::path::Path;
use world_core::area::fingerprint;

/// The baked routines, by index (the key's routine field).
pub const ROUTINES: [[u8; 4]; 29] = [
    *b"ati0", *b"ati1", *b"ati2", *b"damg", *b"chit", *b"sway", *b"dead", *b"dada", *b"ldad",
    *b"ldam", *b"gurd", *b"pary", *b"gur1", *b"cnt0", *b"sb00", *b"sb01", *b"sb02", *b"sb03",
    *b"sb04", *b"sb05", *b"sb06", *b"sb07", *b"sb08", *b"sb09", *b"cabk", *b"cawh", *b"shbk",
    *b"shwh", *b"cate",
];
pub const SWING: [usize; 3] = [0, 1, 2];
pub const DAMAGE: usize = 3;
pub const HIT: usize = 4;
pub const EVADE: usize = 5;
pub const DEATH: usize = 6;
/// The resident system bank's result routine every swing starts.
pub const RESULT: usize = 7;
/// re708: the system bank's ranged result routine (`ldad`, run by a ranged
/// finish `ls##`, SPEC-presentation-3 §1.2): through `daml` it hands the
/// target its ranged hit reaction `ldam` (or `sway` on a miss).
pub const RANGED_RESULT: usize = 8;
/// re708: a target's ranged hit reaction (pain sound, flinch, voice).
pub const RANGED_DAMAGE: usize = 9;
/// re721: the target's defensive reactions `dam0` hands off by result
/// reaction 0x28 (SPEC-battle-fx §1): 2 guard `gurd`, 3 parry `pary`,
/// 4 shield block `gur1`. Weapon-free on a PC (its MOVE file's).
pub const GUARD: usize = 10;
pub const PARRY: usize = 11;
pub const SHIELD: usize = 12;
pub const DEFENSES: [usize; 3] = [GUARD, PARRY, SHIELD];
/// re723: the counter the target runs in place of its reaction when the
/// result's spikes variable 0x33 is 63 (`dam0` hands off `cnt0`; a
/// creature's model owns one, a PC's is its battle file's, by weapon, as
/// its swings).
pub const COUNTER: usize = 13;
/// re723: the spikes routines `dam0` hands the target for 0x33 = 1..10
/// (`sb00`..`sb09`, the resident system bank's).
pub const SPIKES: [usize; 10] = [14, 15, 16, 17, 18, 19, 20, 21, 22, 23];
/// re723: a creature's own cast start (`cabk` black, `cawh` white: the
/// casting glow and its `ma0?` clip) and release (`shbk` / `shwh`: the
/// release burst and its `ma1?` / `ma2?` clips), for field monster spells.
pub const CAST_BLACK: usize = 24;
pub const CAST_WHITE: usize = 25;
pub const RELEASE_BLACK: usize = 26;
pub const RELEASE_WHITE: usize = 27;
pub const CASTS: [usize; 4] = [CAST_BLACK, CAST_WHITE, RELEASE_BLACK, RELEASE_WHITE];
/// re830: a creature's TP-move readying (`cate`: LandSandBoat's category 7
/// start names it, FourCC `SkillUse`; the actor runs its own scheduler of
/// that name, SPEC-presentation-3 §1.1): the owned readying glow `nerm`
/// (`nm00`'s `sgnm` sound, `gnm1` then `gnm0`) and its `cast` clip `ma0?`.
/// LandSandBoat's interruption `spte` has no creature scheduler.
pub const READY: usize = 28;
pub const READIES: [usize; 1] = [READY];
/// The spikes routine of `dam0`'s value 0x33 = `value` (1..10).
pub fn spikes(value: u32) -> Option<usize> {
    (1..=10)
        .contains(&value)
        .then(|| SPIKES[value as usize - 1])
}
/// Whether `routine` is the resident system bank's (it reads only the
/// result's variables and is baked once).
pub fn system(routine: usize) -> bool {
    routine == RESULT || routine == RANGED_RESULT || SPIKES.contains(&routine)
}
/// re723: the key's routine field is 5 bits: the low four in the action
/// (bits 11..14, as re704), the fifth in the race byte (0x10; the race is
/// the low nibble), so every key of the first 16 routines is unchanged.
const ROUTINE_HIGH: u8 = 0x10;
/// re778: a creature model from 0x7ff (2047) on has a wide key: the action's
/// low 11 bits hold `(model - 0x7ff) & 0x7ff` and the race byte's top three
/// bits (0xe0) `1 + ((model - 0x7ff) >> 11)`, so every narrower key (and the
/// system bank's 0x7ff) is unchanged. A cache holding one is version 8.
pub const WIDE_SHIFT: u8 = 5;
pub const WIDE_MASK: u8 = 0xe0;
/// re778: the first model past the wide key space.
pub const WIDE_END: u32 = 0x7ff + 7 * 0x800;
/// re778: whether `key` is a wide creature key (it needs cache version 8).
pub fn wide(key: Key) -> bool {
    key.category == BATTLE_CATEGORY && key.race & WIDE_MASK != 0
}
/// A PC routine that does not depend on the weapon (`damg`, `sway`, `dead`).
pub const ANY_WEAPON: u16 = 0x7ff;
/// re721: PC battle voices. A body's weapon-free routines hook `sdam`,
/// `vdam` (`damg`), `vswy` (`sway`) and `vded` (`dead`); the voices are
/// type-7 schedulers of the body's face (HEAD) file, not of its MOVE file,
/// and each creation face has its own voice waves (2f and 2f+1, the two
/// hairs, share them). A voiced owner is `Pc(race, voiced(face model))`:
/// the weapon field's 0x7e0..0x7ef, above every main-hand model the engine
/// uses; its routines search that face file for their hooks (resolver
/// resource 3, as the song routines' HEAD). `ANY_WEAPON` keeps re704's
/// voiceless entries.
pub const VOICED: u16 = 0x7e0;
pub const FACES: u16 = 16;
pub fn voiced(face: u16) -> Option<u16> {
    (face < FACES).then_some(VOICED + face)
}
pub fn voice_face(weapon: u16) -> Option<u16> {
    weapon.checked_sub(VOICED).filter(|face| *face < FACES)
}
/// A weapon-free PC owner (voiceless or voiced).
pub fn weapon_free(weapon: u16) -> bool {
    weapon == ANY_WEAPON || voice_face(weapon).is_some()
}
/// Resolver files the scheduler may search for an actor's op 0x57 hooks: its
/// own file, its MOVE/model file and its first hook file (a PC's weapon).
pub const INVOCATION: [u16; 3] = [0, 1, 3];
/// The actor predicates a battle routine reads: `dam0` tests predicate 0x3B
/// of the attacker and takes `damh` (the `chih` hooks `efhl`/`sehl`, LIKELY
/// the off-hand weapon's) when it is 1, else `damg`. The host's melee results
/// are main-hand swings, so it is 0 (engine policy); the rest stay unjoined.
pub fn predicates() -> [Option<super::scheduler::Value>; 5] {
    [
        None,
        Some(super::scheduler::Value::Signed(0)),
        None,
        None,
        None,
    ]
}

/// Package creature caches converted before the monster model table, by
/// converted identity and the owned model their recorded source is (HANDOFF
/// 2026-10: Orc ROM/6/0.DAT = file 1795, Funguar ROM/5/9.DAT = file 1620).
pub const LEGACY_CREATURES: [(u64, u16, &str); 2] = [
    (0x68bb8110a71a54a3, 495, "ROM/6/0.DAT"),
    (0x23ced24a76e37e29, 320, "ROM/5/9.DAT"),
];
/// The owned model of a converted creature identity: the engine's verified
/// monster model table first, then the recorded legacy caches. A rig a
/// patched install gave another fingerprint is looked up by the one the
/// tables record (`creature_registry::recorded`, from its registry row).
pub fn creature_model(identity: u64) -> Option<u16> {
    // Every drawn creature asks as it appears: the table is read once, the
    // first row of an identity counts.
    static MODELS: std::sync::LazyLock<Option<std::collections::HashMap<u64, u16>>> =
        std::sync::LazyLock::new(|| {
            let mut models = std::collections::HashMap::new();
            for row in crate::monster_models::table().ok()? {
                if let Some(model) = row.model {
                    models.entry(row.identity).or_insert(model);
                }
            }
            Some(models)
        });
    let identity = crate::creature_registry::recorded(identity);
    MODELS.as_ref()?.get(&identity).copied().or_else(|| {
        LEGACY_CREATURES
            .iter()
            .find(|(i, _, _)| *i == identity)
            .map(|(_, m, _)| *m)
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// An owned monster model id (file 1300 + model).
    Creature(u16),
    /// A PC body and its main weapon model (`ANY_WEAPON` for routines that
    /// do not read the weapon).
    Pc(LookRace, u16),
    /// The resident system bank (file 0): `dada`, which every swing starts on
    /// its own actor and which reads only the result's variables.
    System,
}
pub fn routine(name: [u8; 4]) -> Option<usize> {
    ROUTINES.iter().position(|r| *r == name)
}
/// The presentation-only key of one owner's routine.
pub fn key(owner: Owner, routine: usize) -> Result<Key, String> {
    if routine >= ROUTINES.len() {
        return Err("Unknown battle routine".into());
    }
    let r = ((routine & 0xf) as u16) << 11;
    let high = if routine >= 16 { ROUTINE_HIGH } else { 0 };
    if (owner == Owner::System) != system(routine) {
        return Err("Only the system bank owns the result routines".into());
    }
    if (CASTS.contains(&routine) || READIES.contains(&routine))
        && !matches!(owner, Owner::Creature(_))
    {
        return Err("Only a creature owns the field cast and readying routines".into());
    }
    Ok(match owner {
        Owner::System => Key {
            category: BATTLE_CATEGORY,
            action: r | 0x7ff,
            race: LookRace::HumeMale as u8 | high,
        },
        Owner::Creature(model) if model < 0x7ff => Key {
            category: BATTLE_CATEGORY,
            action: r | model,
            race: LookRace::HumeMale as u8 | high,
        },
        // re778: the wide creature keys.
        Owner::Creature(model) if u32::from(model) < WIDE_END => {
            let over = model - 0x7ff;
            Key {
                category: BATTLE_CATEGORY,
                action: r | (over & 0x7ff),
                race: LookRace::HumeMale as u8 | high | ((1 + (over >> 11)) as u8) << WIDE_SHIFT,
            }
        }
        Owner::Pc(race, weapon) if weapon <= ANY_WEAPON => Key {
            category: BATTLE_CATEGORY,
            action: 0x8000 | r | weapon,
            race: race as u8 | high,
        },
        _ => return Err("Battle owner outside the key space".into()),
    })
}
pub fn decode(key: Key) -> Option<(Owner, usize)> {
    if key.category != BATTLE_CATEGORY {
        return None;
    }
    let routine = usize::from((key.action >> 11) & 0xf) | usize::from(key.race & ROUTINE_HIGH);
    let id = key.action & 0x7ff;
    let race = LookRace::ALL
        .into_iter()
        .find(|r| *r as u8 == key.race & !(ROUTINE_HIGH | WIDE_MASK))?;
    (routine < ROUTINES.len()).then_some(())?;
    let band = u16::from((key.race & WIDE_MASK) >> WIDE_SHIFT);
    Some((
        if band != 0 {
            if key.action & 0x8000 != 0 || race != LookRace::HumeMale {
                return None;
            }
            Owner::Creature(0x7ff + ((band - 1) << 11) + id)
        } else if key.action & 0x8000 != 0 {
            Owner::Pc(race, id)
        } else if race == LookRace::HumeMale && id == 0x7ff {
            Owner::System
        } else if race == LookRace::HumeMale {
            Owner::Creature(id)
        } else {
            return None;
        },
        routine,
    ))
}

struct Owned {
    root: std::path::PathBuf,
    tables: formats::ftable::FileTables,
}
impl Owned {
    fn open(root: &Path) -> Result<Self, String> {
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
        Ok(Self { root, tables })
    }
    fn load(&self, id: u32) -> Result<Vec<u8>, String> {
        use std::io::Read;
        let relative = self
            .tables
            .resolve(id as usize)
            .ok_or_else(|| format!("Missing owned battle resource {id}"))?
            .relative_path();
        let path = self
            .root
            .join(relative)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !path.starts_with(&self.root) {
            return Err("Battle source escaped owned install".into());
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(32 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > 32 * 1024 * 1024 {
            return Err("Battle source exceeds32MiB".into());
        }
        Ok(bytes)
    }
}

/// The owned files of one PC body: the MOVE file and, for a weapon, its main
/// model file and its battle file (BATTLE[race] + the weapon's class).
pub struct PcFiles {
    pub movement: u32,
    pub weapon: Option<u32>,
    pub battle: Option<u32>,
}
pub fn pc_files(root: &Path, race: LookRace, weapon: u16) -> Result<PcFiles, String> {
    let owned = Owned::open(root)?;
    let dll = crate::original_body::read_client(&owned.root).map(|(dll, _)| dll)?;
    let movement = pc_tables::motion_table(&dll, MotionCategory::Movement)
        .map_err(|e| e.to_string())?
        .bases[race as usize - 1];
    if weapon == ANY_WEAPON {
        return Ok(PcFiles {
            movement: movement.into(),
            weapon: None,
            battle: None,
        });
    }
    let gear = pc_tables::gear_tables(&dll).map_err(|e| e.to_string())?;
    let file = gear[race as usize - 1]
        .client_resolve(ModelSlot::Main, weapon)
        .ok_or("Weapon model resolves to no owned file")?;
    let info = formats::equipment_info::collect(&owned.load(file)?)
        .map_err(|e| e.to_string())?
        .and_then(|i| i.weapon_animation())
        .ok_or("Weapon model has no battle class")?;
    let battle = pc_tables::motion_bank(&dll, MotionCategory::Battle)
        .map_err(|e| e.to_string())?
        .resources(race, info.0.into())
        .map_err(|e| e.to_string())?[0];
    Ok(PcFiles {
        movement: movement.into(),
        weapon: Some(file),
        battle: Some(battle.into()),
    })
}

/// Bake one owner's routine. A creature's routines are its own model's; a
/// PC's swings are its battle file's and its other routines its MOVE file's,
/// with the weapon file searched for hooks.
pub fn bake(root: &Path, owner: Owner, routine: usize) -> Result<(Entry, Vec<Skipped>), String> {
    let key = key(owner, routine)?;
    let name = ROUTINES[routine];
    let owned = Owned::open(root)?;
    let (own, movement, hooks) = match owner {
        Owner::System => {
            let files = pc_files(root, LookRace::HumeMale, ANY_WEAPON)?;
            (owned.load(0)?, owned.load(files.movement)?, Vec::new())
        }
        Owner::Creature(model) => {
            // re778: the model's own file: below 1500 slot 1300 + id as
            // before; from 1500 its later-range body (`model_slot`), which
            // holds its `ati*`, `damg`, `dead` ... (slot 1300 + id there is
            // an effect layer without them, and without a skeleton).
            let bytes = owned.load(formats::ftable::model_slot(model))?;
            // An assembled look (`formats::assembly`) has no rig of its
            // own: its base model's file is the actor's model file (rig and
            // semantic points). The routine is the look file's when it
            // holds one of that name (the Trolls' and Qutrubs'), else the
            // base file's (the Mamool Ja's, Lamiae's and automatons').
            let base = if formats::skeleton::collect(&bytes)
                .map_err(|e| e.to_string())?
                .is_empty()
            {
                formats::assembly::base_model(&bytes).map_err(|e| e.to_string())?
            } else {
                None
            };
            match base {
                Some(base) => {
                    let movement = owned.load(formats::ftable::model_slot(base))?;
                    let holds = formats::rom::walk_chunks(&bytes)
                        .map_err(|e| e.to_string())?
                        .iter()
                        .any(|r| r.declared & 0x7f == 7 && r.tag == name);
                    let own = if holds { bytes } else { movement.clone() };
                    (own, movement, Vec::new())
                }
                None => (bytes.clone(), bytes, Vec::new()),
            }
        }
        Owner::Pc(race, weapon) => {
            // re723: a PC's counter is its battle file's, as its swings.
            let swing = SWING.contains(&routine) || routine == COUNTER;
            if (swing || routine == HIT) == weapon_free(weapon) {
                return Err(
                    "PC swing, counter and hit routines need a weapon; others take none".into(),
                );
            }
            let files = pc_files(
                root,
                race,
                if weapon_free(weapon) {
                    ANY_WEAPON
                } else {
                    weapon
                },
            )?;
            let movement = owned.load(files.movement)?;
            let hooks = match (files.weapon, voice_face(weapon)) {
                (Some(file), _) => vec![owned.load(file)?],
                // re721: a voiced owner searches its face file's hooks.
                (None, Some(face)) => {
                    let tables = crate::pc_geometry::Tables::open(&owned.root)?;
                    vec![
                        tables
                            .slot_file(&owned.root, race, ModelSlot::Face, face)?
                            .2,
                    ]
                }
                (None, None) => Vec::new(),
            };
            let own = match (swing, files.battle) {
                (true, Some(battle)) => owned.load(battle)?,
                _ => movement.clone(),
            };
            (own, movement, hooks)
        }
    };
    let (program, particles, mut skipped) = crate::original_emote::resolve_battle_program(
        &own,
        owned.load(0)?,
        &movement,
        name,
        &hooks,
        owned_mmb_calibration(&owned.root)?,
    )?;
    let records = formats::rom::walk_chunks(&movement).map_err(|e| e.to_string())?;
    let skeleton = records
        .iter()
        .find(|r| r.declared & 0x7f == 0x29)
        .ok_or("Battle owner lacks a skeleton")?;
    let points = formats::skeleton::parse_semantic_table(&movement, skeleton)
        .map_err(|e| e.to_string())?
        .points
        .into_iter()
        .enumerate()
        .map(|(index, p)| crate::original_emote_particle::Point {
            index: index as u8,
            bone: p.bone,
            offset: p.offset,
            rotation: p.rotation,
        })
        .collect();
    let waves: std::collections::BTreeSet<_> = particles
        .generators()
        .iter()
        .filter_map(|g| g.wave())
        .chain(
            program
                .programs
                .iter()
                .flat_map(|p| p.commands.iter())
                .filter(|i| matches!(i.opcode, 0x0a | 0x0b | 0x53 | 0x60))
                .filter_map(|i| i.link),
        )
        .collect();
    let mut sounds = Vec::new();
    for wave in waves {
        match bake_sound(&owned.root, wave) {
            Ok(sound) => sounds.push(sound),
            Err(error) => skipped.push(Skipped {
                at: 0,
                name: *b"snd?",
                reason: format!("wave{wave} PCM unavailable: {error}"),
            }),
        }
    }
    let source = hooks
        .iter()
        .fold(fingerprint(&own), |a, h| a.rotate_left(17) ^ fingerprint(h))
        .max(1);
    let entry = Entry {
        fire_provenance: None,
        trails: Vec::new(),
        actor_resources: None,
        cast: None,
        sounds,
        key,
        animation: key.action,
        slot: u32::from(key.action),
        source,
        window: 3600,
        tracks: Vec::new(),
        program: Some(program),
        particles,
        points,
    };
    entry.validate()?;
    Ok((entry, skipped))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_round_trip_and_refuse_outside_values() {
        for (owner, routine) in [
            (Owner::Creature(268), DAMAGE),
            (Owner::Creature(0x7fe), DEATH),
            (Owner::System, RESULT),
            (Owner::Pc(LookRace::Galka, 3), HIT),
            (Owner::Pc(LookRace::Mithra, ANY_WEAPON), EVADE),
            (Owner::System, RANGED_RESULT),
            (Owner::Creature(268), RANGED_DAMAGE),
        ] {
            let k = key(owner, routine).unwrap();
            assert_eq!(k.category, BATTLE_CATEGORY);
            assert_eq!(decode(k), Some((owner, routine)));
        }
        // re778: from 0x7ff a creature's key is wide; narrower keys are
        // unchanged.
        for model in [0x7ffu16, 2049, 2249, 0x7ff + 0x800, (WIDE_END - 1) as u16] {
            for routine in [SWING[0], DAMAGE, DEATH, CAST_BLACK] {
                let k = key(Owner::Creature(model), routine).unwrap();
                assert!(wide(k), "{model}");
                assert_eq!(decode(k), Some((Owner::Creature(model), routine)));
                assert_eq!(k.race & ROUTINE_HIGH != 0, routine >= 16);
            }
        }
        assert_eq!(
            key(Owner::Creature(2049), DAMAGE).unwrap(),
            Key {
                category: BATTLE_CATEGORY,
                action: (DAMAGE as u16) << 11 | 2,
                race: LookRace::HumeMale as u8 | 0x20,
            }
        );
        assert!(!wide(key(Owner::Creature(0x7fe), DAMAGE).unwrap()));
        assert!(!wide(key(Owner::System, RESULT).unwrap()));
        assert!(key(Owner::Creature(WIDE_END as u16), 0).is_err());
        // A wide band on a PC or another race decodes to nothing.
        let mut pc = key(Owner::Pc(LookRace::Galka, 3), HIT).unwrap();
        pc.race |= 0x20;
        assert_eq!(decode(pc), None);
        let mut other = key(Owner::Creature(2049), DAMAGE).unwrap();
        other.race = LookRace::Galka as u8 | 0x20;
        assert_eq!(decode(other), None);
        assert!(key(Owner::System, DAMAGE).is_err());
        assert!(key(Owner::Creature(1), RESULT).is_err());
        assert!(key(Owner::Creature(1), RANGED_RESULT).is_err());
        assert!(key(Owner::System, RANGED_DAMAGE).is_err());
        assert_eq!(routine(*b"ldam"), Some(RANGED_DAMAGE));
        assert!(key(Owner::Pc(LookRace::HumeMale, 0x800), 0).is_err());
        assert!(key(Owner::Creature(1), ROUTINES.len()).is_err());
        assert_eq!(routine(*b"chit"), Some(HIT));
        // re723: the counter, spikes and creature cast routines; the first
        // 16 routines keep re704's keys, the rest set the race's 0x10.
        assert_eq!(routine(*b"cnt0"), Some(COUNTER));
        assert_eq!(spikes(1), Some(routine(*b"sb00").unwrap()));
        assert_eq!(spikes(10), Some(routine(*b"sb09").unwrap()));
        assert_eq!((spikes(0), spikes(11)), (None, None));
        for (owner, routine) in [
            (Owner::Creature(268), COUNTER),
            (Owner::Pc(LookRace::Galka, 0), COUNTER),
            (Owner::System, SPIKES[0]),
            (Owner::System, SPIKES[9]),
            (Owner::Creature(584), CAST_BLACK),
            (Owner::Creature(583), RELEASE_WHITE),
        ] {
            let k = key(owner, routine).unwrap();
            assert_eq!(decode(k), Some((owner, routine)));
            assert_eq!(k.race & ROUTINE_HIGH != 0, routine >= 16);
        }
        assert_eq!(
            key(Owner::Creature(268), DAMAGE).unwrap().race,
            LookRace::HumeMale as u8
        );
        assert!(key(Owner::Pc(LookRace::HumeMale, ANY_WEAPON), CAST_BLACK).is_err());
        assert!(key(Owner::Creature(268), SPIKES[0]).is_err());
        let foreign = Key {
            category: 4,
            action: 1,
            race: 1,
        };
        assert_eq!(decode(foreign), None);
    }

    fn owned_root() -> Option<std::path::PathBuf> {
        owned_tests::reference().map(Into::into)
    }

    /// The rarab's own routines carry its pain sound, voices, the system hit
    /// spark and the op 0x09 hand-offs the chain needs (SPEC-battle-fx §1).
    #[test]
    fn owned_rarab_routines_hand_off_and_carry_their_sounds() {
        use super::super::scheduler::{Actor, Context, Invocation, Target, Value};
        let Some(root) = owned_root() else { return };
        let actor = |entity| Actor {
            entity,
            predicates: predicates(),
            invocation: Some(Invocation {
                resources: INVOCATION.to_vec(),
                ranged_class: None,
                selection_suppressed: None,
            }),
            ..Default::default()
        };
        let context = |reaction: u32| Context {
            source: actor(7),
            targets: vec![Target {
                actor: actor(0),
                variables: [(0x28, Value::Unsigned(reaction))].into_iter().collect(),
            }],
            enabled_content: 1,
            swap_handoffs: true,
            ..Default::default()
        };
        let (swing, _) = bake(&root, Owner::Creature(268), SWING[0]).unwrap();
        let swung = swing
            .program
            .as_ref()
            .unwrap()
            .evaluate_operations(&context(0), 3600);
        // skaz (6062) at its swing tick, then the system dada on itself.
        assert!(swung.sounds.iter().any(|s| s.wave == 6062));
        let dada = swung.handoffs.iter().find(|d| d.name == *b"dada").unwrap();
        assert!(!dada.swapped && dada.at > 0);
        let (result, _) = bake(&root, Owner::System, RESULT).unwrap();
        let result = result.program.as_ref().unwrap();
        let hit = result.evaluate_operations(&context(0), 3600);
        let damg = hit.handoffs.iter().find(|d| d.name == *b"damg").unwrap();
        assert!(damg.swapped);
        let miss = result.evaluate_operations(&context(1), 3600);
        assert!(miss.handoffs.iter().any(|d| d.name == *b"sway"));
        assert!(!miss.handoffs.iter().any(|d| d.name == *b"damg"));
        let (damage, _) = bake(&root, Owner::Creature(268), DAMAGE).unwrap();
        let reaction = damage
            .program
            .as_ref()
            .unwrap()
            .evaluate_operations(&context(0), 3600);
        // sdam 6003 plus one of the dam1..4 voices; chit goes back.
        assert!(reaction.sounds.iter().any(|s| s.wave == 6003));
        assert!(reaction
            .sounds
            .iter()
            .any(|s| (204007..=204010).contains(&s.wave)));
        assert!(reaction.handoffs.iter().any(|d| d.name == *b"chit"));
        assert!(!reaction.reactions.is_empty());
        let (chit, _) = bake(&root, Owner::Creature(268), HIT).unwrap();
        let spark = chit
            .program
            .as_ref()
            .unwrap()
            .evaluate_operations(&context(0), 3600);
        assert!(spark.sounds.iter().any(|s| s.wave == 6063));
        assert!(spark
            .tracks
            .iter()
            .flat_map(|t| t.commands.iter())
            .any(|c| matches!(
                c.op,
                crate::original_emote_particle::ActionOp::Launch { .. }
            )));
        let (dead, _) = bake(&root, Owner::Creature(268), DEATH).unwrap();
        let death = dead
            .program
            .as_ref()
            .unwrap()
            .evaluate_operations(&context(0), 3600);
        assert!(death
            .sounds
            .iter()
            .any(|s| (204014..=204016).contains(&s.wave)));
        for entry in [&swing, &damage, &chit, &dead] {
            assert!(entry.sounds.iter().all(|s| s.pcm.samples.len() > 100));
        }
    }

    /// re708: the system `ldad` of a ranged finish hands the target its
    /// ranged reaction `ldam` on a hit and `sway` on a miss (through
    /// `daml`); the rarab's `ldam` plays its pain sound and voice and asks
    /// for the op 0x21 flinch.
    #[test]
    fn owned_ranged_result_hands_the_target_its_ranged_reaction() {
        use super::super::scheduler::{Actor, Context, Invocation, Target, Value};
        let Some(root) = owned_root() else { return };
        let actor = |entity| Actor {
            entity,
            predicates: predicates(),
            invocation: Some(Invocation {
                resources: INVOCATION.to_vec(),
                ranged_class: None,
                selection_suppressed: None,
            }),
            ..Default::default()
        };
        let context = |reaction: u32| Context {
            source: actor(0),
            targets: vec![Target {
                actor: actor(7),
                variables: [(0x28, Value::Unsigned(reaction))].into_iter().collect(),
            }],
            enabled_content: 1,
            swap_handoffs: true,
            ..Default::default()
        };
        let (result, _) = bake(&root, Owner::System, RANGED_RESULT).unwrap();
        let result = result.program.as_ref().unwrap();
        let hit = result.evaluate_operations(&context(0), 3600);
        let ldam = hit.handoffs.iter().find(|d| d.name == *b"ldam").unwrap();
        assert!(ldam.swapped);
        let miss = result.evaluate_operations(&context(1), 3600);
        assert!(miss
            .handoffs
            .iter()
            .any(|d| d.name == *b"sway" && d.swapped));
        assert!(!miss.handoffs.iter().any(|d| d.name == *b"ldam"));
        let (ranged, _) = bake(&root, Owner::Creature(268), RANGED_DAMAGE).unwrap();
        let reaction = ranged
            .program
            .as_ref()
            .unwrap()
            .evaluate_operations(&context(0), 3600);
        assert!(reaction.sounds.iter().any(|s| s.wave == 6003));
        assert!(reaction
            .sounds
            .iter()
            .any(|s| (204007..=204010).contains(&s.wave)));
        assert_eq!(reaction.reactions.len(), 1);
    }

    /// The recorded legacy caches convert from their owned source to their
    /// identity, and that source is the model file their key names.
    #[test]
    fn owned_legacy_creatures_are_their_recorded_models() {
        let Some(root) = owned_root() else { return };
        let tables = formats::ftable::FileTables::open(&root).unwrap();
        for (identity, model, source) in LEGACY_CREATURES {
            let converted =
                crate::creature::Creature::load_owned_candidate(&root, Path::new(source)).unwrap();
            assert_eq!(converted.identity().unwrap(), identity);
            assert_eq!(
                tables
                    .resolve(formats::ftable::model_slot(model) as usize)
                    .unwrap()
                    .relative_path(),
                source
            );
            assert_eq!(creature_model(identity), Some(model));
        }
        assert_eq!(creature_model(0xece9905b1b42a547), Some(268));
    }
    /// Assembled looks (`formats::assembly`) take their rig's semantic
    /// points from their base model's file, and each routine from the look's
    /// own file (a Troll's, a Qutrub's) or else the base's (a Mamool Ja's, a
    /// Lamia's, an automaton's).
    #[test]
    fn assembled_looks_have_their_battle_routines() {
        let Some(root) = owned_root() else { return };
        for model in [1609u16, 1653, 1685, 1733, 1977] {
            for routine in [SWING[0], DAMAGE, HIT, DEATH] {
                let (entry, _) = bake(&root, Owner::Creature(model), routine)
                    .unwrap_or_else(|e| panic!("{model} {routine}: {e}"));
                assert!(!entry.points.is_empty(), "{model}");
            }
        }
    }
    /// re765: re756's LandSandBoat species (the `species` bake set) own
    /// their melee routines: the swing with its voice, the target's pain
    /// sound and voices, the hit spark's particles and the death voices.
    #[test]
    fn owned_landsandboat_species_have_their_battle_routines() {
        let Some(root) = owned_root() else { return };
        let models = crate::monster_models::species_models().unwrap();
        // Opo-opo 416, sapling 392, sheep 340, crawler 396, beetle 408.
        for model in [416u16, 392, 340, 396, 408] {
            assert!(models.contains(&model), "{model}");
            let owner = Owner::Creature(model);
            let (swing, _) = bake(&root, owner, SWING[0]).unwrap();
            assert!(!swing.sounds.is_empty(), "{model} ati0");
            let (damg, _) = bake(&root, owner, DAMAGE).unwrap();
            assert!(damg.sounds.len() >= 2, "{model} damg");
            let (chit, _) = bake(&root, owner, HIT).unwrap();
            assert!(!chit.particles.generators().is_empty(), "{model} chit");
            let (dead, _) = bake(&root, owner, DEATH).unwrap();
            assert!(!dead.sounds.is_empty(), "{model} dead");
        }
        // re778: the later-range models' routines are their later-range
        // bodies' (gnole 2033 below the wide keys; orc 2049 and tiger 2249
        // with wide keys), each with its semantic points.
        for model in [2033u16, 2049, 2249] {
            assert!(models.contains(&model), "{model}");
            for routine in [SWING[0], DAMAGE, HIT, DEATH] {
                let (entry, _) = bake(&root, Owner::Creature(model), routine)
                    .unwrap_or_else(|e| panic!("{model} {routine}: {e}"));
                assert_eq!(wide(entry.key), model >= 0x7ff);
                assert!(!entry.points.is_empty(), "{model}");
                assert_eq!(decode(entry.key), Some((Owner::Creature(model), routine)));
            }
        }
    }
    /// A Hume male's sword hit: the battle-file swing with the weapon's
    /// `skaz`, and the MOVE `chit` with the weapon's own hit sound hooks.
    #[test]
    fn owned_pc_weapon_routines_resolve_through_the_weapon_file() {
        let Some(root) = owned_root() else { return };
        let files = pc_files(&root, LookRace::HumeMale, ANY_WEAPON).unwrap();
        assert_eq!(files.movement, 7072);
        let (damg, _) = bake(&root, Owner::Pc(LookRace::HumeMale, ANY_WEAPON), DAMAGE).unwrap();
        let names: Vec<_> = damg
            .program
            .as_ref()
            .unwrap()
            .programs
            .iter()
            .map(|p| p.name)
            .collect();
        assert!(names.contains(b"damg") && !names.contains(b"chit"));
        let hands = damg.program.as_ref().unwrap().evaluate_operations(
            &super::super::scheduler::Context {
                swap_handoffs: true,
                enabled_content: 1,
                source: super::super::scheduler::Actor {
                    entity: 0,
                    ..Default::default()
                },
                targets: vec![Default::default()],
                ..Default::default()
            },
            3600,
        );
        // The PC's damg hands the hit spark and sound back to the attacker.
        assert!(hands
            .handoffs
            .iter()
            .any(|d| d.name == *b"chit" && d.swapped));
        let (chit, _) = bake(&root, Owner::Pc(LookRace::HumeMale, 0), HIT).unwrap();
        assert!(!chit.sounds.is_empty() && !chit.particles.generators().is_empty());
        assert!(bake(&root, Owner::Pc(LookRace::HumeMale, ANY_WEAPON), HIT).is_err());
    }

    /// re721: voiced owners stay in the PC key space apart from every
    /// weapon model, and round-trip.
    #[test]
    fn voiced_owners_are_weapon_free_and_round_trip() {
        assert_eq!(voiced(0), Some(VOICED));
        assert_eq!(voiced(FACES), None);
        assert_eq!(voice_face(VOICED + 15), Some(15));
        assert_eq!(voice_face(ANY_WEAPON), None);
        assert!(weapon_free(ANY_WEAPON) && weapon_free(VOICED + 3) && !weapon_free(265));
        for routine in [DAMAGE, EVADE, DEATH, GUARD, PARRY, SHIELD] {
            let owner = Owner::Pc(LookRace::Mithra, voiced(9).unwrap());
            assert_eq!(decode(key(owner, routine).unwrap()), Some((owner, routine)));
        }
        for body in world_core::appearance::BodyKey::ALL {
            let models = world_core::item_models::models(body, world_core::loadout::Slot::Main);
            assert!(models.iter().all(|m| *m < VOICED), "{body:?}");
        }
    }

    /// re721: the system `dada` hands the target its own `gurd` / `pary` /
    /// `gur1` for reactions 2-4 and, on effect A bit 2, runs `crtl`: `hi14`
    /// for a PC attacker, `hi29` otherwise. The rarab's `gurd` plays its
    /// own `gud?` clip and attack voice; a PC face carries the body's
    /// battle voices (Hume male face 0: 501007.., face 2: 502007..; both
    /// hairs of a face share them), which the MOVE file alone lacks.
    #[test]
    fn owned_defensive_reactions_criticals_and_pc_voices() {
        use super::super::scheduler::{Actor, Context, Invocation, Target, Value};
        let Some(root) = owned_root() else { return };
        let actor = |entity| Actor {
            entity,
            predicates: predicates(),
            invocation: Some(Invocation {
                resources: INVOCATION.to_vec(),
                ranged_class: None,
                selection_suppressed: None,
            }),
            ..Default::default()
        };
        let context = |source: u32, reaction: u32, effect: u32| Context {
            source: actor(source),
            targets: vec![Target {
                actor: actor(0x0106_4007),
                variables: [
                    (0x28, Value::Unsigned(reaction)),
                    (0x2b, Value::Unsigned(effect)),
                ]
                .into_iter()
                .collect(),
            }],
            enabled_content: 1,
            swap_handoffs: true,
            ..Default::default()
        };
        let (result, _) = bake(&root, Owner::System, RESULT).unwrap();
        let result = result.program.as_ref().unwrap();
        for (reaction, name) in [(2, *b"gurd"), (3, *b"pary"), (4, *b"gur1")] {
            let e = result.evaluate_operations(&context(0x0106_4008, reaction, 0), 3600);
            assert!(e.handoffs.iter().any(|d| d.name == name && d.swapped));
            assert!(!e.handoffs.iter().any(|d| d.name == *b"damg"));
        }
        let launches = |e: &super::super::scheduler::Evaluation| {
            e.tracks
                .iter()
                .flat_map(|t| t.commands.iter())
                .filter(|c| {
                    matches!(
                        c.op,
                        crate::original_emote_particle::ActionOp::Launch { .. }
                    )
                })
                .count()
        };
        let plain = result.evaluate_operations(&context(0, 0, 0), 3600);
        let pc = result.evaluate_operations(&context(0, 0, 2), 3600);
        let monster = result.evaluate_operations(&context(0x0106_4008, 0, 2), 3600);
        assert!(launches(&pc) > launches(&plain), "hi14 on a PC critical");
        assert!(launches(&monster) > launches(&plain), "hi29 otherwise");
        assert!(pc.calls.iter().any(|d| d.name == *b"hi14"));
        assert!(monster.calls.iter().any(|d| d.name == *b"hi29"));
        let (guard, _) = bake(&root, Owner::Creature(268), GUARD).unwrap();
        assert!(crate::action_motions::requested(&guard).contains(b"gud?"));
        assert!(guard
            .sounds
            .iter()
            .any(|s| (204003..=204006).contains(&s.wave)));
        let waves = |face| {
            let owner = Owner::Pc(LookRace::HumeMale, voiced(face).unwrap());
            let (e, _) = bake(&root, owner, DAMAGE).unwrap();
            e.sounds.iter().map(|s| s.wave).collect::<Vec<_>>()
        };
        assert_eq!(waves(0), [501007, 501008, 501009, 501010]);
        assert_eq!(waves(1), waves(0));
        assert_eq!(waves(2), [502007, 502008, 502009, 502010]);
        let (voiceless, _) =
            bake(&root, Owner::Pc(LookRace::HumeMale, ANY_WEAPON), DAMAGE).unwrap();
        assert!(voiceless.sounds.is_empty());
    }

    /// re723: `dada`'s added-effect and spikes/counter branches, the spikes
    /// routines' shared element hits, a PC's counter and a caster's own cast
    /// routines and clips (SPEC-battle-fx §3).
    #[test]
    fn owned_added_effects_spikes_counters_and_creature_casts() {
        use super::super::scheduler::{Actor, Context, Invocation, Target, Value};
        let Some(root) = owned_root() else { return };
        let actor = |entity| Actor {
            entity,
            predicates: predicates(),
            invocation: Some(Invocation {
                resources: INVOCATION.to_vec(),
                ranged_class: None,
                selection_suppressed: None,
            }),
            ..Default::default()
        };
        let context = |added: u32, spikes: u32| Context {
            source: actor(0),
            targets: vec![Target {
                actor: actor(0x0106_4007),
                variables: [
                    (0x28, Value::Unsigned(0)),
                    (0x2f, Value::Unsigned(added)),
                    (0x33, Value::Unsigned(spikes)),
                ]
                .into_iter()
                .collect(),
            }],
            enabled_content: 1,
            swap_handoffs: true,
            ..Default::default()
        };
        let (result, _) = bake(&root, Owner::System, RESULT).unwrap();
        let result = result.program.as_ref().unwrap();
        // atpr: added effect 1 runs hit3, 2 hit5, 5 hit4 (the enspell order).
        for (added, name) in [(1, *b"hit3"), (2, *b"hit5"), (5, *b"hit4"), (7, *b"hit6")] {
            let e = result.evaluate_operations(&context(added, 0), 3600);
            assert!(e.calls.iter().any(|c| c.name == name), "{added}");
        }
        let plain = result.evaluate_operations(&context(0, 0), 3600);
        assert!(!plain.calls.iter().any(|c| c.name == *b"hit3"));
        // dam0: spikes 1..10 hand the target sb00..sb09 and keep its
        // reaction; 63 hands it cnt0 in place of damg.
        for value in [1, 2, 5, 10] {
            let e = result.evaluate_operations(&context(0, value), 3600);
            let name = ROUTINES[spikes(value).unwrap()];
            assert!(e.handoffs.iter().any(|d| d.name == name && d.swapped));
            assert!(e.handoffs.iter().any(|d| d.name == *b"damg"));
        }
        let countered = result.evaluate_operations(&context(0, 63), 3600);
        assert!(countered
            .handoffs
            .iter()
            .any(|d| d.name == *b"cnt0" && d.swapped));
        assert!(!countered.handoffs.iter().any(|d| d.name == *b"damg"));
        // Blaze, Ice and Shock Spikes' routines run the element hits the
        // added effects 1, 2 and 5 run.
        for (value, hit) in [(1, *b"hit3"), (2, *b"hit5"), (5, *b"hit4")] {
            let (entry, _) = bake(&root, Owner::System, spikes(value).unwrap()).unwrap();
            let names: Vec<_> = entry
                .program
                .as_ref()
                .unwrap()
                .programs
                .iter()
                .map(|p| p.name)
                .collect();
            assert!(names.contains(&hit), "{value}: {names:?}");
        }
        // A PC body's counter is its battle file's (bare hands here).
        let (counter, _) = bake(&root, Owner::Pc(LookRace::HumeMale, 0), COUNTER).unwrap();
        assert!(counter.program.is_some());
        assert!(bake(&root, Owner::Pc(LookRace::HumeMale, ANY_WEAPON), COUNTER).is_err());
        // A caster's own cast start and release, with their model clips.
        for (model, start, release) in [
            (584, CAST_BLACK, RELEASE_BLACK),
            (583, CAST_WHITE, RELEASE_WHITE),
        ] {
            let (cast, _) = bake(&root, Owner::Creature(model), start).unwrap();
            assert!(crate::action_motions::requested(&cast).contains(b"ma0?"));
            let (shot, _) = bake(&root, Owner::Creature(model), release).unwrap();
            let clips = crate::action_motions::requested(&shot);
            assert!(
                clips.contains(b"ma1?") && clips.contains(b"ma2?"),
                "{clips:?}"
            );
        }
    }

    /// re723: every caster species of the engine's monster spell table is
    /// rendered with an owned model that has its role's cast routines, and
    /// every spell row is the owned spell table's id and name.
    #[test]
    fn owned_monster_spell_rows_and_caster_models() {
        let Some(root) = owned_root() else { return };
        let files = formats::ftable::FileTables::open(&root).unwrap();
        let load = |id: usize| {
            std::fs::read(root.join(files.resolve(id).unwrap().relative_path())).unwrap()
        };
        let catalog =
            formats::spell_catalog::decode(&load(11), &load(55702), &load(55734)).unwrap();
        let spells = world_core::monster_spells::table();
        for row in &spells.spells {
            let owned = catalog
                .iter()
                .find(|r| r.id == row.spell as u16)
                .unwrap_or_else(|| panic!("owned spell {}", row.name));
            assert_eq!(std::str::from_utf8(&owned.name_bytes).unwrap(), row.name);
        }
        let models = crate::monster_models::table().unwrap();
        for (name, role, _) in &spells.species {
            let model = models
                .iter()
                .find(|r| r.name == *name)
                .and_then(|r| r.model)
                .unwrap_or_else(|| panic!("{name} has no owned model"));
            let (start, release) = if *role == "black" {
                (CAST_BLACK, RELEASE_BLACK)
            } else {
                (CAST_WHITE, RELEASE_WHITE)
            };
            for routine in [start, release] {
                bake(&root, Owner::Creature(model), routine)
                    .unwrap_or_else(|e| panic!("{name} model {model}: {e}"));
            }
        }
    }
}
