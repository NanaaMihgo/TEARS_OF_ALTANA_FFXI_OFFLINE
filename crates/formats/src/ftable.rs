//! `FTABLE`/`VTABLE` — the modern Steam client's slot → physical-file index.
//!
//! Cracked empirically on 2026-10-06 against a user-owned install
//! (see `docs/research/steam-client-layout.md`, `[OBS]` log in
//! `docs/research/provenance.md`). Structure, derived purely from
//! observation of the tables + 85k content checks:
//!
//! * There are up to 9 table *pairs*: the base pair at the game root
//!   (`FTABLE.DAT` + `VTABLE.DAT`) and one pair per expansion pack folder
//!   (`ROMn/FTABLEn.DAT` + `ROMn/VTABLEn.DAT`, n = 2..9).
//! * `FTABLE` = little-endian `u16` array; `VTABLE` = `u8` array, both
//!   exactly 109,401 entries — a logical **slot space** shared by all pairs.
//! * `VTABLEn[slot] == n` (base uses `1`) means *this pack owns the slot*
//!   and `FTABLEn[slot]` is its physical **file id**; every slot has at most
//!   one owner (observed: exactly one across 85,230 live slots).
//! * A file id decomposes as `dir = id / 128`, `file = id % 128`, addressing
//!   `<ROM|ROMn>/<dir>/<file>.DAT` (observed geometry: base has 384 dirs ×
//!   ≤128 files; pack folders have their own smaller dir counts).
//! * Validation performed: 100% of owned slots resolve to files present on
//!   disk; consecutive slot ranges cluster by content 4CC (e.g. 768-slot
//!   runs of `hm_b`/`hf_b`/`em_b`/`ef_b`/`tr_b` model-part families).

use std::path::{Path, PathBuf};

use crate::error::{FormatError, FormatResult};

/// Number of slots in the shared logical space (table length) of the later
/// observed client.
pub const SLOT_COUNT: usize = 109_401;
/// The table length of the oldest client the engine supports. A later client
/// appends slots (observed: 102,961 and 109,401); a shorter table is an
/// older client ([`crate::client_profile`]).
pub const MIN_SLOT_COUNT: usize = 102_961;
/// Files per ROM directory (file-id low bits).
pub const FILES_PER_DIR: u16 = 128;

/// re767: the first non-PC model id of the later model range.
pub const LATER_MODELS: u16 = 1500;
/// re767: the slot of the later range's first model ([`LATER_MODELS`]).
pub const LATER_MODEL_SLOT: u32 = 51_795;

/// re816: the FTABLE slot of a zone's own file (geometry, weather, its
/// drawn models): 100 + zone below 256; the Seekers of Adoulin block (zones
/// 256-999) starts at 83891 (owned install: `ROM9/0/3.DAT` is Western
/// Adoulin's, `ROM9/0/8.DAT` Ceizak Battlegrounds').
pub fn zone_slot(zone: u32) -> usize {
    match zone {
        256..=999 => 83635 + zone as usize,
        _ => 100 + zone as usize,
    }
}

/// re767: the logical slot of a non-PC (monster or NPC) model id: 1300 +
/// id below [`LATER_MODELS`], else [`LATER_MODEL_SLOT`] + (id - 1500).
///
/// `[OBS]` on the owned install: slots 1300 + id hold one rig each for ids
/// up to at least 1499, while slot 2800 (1300 + 1500) and the slots of the
/// LandSandBoat look models 2012-2249 hold effect files with no rig; under
/// the later base those ids hold rigs whose skeleton sizes match their
/// family's classic models (orc 2037/2043/2049: 95 bones as orc 613; yagudo
/// 2080: 75 as 599; scorpion 2243: 57 as 284; coeurl 2246: 76 as 367; tiger
/// 2248: 67 as 308), and the gnole 2033 rig carries the two-stance (`1*`)
/// clips gnoles switch between.
pub fn model_slot(model: u16) -> u32 {
    if model < LATER_MODELS {
        1300 + u32::from(model)
    } else if model < TRUST_MODELS {
        LATER_MODEL_SLOT + u32::from(model - LATER_MODELS)
    } else if model < NEWEST_MODELS {
        TRUST_MODEL_BASE + u32::from(model)
    } else {
        NEWEST_MODEL_BASE + u32::from(model)
    }
}

/// re823: the client's third and fourth non-PC model ranges (read from the
/// owned client's model-slot routine): ids 3000-3499 (the alter egos'
/// own models, LandSandBoat's Trust looks 3000+) sit at slot id + 96907,
/// ids from 3500 at slot id + 98239.
pub const TRUST_MODELS: u16 = 3000;
/// re823: the first id of the client's fourth model range.
pub const NEWEST_MODELS: u16 = 3500;
/// re823: added to an id of [`TRUST_MODELS`]..[`NEWEST_MODELS`].
pub const TRUST_MODEL_BASE: u32 = 96_907;
/// re823: added to an id from [`NEWEST_MODELS`].
pub const NEWEST_MODEL_BASE: u32 = 98_239;

