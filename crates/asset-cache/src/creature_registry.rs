//! Bounded, area-local references to shared converted creature files. No DAT
//! access or name-based model inference occurs during runtime loading.
use crate::creature::{Creature, MAX_CACHE_BYTES};
use std::{
    collections::BTreeMap,
    io::Read,
    path::{Component, Path},
    sync::Arc,
};
/// 32 KiB (was 16): 512 event registry rows of about 38 bytes each.
const MAX_MANIFEST: usize = 32 * 1024;
/// re724: 32 (was 16). The event creature registry (`FFXI_EVENT_CREATURES`)
/// holds the event-only rigs plus a rig for every catalog hostile otherwise
/// drawn as a Hume stand-in (21 in all); the byte budget below is unchanged.
/// re772: 64 (was 32): a field area grown under the 384-actor bound holds
/// more species; field rigs are at most about 1 MB each, so the 128 MiB
/// total budget is unchanged.
/// re789: 128 (was 64): the event registry holds 65 rigs with the Zilart
/// event cast and battlefield opponents (about 46 MB, inside the unchanged
/// 128 MiB budget). An older engine refuses a registry above 64.
/// 256 (was 128): the event registry holds 135 rigs with the quest log's
/// monsters (about 85 MB, inside the unchanged 128 MiB budget). An older
/// engine refuses a registry above 128.
/// 512 (was 256): the event registry holds 344 rigs with the Abyssea,
/// Dynamis, Limbus, Sea and Escha monsters (about 230 MB), so the byte
/// budget is 384 MiB (was 128). An older engine refuses a registry above 256.
pub const MAX_MODELS: usize = 512;
const MAX_TOTAL: usize = 384 * 1024 * 1024;
/// re756: the town NPC model shelf (`npc.models`): one rig per owned NPC
/// model the engine draws, read only when a town shows that model.
const SHELF_MODELS: usize = 512;
const SHELF_MANIFEST: usize = 64 * 1024;
/// The most rig bytes a shelf keeps decoded beyond those actors draw.
const SHELF_TOTAL: usize = EVENT_KEPT;
/// A registry's rigs by fingerprint, and the recorded fingerprints of the
/// rigs a patched install gave another one (recorded -> actual).
#[derive(Default)]
pub struct Registry(BTreeMap<u64, Arc<Creature>>, BTreeMap<u64, u64>);
impl Registry {
    /// The fingerprints of the rigs it holds (as this install gave them).
    pub fn identities(&self) -> impl Iterator<Item = u64> + '_ {
        self.0.keys().copied()
    }
    /// The rig of `identity`, or of the rig a row records `identity` for
    /// ([`aliases`]).
    pub fn get(&self, identity: u64) -> Option<&Arc<Creature>> {
        self.0
            .get(&identity)
            .or_else(|| self.0.get(self.1.get(&identity)?))
    }
    /// Bounded manifest/path checks only. Cache bodies and fingerprints remain
    /// unverified until `read`; this is for fast catalog reference validation.
    /// The fingerprints are the rigs' own (a row's recorded one is not
    /// listed).
    pub fn references(path: &Path) -> Result<Vec<(u64, std::path::PathBuf)>, String> {
        Ok(references_bounded(path, MAX_MANIFEST, MAX_MODELS)?
            .into_iter()
            .map(|(identity, path, _)| (identity, path))
            .collect())
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let mut result = Self::default();
        let mut remaining = MAX_TOTAL;
        for (identity, source, recorded) in references_bounded(path, MAX_MANIFEST, MAX_MODELS)? {
            let limit = remaining.min(MAX_CACHE_BYTES);
            let (creature, len) = read_rig_shared(&source, identity, limit)?;
            remaining -= len;
            result.0.insert(identity, creature);
            if let Some(recorded) = recorded {
                result.1.insert(recorded, identity);
            }
        }
        Ok(result)
    }
}

