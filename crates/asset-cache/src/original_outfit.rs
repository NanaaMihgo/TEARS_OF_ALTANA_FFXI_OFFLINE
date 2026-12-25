//! Gate S4a: the engine's authored item → model table
//! ([`world_core::item_models`]) drawn on the eight original-clip bodies
//! (Tarutaru male/female, Mithra, Galka and the presentations of Hume
//! male/female and Elvaan male/female).
//!
//! - Armor: the equipped Head/Body/Hands/Legs/Feet models replace the body's
//!   own model-0 pieces; the face (whichever creation head is worn) is kept.
//!   The original occupancy rules apply over the whole composition
//!   (`original_gear`: each piece's occlusion class hides the categorical
//!   display classes of the others, e.g. a helmet hides the hair). With no
//!   armor model equipped the body's own parts are kept unchanged.
//! - Weapons: the Main/Sub/Ranged models are added to the body's armory with
//!   the battle bank their main `info` byte 3 selects, the shield movement
//!   (Sub byte 5 = 1) and the ranged routine of their class (byte 14).
//! - A dressed character is a new value: the caller replaces its drawn
//!   character only when [`Wardrobe::dress`] succeeds (atomic swap).
//!
//! ## Cache
//! `<body>.wardrobe` (registry version 6 rows `wardrobe-<body>`): magic
//! `FFXIWARD`, version 1, body key (u16), base mask (u8: bit i = armor slot
//! i + 1's model-0 piece is part of the body), a zero byte, tail part count
//! (u32: the body's parts after its face), the rules identity (u64), source
//! count (u32), then per source its slot (u8), model (u16), owned file id
//! (u32), length (u32) and the owned file's bytes unchanged, sorted by slot
//! and model; then the weapon fragment's length (u32) and bytes; then an FNV
//! checksum of everything before it. Decoding is canonical. The sources are
//! exactly the body's [`scope`] and match the closed manifest's extents; a
//! source is decoded on first use and kept in a small bounded cache, so a
//! registry holds the owned bytes (a few MiB per body), not decoded images.
use crate::{
    character::AnimatedCharacter,
    original_armory::{Armory, Bank, Weapon},
    original_body,
    original_gear::{self, Piece},
    original_ranged::{Routine, Sound},
    rig_probe::{self, SourceFile},
};
use formats::{
    ftable::FileTables,
    motion::Motion,
    pc_tables::{self, LookRace, ModelSlot},
    skinned::CharacterMesh,
};
use std::{
    collections::BTreeMap,
    fmt::Write,
    path::Path,
    sync::{Arc, Mutex},
};
use world_core::{
    appearance::BodyKey,
    inventory::Item,
    item_models::{self, Visual},
    loadout::Slot,
};

type Result<T> = std::result::Result<T, String>;

const SOURCES: &str = include_str!("original_outfit_sources.tsv");
const MAGIC: &[u8; 8] = b"FFXIWARD";
const VERSION: u32 = 1;
/// Upper bound of one wardrobe cache.
pub const MAX_BYTES: usize = 64 * 1024 * 1024;
/// Decoded sources kept per wardrobe before the oldest are dropped.
const DECODED_LIMIT: usize = 48;
/// Review-only alternates rendered beside the table's choice (Gate S4a
/// conflict review). Never selected by an item.
pub const REVIEW_MODELS: [(BodyKey, u8, u16); 2] =
    [(BodyKey::Mithra, 6, 125), (BodyKey::Mithra, 6, 269)];

/// Digest of the composition rule and the item table a cache serves.
pub fn rules_identity() -> u64 {
    let mut text = b"ffxi-wardrobe-v1:armor-replaces-model0-pieces-after-the-face:\
        original-occlusion-display-classes:weapons-join-the-armory-with-their-banks:\
        composed-face-uv-clamped-to-the-edge:"
        .to_vec();
    text.extend(item_models::identity().to_le_bytes());
    world_core::area::fingerprint(&text)
}

fn race(body: BodyKey) -> LookRace {
    LookRace::ALL[body as usize - 1]
}

fn model_slot(slot: u8) -> Result<ModelSlot> {
    Ok(match slot {
        1 => ModelSlot::Head,
        2 => ModelSlot::Body,
        3 => ModelSlot::Hands,
        4 => ModelSlot::Legs,
        5 => ModelSlot::Feet,
        6 => ModelSlot::Main,
        7 => ModelSlot::Sub,
        8 => ModelSlot::Ranged,
        _ => return Err("Not a drawn model slot".into()),
    })
}

/// re756: the town residents' gear of `body` a wardrobe may hold
/// (`world_core::lsb_npcs::resident_models`: armor and main/sub weapons;
/// ranged models are left out, their routines are not pinned).
fn resident_candidates(body: BodyKey) -> Vec<(u8, u16)> {
    world_core::lsb_npcs::resident_models(body)
        .into_iter()
        .filter(|(slot, _)| *slot <= 7)
        .collect()
}

/// re801: the (model slot, model) of every Geomancer/Rune Fencer armor row.
pub fn expansion_candidates() -> Vec<(u8, u16)> {
    world_core::expansion_gear::rows()
        .iter()
        .flat_map(|r| {
            item_models::DRAWN
                .into_iter()
                .filter(move |slot| r.slots & (1 << *slot as u8) != 0)
                .filter_map(move |slot| item_models::model_slot(slot).map(|n| (n, r.model)))
        })
        // Armor only: a handbell's ranged routine is not pinned (as the
        // residents' ranged gear), so a bell draws nothing yet.
        .filter(|(n, _)| *n <= 5)
        .collect()
}

