//! Private zone event cache (`FFXIEVNT`, Gate E1): for each chosen zone the
//! owned event script file, the English event message file and the zone's
//! entity-name file, plus every event effect file (camera shots, screen
//! fades) the zone's scripts name with a constant file index. Files are
//! stored byte for byte and re-parsed strictly on load
//! (`formats::event`), so a damaged or foreign cache is rejected.
//!
//! Version 2 (Gate E2) adds the event motion files the zones' scripts name
//! with constant ids (ops 0x5B/0x66 and the 0x5F no-yield forms; slots from
//! `formats::event::event_motion_file` / `race_motion_file`), byte for
//! byte, and the owned names of the items the engine passes as message
//! parameters (`world_core::opening::MESSAGE_ITEMS`, and since Gate N1
//! `world_core::nation_events::MESSAGE_ITEMS`).
//!
//! re781: the item table also holds the owned names of every key item
//! (the owned key-item table `formats::key_item`), under the reserved ids
//! `formats::event::text::KEY_ITEM` + id and `KEY_ITEM_WITH_ARTICLE` + id.
//! The layout and rules are unchanged (still version 2): an engine before
//! re781 reads such a cache and never looks those ids up. The plural log
//! names of the same items sit under `formats::event::text::ITEM_PLURAL` +
//! id the same way (an older cache lacks them: plural and counted item
//! segments then show the singular).
//!
//! The runtime reads only this cache (viewer `FFXI_EVENTS`); the bake reads
//! the owned install. No owned bytes are embedded here.
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use engine::event::ZoneData;
use formats::entity_names::EntityNames;
use formats::event::{self, camera, effect_family, effect_file_id, ops, script, text};
use formats::ftable::FileTables;
use world_core::area::fingerprint;

pub const MAGIC: &[u8; 8] = b"FFXIEVNT";
pub const VERSION: u32 = 2;
/// Largest accepted cache. re760: 512 MiB (was 256 MiB). v99's 60 zones
/// are 249.8 MiB and the six resident towns re757 named bring the cache to
/// 334.5 MiB. re802: 1 GiB: re800's 90 zones are 519,751,431 bytes and
/// Bastok Markets [S] and Windurst Waters [S] took them to 552,465,867,
/// over the old bound. 2 GiB: the 190 zones of the game recipe
/// (`scripts/game-recipe/events.zones`) are 1,097,636,031 bytes, over 1 GiB.
/// Still a bound: a larger file is refused before it is read, and a bake
/// that would pass it is refused before it is written.
pub const MAX_BYTES: usize = 2 * 1024 * 1024 * 1024;
/// The nine starting-city zones (South/North/Port San d'Oria, Bastok
/// Mines/Markets/Port, Windurst Waters/Port/Woods).
pub const CITY_ZONES: [u32; 9] = [230, 231, 232, 234, 235, 236, 238, 240, 241];
/// FTABLE slot of a zone's entity-name file (re816: the Adoulin block's
/// own base from zone 256, `formats::entity_names::zone_slot`).
pub fn names_slot(zone: u32) -> u32 {
    formats::entity_names::zone_slot(zone)
}

fn rules() -> u64 {
    fingerprint(b"events-v2:script-5820+z:messages-en-6420+z:names-6720+z:effects-constant-index-play-ops:motions-5b-66-5f-constant-ids:race-bank-32712:item-names-general-73:raw-files-reparsed")
}

/// One zone's cached files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneFiles {
    pub zone: u32,
    pub script: Vec<u8>,
    pub messages: Vec<u8>,
    /// The entity-name file (may be empty when the zone has none).
    pub names: Vec<u8>,
}

/// The cache contents.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cache {
    pub zones: Vec<ZoneFiles>,
    /// Effect files by FTABLE slot.
    pub effects: BTreeMap<u32, Vec<u8>>,
    /// Event motion files by FTABLE slot.
    pub motions: BTreeMap<u32, Vec<u8>>,
    /// Item id → (singular log name, article "an").
    pub items: BTreeMap<u32, (String, bool)>,
}

/// A loaded zone: parsed event data and entity display names.
#[derive(Debug, Clone)]
pub struct Zone {
    pub data: ZoneData,
    /// Entity id → display name.
    pub names: BTreeMap<u32, String>,
}

/// The loaded cache.
#[derive(Debug, Clone, Default)]
pub struct Events {
    pub zones: BTreeMap<u32, Zone>,
    /// Event motion files by FTABLE slot (checked to hold motion clips).
    pub motions: Motions,
}

/// Where each motion file's bytes lie in a cache file.
type MotionIndex = BTreeMap<u32, (usize, usize)>;

/// re850: the event motion files by FTABLE slot. A cache read from a file
/// ([`read`]) checks every motion file at load as before but keeps only
/// its place and fingerprint; the bytes are read back from the file the
/// first time an event asks for them (and kept). Before re850 all of them
/// (472 MB of the 765 MB 120-zone cache) stayed resident for the whole
/// session although an event uses a handful. A file that changed since
/// the load reads as missing (never other bytes).
#[derive(Debug, Clone, Default)]
pub struct Motions(Arc<BTreeMap<u32, Motion>>);

