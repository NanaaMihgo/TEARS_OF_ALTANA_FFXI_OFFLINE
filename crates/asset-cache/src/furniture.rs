//! The models of the Mog House furnishings
//! (`world_core::mog_room::furnishings`), baked from the player's install:
//! each item's own file (its FTABLE slot follows from its id, [`slot`]) holds
//! the images and static meshes of the piece, standing at its origin.
//!
//! The cache is an index and one visual blob an item, so a viewer reads only
//! the pieces that stand in the room. A piece whose file holds no mesh (its
//! picture is particles only) is left out and named in the bake's log.
use engine::{mesh::MeshData, surface::MeshSurface};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 8] = b"FFXIFURN";
const VERSION: u32 = 1;
const HEADER: usize = 16;
const ENTRY: usize = 2 + 8 + 8 + 8;
const MAX_ITEMS: usize = 4096;
const MAX_BLOB: u64 = 64 * 1024 * 1024;

/// The FTABLE slot of a furnishing's model.
pub fn slot(item: u16) -> Option<usize> {
    let id = usize::from(item);
    Some(match id {
        0..=255 => 32_927 + id,
        256..=511 => 51_183 + id,
        3584..=4095 => 59_227 + id,
        _ => return None,
    })
}

/// One piece's textured mesh, in the engine's frame (Y up).
pub type Model = (MeshData, MeshSurface);
/// The models by item, and a line for each furnishing left out.
pub type Baked = (Vec<(u16, Model)>, Vec<String>);

/// Convert a furnishing's file. `literal` and `calibration` are the two
/// containers the zone bakes decode encoded meshes by; `Ok(None)`: no mesh.
pub fn convert(
    bytes: &[u8],
    decoder: &formats::mmb_encoded::Decoder,
) -> Result<Option<Model>, String> {
    use formats::{landscape, mzb, rom};
    let records = rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let models: Vec<_> = decoder
        .collect(bytes, &records)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|(_, _, m)| m)
        .collect();
    if models.is_empty() {
        return Ok(None);
    }
    // Every mesh of the file stands at its origin.
    let placements = models
        .iter()
        .enumerate()
        .map(|(model, m)| landscape::PlacedModel {
            model,
            object: mzb::MzbObject {
                id: m.model_name,
                translation: [0.; 3],
                rotation: [0.; 3],
                scale: [1.; 3],
                extra: [0.; 4],
                refs: Vec::new(),
            },
        })
        .collect();
    let world = landscape::ZoneWorld {
        models,
        placements,
        unmatched: 0,
    };
    crate::zone::textured_placed_mesh(bytes, &world).map(Some)
}

/// Bake every furnishing of the install at `root`; a line for each left out.
pub fn bake(root: &Path) -> Result<Baked, String> {
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let file = |name: &str| std::fs::read(root.join(name)).map_err(|e| format!("{name}: {e}"));
    let decoder = formats::mmb_encoded::Decoder::from_containers(
        &file("ROM/0/75.DAT")?,
        &file("ROM/0/126.DAT")?,
    )
    .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    let mut left = Vec::new();
    for f in world_core::mog_room::furnishings() {
        let bytes = slot(f.item)
            .and_then(|s| tables.resolve(s))
            .and_then(|r| std::fs::read(formats::ftable::FileTables::path_for(root, &r)).ok());
        let Some(bytes) = bytes else {
            left.push(format!("item {}: no file", f.item));
            continue;
        };
        match convert(&bytes, &decoder) {
            Ok(Some(model)) => out.push((f.item, model)),
            Ok(None) => left.push(format!("item {}: no mesh", f.item)),
            Err(error) => left.push(format!("item {}: {error}", f.item)),
        }
    }
    Ok((out, left))
}

pub fn encode(models: &[(u16, Model)]) -> Result<Vec<u8>, String> {
    if models.len() > MAX_ITEMS || models.windows(2).any(|w| w[0].0 >= w[1].0) {
        return Err("furniture models out of order".into());
    }
    let mut index = Vec::new();
    let mut blobs = Vec::new();
    for (item, (mesh, surface)) in models {
        let blob =
            crate::bundle::encode_visual(mesh, surface).map_err(|e| format!("item {item}: {e}"))?;
        let at = (HEADER + models.len() * ENTRY + blobs.len()) as u64;
        index.extend_from_slice(&item.to_le_bytes());
        index.extend_from_slice(&at.to_le_bytes());
        index.extend_from_slice(&(blob.len() as u64).to_le_bytes());
        index.extend_from_slice(&world_core::area::fingerprint(&blob).to_le_bytes());
        blobs.extend_from_slice(&blob);
    }
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&(models.len() as u32).to_le_bytes());
    out.extend_from_slice(&index);
    out.extend_from_slice(&blobs);
    Ok(out)
}