/// re848: the (model slot, model) of every drawn kept story reward row
/// (`world_core::kept_gear`: Sprinter's Shoes' feet 163).
pub fn kept_candidates() -> Vec<(u8, u16)> {
    world_core::kept_gear::rows()
        .iter()
        // The dropped gear's models are not baked yet: a wardrobe's scope is
        // exact, and existing ones do not hold them.
        .filter(|r| !world_core::drop_gear::contains(r.item))
        .flat_map(|r| {
            item_models::DRAWN
                .into_iter()
                .filter(move |slot| r.slots & (1 << *slot as u8) != 0)
                .filter_map(move |slot| item_models::model_slot(slot).map(|n| (n, r.model)))
        })
        .filter(|(n, model)| *n <= 5 && *model != 0)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Every (model slot, model) a body's wardrobe holds: model 0 of each armor
/// slot, every model the item table names for the body, the review
/// alternates, and (re756) every town resident's gear of the body that the
/// closed manifest pins. Sorted, unique.
pub fn scope(body: BodyKey) -> Vec<(u8, u16)> {
    scope_kept(body, true, true, true)
}

/// re829: resident pieces (race, model slot, model) the manifest pins since
/// their highlight-class (4) material blocks are admitted
/// (`original_gear::material`); a wardrobe baked earlier lacks them.
const RE829_RESIDENT_PIECES: [(u8, u8, u16); 2] = [(2, 6, 240), (7, 2, 22)];

/// [`scope`] with or without the re801 gear and the re829 resident pieces.
/// A wardrobe baked before re801 (neither) or before re829 (no re829
/// pieces) holds a narrower scope and stays readable; its outfits draw the
/// body's own piece where a model is missing ([`Wardrobe::dress`]) and its
/// armory presents no missing weapon.
pub fn scope_with(body: BodyKey, expansion: bool, re829: bool) -> Vec<(u8, u16)> {
    scope_kept(body, expansion, re829, false)
}

/// re848: [`scope_with`] with or without the kept story reward gear's
/// models ([`kept_candidates`]). A wardrobe baked before re848 lacks them
/// (except where a resident already wears the model: Hume female's feet
/// 163) and stays readable; its outfits draw the body's own piece there.
pub fn scope_kept(body: BodyKey, expansion: bool, re829: bool, kept: bool) -> Vec<(u8, u16)> {
    let mut out = item_scope(body);
    let race = race(body);
    if kept {
        out.extend(
            kept_candidates()
                .into_iter()
                .filter(|(slot, model)| source(race, *slot, *model).is_some()),
        );
    }
    out.extend(
        resident_candidates(body)
            .into_iter()
            .filter(|(slot, model)| source(race, *slot, *model).is_some())
            .filter(|(slot, model)| {
                re829 || !RE829_RESIDENT_PIECES.contains(&(race as u8, *slot, *model))
            }),
    );
    // re801: the Geomancer/Rune Fencer gear (LandSandBoat MId) a wardrobe
    // may hold; like the residents', outside the item table's identity.
    if expansion {
        out.extend(
            expansion_candidates()
                .into_iter()
                .filter(|(slot, model)| source(race, *slot, *model).is_some()),
        );
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// The item-table part of [`scope`] (model 0, the table's models, the
/// review alternates).
fn item_scope(body: BodyKey) -> Vec<(u8, u16)> {
    let mut out = Vec::new();
    for slot in item_models::DRAWN {
        let n = item_models::model_slot(slot).expect("drawn slot");
        if n <= 5 {
            out.push((n, 0));
        }
        out.extend(item_models::models(body, slot).into_iter().map(|m| (n, m)));
    }
    out.extend(
        REVIEW_MODELS
            .iter()
            .filter(|(b, _, _)| *b == body)
            .map(|(_, s, m)| (*s, *m)),
    );
    out.sort_unstable();
    out.dedup();
    out
}

/// The closed manifest row of one source.
pub(crate) fn source(race: LookRace, slot: u8, model: u16) -> Option<SourceFile> {
    let mut found = None;
    for line in SOURCES.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<_> = line.split('\t').collect();
        if f.len() != 6 {
            return None;
        }
        if f[0].parse::<u8>().ok() == Some(race as u8)
            && f[1].parse::<u8>().ok() == Some(slot)
            && f[2].parse::<u16>().ok() == Some(model)
        {
            if found.is_some() {
                return None;
            }
            found = Some(SourceFile {
                path: f[5],
                sha256: f[4],
                bytes: f[3].parse().ok()?,
            });
        }
    }
    found
}

/// Research only: every body's scope resolved through the owned client
/// tables (manifest rows `body slot model bytes sha256 path`), the battle
/// banks their main models' classes need (`combat` rows, classes the closed
/// combat manifest lacks) and each weapon's `info` bytes. Never a trust
/// grant; the closed manifests pin the result. re756: the town residents'
/// gear is resolved too; a resident model the client tables do not reach
/// is listed as a `# skipped` comment, not an error.
pub fn source_manifest(root: &Path) -> Result<String> {
    let dll = original_body::read_client(root).map(|(dll, _)| dll)?;
    let gear = pc_tables::gear_tables(&dll).map_err(|e| e.to_string())?;
    let battle = pc_tables::motion_bank(&dll, pc_tables::MotionCategory::Battle)
        .map_err(|e| e.to_string())?;
    let files = FileTables::open(root).map_err(|e| e.to_string())?;
    let observe = |id: u32| -> Result<(String, usize, String, Vec<u8>)> {
        let path = files
            .resolve(id as usize)
            .ok_or_else(|| format!("Unowned file id {id}"))?
            .relative_path();
        let (bytes, sha) = rig_probe::observe_source(root, &path)?;
        Ok((path, bytes.len(), sha, bytes))
    };
    let mut out = String::new();
    for body in BodyKey::ALL {
        let race = race(body);
        let table = &gear[race as usize - 1];
        let mut classes = std::collections::BTreeSet::new();
        let items = item_scope(body);
        let mut wanted = items.clone();
        wanted.extend(resident_candidates(body));
        wanted.sort_unstable();
        wanted.dedup();
        for (slot, model) in wanted {
            let kind = model_slot(slot)?;
            let resident = !items.contains(&(slot, model));
            let resolved = table
                .resolve(kind, model)
                .filter(|id| table.client_resolve(kind, model) == Some(*id))
                .filter(|id| files.resolve(*id as usize).is_some());
            let id = match resolved {
                Some(id) => id,
                None if resident => {
                    writeln!(
                        out,
                        "# skipped\t{}\t{slot}\t{model}\tunreachable",
                        race as u8
                    )
                    .unwrap();
                    continue;
                }
                None => {
                    return Err(format!(
                        "{race:?} {kind:?} {model} has no file or is unreachable in the client"
                    ))
                }
            };
            let (path, len, sha, bytes) = observe(id)?;
            if resident {
                // A resident piece the composition cannot draw, or a weapon
                // without its original info, is not pinned.
                let refused = match Piece::decode(&bytes) {
                    Err(e) => Some(e),
                    Ok(p) if slot >= 6 && p.info.is_none() => Some("no weapon info".into()),
                    Ok(_) => None,
                };
                if let Some(reason) = refused {
                    writeln!(out, "# skipped\t{}\t{slot}\t{model}\t{reason}", race as u8).unwrap();
                    continue;
                }
            }
            writeln!(out, "{}\t{slot}\t{model}\t{len}\t{sha}\t{path}", race as u8).unwrap();
            if slot >= 6 {
                let info = formats::equipment_info::collect(&bytes)
                    .map_err(|e| e.to_string())?
                    .map(|i| i.raw);
                if let Some(raw) = info {
                    writeln!(
                        out,
                        "# info\t{}\t{slot}\t{model}\tclass={}\tvariant={}\tshield={}\tranged={}",
                        race as u8, raw[3], raw[4], raw[5], raw[14]
                    )
                    .unwrap();
                    if slot == 6 && raw[3] != 255 {
                        classes.insert(raw[3]);
                    }
                } else {
                    writeln!(out, "# info\t{}\t{slot}\t{model}\tnone", race as u8).unwrap();
                }
            }
        }
        for class in classes {
            let ids = battle
                .resources(race, class.into())
                .map_err(|e| e.to_string())?;
            for (part, id) in ids.into_iter().enumerate() {
                let (path, len, sha, _) = observe(id.into())?;
                writeln!(
                    out,
                    "# combat\t{}\t{class}\t{part}\t{len}\t{sha}\t{path}",
                    race as u8
                )
                .unwrap();
            }
        }
    }
    Ok(out)
}

/// The weapon part of a wardrobe: battle banks of classes the body's armory
/// lacks, the shield movement clips, ranged routines of classes it lacks and
/// the hook sounds of the wardrobe's ranged models.
#[derive(Clone, Debug, PartialEq)]
pub struct Fragment {
    pub(crate) banks: Vec<Bank>,
    pub(crate) shield_moves: Vec<Motion>,
    pub(crate) ranged: Vec<Routine>,
    pub(crate) sounds: Vec<Sound>,
}

/// Models a body wears: the five armor ordinals (0 = the body's own) and the
/// weapon models (model slot 6/7/8, model).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Outfit {
    pub armor: [u16; 5],
    pub weapons: Vec<(u8, u16)>,
}
impl Outfit {
    /// Whether nothing is drawn beyond the body's own parts and armory.
    pub fn is_bare(&self) -> bool {
        self.armor == [0; 5] && self.weapons.is_empty()
    }
}

/// Equipped items in drawn-slot order: head, body, hands, legs, feet, main,
/// sub, ranged.
pub type Equipped = [Option<Item>; 8];

/// The outfit the item table gives `items` on `body`. Invisible and
/// fallback armor show the body's own piece; a fallback weapon draws no
/// real model (its authored prop stays); a hand-to-hand main model is drawn
/// on both hands.
pub fn outfit(body: BodyKey, items: &Equipped) -> Outfit {
    let mut result = Outfit::default();
    for (i, slot) in item_models::DRAWN.into_iter().enumerate() {
        let Some(item) = items[i] else {
            continue;
        };
        let Visual::Model(model) = item_models::visual(item, slot, body) else {
            continue;
        };
        let n = item_models::model_slot(slot).expect("drawn slot");
        if n <= 5 {
            result.armor[usize::from(n) - 1] = model;
            continue;
        }
        result.weapons.push((n, model));
        if slot == Slot::Main {
            if let Some(paired) = item_models::paired(item, body) {
                result.weapons.push((7, paired));
            }
        }
    }
    // A paired main occupies the sub hand.
    if result.weapons.iter().filter(|(s, _)| *s == 7).count() > 1 {
        let mut seen = false;
        result.weapons.retain(|(s, _)| {
            if *s != 7 {
                return true;
            }
            let keep = !seen;
            seen = true;
            keep
        });
    }
    result.weapons.sort_unstable();
    result.weapons.dedup();
    result
}

struct Source {
    slot: u8,
    model: u16,
    file_id: u32,
    bytes: Vec<u8>,
}

pub struct Wardrobe {
    body: BodyKey,
    /// Bit i: armor slot i + 1's model-0 piece is part of the body.
    base: u8,
    tail: usize,
    sources: Vec<Source>,
    fragment: Fragment,
    /// Research only ([`Wardrobe::research`]): never encoded or registered.
    research: bool,
    decoded: Mutex<BTreeMap<(u8, u16), Arc<Piece>>>,
    /// re756: the armories of the weapon sets dressed so far, by base
    /// armory allocation and added weapons, shared between the looks that
    /// carry the same weapons (bounded; never encoded).
    armed: Mutex<ArmedArmories>,
}

/// re756: armed armories by base armory allocation and added weapons.
type ArmedArmories = BTreeMap<(usize, Vec<(u8, u16)>), Arc<Armory>>;

/// re756: armed armories kept per wardrobe before the cache is cleared.
const ARMED_LIMIT: usize = 64;

/// The body's own model-0 pieces (from its last part backwards): the mask
/// of armor slots whose model-0 piece is part of the body and the count of
/// parts after the face.
fn base_mask(base: &AnimatedCharacter, sources: &[Source]) -> Result<(u8, usize)> {
    let mut end = base.parts.len();
    let mut mask = 0u8;
    for slot in (1..=5u8).rev() {
        let s = sources
            .iter()
            .find(|s| (s.slot, s.model) == (slot, 0))
            .ok_or("Missing model-0 source")?;
        let piece = Piece::decode(&s.bytes)?;
        let n = piece.parts.len();
        if end > n && same_parts(&base.parts[end - n..end], &piece.parts) {
            end -= n;
            mask |= 1 << (slot - 1);
        }
    }
    let tail = base.parts.len() - end;
    if end == 0 || tail == 0 {
        return Err("Body parts do not end with its model-0 armor".into());
    }
    Ok((mask, tail))
}

impl std::fmt::Debug for Wardrobe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Wardrobe")
            .field("body", &self.body)
            .field("sources", &self.sources.len())
            .finish()
    }
}