#[derive(Debug)]
struct Motion {
    bytes: std::sync::OnceLock<Option<Arc<[u8]>>>,
    source: Option<Source>,
}

#[derive(Debug)]
struct Source {
    path: Arc<std::path::PathBuf>,
    at: u64,
    len: usize,
    sum: u64,
}

impl Motion {
    fn loaded(bytes: Arc<[u8]>) -> Self {
        Self {
            bytes: std::sync::OnceLock::from(Some(bytes)),
            source: None,
        }
    }
    fn bytes(&self, slot: u32) -> Option<&Arc<[u8]>> {
        self.bytes
            .get_or_init(|| {
                let source = self.source.as_ref()?;
                match source.read() {
                    Ok(bytes) => Some(bytes),
                    Err(error) => {
                        log::warn!("event motion file {slot}: {error}");
                        None
                    }
                }
            })
            .as_ref()
    }
}

impl Source {
    fn read(&self) -> Result<Arc<[u8]>, String> {
        use std::io::{Seek, SeekFrom};
        let mut file = File::open(&*self.path).map_err(|e| format!("open event cache: {e}"))?;
        file.seek(SeekFrom::Start(self.at))
            .map_err(|e| format!("seek event cache: {e}"))?;
        let mut bytes = vec![0; self.len];
        file.read_exact(&mut bytes)
            .map_err(|e| format!("read event cache: {e}"))?;
        if fingerprint(&bytes) != self.sum {
            return Err("the event cache changed since it was loaded".into());
        }
        Ok(bytes.into())
    }
}

impl Motions {
    /// The file's bytes (read on first use when kept on disk).
    pub fn get(&self, slot: &u32) -> Option<&Arc<[u8]>> {
        self.0.get(slot)?.bytes(*slot)
    }
    pub fn contains_key(&self, slot: &u32) -> bool {
        self.0.contains_key(slot)
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn keys(&self) -> impl Iterator<Item = &u32> {
        self.0.keys()
    }
    /// Every file with its bytes (each read when kept on disk; one that
    /// cannot be read back is skipped).
    pub fn iter(&self) -> impl Iterator<Item = (&u32, &Arc<[u8]>)> {
        self.0
            .iter()
            .filter_map(|(slot, motion)| Some((slot, motion.bytes(*slot)?)))
    }
    /// Files whose bytes are in memory now.
    pub fn resident(&self) -> usize {
        self.0
            .values()
            .filter(|m| m.bytes.get().is_some_and(Option::is_some))
            .count()
    }
}

impl<'a> IntoIterator for &'a Motions {
    type Item = (&'a u32, &'a Arc<[u8]>);
    type IntoIter = Box<dyn Iterator<Item = Self::Item> + 'a>;
    fn into_iter(self) -> Self::IntoIter {
        Box::new(self.iter())
    }
}

impl std::ops::Index<&u32> for Motions {
    type Output = Arc<[u8]>;
    fn index(&self, slot: &u32) -> &Arc<[u8]> {
        self.get(slot).expect("event motion file")
    }
}

impl FromIterator<(u32, Arc<[u8]>)> for Motions {
    fn from_iter<I: IntoIterator<Item = (u32, Arc<[u8]>)>>(iter: I) -> Self {
        Self(Arc::new(
            iter.into_iter()
                .map(|(slot, bytes)| (slot, Motion::loaded(bytes)))
                .collect(),
        ))
    }
}

impl Events {
    pub fn zone(&self, zone: u32) -> Option<&Zone> {
        self.zones.get(&zone)
    }

    /// The event routine `name` of motion file `file`, resolved for a
    /// skeleton of `bones` bones (`None` when the file is not cached, the
    /// routine is missing or its clips do not fit the skeleton).
    pub fn routine(
        &self,
        file: u32,
        name: [u8; 4],
        bones: usize,
    ) -> Option<crate::original_emote::EventRoutine> {
        let bytes = self.motions.get(&file)?;
        crate::original_emote::EventRoutine::resolve(bytes, name, bones).ok()
    }
}

fn put(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend((bytes.len() as u32).to_le_bytes());
    out.extend(bytes);
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn u32(&mut self) -> Result<u32, String> {
        let v = self
            .b
            .get(self.at..self.at + 4)
            .ok_or("Event cache is truncated.")?;
        self.at += 4;
        Ok(u32::from_le_bytes(v.try_into().unwrap()))
    }

    fn bytes(&mut self) -> Result<&'a [u8], String> {
        let n = self.u32()? as usize;
        let v = self
            .b
            .get(self.at..self.at + n)
            .ok_or("Event cache entry is truncated.")?;
        self.at += n;
        Ok(v)
    }
}

