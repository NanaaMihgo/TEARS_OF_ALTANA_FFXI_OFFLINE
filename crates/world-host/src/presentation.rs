//! Host-bound opaque presentation state, committed beside unchanged gameplay.
//! The payload is interpreted by the presenter; it cannot supply authority data.
use crate::save::{fingerprint, Snapshot};
use std::sync::Arc;
use world_core::{WorldSelection, WorldVariant};

pub const MAX_PAYLOAD: usize = 96 * 1024 * 1024;
pub(crate) const CAPSULE_HEADER: usize = 88;
pub(crate) const CAPSULE_MAX: usize = CAPSULE_HEADER + MAX_PAYLOAD + 8;
pub(crate) const WRAPPER_HEADER: usize = 32;
pub(crate) const SAVE_VERSION: u32 = 150;
pub(crate) const JOURNAL_VERSION: u32 = 132;
const MAGIC: &[u8; 8] = b"WEATCAP1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capsule {
    selection: WorldSelection,
    area_identity: u64,
    tick: u64,
    gameplay_digest: u64,
    revision: u64,
    payload: Arc<[u8]>,
}
impl Capsule {
    /// Revision zero denotes a standalone save; journals use their exact revision.
    pub fn new(snapshot: &Snapshot, revision: u64, payload: Vec<u8>) -> Result<Self, String> {
        snapshot.validate()?;
        if payload.is_empty() || payload.len() > MAX_PAYLOAD {
            return Err("Presentation payload is empty or exceeds capacity".into());
        }
        Ok(Self {
            selection: snapshot.world_selection()?,
            area_identity: snapshot.area_identity,
            tick: snapshot.clock.ticks(),
            gameplay_digest: fingerprint(&snapshot.encode()),
            revision,
            payload: payload.into(),
        })
    }
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }
    pub fn selection(&self) -> WorldSelection {
        self.selection
    }
    pub fn area_identity(&self) -> u64 {
        self.area_identity
    }
    pub fn tick(&self) -> u64 {
        self.tick
    }
    pub fn gameplay_digest(&self) -> u64 {
        self.gameplay_digest
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn validate(&self, snapshot: &Snapshot, revision: u64) -> Result<(), String> {
        snapshot.validate()?;
        if self.payload.is_empty()
            || self.payload.len() > MAX_PAYLOAD
            || self.selection != snapshot.world_selection()?
            || self.area_identity != snapshot.area_identity
            || self.tick != snapshot.clock.ticks()
            || self.gameplay_digest != fingerprint(&snapshot.encode())
            || self.revision != revision
        {
            return Err(
                "Presentation capsule differs from its committed gameplay/world/revision".into(),
            );
        }
        Ok(())
    }
    pub(crate) fn rebind_revision(&mut self, revision: u64) {
        self.revision = revision;
    }
    pub(crate) fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(CAPSULE_HEADER + self.payload.len() + 8);
        out.extend(MAGIC);
        out.extend(1u32.to_le_bytes());
        out.extend(self.selection.scene.to_le_bytes());
        match self.selection.variant {
            WorldVariant::Ordinary => {
                out.extend(0u32.to_le_bytes());
                out.extend([0; 24]);
            }
            WorldVariant::PuppetmasterTrial(attempt) => {
                out.extend(1u32.to_le_bytes());
                out.extend(attempt.number.to_le_bytes());
                out.extend(attempt.scene.to_le_bytes());
                out.extend(attempt.population.to_le_bytes());
                out.extend(attempt.owner.to_le_bytes());
            }
        }
        out.extend(0u32.to_le_bytes());
        for n in [
            self.area_identity,
            self.tick,
            self.gameplay_digest,
            self.revision,
        ] {
            out.extend(n.to_le_bytes());
        }
        out.extend((self.payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&self.payload);
        let checksum = fingerprint(&out);
        out.extend(checksum.to_le_bytes());
        out
    }
    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < CAPSULE_HEADER + 9
            || bytes.len() > CAPSULE_MAX
            || &bytes[..8] != MAGIC
            || u32::from_le_bytes(bytes[8..12].try_into().unwrap()) != 1
            || bytes[48..52] != [0; 4]
        {
            return Err("Invalid presentation capsule header/extent".into());
        }
        let end = bytes.len() - 8;
        if fingerprint(&bytes[..end]) != u64::from_le_bytes(bytes[end..].try_into().unwrap()) {
            return Err("Presentation capsule checksum mismatch".into());
        }
        let n = u32::from_le_bytes(bytes[84..88].try_into().unwrap()) as usize;
        if n == 0 || n > MAX_PAYLOAD || CAPSULE_HEADER.checked_add(n) != Some(end) {
            return Err("Invalid presentation capsule payload length".into());
        }
        let u64_at = |at| u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap());
        let scene = u64_at(12);
        let selection = match u32::from_le_bytes(bytes[20..24].try_into().unwrap()) {
            0 if bytes[24..48] == [0; 24] => WorldSelection::ordinary(scene),
            1 => WorldSelection {
                scene,
                variant: WorldVariant::PuppetmasterTrial(
                    world_core::puppetmaster_trial::progress::Attempt {
                        number: u32::from_le_bytes(bytes[24..28].try_into().unwrap()),
                        scene: u64_at(28),
                        population: u64_at(36),
                        owner: u32::from_le_bytes(bytes[44..48].try_into().unwrap()),
                    },
                ),
            },
            _ => return Err("Invalid presentation world variant".into()),
        };
        selection.validate()?;
        Ok(Self {
            selection,
            area_identity: u64_at(52),
            tick: u64_at(60),
            gameplay_digest: u64_at(68),
            revision: u64_at(76),
            payload: Arc::from(&bytes[CAPSULE_HEADER..end]),
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SavedBundle {
    pub gameplay: Snapshot,
    pub presentation: Option<Capsule>,
}
impl SavedBundle {
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.gameplay.validate()?;
        let inner = self.gameplay.encode();
        match &self.presentation {
            None => Ok(inner),
            Some(capsule) => {
                capsule.validate(&self.gameplay, 0)?;
                Ok(wrap(b"FFXISAVE", SAVE_VERSION, &inner, &capsule.encode()))
            }
        }
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() >= 12 && bytes[8..12] == SAVE_VERSION.to_le_bytes() {
            let (inner, encoded) = unwrap(
                bytes,
                b"FFXISAVE",
                SAVE_VERSION,
                crate::save::MIXED_SAVE_MAX,
            )?;
            if inner.len() >= 12 && inner[8..12] == SAVE_VERSION.to_le_bytes() {
                return Err("Nested presentation save wrapper".into());
            }
            let (gameplay, lowered) = crate::save::noting_lowered(|| Snapshot::decode(inner));
            let gameplay = gameplay?;
            let capsule = Capsule::decode(encoded)?;
            capsule.validate(&gameplay, 0)?;
            let bundle = Self {
                gameplay,
                presentation: Some(capsule),
            };
            // TP records keep the rules identity they were read with.
            let encoded = world_core::tactical::as_read(|| {
                if bundle.gameplay.trust.recast_count() > 0 {
                    // re831: an re830 save (recasts after TRU1), converted on load.
                    crate::save::re830_layout(|| bundle.encode())
                } else {
                    bundle.encode()
                }
            })?;
            if !lowered && encoded != bytes {
                return Err("Noncanonical presentation save wrapper".into());
            }
            Ok(bundle)
        } else {
            Ok(Self {
                gameplay: Snapshot::decode(bytes)?,
                presentation: None,
            })
        }
    }
}

pub(crate) fn wrap(magic: &[u8; 8], version: u32, inner: &[u8], capsule: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(WRAPPER_HEADER + inner.len() + capsule.len() + 8);
    out.extend(magic);
    out.extend(version.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend((inner.len() as u64).to_le_bytes());
    out.extend((capsule.len() as u64).to_le_bytes());
    out.extend(inner);
    out.extend(capsule);
    let checksum = fingerprint(&out);
    out.extend(checksum.to_le_bytes());
    out
}
pub(crate) fn unwrap<'a>(
    bytes: &'a [u8],
    magic: &[u8; 8],
    version: u32,
    inner_max: usize,
) -> Result<(&'a [u8], &'a [u8]), String> {
    if bytes.len() < WRAPPER_HEADER + 8
        || bytes.len() > wrapper_max(inner_max)
        || &bytes[..8] != magic
        || bytes[8..12] != version.to_le_bytes()
        || bytes[12..16] != [0; 4]
    {
        return Err("Invalid presentation wrapper header/extent".into());
    }
    let body = bytes.len() - 8;
    if fingerprint(&bytes[..body]) != u64::from_le_bytes(bytes[body..].try_into().unwrap()) {
        return Err("Presentation wrapper checksum mismatch".into());
    }
    let inner = u64::from_le_bytes(bytes[16..24].try_into().unwrap());
    let capsule = u64::from_le_bytes(bytes[24..32].try_into().unwrap());
    if inner > inner_max as u64
        || capsule > CAPSULE_MAX as u64
        || inner
            .checked_add(capsule)
            .and_then(|n| n.checked_add(WRAPPER_HEADER as u64))
            != Some(body as u64)
    {
        return Err("Invalid bounded presentation wrapper lengths".into());
    }
    let middle = WRAPPER_HEADER + inner as usize;
    Ok((&bytes[WRAPPER_HEADER..middle], &bytes[middle..body]))
}
pub(crate) const fn wrapper_max(inner_max: usize) -> usize {
    WRAPPER_HEADER + inner_max + CAPSULE_MAX + 8
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        io::Write,
        sync::atomic::{AtomicU64, Ordering},
    };
    static TEMP: AtomicU64 = AtomicU64::new(0);
    fn root() -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "ffxi-presentation-storage-{}-{}",
            std::process::id(),
            TEMP.fetch_add(1, Ordering::Relaxed)
        ))
    }
    fn signed(bytes: &mut [u8]) {
        let end = bytes.len() - 8;
        let checksum = fingerprint(&bytes[..end]);
        bytes[end..].copy_from_slice(&checksum.to_le_bytes());
    }
    #[test]
    fn weather_presentation_storage_preserves_legacy_and_disk_bundle() {
        let saved = crate::save::tests::sample();
        let legacy = saved.encode();
        let plain = SavedBundle {
            gameplay: saved.clone(),
            presentation: None,
        };
        assert_eq!(plain.encode().unwrap(), legacy);
        assert_eq!(SavedBundle::decode(&legacy).unwrap(), plain);
        let capsule = Capsule::new(&saved, 0, vec![1, 2, 3, 4]).unwrap();
        assert_eq!(capsule.selection(), saved.world_selection().unwrap());
        let bundle = SavedBundle {
            gameplay: saved.clone(),
            presentation: Some(capsule),
        };
        let bytes = bundle.encode().unwrap();
        assert_eq!(&bytes[8..12], &SAVE_VERSION.to_le_bytes());
        let (inner, _) = unwrap(
            &bytes,
            b"FFXISAVE",
            SAVE_VERSION,
            crate::save::MIXED_SAVE_MAX,
        )
        .unwrap();
        assert_eq!(inner, legacy);
        assert_eq!(SavedBundle::decode(&bytes).unwrap(), bundle);
        let root = root();
        let store = crate::save::SaveStore::new(&root, saved.zone);
        store.write_bundle(&bundle).unwrap();
        assert_eq!(store.read_bundle().unwrap(), bundle);
        assert_eq!(store.read().unwrap(), saved);
        store.write(saved.clone()).unwrap();
        assert_eq!(fs::read(&store.path).unwrap(), legacy);
        assert!(store.read_bundle().unwrap().presentation.is_none());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn weather_presentation_storage_rejects_binding_corruption_and_preserves_old_commit() {
        let saved = crate::save::tests::sample();
        let capsule = Capsule::new(&saved, 0, vec![9; 64]).unwrap();
        assert!(capsule.validate(&saved, 1).is_err());
        let mut foreign = saved.clone();
        foreign.position[0] += 1.;
        assert!(capsule.validate(&foreign, 0).is_err());
        let bundle = SavedBundle {
            gameplay: saved.clone(),
            presentation: Some(capsule.clone()),
        };
        let bytes = bundle.encode().unwrap();
        for at in (0..bytes.len()).step_by(43) {
            let mut bad = bytes.clone();
            bad[at] ^= 128;
            assert!(SavedBundle::decode(&bad).is_err());
        }
        for len in [0, 1, 12, WRAPPER_HEADER, bytes.len() - 8, bytes.len() - 1] {
            assert!(SavedBundle::decode(&bytes[..len]).is_err());
        }
        let mut oversized = bytes.clone();
        oversized[24..32].copy_from_slice(&(CAPSULE_MAX as u64 + 1).to_le_bytes());
        signed(&mut oversized);
        assert!(SavedBundle::decode(&oversized).is_err());
        let nested = wrap(b"FFXISAVE", SAVE_VERSION, &bytes, &capsule.encode());
        assert!(SavedBundle::decode(&nested).is_err());
        let mut invalid_capsule = capsule.encode();
        invalid_capsule[60..68].copy_from_slice(&1u64.to_le_bytes());
        signed(&mut invalid_capsule);
        let changed_tick = wrap(b"FFXISAVE", SAVE_VERSION, &saved.encode(), &invalid_capsule);
        assert!(SavedBundle::decode(&changed_tick).is_err());
        let mut wrong_variant = capsule.encode();
        wrong_variant[20..24].copy_from_slice(&2u32.to_le_bytes());
        signed(&mut wrong_variant);
        assert!(Capsule::decode(&wrong_variant).is_err());
        let root = root();
        let store = crate::save::SaveStore::new(&root, saved.zone);
        store.write(saved.clone()).unwrap();
        let before = fs::read(&store.path).unwrap();
        let wrong = SavedBundle {
            gameplay: foreign,
            presentation: Some(capsule),
        };
        assert!(store.write_bundle(&wrong).is_err());
        assert_eq!(fs::read(&store.path).unwrap(), before);
        assert!(store
            .replace_with(|file| {
                file.write_all(b"incomplete")?;
                Err(std::io::Error::other("injected pre-rename failure"))
            })
            .is_err());
        assert_eq!(fs::read(&store.path).unwrap(), before);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn weather_presentation_storage_keeps_complete_instance_selection() {
        use world_core::{puppetmaster_trial as trial, puppetmaster_trial_instance as instance};
        let mut ordinary = crate::save::tests::sample();
        ordinary.zone = instance::SCENE;
        let mut capsule = Capsule::new(&ordinary, 0, vec![1]).unwrap();
        let attempt = trial::progress::Attempt {
            number: 1,
            scene: instance::SCENE,
            population: instance::derived_population(),
            owner: trial::MENTOR_ACTOR,
        };
        capsule.selection = WorldSelection::puppetmaster(attempt).unwrap();
        assert_eq!(Capsule::decode(&capsule.encode()).unwrap(), capsule);
        assert!(
            capsule.validate(&ordinary, 0).is_err(),
            "shared terrain does not make an instance ordinary"
        );
        let mut second = capsule.clone();
        second.selection = WorldSelection::puppetmaster(trial::progress::Attempt {
            number: 2,
            ..attempt
        })
        .unwrap();
        assert_ne!(capsule.selection(), second.selection());
        assert_ne!(capsule.encode(), second.encode());
    }
}