fn same_parts(a: &[CharacterMesh], b: &[CharacterMesh]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| crate::original_heads::same_part(x, y))
}

impl Wardrobe {
    pub fn body(&self) -> BodyKey {
        self.body
    }
    /// The (model slot, model) pairs held.
    /// Whether the wardrobe holds a model (re801: older bakes lack the gear).
    pub fn holds(&self, slot: u8, model: u16) -> bool {
        self.sources
            .iter()
            .any(|s| s.slot == slot && s.model == model)
    }
    pub fn models(&self) -> Vec<(u8, u16)> {
        self.sources.iter().map(|s| (s.slot, s.model)).collect()
    }
    /// Total owned source bytes held.
    pub fn source_bytes(&self) -> usize {
        self.sources.iter().map(|s| s.bytes.len()).sum()
    }
    /// Battle bank classes the fragment adds.
    pub fn bank_classes(&self) -> Vec<u8> {
        self.fragment.banks.iter().map(|b| b.class).collect()
    }
    /// Ranged classes the fragment adds.
    pub fn ranged_classes(&self) -> Vec<u8> {
        self.fragment.ranged.iter().map(|r| r.class).collect()
    }
    /// Armor slots whose model-0 piece is part of the body (1–5).
    pub fn base_slots(&self) -> Vec<u8> {
        (0..5)
            .filter(|i| self.base & (1 << i) != 0)
            .map(|i| i + 1)
            .collect()
    }