impl Cache {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.extend(VERSION.to_le_bytes());
        out.extend(rules().to_le_bytes());
        out.extend((self.zones.len() as u32).to_le_bytes());
        for z in &self.zones {
            out.extend(z.zone.to_le_bytes());
            put(&mut out, &z.script);
            put(&mut out, &z.messages);
            put(&mut out, &z.names);
        }
        out.extend((self.effects.len() as u32).to_le_bytes());
        for (slot, bytes) in &self.effects {
            out.extend(slot.to_le_bytes());
            put(&mut out, bytes);
        }
        out.extend((self.motions.len() as u32).to_le_bytes());
        for (slot, bytes) in &self.motions {
            out.extend(slot.to_le_bytes());
            put(&mut out, bytes);
        }
        out.extend((self.items.len() as u32).to_le_bytes());
        for (id, (name, an)) in &self.items {
            out.extend(id.to_le_bytes());
            out.push(u8::from(*an));
            put(&mut out, name.as_bytes());
        }
        let sum = fingerprint(&out);
        out.extend(sum.to_le_bytes());
        out
    }

    pub fn decode(b: &[u8]) -> Result<Self, String> {
        Self::decode_with(b, None)
    }

    /// [`Self::decode`]; with `index`, the motion files are not copied but
    /// their places in `b` are recorded (re850: [`read`] keeps them on disk).
    fn decode_with(b: &[u8], mut index: Option<&mut MotionIndex>) -> Result<Self, String> {
        if b.len() > MAX_BYTES {
            return Err(too_large(b.len() as u64));
        }
        if b.len() < 32 || &b[..8] != MAGIC {
            return Err("Not a private event cache (FFXIEVNT).".into());
        }
        let (body, sum) = b.split_at(b.len() - 8);
        if fingerprint(body) != u64::from_le_bytes(sum.try_into().unwrap()) {
            return Err("Event cache checksum mismatch.".into());
        }
        let mut r = Reader { b: body, at: 8 };
        let version = r.u32()?;
        if version != VERSION {
            return Err(format!(
                "Event cache version {version} is not {VERSION}; rebake it."
            ));
        }
        let lo = r.u32()? as u64;
        let hi = r.u32()? as u64;
        if lo | hi << 32 != rules() {
            return Err("Event cache rules differ; rebake it.".into());
        }
        let mut cache = Cache::default();
        let zones = r.u32()?;
        if zones > 1000 {
            return Err("Event cache zone count.".into());
        }
        for _ in 0..zones {
            let zone = r.u32()?;
            cache.zones.push(ZoneFiles {
                zone,
                script: r.bytes()?.to_vec(),
                messages: r.bytes()?.to_vec(),
                names: r.bytes()?.to_vec(),
            });
        }
        let effects = r.u32()?;
        if effects > 100_000 {
            return Err("Event cache effect count.".into());
        }
        for _ in 0..effects {
            let slot = r.u32()?;
            cache.effects.insert(slot, r.bytes()?.to_vec());
        }
        let motions = r.u32()?;
        if motions > 100_000 {
            return Err("Event cache motion count.".into());
        }
        for _ in 0..motions {
            let slot = r.u32()?;
            let at = r.at + 4;
            let bytes = r.bytes()?;
            match index.as_deref_mut() {
                Some(index) => {
                    index.insert(slot, (at, bytes.len()));
                }
                None => {
                    cache.motions.insert(slot, bytes.to_vec());
                }
            }
        }
        let items = r.u32()?;
        if items > 100_000 {
            return Err("Event cache item count.".into());
        }
        for _ in 0..items {
            let id = r.u32()?;
            let an = *r.b.get(r.at).ok_or("Event cache is truncated.")?;
            r.at += 1;
            if an > 1 {
                return Err("Event cache item article.".into());
            }
            let name = std::str::from_utf8(r.bytes()?)
                .map_err(|_| "Event cache item name is not text.")?
                .to_string();
            cache.items.insert(id, (name, an == 1));
        }
        if r.at != body.len() {
            return Err("Event cache has trailing bytes.".into());
        }
        Ok(cache)
    }

    /// Parse everything.
    pub fn load(&self) -> Result<Events, String> {
        self.clone().into_events()
    }

    /// [`Self::load`] consuming the cache: each raw file is freed as soon
    /// as its parsed form exists (re850), so the load holds about one copy
    /// of the cache instead of the raw and the loaded copy together.
    pub fn into_events(self) -> Result<Events, String> {
        let Cache {
            zones: raw_zones,
            effects: raw_effects,
            motions: raw_motions,
            items: raw_items,
        } = self;
        let mut effects = BTreeMap::new();
        for (slot, bytes) in raw_effects {
            effects.insert(
                slot,
                camera::EffectFile::parse(&bytes)
                    .map_err(|e| format!("effect file {slot}: {e}"))?,
            );
        }
        let effects = Arc::new(effects);
        let mut motions = BTreeMap::new();
        for (slot, bytes) in raw_motions {
            if formats::motion::collect(&bytes)
                .map_err(|e| format!("motion file {slot}: {e}"))?
                .is_empty()
            {
                return Err(format!("motion file {slot} holds no clip"));
            }
            motions.insert(slot, Motion::loaded(Arc::<[u8]>::from(bytes)));
        }
        let motions = Motions(Arc::new(motions));
        let items: Arc<BTreeMap<i32, (String, bool)>> = Arc::new(
            raw_items
                .into_iter()
                .map(|(id, v)| (id as i32, v))
                .collect(),
        );
        let mut zones = BTreeMap::new();
        for z in raw_zones {
            let script = script::ScriptFile::parse(&z.script)
                .map_err(|e| format!("zone {} script: {e}", z.zone))?;
            let messages = text::MessageFile::parse(&z.messages)
                .map_err(|e| format!("zone {} messages: {e}", z.zone))?;
            let mut names = BTreeMap::new();
            if !z.names.is_empty() {
                let rows = EntityNames::decode(&z.names)
                    .map_err(|e| format!("zone {} names: {e}", z.zone))?;
                for row in rows.rows() {
                    if row.id != 0 && !row.name_bytes.is_empty() {
                        names.entry(row.id).or_insert_with(|| {
                            String::from_utf8_lossy(row.name_bytes).into_owned()
                        });
                    }
                }
            }
            zones.insert(
                z.zone,
                Zone {
                    data: ZoneData {
                        // A second event table runs as its own zone's events.
                        zone: event::table_zone(z.zone),
                        script: Arc::new(script),
                        messages: Arc::new(messages),
                        effects: effects.clone(),
                        items: items.clone(),
                    },
                    names,
                },
            );
        }
        Ok(Events { zones, motions })
    }
}

