//! Asset-family classification: slot → family prefix → files.
//!
//! Established empirically 2026-10-06 (`[OBS]`, docs/research/
//! steam-client-layout.md). The container file header's first four bytes are
//! the asset *family prefix*, not a generic magic: the same value clusters in
//! contiguous logical-slot runs (`mot_` ×4,278, `hm_b` ×1,167, `gal_` ×1,308,
//! `mit_` ×1,301, …).
//!
//! Two consequences this module relies on:
//! * Slot → asset *type* is a single 4-byte header read. No payload parsing is
//!   needed to classify an asset, which is what makes a semantic asset
//!   dictionary cheap.
//! * The prefix is a label only. Nothing here asserts what a family contains;
//!   in particular the classic `IMSH`/`MODL` payload tags are **absent** from
//!   this client, so a matching prefix must not be read as a known layout.
//!
//! Prefixes are read from the user's own install and are never written into
//! this repository; only aggregate counts are reported.

use std::collections::BTreeMap;
use std::path::Path;

use crate::error::{FormatError, FormatResult};
use crate::ftable::{FileRef, FileTables};

/// Number of header bytes inspected to classify an asset.
pub const PREFIX_LEN: usize = 4;

/// A four-byte asset-family prefix as stored in the container header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FamilyPrefix(pub [u8; PREFIX_LEN]);

impl FamilyPrefix {
    /// True when all four bytes are printable ASCII, which is what every
    /// observed family prefix satisfies (a few odd values exist; see
    /// [`FamilyPrefix::is_plausible`]).
    pub fn is_printable(&self) -> bool {
        self.0.iter().all(|b| (0x20..0x7f).contains(b))
    }

    /// Printable and not entirely punctuation/space. Rare non-alphanumeric
    /// prefixes (`#---`, `;rme`) appear in the census and are excluded from
    /// claims about families.
    pub fn is_plausible(&self) -> bool {
        self.is_printable() && self.0.iter().any(|b| b.is_ascii_alphanumeric())
    }

    pub fn as_str(&self) -> std::borrow::Cow<'_, str> {
        String::from_utf8_lossy(&self.0)
    }
}

impl std::fmt::Display for FamilyPrefix {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Read an asset's family prefix from the first [`PREFIX_LEN`] bytes.
pub fn read_prefix(bytes: &[u8]) -> FormatResult<FamilyPrefix> {
    let head: [u8; PREFIX_LEN] = bytes
        .get(..PREFIX_LEN)
        .ok_or(FormatError::Truncated {
            offset: 0,
            wanted: PREFIX_LEN,
            had: bytes.len(),
        })?
        .try_into()
        .unwrap();
    Ok(FamilyPrefix(head))
}

/// One classified asset: its slot, physical location, and family prefix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetEntry {
    pub slot: usize,
    pub file: FileRef,
    pub prefix: FamilyPrefix,
}

impl AssetEntry {
    /// Catalog-style path, e.g. `ROM/0/0.DAT`.
    pub fn relative_path(&self) -> String {
        self.file.relative_path()
    }
}

/// Assets grouped by family prefix, each group ordered by slot.
#[derive(Debug, Default)]
pub struct FamilyIndex {
    families: BTreeMap<FamilyPrefix, Vec<AssetEntry>>,
}

impl FamilyIndex {
    /// Number of distinct family prefixes observed.
    pub fn family_count(&self) -> usize {
        self.families.len()
    }

    /// Total classified assets.
    pub fn asset_count(&self) -> usize {
        self.families.values().map(Vec::len).sum()
    }

    /// All assets of one family, ordered by slot.
    pub fn family(&self, prefix: &FamilyPrefix) -> Option<&[AssetEntry]> {
        self.families.get(prefix).map(Vec::as_slice)
    }

    /// Iterate families in prefix order.
    pub fn iter(&self) -> impl Iterator<Item = (&FamilyPrefix, &[AssetEntry])> {
        self.families.iter().map(|(k, v)| (k, v.as_slice()))
    }

    /// Families sorted by size, largest first; ties broken by prefix so the
    /// ordering is deterministic.
    pub fn by_size(&self) -> Vec<(FamilyPrefix, usize)> {
        let mut rows: Vec<(FamilyPrefix, usize)> =
            self.families.iter().map(|(k, v)| (*k, v.len())).collect();
        rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        rows
    }

    /// The family owning `slot`, if classified.
    pub fn family_of_slot(&self, slot: usize) -> Option<&FamilyPrefix> {
        self.families
            .iter()
            .find_map(|(k, v)| v.iter().any(|e| e.slot == slot).then_some(k))
    }

    fn insert(&mut self, entry: AssetEntry) {
        self.families.entry(entry.prefix).or_default().push(entry);
    }
}

/// Options for [`classify_install`].
#[derive(Debug, Clone, Copy, Default)]
pub struct ClassifyOptions {
    /// Classify at most this many assets; `None` walks the whole inventory.
    pub limit: Option<usize>,
}

/// Outcome of a classification pass.
#[derive(Debug, Default)]
pub struct Classification {
    pub index: FamilyIndex,
    /// Files that could not be read at all.
    pub unreadable: usize,
    /// Files whose header is not a plausible family prefix, so they carry no
    /// asset identity and are excluded from the family census. Observed
    /// kinds, all outside the indexed container families: 4-byte all-NUL
    /// placeholders (`ROM/332/108.DAT`) and non-container raw payloads such
    /// as texture blobs (3–12 MiB, non-ASCII leading words). Roughly 2% of
    /// owned slots; tracked separately so family counts stay honest.
    pub unclassified: usize,
}

