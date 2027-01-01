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
//! registry holds the owned bytes (some tens of MiB per body), not decoded
//! images.
//!
//! Version 2 adds the gear's models ([`gear_candidates`]): between the
//! sources and the weapon fragment, a count (u32, not 0) and that many
//! records of the same shape, sorted, none of them in the scope. They have
//! no manifest row and no fixed list: the bake finds each file through the
//! install's own gear tables, leaves out (with a printed line) a model the
//! install lacks or the engine cannot draw, and the cache's checksum guards
//! the bytes. A reader takes whatever set a cache holds, so a later table
//! of gear needs no new version. A cache without them is version 1.
//!
//! Version 3 adds the motion of a one-handed weapon in each hand
//! ([`crate::original_dual`]) after the weapon fragment: its length (u32)
//! and bytes. Its gear count may be 0. A cache without it is version 1 or 2,
//! and the Sub weapon is then not drawn while its wearer fights.
use crate::{
    character::AnimatedCharacter,
    original_armory::{Armory, Bank, Pair, Weapon},
    original_body,
    original_gear::{self, Piece},
    original_ranged::{self, Routine, Sound},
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
/// A cache that also holds the gear's models.
const GEAR_VERSION: u32 = 2;
/// A cache that also holds a dual wielder's battle banks, after the weapon
/// fragment (its gear section may be empty).
const DUAL_VERSION: u32 = 3;
/// The most gear models one cache may hold.
const MAX_GEAR: usize = 4096;
/// The largest model file one cache may hold.
const MAX_SOURCE_BYTES: usize = 8 * 1024 * 1024;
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

/// re848: the kept gear's (model slot, model) that a wardrobe's pinned scope
/// holds: the starter outfits' model 8 (`world_core::starter_outfit`) and
/// Sprinter's Shoes' feet 163. Fixed: a wardrobe is told by its scope, so a
/// later piece's model stands beside it ([`gear_candidates`]).
pub fn kept_candidates() -> Vec<(u8, u16)> {
    vec![(2, 8), (3, 8), (4, 8), (5, 8), (5, 163)]
}

/// The (model slot, model) of everything the gear outside the item table
/// draws (`world_core::kept_gear`, the pieces monsters drop among it,
/// `world_core::expansion_gear` and `world_core::artifact_gear`): armor, both hands' weapons, shields and
/// ranged weapons. Sorted, unique. A bake holds those its install has and
/// the engine can draw ([`Wardrobe::bake`]).
pub fn gear_candidates() -> Vec<(u8, u16)> {
    let kept = world_core::kept_gear::rows().iter().map(|r| r.item);
    let expansion = world_core::expansion_gear::rows().iter().map(|r| r.item);
    let artifact = world_core::artifact_gear::pieces()
        .iter()
        .map(|p| p.row.item);
    // These rows name one model for every body.
    let body = BodyKey::HumeMale;
    let mut out = std::collections::BTreeSet::new();
    for item in kept.chain(expansion).chain(artifact) {
        for slot in item_models::DRAWN {
            if let Visual::Model(model) = item_models::visual(item, slot, body) {
                out.insert((item_models::model_slot(slot).expect("drawn slot"), model));
            }
        }
        out.extend(item_models::paired(item, body).map(|m| (7, m)));
    }
    out.retain(|(_, model)| *model != 0);
    out.into_iter().collect()
}

/// Every (model slot, model) of the pinned part of a body's wardrobe: model
/// 0 of each armor slot, every model the item table names for the body, the
/// review alternates, and (re756) every town resident's gear of the body
/// that the closed manifest pins. Sorted, unique.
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

/// The closed manifest row of one source (`None` also for a row that is
/// there twice).
pub(crate) fn source(race: LookRace, slot: u8, model: u16) -> Option<SourceFile> {
    type Rows = BTreeMap<(u8, u8, u16), Option<SourceFile>>;
    static ROWS: std::sync::OnceLock<Rows> = std::sync::OnceLock::new();
    let rows = ROWS.get_or_init(|| {
        let mut rows = Rows::new();
        for line in SOURCES.lines().filter(|l| !l.starts_with('#')) {
            let f: Vec<_> = line.split('\t').collect();
            let row = (|| {
                let key = (
                    f.first()?.parse().ok()?,
                    f.get(1)?.parse().ok()?,
                    f.get(2)?.parse().ok()?,
                );
                let file = SourceFile {
                    path: f.get(5)?,
                    sha256: f.get(4)?,
                    bytes: f.get(3)?.parse().ok()?,
                };
                (f.len() == 6).then_some((key, file))
            })();
            if let Some((key, file)) = row {
                rows.entry(key)
                    .and_modify(|r| *r = None)
                    .or_insert(Some(file));
            }
        }
        rows
    });
    rows.get(&(race as u8, slot, model)).copied().flatten()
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
    /// The two hands' banks of a dual wielder (empty in caches baked before
    /// them, [`DUAL_VERSION`]).
    pub(crate) dual: crate::original_dual::Dual,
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
    /// The pinned scope's sources, then the gear's.
    sources: Vec<Source>,
    /// How many of `sources` are the pinned scope's.
    pinned: usize,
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
type ArmedArmories = BTreeMap<ArmedKey, Arc<Armory>>;
/// The base armory's allocation, the added weapons and the Main and Sub
/// models of a dual wielder's pair.
type ArmedKey = (usize, Vec<(u8, u16)>, Option<(u16, u16)>);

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

/// A drawn weapon model as an armory holds it.
fn weapon_of(slot: u8, model: u16, piece: &Piece) -> Result<Weapon> {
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

/// The bake's line for a gear model it leaves out.
fn skipped(body: BodyKey, slot: u8, model: u16, reason: &str) {
    eprintln!("wardrobe {body:?}: model {model} of slot {slot} left out: {reason}");
}

/// Whether the bake can draw a gear model with what the install holds. The
/// banks and routines already tried are remembered.
struct GearProof<'a> {
    root: &'a Path,
    race: LookRace,
    bones: usize,
    /// By a main weapon's (class, draw variant).
    banks: BTreeMap<(u8, u8), Result<()>>,
    /// By a ranged weapon's class: its routine's hooks.
    routines: BTreeMap<u8, Result<Vec<[u8; 4]>>>,
}
impl<'a> GearProof<'a> {
    fn new(root: &'a Path, race: LookRace, bones: usize) -> Self {
        Self {
            root,
            race,
            bones,
            banks: BTreeMap::new(),
            routines: BTreeMap::new(),
        }
    }
    fn admits(&mut self, source: &Source) -> Result<()> {
        let piece = Piece::decode(&source.bytes)?;
        if source.slot < 6 {
            return Ok(());
        }
        let weapon = weapon_of(source.slot, source.model, &piece)?;
        if source.slot == ModelSlot::Main as u8 {
            let animation = weapon.motion_class().ok_or("it names no battle class")?;
            let (root, race) = (self.root, self.race);
            self.banks
                .entry(animation)
                .or_insert_with(|| {
                    if animation.0 == crate::original_armory::Armament::UNARMED.class {
                        return Ok(());
                    }
                    crate::original_combat::Set::load(root, race, animation)
                        .map(|_| ())
                        .map_err(|e| format!("battle class {animation:?}: {e}"))
                })
                .clone()?;
        }
        if source.slot == ModelSlot::Ranged as u8 {
            let class = weapon.ranged_class().ok_or("it names no ranged class")?;
            let (root, race, bones) = (self.root, self.race, self.bones);
            let hooks = self
                .routines
                .entry(class)
                .or_insert_with(|| {
                    let routines = original_ranged::load(root, race, bones, &[class])
                        .map_err(|e| format!("ranged class {class}: {e}"))?;
                    Ok(routines
                        .iter()
                        .flat_map(|r| r.aim_hooks.iter().chain(&r.release_hooks))
                        .map(|(_, name)| *name)
                        .collect())
                })
                .clone()?;
            original_ranged::sounds_in(root, source.model, &source.bytes, &hooks)?;
        }
        Ok(())
    }
}

/// Gives a piece's texture that another piece already names, with another
/// picture, a name of its own. The client looks a texture up in the piece's
/// own file.
fn own_textures(
    pictures: &[([u8; 16], engine::surface::RgbaImage)],
    at: u8,
    images: &Images,
) -> BTreeMap<[u8; 16], [u8; 16]> {
    let mut own = BTreeMap::new();
    for (name, image) in pictures {
        if images.iter().any(|(n, i)| n == name && i != image) {
            let mut other = *name;
            (other[14], other[15]) = (0xff, at);
            own.insert(*name, other);
        }
    }
    own
}

/// A drawn character's named textures.
type Images = Vec<([u8; 16], engine::surface::RgbaImage)>;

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
    /// Whether the wardrobe holds a model (re801: older bakes lack the gear).
    pub fn holds(&self, slot: u8, model: u16) -> bool {
        self.sources
            .iter()
            .any(|s| s.slot == slot && s.model == model)
    }
    /// The (model slot, model) pairs held, sorted.
    pub fn models(&self) -> Vec<(u8, u16)> {
        let mut out: Vec<_> = self.sources.iter().map(|s| (s.slot, s.model)).collect();
        out.sort_unstable();
        out
    }
    /// How many gear models are held beside the pinned scope (0 in a
    /// wardrobe baked before them).
    pub fn gear_models(&self) -> usize {
        self.sources.len() - self.pinned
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
    /// body exactly as its registry cache holds it. A gear model
    /// ([`gear_candidates`]) the install lacks or the engine cannot draw is
    /// left out with a printed line; the pinned scope must be whole.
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
        let pinned = sources.len();
        let scope: std::collections::BTreeSet<_> =
            sources.iter().map(|s| (s.slot, s.model)).collect();
        let mut proof = GearProof::new(root, race, bones);
        for (slot, model) in gear_candidates() {
            if scope.contains(&(slot, model)) {
                continue;
            }
            let read = || -> Result<Source> {
                let kind = model_slot(slot)?;
                let id = table
                    .resolve(kind, model)
                    .filter(|id| table.client_resolve(kind, model) == Some(*id))
                    .ok_or("the install's gear table has no such model")?;
                let path = files
                    .resolve(id as usize)
                    .ok_or("the install lacks its file")?
                    .relative_path();
                let bytes = rig_probe::read_installed(root, &path)?;
                if bytes.len() > MAX_SOURCE_BYTES {
                    return Err("its file exceeds the model bound".into());
                }
                Ok(Source {
                    slot,
                    model,
                    file_id: id,
                    bytes,
                })
            };
            match read().and_then(|s| proof.admits(&s).map(|()| s)) {
                Ok(source) => sources.push(source),
                Err(reason) => skipped(body, slot, model, &reason),
            }
        }
        let read: BTreeMap<u16, &[u8]> = sources
            .iter()
            .filter(|s| s.slot == ModelSlot::Ranged as u8)
            .map(|s| (s.model, s.bytes.as_slice()))
            .collect();
        let mut weapons = sources
            .iter()
            .filter(|s| s.slot >= 6)
            .map(|s| weapon_of(s.slot, s.model, &Piece::decode(&s.bytes)?))
            .collect::<Result<Vec<_>>>()?;
        weapons.sort_by_key(|w| (w.slot, w.model));
        let sounds = |model: u16, hooks: &[[u8; 4]]| {
            let bytes = read.get(&model).ok_or("Ranged model was not read")?;
            original_ranged::sounds_in(root, model, bytes, hooks)
        };
        let loaded = crate::original_armory::assemble_weapons(root, race, bones, weapons, &sounds)?;
        // The motion classes a Sub weapon names; a shield or the second of
        // a hand-to-hand pair names none.
        let mut hands: Vec<u8> = loaded
            .weapons
            .iter()
            .filter(|w| w.slot == ModelSlot::Sub as u8)
            .filter_map(|w| w.motion_class().map(|(class, _)| class))
            .collect();
        hands.sort_unstable();
        hands.dedup();
        let dual = crate::original_dual::Dual::load(root, race, bones, &hands);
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
            dual,
        };
        let mut wardrobe = Self {
            body,
            base: mask,
            tail,
            sources,
            pinned,
            fragment,
            research: false,
            decoded: Mutex::new(BTreeMap::new()),
            armed: Mutex::new(BTreeMap::new()),
        };
        // Every weapon joins the body's armory on its own, and every piece
        // of the gear's armor dresses the body.
        let mut refused = Vec::new();
        for (i, s) in wardrobe.sources.iter().enumerate() {
            let proven = if s.slot >= 6 {
                wardrobe.weapon(s.slot, s.model).and_then(|weapon| {
                    armory
                        .with_weapons(vec![weapon], &wardrobe.fragment, bones)
                        .map(|_| ())
                })
            } else if i >= pinned {
                let mut outfit = Outfit::default();
                outfit.armor[usize::from(s.slot) - 1] = s.model;
                wardrobe.dress(base, &outfit).map(|_| ())
            } else {
                Ok(())
            };
            match proven {
                Err(reason) if i >= pinned => {
                    skipped(body, s.slot, s.model, &reason);
                    refused.push((s.slot, s.model));
                }
                other => other?,
            }
        }
        wardrobe
            .sources
            .retain(|s| !refused.contains(&(s.slot, s.model)));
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
            pinned: sources.len(),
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
        weapon_of(slot, model, &*self.piece(slot, model)?)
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
            let mut images = Images::new();
            let used = |name: &[u8; 16]| {
                face_parts
                    .iter()
                    .flat_map(|p| &p.faces)
                    .any(|f| f.texture == Some(*name))
            };
            for (name, image) in base.images.iter().filter(|(n, _)| used(n)) {
                original_gear::merge_image(&mut images, *name, image.clone())?;
            }
            let mut renamed = Vec::with_capacity(pieces.len());
            for (at, piece) in pieces.iter().enumerate() {
                let own = own_textures(&piece.images, at as u8, &images);
                for (name, image) in &piece.images {
                    let name = own.get(name).unwrap_or(name);
                    original_gear::merge_image(&mut images, *name, image.clone())?;
                }
                renamed.push(own);
            }
            let none = BTreeMap::new();
            let mut parts = Vec::new();
            for (part, own) in face_parts.iter().map(|p| (p, &none)).chain(
                pieces
                    .iter()
                    .zip(&renamed)
                    .flat_map(|(p, own)| p.parts.iter().map(move |part| (part, own))),
            ) {
                let mut visible = part.clone();
                visible.faces.clear();
                for f in &part.faces {
                    if !original_gear::hidden(original_gear::display_type(f)?, &occluders) {
                        let mut f = f.clone();
                        if let Some(name) = f.texture.and_then(|n| own.get(&n)) {
                            f.texture = Some(*name);
                        }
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
            let pair = self.pair(&armory, outfit)?;
            let merged = if added.is_empty() && pair.is_none() {
                armory
            } else {
                let key = (
                    Arc::as_ptr(&armory) as usize,
                    added.clone(),
                    pair.as_ref().map(|(p, _)| (p.main, p.sub)),
                );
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
                        let bones = base.skeleton.bones.len();
                        let mut built = armory.with_weapons(weapons, &self.fragment, bones)?;
                        if let Some((pair, bank)) = pair {
                            built = built.with_pair(pair, bank, bones)?;
                        }
                        let built = Arc::new(built);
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

    /// The Main and Sub weapon models of `outfit` that `armory` or this
    /// wardrobe holds and the battle bank composed for them; `None` unless
    /// both are one-handed weapons whose motion the wardrobe has.
    fn pair(&self, armory: &Armory, outfit: &Outfit) -> Result<Option<(Pair, Bank)>> {
        if self.fragment.dual.is_empty() {
            return Ok(None);
        }
        let held = |slot: ModelSlot| -> Result<Option<(u16, [u8; 16])>> {
            let slot = slot as u8;
            let Some(&(_, model)) = outfit.weapons.iter().find(|(s, m)| {
                *s == slot && (armory.weapon(*s, *m).is_some() || self.holds(*s, *m))
            }) else {
                return Ok(None);
            };
            let info = match armory.weapon(slot, model) {
                Some(weapon) => weapon.info,
                None => self.weapon(slot, model)?.info,
            };
            // A shield or the second of a hand-to-hand pair names no class.
            Ok((info[3] != 255 && info[4] != 255).then_some((model, info)))
        };
        let (Some((main, right)), Some((sub, left))) =
            (held(ModelSlot::Main)?, held(ModelSlot::Sub)?)
        else {
            return Ok(None);
        };
        let dual = &self.fragment.dual;
        Ok(dual
            .compose((right[3], right[4]), (left[3], left[4]))
            .zip(dual.grips(right[6], left[6]))
            .map(|(bank, grips)| (Pair { main, sub, grips }, bank)))
    }

    pub fn encode(&self) -> Result<Vec<u8>> {
        if self.research {
            return Err("A research wardrobe is never encoded".into());
        }
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        let gear = self.gear_models() != 0;
        let dual = !self.fragment.dual.is_empty();
        let version = match (dual, gear) {
            (true, _) => DUAL_VERSION,
            (false, true) => GEAR_VERSION,
            (false, false) => VERSION,
        };
        out.extend(version.to_le_bytes());
        out.extend((self.body as u16).to_le_bytes());
        out.push(self.base);
        out.push(0);
        out.extend(u32::try_from(self.tail).map_err(|_| "tail")?.to_le_bytes());
        out.extend(rules_identity().to_le_bytes());
        out.extend((self.pinned as u32).to_le_bytes());
        for (i, s) in self.sources.iter().enumerate() {
            if i == self.pinned {
                out.extend((self.gear_models() as u32).to_le_bytes());
            }
            out.push(s.slot);
            out.extend(s.model.to_le_bytes());
            out.extend(s.file_id.to_le_bytes());
            out.extend((s.bytes.len() as u32).to_le_bytes());
            out.extend_from_slice(&s.bytes);
        }
        if dual && !gear {
            out.extend(0u32.to_le_bytes());
        }
        let fragment = crate::bundle::encode_outfit_fragment(&self.fragment);
        out.extend((fragment.len() as u32).to_le_bytes());
        out.extend(fragment);
        if dual {
            let dual = crate::bundle::encode_dual(&self.fragment.dual);
            out.extend((dual.len() as u32).to_le_bytes());
            out.extend(dual);
        }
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
        if ![VERSION, GEAR_VERSION, DUAL_VERSION].contains(&version(bytes)) {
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
            if (slot, model) != *key || len as u64 != manifest.bytes || len > MAX_SOURCE_BYTES {
                return Err("Wardrobe source differs from the closed manifest".into());
            }
            sources.push(Source {
                slot,
                model,
                file_id,
                bytes: r.take(len)?.to_vec(),
            });
        }
        let pinned = sources.len();
        if version(bytes) >= GEAR_VERSION {
            let count = r.u32()? as usize;
            if (count == 0 && version(bytes) == GEAR_VERSION) || count > MAX_GEAR {
                return Err("Noncanonical wardrobe gear count".into());
            }
            let mut last = (0, 0);
            for _ in 0..count {
                let slot = r.take(1)?[0];
                let model = u16::from_le_bytes(r.take(2)?.try_into().unwrap());
                let file_id = r.u32()?;
                let len = r.u32()? as usize;
                let key = (slot, model);
                if !(1..=8).contains(&slot)
                    || model == 0
                    || key <= last
                    || expected.binary_search(&key).is_ok()
                    || len > MAX_SOURCE_BYTES
                {
                    return Err("Noncanonical wardrobe gear model".into());
                }
                last = key;
                sources.push(Source {
                    slot,
                    model,
                    file_id,
                    bytes: r.take(len)?.to_vec(),
                });
            }
        }
        let len = r.u32()? as usize;
        let rest = r.take(len)?;
        let (mut fragment, used) = crate::bundle::decode_outfit_fragment(rest, bones)?;
        if used != len {
            return Err("Noncanonical wardrobe cache".into());
        }
        if version(bytes) == DUAL_VERSION {
            let len = r.u32()? as usize;
            let (dual, used) = crate::bundle::decode_dual(r.take(len)?, bones)?;
            if used != len {
                return Err("Noncanonical wardrobe cache".into());
            }
            fragment.dual = dual;
        }
        if r.at != data.len() {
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
            pinned,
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

/// The version word of a wardrobe cache's header.
fn version(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[8..12].try_into().unwrap())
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
    use crate::original_armory::Armament;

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

    /// A wardrobe whose sources are `models` with empty files of the pinned
    /// lengths, and `gear` beside them.
    fn hollow(body: BodyKey, models: Vec<(u8, u16)>, gear: &[(u8, u16)]) -> Wardrobe {
        let file = |slot, model, len| Source {
            slot,
            model,
            file_id: 1,
            bytes: vec![0; len],
        };
        let mut sources: Vec<_> = models
            .into_iter()
            .map(|(s, m)| file(s, m, source(race(body), s, m).unwrap().bytes as usize))
            .collect();
        let pinned = sources.len();
        sources.extend(gear.iter().map(|(s, m)| file(*s, *m, 16)));
        Wardrobe {
            body,
            base: 0b11110,
            tail: 4,
            sources,
            pinned,
            fragment: Fragment {
                banks: Vec::new(),
                shield_moves: Vec::new(),
                ranged: Vec::new(),
                sounds: Vec::new(),
                dual: Default::default(),
            },
            research: false,
            decoded: Mutex::new(BTreeMap::new()),
            armed: Mutex::new(BTreeMap::new()),
        }
    }

    /// The gear's models cover every drawn slot of every piece monsters
    /// drop, a hand-to-hand weapon on both hands.
    #[test]
    fn gear_candidates_hold_every_dropped_piece() {
        let models = gear_candidates();
        assert!(models.windows(2).all(|p| p[0] < p[1]));
        assert!(models.iter().all(|(s, m)| (1..=8).contains(s) && *m != 0));
        let mut fists = 0;
        for item in world_core::drop_gear::items() {
            let row = world_core::kept_gear::row(*item).unwrap();
            for slot in item_models::DRAWN {
                if row.model != 0 && row.slots & (1 << slot as u8) != 0 {
                    let n = item_models::model_slot(slot).unwrap();
                    assert!(models.contains(&(n, row.model)), "{item:?} {slot:?}");
                }
            }
            if let Some(model) = item_models::paired(*item, BodyKey::Galka) {
                assert!(models.contains(&(7, model)));
                let mut worn: Equipped = [None; 8];
                worn[5] = Some(*item);
                assert_eq!(
                    outfit(BodyKey::Galka, &worn).weapons,
                    [(6, model), (7, model)]
                );
                fists += 1;
            }
        }
        assert_ne!(fists, 0);
    }

    /// Every piece the gear outside the item table shows (the conquest
    /// guards' and the Assault shops' among it) has its model on every body:
    /// the install's gear table names it and its file decodes. The excepted
    /// models are of pieces newer than the reference install: its client's
    /// table ends before them or it has no file for them.
    #[test]
    fn owned_every_gear_model_is_drawn_on_every_body() {
        const NEWER: [(u8, u16); 13] = [
            (2, 579),
            (2, 581),
            (2, 8652),
            (4, 579),
            (6, 785),
            (6, 786),
            (6, 791),
            (6, 794),
            (6, 804),
            (6, 25373),
            (7, 785),
            (7, 804),
            (8, 138),
        ];
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = Path::new(&root);
        let (dll, _) = original_body::read_client(root).unwrap();
        let gear = pc_tables::gear_tables(&dll).unwrap();
        let files = FileTables::open(root).unwrap();
        let mut missing = Vec::new();
        for body in BodyKey::ALL {
            let race = race(body);
            let table = &gear[race as usize - 1];
            for (slot, model) in gear_candidates() {
                let kind = model_slot(slot).unwrap();
                let read = || -> Result<()> {
                    let id = table
                        .resolve(kind, model)
                        .filter(|id| table.client_resolve(kind, model) == Some(*id))
                        .ok_or("no table entry")?;
                    let path = files.resolve(id as usize).ok_or("no file")?.relative_path();
                    let bytes = rig_probe::read_installed(root, &path)?;
                    Piece::decode(&bytes).map(|_| ())
                };
                if let Err(reason) = read() {
                    if NEWER.contains(&(slot, model)) {
                        continue;
                    }
                    missing.push((body, slot, model, reason));
                }
            }
        }
        assert!(missing.is_empty(), "{missing:?}");
    }

    /// Every scope a wardrobe was ever baked with still reads, unchanged,
    /// as version 1; the gear beside the scope makes version 2, whatever
    /// set of it there is.
    #[test]
    fn older_wardrobes_read_and_gear_sets_are_open() {
        let body = BodyKey::Galka;
        let missing = gear_candidates()
            .into_iter()
            .find(|k| !scope(body).contains(k))
            .unwrap();
        for models in [
            scope_with(body, false, false),
            scope_with(body, true, true),
            scope(body),
        ] {
            let old = hollow(body, models, &[]).encode().unwrap();
            assert_eq!(version(&old), VERSION);
            let read = Wardrobe::decode(&old, 1).unwrap();
            assert_eq!(read.gear_models(), 0);
            assert!(!read.holds(missing.0, missing.1));
            assert_eq!(read.encode().unwrap(), old);
        }
        // A set no table names any more is read as it is.
        for gear in [&[missing][..], &[(1, 65000), (6, 65000), (8, 65000)]] {
            let new = hollow(body, scope(body), gear).encode().unwrap();
            assert_eq!(version(&new), GEAR_VERSION);
            let read = Wardrobe::decode(&new, 1).unwrap();
            assert_eq!(read.gear_models(), gear.len());
            assert!(gear.iter().all(|(s, m)| read.holds(*s, *m)));
            assert_eq!(read.encode().unwrap(), new);
            let mut damaged = new.clone();
            let at = damaged.len() - 40;
            damaged[at] ^= 1;
            assert!(Wardrobe::decode(&damaged, 1).is_err());
        }
        // The two-weapon motion makes version 3, with or without gear.
        for gear in [&[][..], &[missing]] {
            let mut new = hollow(body, scope(body), gear);
            new.fragment.dual = crate::original_dual::tests::sample();
            let new = new.encode().unwrap();
            assert_eq!(version(&new), DUAL_VERSION);
            let read = Wardrobe::decode(&new, 5).unwrap();
            assert_eq!(read.gear_models(), gear.len());
            assert_eq!(read.fragment.dual, crate::original_dual::tests::sample());
            assert_eq!(read.encode().unwrap(), new);
            // A joint outside the body is refused.
            assert!(Wardrobe::decode(&new, 4).is_err());
        }
        // Unsorted, doubled, unnumbered or pinned models are refused.
        for gear in [
            &[(6, 65000), (1, 65000)][..],
            &[(1, 65000), (1, 65000)],
            &[(1, 0)],
            &[(9, 1)],
            &[(5, 163)],
        ] {
            let bytes = hollow(body, scope(body), gear).encode().unwrap();
            assert!(Wardrobe::decode(&bytes, 1).is_err(), "{gear:?}");
        }
    }

    /// Two pieces that give one texture name to different pictures each keep
    /// their own.
    #[test]
    fn pieces_keep_their_own_picture_of_a_shared_name() {
        let picture = |v: u8| engine::surface::RgbaImage {
            width: 1,
            height: 1,
            pixels: vec![v; 4],
        };
        let (one, two) = ([1; 16], [2; 16]);
        let worn: Images = vec![(one, picture(1)), (two, picture(2))];
        let next = [(one, picture(1)), (two, picture(9))];
        let own = own_textures(&next, 3, &worn);
        assert_eq!(own.len(), 1);
        assert_eq!(own[&two][..14], two[..14]);
        assert_ne!(own[&two], two);
    }

    /// Owned data: a baked wardrobe holds the dropped gear, and the same
    /// wardrobe as an older build has it (without the gear) still reads:
    /// a dropped piece it lacks leaves the body's own in its place and shows
    /// no weapon.
    #[test]
    fn owned_older_wardrobe_dresses_in_dropped_gear_it_lacks() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = Path::new(&root);
        let body = BodyKey::Galka;
        let base =
            crate::original_avatar::load(root, world_core::appearance::Appearance::Galka).unwrap();
        let bones = base.bone_count();
        let baked = Wardrobe::bake(root, body, &base).unwrap();
        assert_ne!(baked.gear_models(), 0);
        let baked = Wardrobe::decode(&baked.encode().unwrap(), bones).unwrap();
        let mut older = Wardrobe::decode(&baked.encode().unwrap(), bones).unwrap();
        older.sources.truncate(older.pinned);
        let older = Wardrobe::decode(&older.encode().unwrap(), bones).unwrap();
        let bare = base.surface().unwrap();
        // Two one-handed weapons play the two-weapon motion with the Sub
        // weapon in hand; a shield or a hand-to-hand pair does not, and a
        // wardrobe without that motion hides the Sub weapon in battle.
        let mut plain = Wardrobe::decode(&baked.encode().unwrap(), bones).unwrap();
        plain.fragment.dual = Default::default();
        let plain = Wardrobe::decode(&plain.encode().unwrap(), bones).unwrap();
        for (weapons, dual) in [
            ([(6, 181), (7, 181)], true),
            ([(6, 181), (7, 36)], false),
            ([(6, 126), (7, 126)], false),
        ] {
            let look = Outfit {
                armor: [0; 5],
                weapons: weapons.to_vec(),
            };
            for (wardrobe, dual, hidden) in [(&baked, dual, false), (&plain, false, dual)] {
                let c = wardrobe.dress(&base, &look).unwrap();
                let armory = c.armory().unwrap();
                let armament = armory.armament(&weapons).unwrap();
                assert_eq!(armament.class == Armament::DUAL, dual, "{weapons:?}");
                assert_eq!(armory.off_hand_unposed(armament, &weapons), hidden);
            }
        }
        // The first piece of each drawn slot whose model an older one lacks.
        for (i, slot) in item_models::DRAWN.into_iter().enumerate() {
            let n = item_models::model_slot(slot).unwrap();
            let item = world_core::drop_gear::items()
                .iter()
                .find(|item| {
                    matches!(
                        item_models::visual(**item, slot, body),
                        Visual::Model(m) if baked.holds(n, m) && !older.holds(n, m)
                    )
                })
                .unwrap();
            let mut worn: Equipped = [None; 8];
            worn[i] = Some(*item);
            let look = outfit(body, &worn);
            let shown = baked.dress(&base, &look).unwrap();
            let kept = older.dress(&base, &look).unwrap();
            if n <= 5 {
                assert_ne!(shown.surface().unwrap(), bare, "{item:?}");
            } else {
                let armed =
                    |c: &AnimatedCharacter| c.armory().unwrap().armament(&look.weapons).is_some();
                assert!(armed(&shown) && !armed(&kept), "{item:?}");
            }
            assert_eq!(kept.surface().unwrap(), bare, "{item:?}");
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