/// Effect file slots the script names with constant file-index operands.
pub fn referenced_effects(file: &script::ScriptFile) -> BTreeSet<u32> {
    let mut out = BTreeSet::new();
    for block in &file.blocks {
        let mut seen = BTreeSet::new();
        let mut todo: Vec<usize> = block.entries.iter().map(|e| e.offset as usize).collect();
        while let Some(ip) = todo.pop() {
            if !seen.insert(ip) {
                continue;
            }
            let Ok(ins) = ops::decode(&block.code, ip) else {
                continue;
            };
            if let Some(family) = effect_family(ins.op) {
                let operand = u16::from_le_bytes([block.code[ip + 1], block.code[ip + 2]]);
                if let Some(index) = (operand & 0x8000 != 0)
                    .then(|| block.constant(operand))
                    .flatten()
                    .filter(|i| *i >= 0)
                {
                    out.insert(effect_file_id(family, index as u32));
                }
            }
            match ins.flow {
                ops::Flow::Next | ops::Flow::SwitchCall { .. } => todo.push(ip + ins.len),
                ops::Flow::Jump(t) => todo.push(t as usize),
                ops::Flow::Branch(t) | ops::Flow::Call(t) => {
                    todo.push(ip + ins.len);
                    todo.push(t as usize);
                }
                _ => {}
            }
        }
    }
    out
}

/// Event motion file slots the script names with constant ids.
pub fn referenced_motions(file: &script::ScriptFile) -> BTreeSet<u32> {
    let mut out = BTreeSet::new();
    for block in &file.blocks {
        for (op, sub, at) in reachable(block) {
            // (id operand offset, race-dependent)
            let (offset, race) = match (op, sub) {
                (0x5B, _) => (1, false),
                (0x66, _) => (1, true),
                (0x5F, Some(3 | 5)) => (2, false),
                (0x5F, Some(4 | 6)) => (2, true),
                _ => continue,
            };
            let operand =
                u16::from_le_bytes([block.code[at + offset], block.code[at + offset + 1]]);
            let Some(id) = (operand & 0x8000 != 0)
                .then(|| block.constant(operand))
                .flatten()
                .filter(|i| *i >= 0)
            else {
                continue;
            };
            let slot = if race {
                event::race_motion_file(id as u32)
            } else {
                Some(event::event_motion_file(id as u32))
            };
            out.extend(slot);
        }
    }
    out
}

/// Every reachable instruction of a block: (opcode, sub-op, offset).
fn reachable(block: &script::Block) -> Vec<(u8, Option<u8>, usize)> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut todo: Vec<usize> = block.entries.iter().map(|e| e.offset as usize).collect();
    while let Some(ip) = todo.pop() {
        if !seen.insert(ip) {
            continue;
        }
        let Ok(ins) = ops::decode(&block.code, ip) else {
            continue;
        };
        out.push((ins.op, ins.sub, ip));
        match ins.flow {
            ops::Flow::Next | ops::Flow::SwitchCall { .. } => todo.push(ip + ins.len),
            ops::Flow::Jump(t) => todo.push(t as usize),
            ops::Flow::Branch(t) | ops::Flow::Call(t) => {
                todo.push(ip + ins.len);
                todo.push(t as usize);
            }
            _ => {}
        }
    }
    out
}