/// re767: slot 1300 + id of a non-PC model: below [`LATER_MODELS`] the
/// model's own file ([`model_slot`]); from 1500 a file of effect
/// generators, keyframes, effect meshes and routines with no rig
/// (re763's "effect layer"), the companion of the body at
/// [`model_slot`]. Event providers keep reading it. re778: `[OBS]` the
/// later-range bodies hold the model's battle routines (`ati*`, `damg`,
/// `chit`, `dead`, `cabk` ...) and the effect layer none, so the battle
/// bake reads [`model_slot`] (the same file below 1500).
pub fn model_routine_slot(model: u16) -> u32 {
    1300 + u32::from(model)
}

/// Which table pair owns a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pack {
    /// Base pack (`FTABLE.DAT`, owns-marker `1`, files under `ROM/`).
    Base,
    /// Expansion folder `ROM<n>` (`FTABLE<n>.DAT`, owns-marker `<n>`).
    Exp(u8),
}

/// A physical asset addressed by a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileRef {
    pub pack: Pack,
    pub dir: u16,
    pub file: u16,
}

impl FileRef {
    /// Catalog-style relative path, e.g. `ROM/0/6.DAT` or `ROM3/9/1.DAT`.
    pub fn relative_path(&self) -> String {
        match self.pack {
            Pack::Base => format!("ROM/{}/{}.DAT", self.dir, self.file),
            Pack::Exp(n) => format!("ROM{n}/{}/{}.DAT", self.dir, self.file),
        }
    }
}

/// One `FTABLE`+`VTABLE` pair.
#[derive(Debug)]
pub struct TablePair {
    pub pack: Pack,
    /// Marker byte expected in VTABLE for slots owned by this pair.
    pub marker: u8,
    ft: Vec<u16>,
    vt: Vec<u8>,
}

impl TablePair {
    fn load(game_root: &Path, pack: Pack) -> FormatResult<Option<Self>> {
        let (ft_path, vt_path, marker) = match pack {
            Pack::Base => (
                game_root.join("FTABLE.DAT"),
                game_root.join("VTABLE.DAT"),
                1u8,
            ),
            Pack::Exp(n) => (
                game_root.join(format!("ROM{n}/FTABLE{n}.DAT")),
                game_root.join(format!("ROM{n}/VTABLE{n}.DAT")),
                n,
            ),
        };
        if !ft_path.exists() {
            return Ok(None);
        }
        let fbytes = std::fs::read(&ft_path)?;
        let vbytes = std::fs::read(&vt_path)?;
        if fbytes.len() != vbytes.len() * 2 {
            return Err(FormatError::BadMagic {
                expected: format!("FTABLE size = 2×VTABLE size for {pack:?}"),
                found: format!("{} vs {}", fbytes.len(), vbytes.len()),
            });
        }
        let ft: Vec<u16> = fbytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        Ok(Some(Self {
            pack,
            marker,
            ft,
            vt: vbytes,
        }))
    }

    /// True if this pair owns `slot` (VTABLE marker check only — file id 0
    /// is a *valid* target, e.g. base slot 0 → `ROM/0/0.DAT` the first zone
    /// file; ownership is defined by VTABLE, not by FTABLE being nonzero).
    pub fn owns(&self, slot: usize) -> bool {
        self.vt.get(slot) == Some(&self.marker)
    }

    /// The pair's table length (its slot space).
    pub fn slot_count(&self) -> usize {
        self.vt.len()
    }

    /// How many slots this pair owns.
    pub fn owned_count(&self) -> usize {
        self.vt.iter().filter(|b| **b == self.marker).count()
    }
}

/// All table pairs of a client install.
#[derive(Debug)]
pub struct FileTables {
    pairs: Vec<TablePair>,
}