/// The fingerprints the game's tables record for the rigs a patched install
/// gave another one, by the fingerprint it gave (actual -> recorded), from
/// every registry opened so far. A registry row
/// `<fingerprint>\t<path>\t<recorded>` names such a rig: the builder
/// writes the third column only when the rig key's fingerprint on the
/// player's install differs from the reference install's.
static ALIASES: std::sync::LazyLock<std::sync::Mutex<BTreeMap<u64, u64>>> =
    std::sync::LazyLock::new(Default::default);

fn remember_aliases<'a>(
    rows: impl IntoIterator<Item = &'a (u64, std::path::PathBuf, Option<u64>)>,
) {
    if let Ok(mut aliases) = ALIASES.lock() {
        for (identity, _, recorded) in rows {
            if let Some(recorded) = recorded {
                aliases.insert(*identity, *recorded);
            }
        }
    }
}

/// The fingerprint the game's tables record for a rig: `identity` itself, or
/// for a rig a patched install gave another fingerprint (a registry row's
/// third column), the recorded one.
pub fn recorded(identity: u64) -> u64 {
    ALIASES
        .lock()
        .ok()
        .and_then(|a| a.get(&identity).copied())
        .unwrap_or(identity)
}

/// `read_rig` through the opt-in decode memo (re866, `crate::decode_memo`):
/// the file is always read and budgeted; identical bytes for the same
/// identity, already decoded and fingerprint-checked, are not decoded again.
fn read_rig_shared(
    source: &Path,
    identity: u64,
    limit: usize,
) -> Result<(Arc<Creature>, usize), String> {
    static MEMO: std::sync::LazyLock<crate::decode_memo::Memo<Creature>> =
        std::sync::LazyLock::new(crate::decode_memo::Memo::new);
    let bytes = read_rig_bytes(source, limit)?;
    let creature = MEMO.get_or(&crate::decode_memo::key(identity, None, &bytes), || {
        decode_rig(&bytes, identity)
    })?;
    Ok((creature, bytes.len()))
}

fn read_rig_bytes(source: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(source)
        .map_err(|e| format!("Open registered creature: {e}"))?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > limit {
        return Err("Creature registry exceeds per-model or total cache budget.".into());
    }
    Ok(bytes)
}

fn decode_rig(bytes: &[u8], identity: u64) -> Result<Creature, String> {
    let creature = Creature::decode(bytes)?;
    if creature.identity()? != identity {
        return Err("Registered creature fingerprint mismatch.".into());
    }
    Ok(creature)
}

/// One registered rig and its encoded size, checked against its fingerprint.
fn read_rig(source: &Path, identity: u64, limit: usize) -> Result<(Creature, usize), String> {
    let bytes = read_rig_bytes(source, limit)?;
    Ok((decode_rig(&bytes, identity)?, bytes.len()))
}

/// A registry's rows: fingerprint, checked path and recorded fingerprint.
type References = Vec<(u64, std::path::PathBuf, Option<u64>)>;

fn references_bounded(path: &Path, manifest: usize, models: usize) -> Result<References, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("Open creature registry: {e}"))?
        .take(manifest as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let rows = parse_bounded(&bytes, manifest, models)?;
    let root = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| format!("Creature registry directory: {e}"))?;
    let rows: References = rows
        .into_iter()
        .map(|(identity, file, recorded)| {
            let source = root
                .join(file)
                .canonicalize()
                .map_err(|e| format!("Creature cache path: {e}"))?;
            if !source.starts_with(&root) {
                return Err("Creature cache escapes registry directory.".into());
            }
            if !source.is_file() {
                return Err("Registered creature path must be a file".into());
            }
            Ok((identity, source, recorded))
        })
        .collect::<Result<_, String>>()?;
    remember_aliases(&rows);
    Ok(rows)
}