/// Bake from an owned install root (the `FINAL FANTASY XI` folder).
pub fn bake(root: &Path, zones: &[u32]) -> Result<Cache, String> {
    let tables = FileTables::open(root).map_err(|e| e.to_string())?;
    let read = |slot: u32| -> Result<Option<Vec<u8>>, String> {
        let Some(r) = tables.resolve(slot as usize) else {
            return Ok(None);
        };
        let path = FileTables::path_for(root, &r);
        let mut b = Vec::new();
        File::open(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?
            .take(64 * 1024 * 1024)
            .read_to_end(&mut b)
            .map_err(|e| e.to_string())?;
        Ok(Some(b))
    };
    let mut cache = Cache::default();
    let mut wanted = BTreeSet::new();
    let mut motions = BTreeSet::new();
    for &zone in zones {
        let script = read(event::script_file_id(zone))?
            .ok_or(format!("zone {zone}: no event script file"))?;
        let messages = read(event::message_file_id_english(zone))?
            .ok_or(format!("zone {zone}: no event message file"))?;
        // A second event table drives its zone's entities: their names.
        let names = read(names_slot(event::table_zone(zone)))?.unwrap_or_default();
        let parsed = script::ScriptFile::parse(&script).map_err(|e| format!("zone {zone}: {e}"))?;
        text::MessageFile::parse(&messages).map_err(|e| format!("zone {zone}: {e}"))?;
        wanted.extend(referenced_effects(&parsed));
        motions.extend(referenced_motions(&parsed));
        cache.zones.push(ZoneFiles {
            zone,
            script,
            messages,
            names,
        });
    }
    for slot in wanted {
        let Some(bytes) = read(slot)? else {
            continue;
        };
        // Only files that parse as event effect files are kept.
        if camera::EffectFile::parse(&bytes).is_ok() {
            cache.effects.insert(slot, bytes);
        } else {
            log::warn!("effect file {slot} does not parse as an event effect file; skipped");
        }
    }
    for slot in motions {
        let Some(bytes) = read(slot)? else {
            continue;
        };
        // Only files that hold motion clips are kept.
        if formats::motion::collect(&bytes).is_ok_and(|c| !c.is_empty()) {
            cache.motions.insert(slot, bytes);
        } else {
            log::warn!("motion file {slot} holds no motion clip; skipped");
        }
    }
    // Gate N1: also the items the owned mission events name.
    // And the items the quest log's events name (`world_core::quest_log`).
    let quest_items = world_core::quest_log::message_items();
    // And the conquest guards' stock, by the names of their rows.
    let conquest_items = world_core::conquest::message_items();
    let mut tables = BTreeMap::new();
    for &id in world_core::opening::MESSAGE_ITEMS
        .iter()
        .chain(world_core::nation_events::MESSAGE_ITEMS)
        .chain(world_core::sandoria_events::MESSAGE_ITEMS)
        .chain(world_core::promathia_events::MESSAGE_ITEMS)
        .chain(&quest_items)
        .chain(&conquest_items)
    {
        // Gate N2: ids from 4096 are usable items (their own table).
        let kind = formats::item_record::Kind::of_any(id);
        let later = |k| formats::item_record::Kind::LATER.contains(&k);
        let record = if kind.is_some_and(|k| k.equipment() || later(k)) {
            // re777: weapon and armour names (the Orcish Axe) from their
            // own tables, and the later tables' (the Trust ciphers). Their records carry no grammar flag the reader
            // keeps; the article is engine-authored from the first letter.
            equipment_name(root, id, &mut tables).map(|(singular, an)| (singular, Vec::new(), an))
        } else if id < formats::general_item::ROWS as u32 {
            formats::general_item::GeneralItemRecord::read_owned(root, id)
                .map(|r| (r.singular_bytes, r.plural_bytes, r.grammar_raw == 1))
                .map_err(|e| e.to_string())
        } else {
            formats::usable_item::UsableItemRecord::read_owned(root, id)
                .map(|r| (r.singular_bytes, r.plural_bytes, r.grammar_raw == 1))
                .map_err(|e| e.to_string())
        };
        match record {
            Ok((singular, plural, an)) => {
                let name = String::from_utf8_lossy(&singular).into_owned();
                cache.items.insert(id, (name, an));
                // The plural log name, for the plural and counted item
                // segments (`text::ITEM_PLURAL` + id).
                if !plural.is_empty() && plural != singular {
                    let plural = String::from_utf8_lossy(&plural).into_owned();
                    cache
                        .items
                        .insert(text::ITEM_PLURAL as u32 + id, (plural, false));
                }
            }
            Err(e) => log::warn!("item {id}: no owned name ({e})"),
        }
    }
    // re781: every key item, which the events name from the owned key-item
    // table, in the item table under `text::KEY_ITEM` + id (and
    // `KEY_ITEM_WITH_ARTICLE` + id after the article its row names).
    let bytes = read(formats::key_item::SLOT as u32)?.ok_or("no owned key-item table")?;
    let table = formats::key_item::decode(&bytes).map_err(|e| e.to_string())?;
    for row in table.iter().filter(|k| !k.name.is_empty()) {
        let name = String::from_utf8_lossy(&row.name).into_owned();
        if let Some(article) = row.article_word() {
            cache.items.insert(
                text::KEY_ITEM_WITH_ARTICLE as u32 + row.id,
                (format!("{article} {name}"), false),
            );
        }
        cache
            .items
            .insert(text::KEY_ITEM as u32 + row.id, (name, false));
    }
    Ok(cache)
}

/// Weapon, armour or later table's item `id`'s log name; `tables`: the item tables read so far,
/// by file.
fn equipment_name(
    root: &Path,
    id: u32,
    tables: &mut BTreeMap<u32, Vec<u8>>,
) -> Result<(Vec<u8>, bool), String> {
    use formats::item_record::{ItemRecord, Kind, RECORD_SIZE};
    let kind = Kind::of_any(id).ok_or("item id outside the tables")?;
    let (base, _, file) = kind.table();
    if let std::collections::btree_map::Entry::Vacant(slot) = tables.entry(file) {
        let ft = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
        let r = ft
            .resolve(file as usize)
            .ok_or("item table not in the file tables")?;
        slot.insert(
            std::fs::read(formats::ftable::FileTables::path_for(root, &r))
                .map_err(|e| e.to_string())?,
        );
    }
    let table = &tables[&file];
    let at = (id - base) as usize * RECORD_SIZE;
    let bytes = table
        .get(at..at + RECORD_SIZE)
        .ok_or("item record outside its table")?;
    let record = ItemRecord::decode(bytes, id).map_err(|e| e.to_string())?;
    let vowel = record
        .singular
        .first()
        .is_some_and(|c| b"aeiouAEIOU".contains(c));
    Ok((record.singular, vowel))
}

pub fn read(path: &Path) -> Result<Events, String> {
    let file = File::open(path).map_err(|e| format!("Open event cache: {e}"))?;
    // re760: refuse an oversized file before reading it, and read into one
    // allocation of the file's size (no doubling growth past it).
    let len = file
        .metadata()
        .map_err(|e| format!("Event cache metadata: {e}"))?
        .len();
    if len > MAX_BYTES as u64 {
        return Err(too_large(len));
    }
    let mut b = Vec::with_capacity(len as usize);
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| format!("Read bounded event cache: {e}"))?;
    // re850: the motion files are checked here and stay in the file.
    let mut index = MotionIndex::new();
    let cache = Cache::decode_with(&b, Some(&mut index))?;
    let source = Arc::new(path.to_path_buf());
    let mut motions = BTreeMap::new();
    for (slot, (at, len)) in index {
        let bytes = &b[at..at + len];
        if formats::motion::collect(bytes)
            .map_err(|e| format!("motion file {slot}: {e}"))?
            .is_empty()
        {
            return Err(format!("motion file {slot} holds no clip"));
        }
        motions.insert(
            slot,
            Motion {
                bytes: std::sync::OnceLock::new(),
                source: Some(Source {
                    path: source.clone(),
                    at: at as u64,
                    len,
                    sum: fingerprint(bytes),
                }),
            },
        );
    }
    // re760: the decoded cache holds its own copy of every other file; free
    // the raw bytes before parsing so the load's peak holds one copy.
    drop(b);
    let mut events = cache.into_events()?;
    events.motions = Motions(Arc::new(motions));
    Ok(events)
}