impl FileTables {
    /// Load base + expansion pairs found under `game_root` (the
    /// `FINAL FANTASY XI` folder).
    pub fn open(game_root: &Path) -> FormatResult<Self> {
        let mut pairs = Vec::new();
        if let Some(base) = TablePair::load(game_root, Pack::Base)? {
            pairs.push(base);
        } else {
            return Err(FormatError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!(
                    "{}: no FTABLE.DAT — not a Steam-layout install?",
                    game_root.display()
                ),
            )));
        }
        for n in 2..=9u8 {
            if let Some(p) = TablePair::load(game_root, Pack::Exp(n))? {
                pairs.push(p);
            }
        }
        Ok(Self { pairs })
    }

    pub fn slot_count(&self) -> usize {
        self.pairs[0].vt.len()
    }

    /// The table pairs found, base first, then `ROM2`..`ROM9` as present.
    pub fn pairs(&self) -> &[TablePair] {
        &self.pairs
    }

    /// Resolve a logical slot to its physical asset, if any.
    ///
    /// Note the observed edge case: file id `0` is a *valid* target for the
    /// base pack (`ROM/0/0.DAT`) — VTABLE ownership is authoritative, and
    /// unowned slots are also zero in FTABLE. We therefore trust VTABLE and
    /// only treat `(Base, id 0)` as real when VTABLE owns it, which the
    /// loader already checked.
    pub fn resolve(&self, slot: usize) -> Option<FileRef> {
        for p in &self.pairs {
            if p.vt.get(slot) == Some(&p.marker) {
                let id = p.ft.get(slot).copied()?;
                return Some(FileRef {
                    pack: p.pack,
                    dir: id / FILES_PER_DIR,
                    file: id % FILES_PER_DIR,
                });
            }
        }
        None
    }

    /// Every owned slot → `FileRef`.
    pub fn inventory(&self) -> Vec<(usize, FileRef)> {
        (0..self.slot_count())
            .filter_map(|s| self.resolve(s).map(|r| (s, r)))
            .collect()
    }

    /// Physical path of a `FileRef` relative to the game root.
    pub fn path_for(game_root: &Path, r: &FileRef) -> PathBuf {
        game_root.join(r.relative_path())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_slots_split_at_the_later_range() {
        assert_eq!(model_slot(0), 1300);
        assert_eq!(model_slot(1499), 2799);
        assert_eq!(model_slot(1500), 51_795);
        assert_eq!(model_slot(2033), 52_328);
    }

    #[test]
    fn file_id_decomposes_and_renders() {
        let r = FileRef {
            pack: Pack::Exp(9),
            dir: 9,
            file: 1,
        };
        assert_eq!(r.relative_path(), "ROM9/9/1.DAT");
        let r = FileRef {
            pack: Pack::Base,
            dir: 0,
            file: 6,
        };
        assert_eq!(r.relative_path(), "ROM/0/6.DAT");
    }

    #[test]
    fn zilart_pair_resolves_pack_two_slots_without_replacing_base_resources() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-ftable2-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("ROM2")).unwrap();
        std::fs::write(root.join("FTABLE.DAT"), [0, 0, 0, 0, 0, 0, 0, 0]).unwrap();
        std::fs::write(root.join("VTABLE.DAT"), [1, 0, 0, 0]).unwrap();
        // Slot1 includes physical file id0, which remains a valid owned resource.
        std::fs::write(root.join("ROM2/FTABLE2.DAT"), [0, 0, 0, 0, 0x71, 6, 0, 0]).unwrap();
        std::fs::write(root.join("ROM2/VTABLE2.DAT"), [0, 2, 2, 0]).unwrap();
        let t = FileTables::open(&root).unwrap();
        assert_eq!(t.resolve(0).unwrap().relative_path(), "ROM/0/0.DAT");
        assert_eq!(t.resolve(1).unwrap().relative_path(), "ROM2/0/0.DAT");
        assert_eq!(t.resolve(2).unwrap().relative_path(), "ROM2/12/113.DAT");
        assert!(t.resolve(3).is_none());
        assert_eq!(t.inventory().len(), 3);
        // A damaged pair fails recoverably before any gameplay source is used.
        std::fs::write(root.join("ROM2/FTABLE2.DAT"), [0]).unwrap();
        assert!(FileTables::open(&root).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Gated on the user's install via `FFXI_DATA_DIR`; verifies the whole
    /// cracked scheme end-to-end: ownership partitioning + existence.
    #[test]
    fn real_install_resolution_is_complete_and_exact() {
        let Some(dir) = owned_tests::reference() else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset or not the reference install");
            return;
        };
        let root = Path::new(&dir);
        let ft = FileTables::open(root).expect("open tables");
        assert!(
            ft.slot_count() >= MIN_SLOT_COUNT,
            "slot count below the minimum client's"
        );

        let inv = ft.inventory();
        assert!(
            inv.len() > 75_000,
            "expected 75k+ owned slots, got {}",
            inv.len()
        );

        // Ownership is exclusive across all present packs, including Zilart.
        for slot in 0..ft.slot_count() {
            assert!(
                ft.pairs.iter().filter(|p| p.owns(slot)).count() <= 1,
                "conflicting owned slot {slot}"
            );
        }
        for p in &ft.pairs {
            let owned = p.vt.iter().filter(|b| **b == p.marker).count();
            log::debug!("{:?} owns {owned}", p.pack);
        }

        // Every resolved slot points at an existing file.
        let mut checked = 0;
        for (_, r) in &inv {
            let path = FileTables::path_for(root, r);
            assert!(path.exists(), "slot file missing: {}", path.display());
            checked += 1;
        }
        assert!(checked > 2000);
    }
}