/// re756: a lazily read creature registry (the town NPC model shelf,
/// `npc.models`, the Trust model shelf and, since the event registry grew
/// to 344 rigs, the event creature registry): the manifest and paths are
/// checked on open; a rig is read, decoded and checked against its
/// fingerprint the first time it is asked for.
///
/// The shelf keeps the rigs it decoded while their encoded total stays
/// under its budget. A rig that would pass the budget makes the shelf
/// forget the least recently asked rigs first ([`Lru`]); a forgotten rig
/// that an actor still draws stays shared (the shelf remembers it weakly
/// and hands that same rig out again), and one no actor holds is freed.
pub struct Shelf {
    references: BTreeMap<u64, std::path::PathBuf>,
    /// Recorded fingerprint -> the rig's own (a patched install's rig).
    aliases: BTreeMap<u64, u64>,
    loaded: std::sync::Mutex<Lru<Creature>>,
}
impl Shelf {
    /// The NPC and Trust model shelves (at most 512 rigs, [`EVENT_KEPT`] bytes kept).
    pub fn open(path: &Path) -> Result<Self, String> {
        Self::open_bounded(path, SHELF_MANIFEST, SHELF_MODELS, SHELF_TOTAL)
    }
    /// The event creature registry (`FFXI_EVENT_CREATURES`), read on
    /// demand: the bounds of [`Registry`], with [`EVENT_KEPT`] bytes of rigs
    /// kept decoded beyond those actors draw.
    pub fn open_event(path: &Path) -> Result<Self, String> {
        Self::open_bounded(path, MAX_MANIFEST, MAX_MODELS, EVENT_KEPT)
    }
    fn open_bounded(
        path: &Path,
        manifest: usize,
        models: usize,
        budget: usize,
    ) -> Result<Self, String> {
        let rows = references_bounded(path, manifest, models)?;
        Ok(Self {
            aliases: rows
                .iter()
                .filter_map(|(identity, _, recorded)| Some(((*recorded)?, *identity)))
                .collect(),
            references: rows
                .into_iter()
                .map(|(identity, path, _)| (identity, path))
                .collect(),
            loaded: std::sync::Mutex::new(Lru::new(budget)),
        })
    }
    /// `identity`, or the rig's own fingerprint when a row records
    /// `identity` for it.
    fn own(&self, identity: u64) -> u64 {
        match self.references.contains_key(&identity) {
            true => identity,
            false => self.aliases.get(&identity).copied().unwrap_or(identity),
        }
    }
    pub fn identities(&self) -> impl Iterator<Item = u64> + '_ {
        self.references.keys().copied()
    }
    /// Whether the registry names `identity`, as its own or its recorded
    /// fingerprint (nothing is read).
    pub fn contains(&self, identity: u64) -> bool {
        self.references.contains_key(&self.own(identity))
    }
    /// How many rigs the shelf keeps decoded, and their encoded bytes.
    pub fn kept(&self) -> (usize, usize) {
        self.loaded
            .lock()
            .map(|l| (l.entries.len(), l.total))
            .unwrap_or_default()
    }
    /// The rig of `identity` (its own or its recorded fingerprint), read on
    /// first use.
    pub fn get(&self, identity: u64) -> Result<Option<Arc<Creature>>, String> {
        let identity = self.own(identity);
        let Some(source) = self.references.get(&identity) else {
            return Ok(None);
        };
        let mut loaded = self.loaded.lock().map_err(|_| "Creature shelf poisoned")?;
        if let Some(rig) = loaded.get(identity) {
            return Ok(Some(rig));
        }
        let (creature, size) = read_rig(source, identity, MAX_CACHE_BYTES)?;
        Ok(Some(loaded.insert(identity, Arc::new(creature), size)))
    }
}

/// The rigs of the event creature registry kept decoded beyond those
/// actors draw (ENGINE-AUTHORED: 24 MiB of encoded rigs, room for an area's
/// event cast; the registry itself holds about 230 MB). A decoded rig takes
/// several times its encoded size, and with 96 MiB here the game grew by
/// more than a gigabyte over the first forty areas visited.
pub const EVENT_KEPT: usize = 24 * 1024 * 1024;