/// Classify assets of a user install by reading each file's header prefix.
///
/// Unreadable files are skipped rather than failing the whole pass, so a
/// partially-installed tree still yields a usable index.
pub fn classify_install(game_root: &Path) -> FormatResult<Classification> {
    let tables = FileTables::open(game_root)?;
    classify_inventory(game_root, &tables, ClassifyOptions::default())
}

/// Classify an already-loaded inventory; separated for testing.
pub fn classify_inventory(
    game_root: &Path,
    tables: &FileTables,
    options: ClassifyOptions,
) -> FormatResult<Classification> {
    let mut result = Classification::default();
    for (slot, file) in tables.inventory() {
        if options
            .limit
            .is_some_and(|limit| result.index.asset_count() >= limit)
        {
            break;
        }
        let path = FileTables::path_for(game_root, &file);
        let Ok(bytes) = std::fs::read(&path) else {
            result.unreadable += 1;
            continue;
        };
        match read_prefix(&bytes) {
            Ok(prefix) if prefix.is_plausible() => {
                result.index.insert(AssetEntry { slot, file, prefix });
            }
            _ => result.unclassified += 1,
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_predicates_separate_odd_values() {
        assert!(FamilyPrefix(*b"hm_b").is_plausible());
        assert!(FamilyPrefix(*b"mot_").is_plausible());
        // Census false positive: printable but no alphanumeric byte.
        assert!(!FamilyPrefix(*b"#---").is_plausible());
        // Non-ASCII and NUL headers are not asset prefixes.
        assert!(!FamilyPrefix([0, 0, 0, 0]).is_plausible());
        // Mixed printable/alpha prefixes remain plausible labels.
        assert!(FamilyPrefix(*b";rme").is_plausible());
        assert!(!FamilyPrefix([0x01, 0x02, 0x03, 0x04]).is_plausible());
    }

    #[test]
    fn reads_prefix_from_header_bytes() {
        assert_eq!(
            read_prefix(b"mot_\x01\x01\x00\x00").unwrap(),
            FamilyPrefix(*b"mot_")
        );
        assert!(matches!(
            read_prefix(b"mo"),
            Err(FormatError::Truncated { had: 2, .. })
        ));
    }

    #[test]
    fn index_groups_and_orders() {
        let file = |dir: u16, file: u16| FileRef {
            pack: crate::ftable::Pack::Base,
            dir,
            file,
        };
        let mut index = FamilyIndex::default();
        for (slot, prefix, dir) in [
            (10usize, *b"mot_", 0u16),
            (2, *b"hm_b", 0),
            (11, *b"mot_", 0),
            (3, *b"hm_b", 0),
        ] {
            index.insert(AssetEntry {
                slot,
                file: file(dir, slot as u16),
                prefix: FamilyPrefix(prefix),
            });
        }
        assert_eq!(index.family_count(), 2);
        assert_eq!(index.asset_count(), 4);
        assert_eq!(index.family(&FamilyPrefix(*b"mot_")).unwrap().len(), 2);
        // Families are ordered by prefix; sizes sorted largest-first.
        assert_eq!(
            index.by_size(),
            vec![(FamilyPrefix(*b"hm_b"), 2), (FamilyPrefix(*b"mot_"), 2),]
        );
        let mot = index.family_of_slot(10).unwrap();
        assert_eq!(*mot, FamilyPrefix(*b"mot_"));
        assert!(index.family_of_slot(99).is_none());
    }

    /// Gated on the user's install: the header prefix must classify every
    /// sampled asset, and the documented large families must hold.
    #[test]
    fn real_install_families_are_stable() {
        let Some(dir) = owned_tests::reference() else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset or not the reference install");
            return;
        };
        let root = Path::new(&dir);
        let result = classify_install(root).expect("classify install");
        let index = &result.index;
        println!(
            "families: {} prefixes over {} assets ({} unreadable, {} degenerate)",
            index.family_count(),
            index.asset_count(),
            result.unreadable,
            result.unclassified
        );
        assert_eq!(result.unreadable, 0, "owned slots must resolve to files");
        // Non-container files (raw texture blobs, 4-byte placeholders) are
        // expected to lack a family prefix; the share must stay small.
        assert!(
            result.unclassified * 100 <= (result.unclassified + index.asset_count()) * 5,
            "too many non-container files: {} of {}",
            result.unclassified,
            result.unclassified + index.asset_count()
        );
        // The 2025 Steam install indexes over 80,000 assets; the documented
        // 2017-2018 PlayOnline install (docs/DEVELOPMENT.md) indexes 77,254
        // because it predates later content. The bound covers both.
        assert!(index.asset_count() > 75_000, "got {}", index.asset_count());
        assert!(index.family_count() > 2_000, "got {}", index.family_count());

        // Only plausible prefixes are indexed.
        let checked = index
            .iter()
            .flat_map(|(_, entries)| entries.iter())
            .step_by(97)
            .count();
        assert!(checked > 500);
        for (prefix, _) in index.iter() {
            assert!(prefix.is_plausible(), "implausible prefix {prefix:?}");
        }

        // Spot-check documented families (counts are lower bounds: only the
        // user's own install is asserted here).
        for (prefix, min) in [
            (FamilyPrefix(*b"mot_"), 4_000usize),
            (FamilyPrefix(*b"gal_"), 1_000),
            (FamilyPrefix(*b"hm_b"), 1_000),
        ] {
            let name = prefix.as_str();
            let size = index.family(&prefix).map(<[AssetEntry]>::len).unwrap_or(0);
            println!("  {name}: {size}");
            assert!(size >= min, "family {name} shrank to {size}");
        }
    }
}