    /// Bake the wardrobe of `body` from the owned install over `base`, the
    /// body exactly as its registry cache holds it.
    pub fn bake(root: &Path, body: BodyKey, base: &AnimatedCharacter) -> Result<Self> {
        let race = race(body);
        let dll = original_body::read_client(root).map(|(dll, _)| dll)?;
        let gear = pc_tables::gear_tables(&dll).map_err(|e| e.to_string())?;
        let table = &gear[race as usize - 1];
        let files = FileTables::open(root).map_err(|e| e.to_string())?;
        let armory = base.armory().ok_or("Wardrobe body lacks an armory")?;
        let bones = base.skeleton.bones.len();
        let mut sources = Vec::new();
        for (slot, model) in scope(body) {
            let kind = model_slot(slot)?;
            let file = source(race, slot, model).ok_or_else(|| {
                format!("{race:?} slot {slot} model {model} outside the closed manifest")
            })?;
            let id = table
                .resolve(kind, model)
                .filter(|id| table.client_resolve(kind, model) == Some(*id))
                .ok_or("Unmapped wardrobe model")?;
            if files
                .resolve(id as usize)
                .is_none_or(|f| f.relative_path() != file.path)
            {
                return Err("Wardrobe table/source mismatch".into());
            }
            let bytes = rig_probe::read_source(root, file)?;
            sources.push(Source {
                slot,
                model,
                file_id: id,
                bytes,
            });
        }
        let (mask, tail) = base_mask(base, &sources)?;
        let weapons: Vec<_> = sources
            .iter()
            .filter(|s| s.slot >= 6)
            .map(|s| Ok((model_slot(s.slot)?, s.model)))
            .collect::<Result<_>>()?;
        let loaded = crate::original_armory::load_weapons(root, race, bones, &weapons)?;
        let fragment = Fragment {
            banks: loaded
                .banks
                .iter()
                .filter(|b| armory.bank(b.class).is_none())
                .cloned()
                .collect(),
            shield_moves: loaded.shield_moves.clone(),
            ranged: loaded
                .ranged
                .iter()
                .filter(|r| armory.routine(r.class).is_none())
                .cloned()
                .collect(),
            sounds: loaded.sounds.clone(),
        };
        let wardrobe = Self {
            body,
            base: mask,
            tail,
            sources,
            fragment,
            research: false,
            decoded: Mutex::new(BTreeMap::new()),
            armed: Mutex::new(BTreeMap::new()),
        };
        // Every weapon joins the body's armory on its own.
        for (slot, model) in &weapons {
            let weapon = wardrobe.weapon(*slot as u8, *model)?;
            armory.with_weapons(vec![weapon], &wardrobe.fragment, bones)?;
        }
        Ok(wardrobe)
    }