/// A bounded least-recently-used set of shared values by identity, budgeted
/// by a size per value. A value it forgets is remembered weakly, so while
/// anyone holds it the same value is handed out again (never a second copy).
pub struct Lru<T> {
    budget: usize,
    total: usize,
    clock: u64,
    entries: BTreeMap<u64, (Arc<T>, usize, u64)>,
    forgotten: BTreeMap<u64, (std::sync::Weak<T>, usize)>,
}
impl<T> Lru<T> {
    pub fn new(budget: usize) -> Self {
        Self {
            budget,
            total: 0,
            clock: 0,
            entries: BTreeMap::new(),
            forgotten: BTreeMap::new(),
        }
    }
    /// The kept or still-held value of `identity`, now the most recent.
    pub fn get(&mut self, identity: u64) -> Option<Arc<T>> {
        self.clock += 1;
        if let Some(entry) = self.entries.get_mut(&identity) {
            entry.2 = self.clock;
            return Some(entry.0.clone());
        }
        let (weak, size) = self.forgotten.remove(&identity)?;
        let value = weak.upgrade()?;
        Some(self.insert(identity, value, size))
    }
    /// Keep `value` as the most recent, forgetting the least recent values
    /// while the total passes the budget (never the one just kept).
    pub fn insert(&mut self, identity: u64, value: Arc<T>, size: usize) -> Arc<T> {
        self.clock += 1;
        if let Some(old) = self
            .entries
            .insert(identity, (value.clone(), size, self.clock))
        {
            self.total -= old.1;
        }
        self.forgotten.remove(&identity);
        self.total += size;
        while self.total > self.budget {
            let Some((&oldest, _)) = self
                .entries
                .iter()
                .filter(|(&id, _)| id != identity)
                .min_by_key(|(_, e)| e.2)
            else {
                break;
            };
            let (rig, size, _) = self.entries.remove(&oldest).expect("present");
            self.total -= size;
            self.forgotten.insert(oldest, (Arc::downgrade(&rig), size));
        }
        self.forgotten
            .retain(|_, (weak, _)| weak.strong_count() > 0);
        value
    }
    /// The identities kept (strongly), oldest first.
    pub fn kept(&self) -> Vec<u64> {
        let mut ids: Vec<_> = self.entries.iter().map(|(&id, e)| (e.2, id)).collect();
        ids.sort_unstable();
        ids.into_iter().map(|(_, id)| id).collect()
    }
}

#[cfg(test)]
fn parse(bytes: &[u8]) -> Result<Vec<(u64, &str)>, String> {
    Ok(parse_bounded(bytes, MAX_MANIFEST, MAX_MODELS)?
        .into_iter()
        .map(|(identity, file, _)| (identity, file))
        .collect())
}
/// A registry's rows: `<fingerprint>\t<relative path>`, with an optional
/// third column `<recorded fingerprint>` for a rig a patched install gave
/// another fingerprint than the game's tables record (never equal to the
/// first, never another row's fingerprint, each once).
type ParsedRow<'a> = (u64, &'a str, Option<u64>);

