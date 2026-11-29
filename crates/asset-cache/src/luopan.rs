//! re796: the Geomancer's luopans, converted from the owned install.
//!
//! LandSandBoat's luopan (`pet_list` 75, `mob_pools` 6040) takes one of eight
//! models by its spell's element (`job_utils/geomancer.lua`: fire 2850 ...
//! light 2856, dark 2865). An owned monster model id names FTABLE slot
//! `51795 + (model - 1500)` (re767); each such file holds one rig with its
//! `idl0` and `btl0` tracks and no walk (a luopan never moves). The cache is
//! the eight converted rigs keyed by model id; the viewer draws the placed
//! luopan from it (`FFXI_LUOPANS`).
use crate::creature::Creature;
use std::sync::Arc;

const MAGIC: &[u8; 8] = b"FFXILUOP";
const VERSION: u32 = 1;
/// The cache stays small: eight rigs of a few hundred kilobytes.
pub const MAX_BYTES: usize = 64 * 1024 * 1024;

/// The owned FTABLE slot of an owned monster model id (re767).
pub fn slot(model: u16) -> u32 {
    if model >= 1500 {
        51795 + u32::from(model - 1500)
    } else {
        1300 + u32::from(model)
    }
}

#[derive(Default)]
pub struct Cache {
    pub entries: Vec<(u16, Arc<Creature>)>,
}

impl Cache {
    pub fn get(&self, model: u16) -> Option<&Arc<Creature>> {
        self.entries
            .iter()
            .find(|(m, _)| *m == model)
            .map(|(_, c)| c)
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let mut b = MAGIC.to_vec();
        b.extend(VERSION.to_le_bytes());
        b.extend((self.entries.len() as u32).to_le_bytes());
        let mut models: Vec<u16> = Vec::new();
        for (model, rig) in &self.entries {
            if models.contains(model) {
                return Err("Repeated luopan model".into());
            }
            models.push(*model);
            let bytes = rig.encode()?;
            b.extend(model.to_le_bytes());
            b.extend((bytes.len() as u32).to_le_bytes());
            b.extend(bytes);
            if b.len() > MAX_BYTES - 8 {
                return Err("Luopan cache exceeds its bound".into());
            }
        }
        b.extend(world_core::area::fingerprint(&b).to_le_bytes());
        Ok(b)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 24 || bytes.len() > MAX_BYTES || &bytes[..8] != MAGIC {
            return Err("Invalid luopan cache".into());
        }
        let (body, tail) = bytes.split_at(bytes.len() - 8);
        if world_core::area::fingerprint(body).to_le_bytes() != tail {
            return Err("Luopan cache fingerprint mismatch".into());
        }
        let word = |at: usize| -> Result<u32, String> {
            body.get(at..at + 4)
                .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
                .ok_or_else(|| "Truncated luopan cache".to_string())
        };
        if word(8)? != VERSION {
            return Err("Unknown luopan cache version".into());
        }
        let count = word(12)? as usize;
        if count > 16 {
            return Err("Too many luopan models".into());
        }
        let mut at = 16;
        let mut entries: Vec<(u16, Arc<Creature>)> = Vec::new();
        for _ in 0..count {
            let model = body
                .get(at..at + 2)
                .map(|w| u16::from_le_bytes(w.try_into().unwrap()))
                .ok_or("Truncated luopan cache")?;
            let len = word(at + 2)? as usize;
            let rig = body
                .get(at + 6..at + 6 + len)
                .ok_or("Truncated luopan rig")?;
            if entries.iter().any(|(m, _)| *m == model) {
                return Err("Repeated luopan model".into());
            }
            entries.push((model, Arc::new(Creature::decode(rig)?)));
            at += 6 + len;
        }
        if at != body.len() {
            return Err("Trailing luopan cache bytes".into());
        }
        Ok(Self { entries })
    }
    pub fn read(path: &std::path::Path) -> Result<Self, String> {
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| format!("Open luopan cache: {e}"))?
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("Read luopan cache: {e}"))?;
        Self::decode(&bytes)
    }
    pub fn write(&self, path: &std::path::Path) -> Result<(), String> {
        crate::area::write_payload(path, &self.encode()?)
    }
}

/// Convert the owned luopan models (a model that never walks: the NPC
/// export, whose Move is its idle).
pub fn bake(root: &std::path::Path, models: &[u16]) -> Result<Cache, String> {
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let mut cache = Cache::default();
    for model in models {
        let relative = tables
            .resolve(slot(*model) as usize)
            .ok_or("Missing owned luopan model")?
            .relative_path();
        let relative = std::path::Path::new(&relative);
        let rig = Creature::load_owned_npc(root, relative)
            .or_else(|_| Creature::load_owned_stationary(root, relative))
            .map_err(|e| format!("luopan {model}: {e}"))?;
        cache.entries.push((*model, Arc::new(rig)));
    }
    Ok(cache)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_follow_the_owned_model_table_and_framing_is_checked() {
        assert_eq!(slot(2856), 53151);
        assert_eq!(slot(2850), 53145);
        assert_eq!(slot(2865), 53160);
        let empty = Cache::default().encode().unwrap();
        assert!(Cache::decode(&empty).unwrap().entries.is_empty());
        let mut bad = empty.clone();
        bad[9] ^= 1;
        assert!(Cache::decode(&bad).is_err());
        assert!(Cache::decode(&empty[..10]).is_err());
        assert!(Cache::read(std::path::Path::new("/nonexistent/luopans")).is_err());
    }

    /// Owned: the eight luopan models convert (run with FFXI_DATA_DIR).
    #[test]
    fn owned_luopans_convert() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let cache = bake(&root, &world_core::geomancy::LUOPAN_MODELS).unwrap();
        assert_eq!(cache.entries.len(), 8);
        let again = Cache::decode(&cache.encode().unwrap()).unwrap();
        assert_eq!(again.entries.len(), 8);
        for (_, rig) in &cache.entries {
            assert!(rig.mesh(crate::creature::Motion::Idle, 0.).is_ok());
        }
    }
}