    /// Research only (Gate S4c candidate review): a wardrobe of `models`
    /// (plus model 0 of every armor slot) resolved through the owned client
    /// tables and read as observed sources, not the closed manifest, with
    /// `borrowed`'s weapon fragment. A main weapon whose class has no bank
    /// is posed with the body's first armed bank, so its model can be seen.
    /// It cannot be encoded and is never registered or used in play.
    pub fn research(
        root: &Path,
        body: BodyKey,
        base: &AnimatedCharacter,
        models: &[(u8, u16)],
        borrowed: &Wardrobe,
    ) -> Result<Self> {
        let race = race(body);
        let dll = original_body::read_client(root).map(|(dll, _)| dll)?;
        let gear = pc_tables::gear_tables(&dll).map_err(|e| e.to_string())?;
        let table = &gear[race as usize - 1];
        let files = FileTables::open(root).map_err(|e| e.to_string())?;
        let mut wanted: Vec<(u8, u16)> = (1..=5).map(|s| (s, 0)).collect();
        wanted.extend_from_slice(models);
        wanted.sort_unstable();
        wanted.dedup();
        let mut sources = Vec::new();
        for (slot, model) in wanted {
            let kind = model_slot(slot)?;
            let id = table
                .resolve(kind, model)
                .filter(|id| table.client_resolve(kind, model) == Some(*id))
                .ok_or_else(|| format!("{race:?} {kind:?} {model} unreachable"))?;
            let path = files
                .resolve(id as usize)
                .ok_or_else(|| format!("Unowned file id {id}"))?
                .relative_path();
            let (bytes, _) = rig_probe::observe_source(root, &path)?;
            sources.push(Source {
                slot,
                model,
                file_id: id,
                bytes,
            });
        }
        let (base_bits, tail) = base_mask(base, &sources)?;
        Ok(Self {
            body,
            base: base_bits,
            tail,
            sources,
            fragment: borrowed.fragment.clone(),
            research: true,
            decoded: Mutex::new(BTreeMap::new()),
            armed: Mutex::new(BTreeMap::new()),
        })
    }

    /// Every model the client tables reach in `slot` for `body` with an
    /// owned file (research).
    pub fn reachable(root: &Path, body: BodyKey, slot: u8) -> Result<Vec<u16>> {
        let dll = original_body::read_client(root).map(|(dll, _)| dll)?;
        let gear = pc_tables::gear_tables(&dll).map_err(|e| e.to_string())?;
        let table = &gear[race(body) as usize - 1];
        let kind = model_slot(slot)?;
        let files = FileTables::open(root).map_err(|e| e.to_string())?;
        Ok((0..4096u16)
            .filter(|&model| {
                table
                    .resolve(kind, model)
                    .filter(|id| table.client_resolve(kind, model) == Some(*id))
                    .is_some_and(|id| files.resolve(id as usize).is_some())
            })
            .collect())
    }

    /// Research only: a held model's parts posed with every bone at the
    /// identity (its own bind space) and its surface, so a model the clips
    /// park (a stowed ranged weapon) can be seen.
    pub fn research_static(
        &self,
        slot: u8,
        model: u16,
        bones: usize,
    ) -> Result<(engine::mesh::MeshData, engine::surface::MeshSurface)> {
        if !self.research {
            return Err("Static weapon views are research only".into());
        }
        let piece = self.piece(slot, model)?;
        let pose = vec![glam::Mat4::IDENTITY; bones];
        let mesh = crate::character::pose_mesh(&piece.parts, &pose).map_err(|e| e.to_string())?;
        let surface = crate::character::build_surface(&piece.parts, &piece.images, true)
            .map_err(|e| e.to_string())?;
        Ok((mesh, surface))
    }

    /// The original `info` bytes of a held weapon model (research notes).
    pub fn weapon_info(&self, slot: u8, model: u16) -> Result<Option<[u8; 16]>> {
        Ok(self.piece(slot, model)?.info.as_ref().map(|i| i.raw))
    }

    fn piece(&self, slot: u8, model: u16) -> Result<Arc<Piece>> {
        let mut decoded = self.decoded.lock().map_err(|_| "Wardrobe cache poisoned")?;
        if let Some(p) = decoded.get(&(slot, model)) {
            return Ok(Arc::clone(p));
        }
        let source = self
            .sources
            .iter()
            .find(|s| (s.slot, s.model) == (slot, model))
            .ok_or("Model outside this body's wardrobe")?;
        let piece = Arc::new(Piece::decode(&source.bytes)?);
        if decoded.len() >= DECODED_LIMIT {
            decoded.clear();
        }
        decoded.insert((slot, model), Arc::clone(&piece));
        Ok(piece)
    }

    fn weapon(&self, slot: u8, model: u16) -> Result<Weapon> {
        let piece = self.piece(slot, model)?;
        Ok(Weapon {
            slot,
            model,
            info: piece
                .info
                .as_ref()
                .ok_or("Wardrobe weapon lacks original info")?
                .raw,
            parts: piece
                .parts
                .iter()
                .map(|p| CharacterMesh {
                    record_offset: 0,
                    trailing_bytes: 0,
                    ..p.clone()
                })
                .collect(),
            images: piece.images.clone(),
        })
    }