/// The cache file, its models read one at a time.
#[derive(Clone, Debug)]
pub struct Furniture {
    path: PathBuf,
    /// Item, offset, length, fingerprint; by item.
    index: Vec<(u16, u64, u64, u64)>,
}
impl Furniture {
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let size = file.metadata().map_err(|e| e.to_string())?.len();
        let mut head = [0; HEADER];
        file.read_exact(&mut head).map_err(|e| e.to_string())?;
        let word = |o: usize| u32::from_le_bytes(head[o..o + 4].try_into().unwrap());
        let count = word(12) as usize;
        if &head[..8] != MAGIC || word(8) != VERSION || count > MAX_ITEMS {
            return Err("not a furniture cache of this build".into());
        }
        let mut raw = vec![0; count * ENTRY];
        file.read_exact(&mut raw).map_err(|e| e.to_string())?;
        let index: Vec<_> = raw
            .as_chunks::<ENTRY>()
            .0
            .iter()
            .map(|e| {
                let long = |o: usize| u64::from_le_bytes(e[o..o + 8].try_into().unwrap());
                (
                    u16::from_le_bytes([e[0], e[1]]),
                    long(2),
                    long(10),
                    long(18),
                )
            })
            .collect();
        if index.windows(2).any(|w| w[0].0 >= w[1].0)
            || index.iter().any(|(_, at, len, _)| {
                *len > MAX_BLOB || at.checked_add(*len).is_none_or(|end| end > size)
            })
        {
            return Err("damaged furniture cache".into());
        }
        Ok(Self {
            path: path.to_path_buf(),
            index,
        })
    }
    pub fn len(&self) -> usize {
        self.index.len()
    }
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }
    pub fn has(&self, item: u16) -> bool {
        self.index.binary_search_by_key(&item, |e| e.0).is_ok()
    }
    /// The model of `item`, `None` when the cache has none.
    pub fn model(&self, item: u16) -> Result<Option<Model>, String> {
        let Ok(i) = self.index.binary_search_by_key(&item, |e| e.0) else {
            return Ok(None);
        };
        let (_, at, len, check) = self.index[i];
        let mut file = std::fs::File::open(&self.path).map_err(|e| e.to_string())?;
        file.seek(SeekFrom::Start(at)).map_err(|e| e.to_string())?;
        let mut blob = vec![0; len as usize];
        file.read_exact(&mut blob).map_err(|e| e.to_string())?;
        if world_core::area::fingerprint(&blob) != check {
            return Err(format!("furniture {item} is damaged"));
        }
        crate::bundle::decode_visual(&blob)
            .map(Some)
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_furnishing_has_a_slot_of_its_own() {
        let mut seen = std::collections::BTreeSet::new();
        for f in world_core::mog_room::furnishings() {
            assert!(seen.insert(slot(f.item).unwrap()), "{}", f.item);
        }
        assert_eq!(slot(4096), None);
    }

    /// Owned data: the furnishings' files convert, stand on the floor and
    /// come back from the cache.
    #[test]
    fn owned_furniture_converts_and_comes_back() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let (mut models, left) = bake(Path::new(&root)).unwrap();
        for line in &left {
            println!("{line}");
        }
        println!("{} models, {} left out", models.len(), left.len());
        assert!(models.len() >= 440, "{}", models.len());
        models.truncate(12);
        let path = std::env::temp_dir().join(format!("ffxi-furniture-{}", std::process::id()));
        std::fs::write(&path, encode(&models).unwrap()).unwrap();
        let cache = Furniture::open(&path).unwrap();
        assert_eq!(cache.len(), models.len());
        for (item, model) in &models {
            assert_eq!(cache.model(*item).unwrap().as_ref(), Some(model));
            let low = model
                .0
                .vertices
                .iter()
                .map(|v| v.position[1])
                .fold(f32::MAX, f32::min);
            assert!(low.abs() < 0.3, "item {item} stands {low} m off the floor");
        }
        assert_eq!(cache.model(4096).unwrap(), None);
        std::fs::remove_file(&path).unwrap();
    }
}