/// The refusal of a cache over [`MAX_BYTES`].
fn too_large(len: u64) -> String {
    format!("Event cache is {len} bytes, over its {MAX_BYTES}-byte bound.")
}

pub fn write(path: &Path, cache: &Cache) -> Result<(), String> {
    let bytes = cache.encode();
    if bytes.len() > MAX_BYTES {
        return Err(too_large(bytes.len() as u64));
    }
    crate::area::write_payload(path, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovers_all_base_motion_banks_and_rejects_unsupported_ids() {
        let ids = [69, 70, 139, 140, 209, 210, 279, 280, -1];
        let mut code = Vec::new();
        for i in 0..ids.len() {
            code.push(0x66);
            code.extend((0x8000 | i as u16).to_le_bytes());
            code.extend(event::PLAYER_ACTOR.to_le_bytes());
            code.extend(event::PLAYER_ACTOR.to_le_bytes());
            code.extend(*b"tlk0");
        }
        code.push(0x00);
        let file = script::ScriptFile {
            blocks: vec![script::Block {
                actor: event::PLAYER_ACTOR,
                entries: vec![script::Entry { offset: 0, id: 1 }],
                constants: ids.to_vec(),
                code,
            }],
        };
        assert_eq!(
            referenced_motions(&file),
            BTreeSet::from([32781, 61241, 61310, 87825, 87894, 102239, 102308])
        );
    }

    #[test]
    fn round_trips_and_rejects_damage() {
        let cache = Cache {
            zones: vec![ZoneFiles {
                zone: 230,
                script: vec![1, 2, 3],
                messages: vec![4],
                names: vec![],
            }],
            effects: BTreeMap::from([(30904, vec![9, 9])]),
            motions: BTreeMap::from([(32733, vec![1])]),
            items: BTreeMap::from([(536, ("adventurer coupon".into(), true))]),
        };
        let b = cache.encode();
        assert_eq!(Cache::decode(&b).unwrap(), cache);
        let mut bad = b.clone();
        bad[20] ^= 1;
        assert!(Cache::decode(&bad).is_err());
        assert!(Cache::decode(&b[..b.len() - 1]).is_err());
        let mut wrong = b.clone();
        wrong[8] = 1;
        let sum = fingerprint(&wrong[..wrong.len() - 8]);
        let n = wrong.len();
        wrong[n - 8..].copy_from_slice(&sum.to_le_bytes());
        assert!(Cache::decode(&wrong).unwrap_err().contains("version"));
        // Garbage files are refused at load.
        assert!(cache.load().is_err());
    }

    #[test]
    fn the_bound_admits_the_resident_towns_and_refuses_larger_files() {
        // re760: the 66-zone cache (350,715,975 bytes) fits; the bound holds.
        const { assert!(350_715_975 < MAX_BYTES) };
        // re802: re800's 90 zones with Bastok Markets [S] and Windurst
        // Waters [S] (552,465,867 bytes) fit under the raised bound.
        const { assert!(552_465_867 < MAX_BYTES) };
        // The game recipe's 190 zones (1,097,636,031 bytes) fit under 2 GiB.
        const { assert!(1_097_636_031 < MAX_BYTES) };
        const { assert!(MAX_BYTES == 2 * 1024 * 1024 * 1024) };
        let dir = std::env::temp_dir().join(format!("re760-events-bound-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("big.cache");
        let f = File::create(&path).unwrap();
        // A sparse file one byte over the bound: refused by size, unread.
        f.set_len(MAX_BYTES as u64 + 1).unwrap();
        drop(f);
        assert!(read(&path).unwrap_err().contains("bound"));
        // A small damaged file is still refused by its checksum.
        let cache = Cache::default();
        let mut b = cache.encode();
        b[20] ^= 1;
        std::fs::write(&path, &b).unwrap();
        assert!(read(&path).unwrap_err().contains("checksum"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Contract (any install from the minimum client): every zone event's
    /// presentation-mode word (op 0x38) resolves before it runs, so the
    /// engine knows whom each staged scene hides (bits 0x2 and 0x10,
    /// `engine::event::mode::hidden`). Every op 0x38 any event can reach
    /// takes a constant its block holds; the census holds plain talk (no
    /// op), PC-only words and words that hide NPCs too.
    #[test]
    fn owned_every_event_presentation_mode_resolves() {
        use engine::event::{mode, ModeOperand};
        let Some(root) = owned_tests::install() else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset");
            return;
        };
        let root = Path::new(&root);
        let tables = FileTables::open(root).unwrap();
        let (mut zones, mut events, mut staged, mut pcs, mut npcs) = (0, 0, 0, 0, 0);
        let mut unresolved = Vec::new();
        for zone in 0..300u32 {
            let Some(r) = tables.resolve(event::script_file_id(zone) as usize) else {
                continue;
            };
            let Ok(bytes) = std::fs::read(FileTables::path_for(root, &r)) else {
                continue;
            };
            let Ok(script) = script::ScriptFile::parse(&bytes) else {
                continue;
            };
            zones += 1;
            let data = ZoneData {
                zone,
                script: Arc::new(script),
                messages: Arc::new(text::MessageFile::default()),
                effects: Arc::new(BTreeMap::new()),
                items: Arc::new(BTreeMap::new()),
            };
            let ids: BTreeSet<u16> = data
                .script
                .blocks
                .iter()
                .flat_map(|b| b.entries.iter().map(|e| e.id))
                .filter(|id| *id != script::ANY_EVENT && *id != script::LABEL_ENTRY)
                .collect();
            for id in ids {
                events += 1;
                let words = data.presentation_words(id);
                staged += usize::from(!words.is_empty());
                for w in words {
                    match w.word {
                        ModeOperand::Word(word) => {
                            let hidden = mode::hidden(word);
                            pcs += usize::from(hidden.pcs);
                            npcs += usize::from(hidden.npcs);
                        }
                        other => {
                            unresolved.push(format!("{zone}/{id} {:#010x}: {other:?}", w.actor))
                        }
                    }
                }
            }
        }
        eprintln!("{zones} zones, {events} events, {staged} set a mode word ({pcs} PC-hiding, {npcs} NPC-hiding words)");
        assert!(zones >= 100, "{zones} zones with an event script");
        assert!(unresolved.is_empty(), "{unresolved:#?}");
        assert!(staged > 0 && staged < events, "most events set no word");
        assert!(
            npcs > 0 && pcs > npcs,
            "PC-only words exist beside NPC-hiding ones"
        );
    }

    #[test]
    fn owned_city_cache_loads_with_the_opening_files() {
        let Some(root) = owned_tests::reference() else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset or not the reference install");
            return;
        };
        let cache = bake(Path::new(&root), &[230]).unwrap();
        let b = cache.encode();
        let events = Cache::decode(&b).unwrap().load().unwrap();
        let zone = events.zone(230).unwrap();
        assert_eq!(zone.data.joining(503).len(), 36);
        // Shots #130 / #208 and the fades #200.
        for slot in [30834, 30912, 30904] {
            assert!(zone.data.effects.contains_key(&slot), "{slot}");
        }
        assert!(zone.names.values().any(|n| n == "Curilla"));
        // The race bank's `sl00` (id 21) and the coupon's name.
        assert!(events.motions.contains_key(&(32712 + 21)));
        // Its clips fit an Elvaan skeleton (deepest track 98), not a Hume
        // male one (93).
        let sl00 = events.routine(32712 + 21, *b"sl00", 99).unwrap();
        assert!(!sl00.steps().is_empty());
        assert!(events.routine(32712 + 21, *b"sl00", 94).is_none());
        assert_eq!(
            zone.data.items.get(&536),
            Some(&("adventurer coupon".to_string(), true))
        );
        // re781: the key items the San d'Oria events name, with their
        // owned articles.
        let key = |base: i32, id: i32| zone.data.items.get(&(base + id)).map(|v| v.0.as_str());
        assert_eq!(
            key(text::KEY_ITEM, 237),
            Some("Royal Knights' Davoi report")
        );
        assert_eq!(key(text::KEY_ITEM_WITH_ARTICLE, 268), Some("a dreamrose"));
        assert_eq!(
            key(text::KEY_ITEM_WITH_ARTICLE, 269),
            Some("an ancient San d'Orian book")
        );
        assert_eq!(
            key(text::KEY_ITEM_WITH_ARTICLE, 288),
            Some("some drops of Amnio")
        );
        // Every key item is there, apart from the item of the same number.
        assert!(key(text::KEY_ITEM, 536).is_some_and(|n| n != "adventurer coupon"));
        // re850: read from a file, the motions stay on disk until asked for
        // and then equal the in-memory load's bytes.
        let dir = std::env::temp_dir().join(format!("re850-events-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("events.cache");
        std::fs::write(&path, &b).unwrap();
        let lazy = read(&path).unwrap();
        assert_eq!(
            lazy.motions.keys().collect::<Vec<_>>(),
            events.motions.keys().collect::<Vec<_>>()
        );
        assert_eq!(lazy.motions.resident(), 0);
        assert_eq!(lazy.motions[&(32712 + 21)], events.motions[&(32712 + 21)]);
        assert_eq!(lazy.motions.resident(), 1);
        assert!(lazy.routine(32712 + 21, *b"sl00", 99).is_some());
        assert_eq!(lazy.motions.iter().count(), events.motions.len());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Aht Urhgan Whitegate's second event table (event file 1000,
    /// `formats::event::SECOND_TABLES`): every entity block in it is a
    /// Whitegate entity, it loads as Whitegate's events with Whitegate's
    /// names, and it holds the code of mission events Whitegate's own table
    /// lists only as empty entries (Naja Salaheem's 3000).
    #[test]
    fn owned_whitegate_second_table_runs_as_whitegate() {
        assert_eq!(event::table_zone(1000), 50);
        assert_eq!(event::table_zone(50), 50);
        assert_eq!(event::script_file_id(1000), 57881);
        assert_eq!(event::message_file_id_english(1000), 57945);
        let Some(root) = owned_tests::reference() else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset or not the reference install");
            return;
        };
        let cache = bake(Path::new(&root), &[50, 1000]).unwrap();
        let events = Cache::decode(&cache.encode()).unwrap().load().unwrap();
        let own = events.zone(50).unwrap();
        let second = events.zone(1000).unwrap();
        assert_eq!(second.data.zone, 50);
        assert_eq!(own.data.zone, 50);
        assert_eq!(second.names, own.names);
        assert!(second.names.values().any(|n| n == "Naja Salaheem"));
        let entities: Vec<u32> = second
            .data
            .script
            .blocks
            .iter()
            .map(|b| b.actor)
            .filter(|a| a >> 24 == 1)
            .collect();
        assert!(entities.len() > 100, "{}", entities.len());
        assert!(entities.iter().all(|a| (a >> 12) & 0xfff == 50));
        // Event 3000 (Land of Sacred Serpents): Naja Salaheem (0x0103208C)
        // takes part in the second table's scene. (That Whitegate's own
        // entry ends at once is checked with `event_run`.)
        assert!(second.data.participants(3000).contains(&0x0103_208C));
    }

    #[test]
    fn motions_kept_on_disk_read_once_and_refuse_a_changed_file() {
        let dir = std::env::temp_dir().join(format!("re850-motions-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("events.cache");
        let mut file = vec![7u8; 40];
        file.extend(b"motion bytes");
        file.extend([9u8; 8]);
        std::fs::write(&path, &file).unwrap();
        let on_disk = |at: u64, len: usize, sum: u64| Motion {
            bytes: std::sync::OnceLock::new(),
            source: Some(Source {
                path: Arc::new(path.clone()),
                at,
                len,
                sum,
            }),
        };
        let sum = fingerprint(b"motion bytes");
        let motions = Motions(Arc::new(BTreeMap::from([
            (5, on_disk(40, 12, sum)),
            (6, Motion::loaded(Arc::from(&b"in memory"[..]))),
        ])));
        assert_eq!(motions.resident(), 1);
        assert!(motions.contains_key(&5) && !motions.contains_key(&7));
        assert_eq!(&*motions[&5], b"motion bytes");
        assert_eq!(motions.resident(), 2);
        // A clone shares the bytes read.
        let shared = motions.clone();
        assert_eq!(shared.resident(), 2);
        assert_eq!(shared.iter().count(), 2);
        // The file changed after the load: the motion reads as missing.
        file[44] ^= 1;
        std::fs::write(&path, &file).unwrap();
        let changed = Motions(Arc::new(BTreeMap::from([(5, on_disk(40, 12, sum))])));
        assert!(changed.get(&5).is_none());
        assert_eq!(changed.iter().count(), 0);
        // Out of the file's bounds: missing, never a panic.
        let short = Motions(Arc::new(BTreeMap::from([(5, on_disk(1000, 12, sum))])));
        assert!(short.get(&5).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