    /// `base` (this body as its registry presents it, wearing any creation
    /// head) dressed in `outfit`. A new character; `base` is unchanged.
    pub fn dress(&self, base: &AnimatedCharacter, outfit: &Outfit) -> Result<AnimatedCharacter> {
        let n = base.parts.len();
        if n <= self.tail {
            return Err("Body is not this wardrobe's".into());
        }
        let face = n - self.tail;
        let mut at = face;
        let mut base_pieces: Vec<Option<Arc<Piece>>> = vec![None; 5];
        for slot in 1..=5u8 {
            if self.base & (1 << (slot - 1)) == 0 {
                continue;
            }
            let piece = self.piece(slot, 0)?;
            let len = piece.parts.len();
            if at + len > n
                || !base.parts[at..at + len]
                    .iter()
                    .zip(&piece.parts)
                    .all(|(a, b)| a.tag == b.tag && a.vertices.len() == b.vertices.len())
            {
                return Err("Body parts differ from its wardrobe base".into());
            }
            at += len;
            base_pieces[usize::from(slot) - 1] = Some(piece);
        }
        let (parts, images) = if outfit.armor == [0; 5] {
            (base.parts.clone(), base.images.clone())
        } else {
            let mut pieces = Vec::new();
            for (i, model) in outfit.armor.into_iter().enumerate() {
                if model == 0 {
                    if let Some(p) = &base_pieces[i] {
                        pieces.push(Arc::clone(p));
                    }
                } else if !self.holds(i as u8 + 1, model) {
                    // re801: a pre-re801 wardrobe lacks the gear model.
                    if let Some(p) = &base_pieces[i] {
                        pieces.push(Arc::clone(p));
                    }
                } else {
                    pieces.push(self.piece(i as u8 + 1, model)?);
                }
            }
            let face_parts = &base.parts[..face];
            let mut occluders = [false; 256];
            for part in face_parts
                .iter()
                .chain(pieces.iter().flat_map(|p| &p.parts))
            {
                occluders[original_gear::occlusion(part)? as usize] = true;
            }
            let mut parts = Vec::new();
            for part in face_parts
                .iter()
                .chain(pieces.iter().flat_map(|p| &p.parts))
            {
                let mut visible = part.clone();
                visible.faces.clear();
                for f in &part.faces {
                    if !original_gear::hidden(original_gear::display_type(f)?, &occluders) {
                        let mut f = f.clone();
                        // Gate S4c: a few composed faces reach one texel past
                        // the image edge (Tarutaru Magus Jubbah sleeves shown
                        // with Bazubands: v = 1.03125). The composed surface
                        // is clamp-addressed; the coordinate is clamped to
                        // the edge it samples.
                        if let Some(uv) = &mut f.uv {
                            for c in uv.iter_mut().flatten() {
                                *c = c.clamp(0., 1.);
                            }
                        }
                        visible.faces.push(f);
                    }
                }
                if !visible.faces.is_empty() {
                    parts.push(visible);
                }
            }
            let mut images = Vec::new();
            let used = |name: &[u8; 16]| {
                face_parts
                    .iter()
                    .flat_map(|p| &p.faces)
                    .any(|f| f.texture == Some(*name))
            };
            for (name, image) in base.images.iter().filter(|(n, _)| used(n)) {
                original_gear::merge_image(&mut images, *name, image.clone())?;
            }
            for piece in &pieces {
                for (name, image) in &piece.images {
                    original_gear::merge_image(&mut images, *name, image.clone())?;
                }
            }
            (parts, images)
        };
        let mut original = base.original.clone();
        if let Some(o) = original.as_deref_mut() {
            o.armory = None;
        }
        let mut character = AnimatedCharacter {
            binding: base.binding.clone(),
            skeleton: base.skeleton.clone(),
            parts,
            clips: base.clips.clone(),
            images,
            alternate_surface: None,
            original,
        };
        let shared = base.shared_armory().filter(|_| !self.research);
        if let Some(armory) = shared {
            // re756: a look without new weapons shares its body's armory;
            // a weapon set's armory is built once and shared by its looks.
            let added: Vec<(u8, u16)> = outfit
                .weapons
                .iter()
                .filter(|(s, m)| armory.weapon(*s, *m).is_none() && self.holds(*s, *m))
                .copied()
                .collect();
            let merged = if added.is_empty() {
                armory
            } else {
                let key = (Arc::as_ptr(&armory) as usize, added.clone());
                let cached = self
                    .armed
                    .lock()
                    .map_err(|_| "Wardrobe armory cache poisoned")?
                    .get(&key)
                    .cloned();
                match cached {
                    Some(a) => a,
                    None => {
                        let weapons = added
                            .iter()
                            .map(|(s, m)| self.weapon(*s, *m))
                            .collect::<Result<Vec<_>>>()?;
                        let built = Arc::new(armory.with_weapons(
                            weapons,
                            &self.fragment,
                            base.skeleton.bones.len(),
                        )?);
                        built
                            .validate(base.skeleton.bones.len())
                            .map_err(|_| "invalid original armory")?;
                        let mut cache = self
                            .armed
                            .lock()
                            .map_err(|_| "Wardrobe armory cache poisoned")?;
                        if cache.len() >= ARMED_LIMIT {
                            cache.clear();
                        }
                        cache.insert(key, Arc::clone(&built));
                        built
                    }
                }
            };
            character = character
                .with_shared_armory(merged)
                .map_err(|e| e.to_string())?;
        } else if let Some(armory) = base.armory() {
            let mut weapons = outfit
                .weapons
                .iter()
                .filter(|(s, m)| armory.weapon(*s, *m).is_none() && self.holds(*s, *m))
                .map(|(s, m)| self.weapon(*s, *m))
                .collect::<Result<Vec<_>>>()?;
            if self.research {
                let armed = armory
                    .banks()
                    .iter()
                    .find(|b| b.class != crate::original_armory::Armament::UNARMED.class)
                    .map(|b| (b.class, b.draws.first().map_or(0, |d| d.0)));
                for w in &mut weapons {
                    let missing = w.motion_class().is_some_and(|(class, _)| {
                        armory.bank(class).is_none()
                            && !self.fragment.banks.iter().any(|b| b.class == class)
                    });
                    if let (6, true, Some((class, variant))) = (w.slot, missing, armed) {
                        w.info[3] = class;
                        w.info[4] = variant;
                    }
                }
            }
            let merged: Armory = if weapons.is_empty() {
                armory.clone()
            } else {
                armory.with_weapons(weapons, &self.fragment, base.skeleton.bones.len())?
            };
            character = character.with_armory(merged).map_err(|e| e.to_string())?;
        } else if !outfit.weapons.is_empty() {
            return Err("Weapons need an original armory".into());
        }
        let surface = character.surface().map_err(|e| e.to_string())?;
        let mesh = character
            .mesh(crate::character::Locomotion::Idle, 0.)
            .map_err(|e| e.to_string())?;
        if surface.vertices.len() != mesh.vertices.len() || mesh.vertices.is_empty() {
            return Err("Dressed surface/mesh mismatch".into());
        }
        Ok(character)
    }

