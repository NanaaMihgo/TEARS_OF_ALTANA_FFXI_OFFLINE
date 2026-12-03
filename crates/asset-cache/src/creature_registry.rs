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
/// The most rig bytes a shelf keeps decoded at once.
const SHELF_TOTAL: usize = 256 * 1024 * 1024;
#[derive(Default)]
pub struct Registry(BTreeMap<u64, Arc<Creature>>);
impl Registry {
    pub fn identities(&self) -> impl Iterator<Item = u64> + '_ {
        self.0.keys().copied()
    }
    pub fn get(&self, identity: u64) -> Option<&Arc<Creature>> {
        self.0.get(&identity)
    }
    /// Bounded manifest/path checks only. Cache bodies and fingerprints remain
    /// unverified until `read`; this is for fast catalog reference validation.
    pub fn references(path: &Path) -> Result<Vec<(u64, std::path::PathBuf)>, String> {
        references_bounded(path, MAX_MANIFEST, MAX_MODELS)
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let mut result = Self::default();
        let mut remaining = MAX_TOTAL;
        for (identity, source) in Self::references(path)? {
            let limit = remaining.min(MAX_CACHE_BYTES);
            let (creature, len) = read_rig_shared(&source, identity, limit)?;
            remaining -= len;
            result.0.insert(identity, creature);
        }
        Ok(result)
    }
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

fn references_bounded(
    path: &Path,
    manifest: usize,
    models: usize,
) -> Result<Vec<(u64, std::path::PathBuf)>, String> {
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
    rows.into_iter()
        .map(|(identity, file)| {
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
            Ok((identity, source))
        })
        .collect()
}

/// re756: a lazily read creature registry (the town NPC model shelf,
/// `npc.models`, at most 512 rigs): the manifest and paths are checked on
/// open; a rig is read, decoded and checked against its fingerprint the
/// first time it is asked for, and kept (shared) while the decoded total
/// stays under its budget.
pub struct Shelf {
    references: BTreeMap<u64, std::path::PathBuf>,
    loaded: std::sync::Mutex<(BTreeMap<u64, Arc<Creature>>, usize)>,
}
impl Shelf {
    pub fn open(path: &Path) -> Result<Self, String> {
        Ok(Self {
            references: references_bounded(path, SHELF_MANIFEST, SHELF_MODELS)?
                .into_iter()
                .collect(),
            loaded: std::sync::Mutex::new((BTreeMap::new(), 0)),
        })
    }
    pub fn identities(&self) -> impl Iterator<Item = u64> + '_ {
        self.references.keys().copied()
    }
    /// The rig of `identity`, read on first use.
    pub fn get(&self, identity: u64) -> Result<Option<Arc<Creature>>, String> {
        let Some(source) = self.references.get(&identity) else {
            return Ok(None);
        };
        let mut loaded = self.loaded.lock().map_err(|_| "Creature shelf poisoned")?;
        if let Some(rig) = loaded.0.get(&identity) {
            return Ok(Some(rig.clone()));
        }
        let limit = SHELF_TOTAL.saturating_sub(loaded.1).min(MAX_CACHE_BYTES);
        let (creature, size) = read_rig(source, identity, limit)?;
        let rig = Arc::new(creature);
        loaded.0.insert(identity, rig.clone());
        loaded.1 += size;
        Ok(Some(rig))
    }
}

#[cfg(test)]
fn parse(bytes: &[u8]) -> Result<Vec<(u64, &str)>, String> {
    parse_bounded(bytes, MAX_MANIFEST, MAX_MODELS)
}
fn parse_bounded(bytes: &[u8], manifest: usize, models: usize) -> Result<Vec<(u64, &str)>, String> {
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
        let (hash, file) = line
            .split_once('\t')
            .ok_or("Registry row needs fingerprint and relative path, tab-separated.")?;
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
        rows.push((identity, file));
    }
    if rows.is_empty() {
        return Err("Creature registry needs at least one model.".into());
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
        for line in table
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let f: Vec<_> = line.split('\t').collect();
            if f[0] == "identity" {
                continue;
            }
            manifest += &format!("{}\t{}\n", f[0], f[1]);
        }
        if let Err(e) = parse(manifest.as_bytes()) {
            panic!("event-creatures.tsv makes a registry the engine refuses: {e}");
        }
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