fn parse_bounded(
    bytes: &[u8],
    manifest: usize,
    models: usize,
) -> Result<Vec<ParsedRow<'_>>, String> {
    if bytes.len() > manifest {
        return Err(format!(
            "Creature registry exceeds {} KiB.",
            manifest / 1024
        ));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "Creature registry must be UTF-8.")?;
    let mut lines = text.lines();
    if lines.next() != Some("FFXI_CREATURES_V1") {
        return Err("Expected FFXI_CREATURES_V1 header.".into());
    }
    let mut rows = Vec::new();
    let mut identities = std::collections::BTreeSet::new();
    let mut files = std::collections::BTreeSet::new();
    for line in lines.filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (hash, rest) = line
            .split_once('\t')
            .ok_or("Registry row needs fingerprint and relative path, tab-separated.")?;
        let (file, recorded) = match rest.split_once('\t') {
            None => (rest, None),
            Some((file, r)) => {
                let recorded = u64::from_str_radix(r, 16)
                    .ok()
                    .filter(|v| r.len() == 16 && *v != 0)
                    .ok_or("Invalid recorded creature fingerprint.")?;
                (file, Some(recorded))
            }
        };
        let identity =
            u64::from_str_radix(hash, 16).map_err(|_| "Invalid creature fingerprint.")?;
        if hash.len() != 16
            || identity == 0
            || !identities.insert(identity)
            || !files.insert(file)
            || file.is_empty()
            || file.len() > 1024
            || file.chars().any(char::is_control)
            || Path::new(file)
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
            || rows.len() == models
        {
            return Err("Invalid/duplicate creature registry entry or too many models.".into());
        }
        rows.push((identity, file, recorded));
    }
    if rows.is_empty() {
        return Err("Creature registry needs at least one model.".into());
    }
    let mut recorded = std::collections::BTreeSet::new();
    for r in rows.iter().filter_map(|r| r.2) {
        if identities.contains(&r) || !recorded.insert(r) {
            return Err("Invalid recorded creature fingerprint.".into());
        }
    }
    Ok(rows)
}
#[cfg(test)]
mod tests {
    use super::*;
    /// The event registry the game recipe writes (`events:events/creatures/`:
    /// the header, then `<identity>\t<file>` per event-creatures.tsv row) is
    /// one this reader accepts: its rows and manifest fit the bounds.
    #[test]
    fn the_recipe_event_registry_fits_the_bounds() {
        let table = include_str!("../../../scripts/game-recipe/event-creatures.tsv");
        let mut manifest = String::from("FFXI_CREATURES_V1\n");
        let mut patched = manifest.clone();
        for line in table
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let f: Vec<_> = line.split('\t').collect();
            if f[0] == "identity" {
                continue;
            }
            manifest += &format!("{}\t{}\n", f[0], f[1]);
            // A patched install gives every rig another fingerprint: the
            // builder writes it and the recorded one.
            patched += &format!(
                "{:016x}\t{}\t{}\n",
                !u64::from_str_radix(f[0], 16).unwrap(),
                f[1],
                f[0]
            );
        }
        if let Err(e) = parse(manifest.as_bytes()) {
            panic!("event-creatures.tsv makes a registry the engine refuses: {e}");
        }
        if let Err(e) = parse(patched.as_bytes()) {
            panic!("a patched install's event registry is refused: {e}");
        }
    }

    /// A rig a patched install gave another fingerprint is found by the
    /// recorded one too, and creature lookups by model learn the alias.
    #[test]
    fn a_registry_row_names_the_recorded_fingerprint_of_a_changed_rig() {
        let rows = parse_bounded(
            b"FFXI_CREATURES_V1\n00000000000000a2\tmodels/a2.creature\t00000000000000a1\n\
              00000000000000b1\tmodels/b1.creature\n",
            MAX_MANIFEST,
            MAX_MODELS,
        )
        .unwrap();
        assert_eq!(rows[0], (0xa2, "models/a2.creature", Some(0xa1)));
        assert_eq!(rows[1], (0xb1, "models/b1.creature", None));
        for bad in [
            // Not 16 digits, zero, its own or another row's fingerprint, twice.
            "00000000000000a2\tm/a.creature\ta1\n",
            "00000000000000a2\tm/a.creature\t0000000000000000\n",
            "00000000000000a2\tm/a.creature\t00000000000000a2\n",
            "00000000000000a2\tm/a.creature\t00000000000000b1\n00000000000000b1\tm/b.creature\n",
            "00000000000000a2\tm/a.creature\t00000000000000a1\n00000000000000b2\tm/b.creature\t00000000000000a1\n",
            "00000000000000a2\tm/a.creature\t00000000000000a1\textra\n",
        ] {
            let text = format!("FFXI_CREATURES_V1\n{bad}");
            assert!(parse(text.as_bytes()).is_err(), "{bad:?}");
        }
        let dir = std::env::temp_dir().join(format!("creature-alias-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::write(dir.join("models/a2.creature"), b"rig").unwrap();
        std::fs::write(
            dir.join("x.creatures"),
            "FFXI_CREATURES_V1\n00000000000000a2\tmodels/a2.creature\t00000000000000a1\n",
        )
        .unwrap();
        let shelf = Shelf::open(&dir.join("x.creatures")).unwrap();
        assert!(shelf.contains(0xa2) && shelf.contains(0xa1) && !shelf.contains(0xa3));
        assert_eq!(shelf.identities().collect::<Vec<_>>(), [0xa2]);
        assert_eq!(
            Registry::references(&dir.join("x.creatures"))
                .unwrap()
                .into_iter()
                .map(|(i, _)| i)
                .collect::<Vec<_>>(),
            [0xa2]
        );
        assert_eq!(recorded(0xa2), 0xa1);
        assert_eq!(recorded(0xa3), 0xa3);
        std::fs::remove_dir_all(&dir).unwrap();
    }
    /// The shelf's LRU keeps values under its budget, forgets the least
    /// recently asked first, never the one just kept, and hands a forgotten
    /// value still held elsewhere out again instead of a second copy.
    #[test]
    fn lru_forgets_least_recent_within_budget_and_shares_held_values() {
        let mut lru = Lru::new(10);
        lru.insert(1, Arc::new("one"), 4);
        lru.insert(2, Arc::new("two"), 4);
        assert_eq!(lru.kept(), [1, 2]);
        // Asking for 1 makes 2 the least recent, so 3 forgets 2.
        assert!(lru.get(1).is_some());
        let held_three = lru.insert(3, Arc::new("three"), 4);
        assert_eq!(lru.kept(), [1, 3]);
        assert_eq!(lru.total, 8);
        // 2 is held by no one: forgotten for good.
        assert!(lru.get(2).is_none());
        // A value larger than the budget is kept alone.
        let big = lru.insert(4, Arc::new("four"), 12);
        assert_eq!(lru.kept(), [4]);
        assert_eq!(lru.total, 12);
        // 3, forgotten but held, comes back as the same value.
        let again = lru.get(3).unwrap();
        assert!(Arc::ptr_eq(&again, &held_three));
        assert_eq!(lru.kept(), [3]);
        drop(big);
        assert!(lru.get(4).is_none());
        // Re-inserting an identity replaces its size, not adds to it.
        lru.insert(3, held_three, 5);
        assert_eq!(lru.total, 5);
        assert!(lru.get(1).is_none());
    }
    #[test]
    fn registry_rejects_ambiguous_unbounded_or_escaping_references() {
        assert_eq!(
            parse(b"FFXI_CREATURES_V1\n0000000000000001\tmodels/rabbit.creature\n").unwrap(),
            vec![(1, "models/rabbit.creature")]
        );
        for row in [
            "0000000000000000\ta",
            "1\ta",
            "0000000000000001\t../a",
            "0000000000000001\t/a",
            "0000000000000001\t./a",
            "0000000000000001\t",
            "0000000000000001\ta\tb",
        ] {
            assert!(
                parse(format!("FFXI_CREATURES_V1\n{row}\n").as_bytes()).is_err(),
                "{row}"
            );
        }
        for rows in [
            "0000000000000001\ta\n0000000000000001\tb",
            "0000000000000001\ta\n0000000000000002\ta",
            "",
        ] {
            assert!(parse(format!("FFXI_CREATURES_V1\n{rows}").as_bytes()).is_err());
        }
        let rows = |n: usize| {
            (1..=n)
                .map(|i| format!("{i:016x}\t{i}.creature\n"))
                .collect::<String>()
        };
        assert_eq!(
            parse(format!("FFXI_CREATURES_V1\n{}", rows(MAX_MODELS)).as_bytes())
                .unwrap()
                .len(),
            MAX_MODELS
        );
        assert!(parse(format!("FFXI_CREATURES_V1\n{}", rows(MAX_MODELS + 1)).as_bytes()).is_err());
        assert!(parse(&vec![b' '; MAX_MANIFEST + 1]).is_err());
        // re756: the shelf's own bounds.
        let shelf = format!("FFXI_CREATURES_V1\n{}", rows(SHELF_MODELS));
        assert_eq!(
            parse_bounded(shelf.as_bytes(), SHELF_MANIFEST, SHELF_MODELS)
                .unwrap()
                .len(),
            SHELF_MODELS
        );
        let over = format!("FFXI_CREATURES_V1\n{}", rows(SHELF_MODELS + 1));
        assert!(parse_bounded(over.as_bytes(), SHELF_MANIFEST, SHELF_MODELS).is_err());
        // The shelf admits at least as many rigs as an eager registry.
        const { assert!(SHELF_MODELS >= MAX_MODELS && SHELF_MANIFEST >= MAX_MANIFEST) };
    }
}