    pub fn encode(&self) -> Result<Vec<u8>> {
        if self.research {
            return Err("A research wardrobe is never encoded".into());
        }
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.extend(VERSION.to_le_bytes());
        out.extend((self.body as u16).to_le_bytes());
        out.push(self.base);
        out.push(0);
        out.extend(u32::try_from(self.tail).map_err(|_| "tail")?.to_le_bytes());
        out.extend(rules_identity().to_le_bytes());
        out.extend((self.sources.len() as u32).to_le_bytes());
        for s in &self.sources {
            out.push(s.slot);
            out.extend(s.model.to_le_bytes());
            out.extend(s.file_id.to_le_bytes());
            out.extend((s.bytes.len() as u32).to_le_bytes());
            out.extend_from_slice(&s.bytes);
        }
        let fragment = crate::bundle::encode_outfit_fragment(&self.fragment);
        out.extend((fragment.len() as u32).to_le_bytes());
        out.extend(fragment);
        let sum = world_core::area::fingerprint(&out);
        out.extend(sum.to_le_bytes());
        if out.len() > MAX_BYTES {
            return Err("Wardrobe cache exceeds its bound".into());
        }
        Ok(out)
    }

    /// Header check only: the body key.
    pub fn header(bytes: &[u8]) -> Result<BodyKey> {
        if bytes.len() < 32 || &bytes[..8] != MAGIC {
            return Err("Not a wardrobe cache".into());
        }
        if u32::from_le_bytes(bytes[8..12].try_into().unwrap()) != VERSION {
            return Err("Unknown wardrobe cache version".into());
        }
        BodyKey::decode(u16::from_le_bytes([bytes[12], bytes[13]]))
    }

    /// Decode a cache for a body whose skeleton has `bones` bones.
    pub fn decode(bytes: &[u8], bones: usize) -> Result<Self> {
        if bytes.len() > MAX_BYTES {
            return Err("Wardrobe cache exceeds its bound".into());
        }
        let body = Self::header(bytes)?;
        let (data, sum) = bytes.split_at(bytes.len() - 8);
        if world_core::area::fingerprint(data).to_le_bytes() != sum {
            return Err("Wardrobe cache checksum mismatch".into());
        }
        let mut r = Cursor { data, at: 14 };
        let head = r.take(2)?;
        let (base, pad) = (head[0], head[1]);
        let tail = r.u32()? as usize;
        let rules = u64::from_le_bytes(r.take(8)?.try_into().unwrap());
        if pad != 0 || base >= 32 || tail == 0 || rules != rules_identity() {
            return Err("Unknown wardrobe rules".into());
        }
        let count = r.u32()? as usize;
        // The newest scope whose size matches (re848, re829, re801,
        // pre-re801).
        let expected = [
            (true, true, true),
            (true, true, false),
            (true, false, false),
            (false, false, false),
        ]
        .into_iter()
        .map(|(expansion, re829, kept)| scope_kept(body, expansion, re829, kept))
        .find(|s| s.len() == count)
        .unwrap_or_else(|| scope(body));
        if count != expected.len() {
            return Err("Wardrobe sources differ from the body's scope".into());
        }
        let race = race(body);
        let mut sources = Vec::with_capacity(count);
        for key in &expected {
            let slot = r.take(1)?[0];
            let model = u16::from_le_bytes(r.take(2)?.try_into().unwrap());
            let file_id = r.u32()?;
            let len = r.u32()? as usize;
            let manifest = source(race, slot, model).ok_or("Wardrobe source outside manifest")?;
            if (slot, model) != *key || len as u64 != manifest.bytes || len > 8 * 1024 * 1024 {
                return Err("Wardrobe source differs from the closed manifest".into());
            }
            sources.push(Source {
                slot,
                model,
                file_id,
                bytes: r.take(len)?.to_vec(),
            });
        }
        let len = r.u32()? as usize;
        let rest = r.take(len)?;
        let (fragment, used) = crate::bundle::decode_outfit_fragment(rest, bones)?;
        if used != len || r.at != data.len() {
            return Err("Noncanonical wardrobe cache".into());
        }
        if fragment.banks.windows(2).any(|p| p[0].class >= p[1].class)
            || fragment.ranged.windows(2).any(|p| p[0].class >= p[1].class)
        {
            return Err("Unsorted wardrobe fragment".into());
        }
        let wardrobe = Self {
            body,
            base,
            tail,
            sources,
            fragment,
            research: false,
            decoded: Mutex::new(BTreeMap::new()),
            armed: Mutex::new(BTreeMap::new()),
        };
        if wardrobe.encode()? != bytes {
            return Err("Noncanonical wardrobe cache".into());
        }
        Ok(wardrobe)
    }
}

struct Cursor<'a> {
    data: &'a [u8],
    at: usize,
}
impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.at.checked_add(n).ok_or("Wardrobe offset overflow")?;
        let v = self
            .data
            .get(self.at..end)
            .ok_or("Truncated wardrobe cache")?;
        self.at = end;
        Ok(v)
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// re829: the two resident pieces admitted with the highlight classes
    /// widen only the Hume female and Mithra scopes; the pre-re829 scope
    /// (still readable) is one model narrower there and equal elsewhere.
    #[test]
    fn re829_resident_pieces_extend_two_scopes() {
        for body in BodyKey::ALL {
            let full = scope_with(body, true, true);
            let before = scope_with(body, true, false);
            let added: Vec<_> = full.iter().filter(|k| !before.contains(k)).collect();
            match body {
                BodyKey::HumeFemale => assert_eq!(added, [&(6, 240)]),
                BodyKey::Mithra => assert_eq!(added, [&(2, 22)]),
                _ => assert!(added.is_empty(), "{body:?} {added:?}"),
            }
            assert!(before.iter().all(|k| full.contains(k)));
            let legacy = scope_with(body, false, false);
            assert!(legacy.iter().all(|k| before.contains(k)));
        }
    }

    /// re848: Sprinter's Shoes' feet 163 joins every body's scope; the
    /// Hume female's already held it (a resident's piece), so only the
    /// other seven grow, by that one model.
    #[test]
    fn re848_kept_gear_extends_seven_scopes() {
        // Sprinter's Shoes' feet 163, and the starter outfits' model 8 of
        // the body, hands, legs and feet (`world_core::starter_outfit`).
        assert_eq!(
            kept_candidates(),
            [(2, 8), (3, 8), (4, 8), (5, 8), (5, 163)]
        );
        for body in BodyKey::ALL {
            let full = scope(body);
            let before = scope_with(body, true, true);
            let added: Vec<_> = full.iter().filter(|k| !before.contains(k)).collect();
            if body == BodyKey::HumeFemale {
                assert!(added.is_empty());
            } else {
                assert_eq!(added, [&(5, 163)], "{body:?}");
            }
            assert!(full.contains(&(5, 163)));
            assert!(before.iter().all(|k| full.contains(k)));
        }
    }

    #[test]
    fn scope_and_manifest_cover_every_table_model_on_every_body() {
        for body in BodyKey::ALL {
            let scope = scope(body);
            for slot in 1..=5 {
                assert!(scope.contains(&(slot, 0)));
            }
            for (slot, model) in &scope {
                let row = source(race(body), *slot, *model);
                assert!(row.is_some(), "{body:?} {slot} {model}");
                assert_eq!(row.unwrap().sha256.len(), 64);
            }
        }
        assert!(scope(BodyKey::Mithra).contains(&(6, 125)));
        assert!(!scope(BodyKey::Galka).contains(&(6, 125)));
    }

    #[test]
    fn outfits_follow_the_item_table() {
        let mut items: Equipped = [None; 8];
        assert!(outfit(BodyKey::Galka, &items).is_bare());
        items[1] = Some(Item::BronzeHarness);
        items[5] = Some(Item::OnionSword);
        items[6] = Some(Item::MapleShield);
        items[7] = Some(Item::Shortbow);
        let o = outfit(BodyKey::HumeMale, &items);
        assert_eq!(o.armor, [0, 15, 0, 0, 0]);
        assert_eq!(o.weapons, vec![(6, 265), (7, 36), (8, 50)]);
        // Invisible items keep the body's own piece.
        let mut items: Equipped = [None; 8];
        items[2] = Some(Item::PlatinumBangles);
        assert!(outfit(BodyKey::Mithra, &items).is_bare());
        // Gate S4c engine-authored rows: the gender-specific Dancer's pair,
        // a paired hand-to-hand main and a katana.
        let mut items: Equipped = [None; 8];
        items[1] = Some(Item::DancersCasaque);
        items[5] = Some(Item::InfernoClaws);
        assert_eq!(outfit(BodyKey::Mithra, &items).armor, [0, 211, 0, 0, 0]);
        let o = outfit(BodyKey::Galka, &items);
        assert_eq!(o.armor, [0, 210, 0, 0, 0]);
        assert_eq!(o.weapons, vec![(6, 121), (7, 121)]);
        items[5] = Some(Item::MasterKatana);
        assert_eq!(outfit(BodyKey::HumeMale, &items).weapons, vec![(6, 313)]);
    }

    #[test]
    fn registered_wardrobes_round_trip_and_reject_damage() {
        // Private version-6 registry (avatars-v19).
        let Some(path) = std::env::var_os("FFXI_WARDROBE_TEST_REGISTRY") else {
            return;
        };
        let path = std::path::PathBuf::from(path);
        let registry = crate::avatar::Registry::read(&path).unwrap();
        assert_eq!(registry.wardrobe_bodies(), BodyKey::ALL.to_vec());
        let wardrobe = registry.wardrobe(BodyKey::Galka).unwrap();
        let bytes = wardrobe.encode().unwrap();
        let base = registry
            .character(world_core::appearance::Appearance::Galka)
            .unwrap();
        let bones = base.bone_count();
        assert!(Wardrobe::decode(&bytes, bones).is_ok());
        let mut damaged = bytes.clone();
        damaged[40] ^= 1;
        assert!(Wardrobe::decode(&damaged, bones).is_err());
        assert!(Wardrobe::decode(&bytes[..bytes.len() - 1], bones).is_err());
        // Another body's wardrobe does not dress this body.
        let taru = registry.wardrobe(BodyKey::TarutaruMale).unwrap();
        let outfit = Outfit {
            armor: [15, 15, 15, 15, 15],
            weapons: Vec::new(),
        };
        assert!(taru.dress(&base, &outfit).is_err());
        let dressed = wardrobe.dress(&base, &outfit).unwrap();
        assert_ne!(dressed.parts_len(), 0);
        // The bare outfit keeps the body.
        let bare = wardrobe.dress(&base, &Outfit::default()).unwrap();
        assert_eq!(bare.surface().unwrap(), base.surface().unwrap());
    }
    #[test]
    fn rules_identity_binds_the_item_table() {
        assert_ne!(rules_identity(), item_models::identity());
        assert_eq!(rules_identity(), rules_identity());
    }
}
