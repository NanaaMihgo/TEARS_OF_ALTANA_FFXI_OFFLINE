//! Explicit authored presentation bindings. Never infer models/services from
//! names, never fall back to a Hume. Retail actor/model associations remain open.
use std::{fs::File, io::Read, path::Path};
use world_core::area::{fingerprint, Definition as Area, Role, MAX_ACTORS};
pub const MAX_BYTES: usize = 56 + MAX_ACTORS * 24;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    BundledBat = 1,
    AuthoredBook = 2,
    /// Explicit fingerprint of the scene's selected cached creature.
    BundledCreature = 3,
    BundledHume = 4,
    BundledHumeAlternate = 5,
    /// Per-actor fingerprint in the active area’s creature registry.
    RegisteredCreature = 6,
    /// Explicit humanoid stand-in used for hostile actors without an owned mob rig.
    BundledHumeHostile = 7,
    /// Explicit shared creature appearance for an interactable beastman NPC.
    RegisteredCreatureNpc = 8,
    /// Interaction anchored to existing landscape geometry; no stand-in mesh.
    LandscapeAnchor = 9,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Binding {
    pub id: u32,
    pub kind: Kind,
    /// Zero for legacy bundled kinds; exact cached rig identity for registry entries.
    pub model: u64,
    pub scale: f32,
    pub yaw: f32,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Definition {
    population: u64,
    bat: u64,
    hume: u64,
    bindings: Vec<Binding>,
    identity: u64,
}
impl Definition {
    pub fn new(area: &Area, bat: u64, bindings: Vec<Binding>) -> Result<Self, String> {
        Self::new_with_hume(area, bat, 0, bindings)
    }
    pub fn new_with_hume(
        area: &Area,
        bat: u64,
        hume: u64,
        mut bindings: Vec<Binding>,
    ) -> Result<Self, String> {
        bindings.sort_by_key(|b| b.id);
        if bindings.len() != area.actors().len()
            || bindings.len() > MAX_ACTORS
            || bindings.windows(2).any(|w| w[0].id == w[1].id)
            || bindings.iter().any(|b| {
                (b.model != 0)
                    != matches!(
                        b.kind,
                        Kind::RegisteredCreature | Kind::RegisteredCreatureNpc
                    )
                    || b.kind == Kind::LandscapeAnchor && (b.scale != 1. || b.yaw != 0.)
                    || !b.scale.is_finite()
                    || !(0.1..=4.).contains(&b.scale)
                    || !b.yaw.is_finite()
                    || b.yaw.abs() > std::f32::consts::PI
                    || area.actor(b.id).is_none_or(|a| match b.kind {
                        Kind::BundledBat
                        | Kind::BundledCreature
                        | Kind::RegisteredCreature
                        | Kind::BundledHumeHostile => a.role != Role::Hostile,
                        Kind::AuthoredBook
                        | Kind::BundledHume
                        | Kind::BundledHumeAlternate
                        | Kind::RegisteredCreatureNpc
                        | Kind::LandscapeAnchor => a.role != Role::Interactable,
                    })
            })
            || bindings
                .iter()
                .any(|b| matches!(b.kind, Kind::BundledBat | Kind::BundledCreature))
                != (bat != 0)
            || bindings.iter().any(|b| {
                matches!(
                    b.kind,
                    Kind::BundledHume | Kind::BundledHumeAlternate | Kind::BundledHumeHostile
                )
            }) != (hume != 0)
            || (bindings.iter().any(|b| b.kind == Kind::BundledBat)
                && bindings.iter().any(|b| b.kind == Kind::BundledCreature))
        {
            return Err("Invalid area presentation coverage/role/transform/rig binding.".into());
        }
        let mut def = Self {
            population: area.identity(),
            bat,
            hume,
            bindings,
            identity: 0,
        };
        def.identity = fingerprint(&def.payload());
        if def.identity == 0 {
            return Err("Reserved zero presentation identity.".into());
        }
        Ok(def)
    }
    pub fn identity(&self) -> u64 {
        self.identity
    }
    /// Add explicitly authored visuals while retaining every historical rig and
    /// transform. Population/source identity extension is validated separately.
    pub fn extend(&self, before: &Area, after: &Area, added: &[Binding]) -> Result<Self, String> {
        before.validate_extension(after)?;
        if self.population != before.identity()
            || added.iter().any(|b| before.actor(b.id).is_some())
        {
            return Err("Presentation extension cannot replace historical bindings".into());
        }
        let mut bindings = self.bindings.clone();
        bindings.extend_from_slice(added);
        Self::new_with_hume(after, self.bat, self.hume, bindings)
    }
    pub fn bat(&self) -> u64 {
        self.bat
    }
    pub fn creature(&self) -> u64 {
        self.bat
    }
    pub fn hume(&self) -> u64 {
        self.hume
    }
    fn version(&self) -> u32 {
        if self
            .bindings
            .iter()
            .any(|b| b.kind == Kind::LandscapeAnchor)
        {
            return 6;
        }
        if self
            .bindings
            .iter()
            .any(|b| b.kind == Kind::RegisteredCreatureNpc)
        {
            return 5;
        }
        if self
            .bindings
            .iter()
            .any(|b| matches!(b.kind, Kind::RegisteredCreature | Kind::BundledHumeHostile))
        {
            return 4;
        }
        if self.hume != 0 {
            return 3;
        }
        if self
            .bindings
            .iter()
            .any(|b| b.kind == Kind::BundledCreature)
        {
            2
        } else {
            1
        }
    }
    pub fn bindings(&self) -> &[Binding] {
        &self.bindings
    }
    pub fn binding(&self, id: u32) -> Option<Binding> {
        self.bindings
            .binary_search_by_key(&id, |b| b.id)
            .ok()
            .map(|i| self.bindings[i])
    }
    pub fn validate_content(
        &self,
        area: &Area,
        creature: Option<&crate::creature::Creature>,
    ) -> Result<(), String> {
        self.validate_models(area, creature, None)
    }
    pub fn validate_models(
        &self,
        area: &Area,
        creature: Option<&crate::creature::Creature>,
        character: Option<&crate::character::AnimatedCharacter>,
    ) -> Result<(), String> {
        self.validate_registry(
            area,
            creature,
            character,
            &crate::creature_registry::Registry::default(),
        )
    }
    pub fn validate_registry(
        &self,
        area: &Area,
        creature: Option<&crate::creature::Creature>,
        character: Option<&crate::character::AnimatedCharacter>,
        registry: &crate::creature_registry::Registry,
    ) -> Result<(), String> {
        let required = self
            .bindings
            .iter()
            .filter(|b| {
                matches!(
                    b.kind,
                    Kind::RegisteredCreature | Kind::RegisteredCreatureNpc
                )
            })
            .map(|b| b.model)
            .collect::<std::collections::BTreeSet<_>>();
        if required != registry.identities().collect() {
            return Err(
                "Presentation registry must contain exactly the referenced creature identities."
                    .into(),
            );
        }
        if self.population != area.identity()
            || Self::new_with_hume(area, self.bat, self.hume, self.bindings.clone())? != *self
        {
            return Err("Presentation population/definition mismatch.".into());
        }
        if self.bat != 0
            && creature
                .ok_or("Explicit creature presentation requires the cached creature rig.")?
                .identity()?
                != self.bat
        {
            return Err("Presentation creature fingerprint mismatch.".into());
        }
        if self.hume != 0 {
            let c = character.ok_or("Explicit NPC appearance requires a cached character rig.")?;
            if c.identity()? != self.hume
                || (self
                    .bindings
                    .iter()
                    .any(|b| b.kind == Kind::BundledHumeAlternate)
                    && !c.supports_head(crate::character::HumeHead::Alternate))
            {
                return Err("NPC character fingerprint or appearance mismatch.".into());
            }
        }
        Ok(())
    }
    fn payload(&self) -> Vec<u8> {
        let mut b = vec![0; 40];
        b[..8].copy_from_slice(b"FFXIAPRE");
        b[8..12].copy_from_slice(&self.version().to_le_bytes());
        b[12..14].copy_from_slice(&(self.bindings.len() as u16).to_le_bytes());
        b[16..24].copy_from_slice(&self.population.to_le_bytes());
        b[24..32].copy_from_slice(&self.bat.to_le_bytes());
        b[32..40].copy_from_slice(&version_rules(self.version()).to_le_bytes());
        if self.version() >= 3 {
            b.extend(self.hume.to_le_bytes());
        }
        for binding in &self.bindings {
            b.extend(binding.id.to_le_bytes());
            b.push(binding.kind as u8);
            b.extend([0; 3]);
            b.extend(binding.scale.to_le_bytes());
            b.extend(binding.yaw.to_le_bytes());
            if self.version() >= 4 {
                b.extend(binding.model.to_le_bytes());
            }
        }
        b
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut b = self.payload();
        b.extend(self.identity.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8], area: &Area) -> Result<Self, String> {
        if !(48..=MAX_BYTES).contains(&b.len())
            || &b[..8] != b"FFXIAPRE"
            || !matches!(u32::from_le_bytes(b[8..12].try_into().unwrap()), 1..=6)
            || b[14..16] != [0; 2]
            || u64::from_le_bytes(b[16..24].try_into().unwrap()) != area.identity()
            || u64::from_le_bytes(b[32..40].try_into().unwrap())
                != version_rules(u32::from_le_bytes(b[8..12].try_into().unwrap()))
        {
            return Err("Invalid area presentation extent/header/context/rules.".into());
        }
        let header = if b[8] >= 3 { 48 } else { 40 };
        let stride = if b[8] >= 4 { 24 } else { 16 };
        if b.len() < header + 8 {
            return Err("Truncated presentation header.".into());
        }
        let count = u16::from_le_bytes(b[12..14].try_into().unwrap()) as usize;
        if count > MAX_ACTORS
            || b.len() != header + 8 + count * stride
            || fingerprint(&b[..b.len() - 8])
                != u64::from_le_bytes(b[b.len() - 8..].try_into().unwrap())
        {
            return Err("Invalid area presentation count/checksum.".into());
        }
        let mut bindings = Vec::with_capacity(count);
        for r in b[header..b.len() - 8].chunks_exact(stride) {
            if r[5..8] != [0; 3] {
                return Err("Reserved area presentation row bytes.".into());
            }
            bindings.push(Binding {
                id: u32::from_le_bytes(r[..4].try_into().unwrap()),
                kind: match r[4] {
                    1 => Kind::BundledBat,
                    2 => Kind::AuthoredBook,
                    3 => Kind::BundledCreature,
                    4 if b[8] >= 3 => Kind::BundledHume,
                    5 if b[8] >= 3 => Kind::BundledHumeAlternate,
                    6 if b[8] >= 4 => Kind::RegisteredCreature,
                    7 if b[8] >= 4 => Kind::BundledHumeHostile,
                    8 if b[8] >= 5 => Kind::RegisteredCreatureNpc,
                    9 if b[8] == 6 => Kind::LandscapeAnchor,
                    _ => return Err("Unknown area presentation kind.".into()),
                },
                model: if stride == 24 {
                    u64::from_le_bytes(r[16..24].try_into().unwrap())
                } else {
                    0
                },
                scale: f32::from_le_bytes(r[8..12].try_into().unwrap()),
                yaw: f32::from_le_bytes(r[12..16].try_into().unwrap()),
            });
        }
        let def = Self::new_with_hume(
            area,
            u64::from_le_bytes(b[24..32].try_into().unwrap()),
            if header == 48 {
                u64::from_le_bytes(b[40..48].try_into().unwrap())
            } else {
                0
            },
            bindings,
        )?;
        if def.encode() != b {
            return Err("Noncanonical area presentation order.".into());
        }
        Ok(def)
    }
}
pub fn rules_identity() -> u64 {
    fingerprint(b"own-area-presentation-v1:all-explicit-actor-ids:hostile-bundled-bat-fingerprint:interactable-authored-book-v1:no-hume-fallback:scale0.1..4:yaw-pi")
}
fn version_rules(version: u32) -> u64 {
    if version == 1 {
        rules_identity()
    } else if version == 6 {
        fingerprint(b"own-area-presentation-v6:explicit-interactable-landscape-anchor:no-stand-in-mesh:zero-model-unit-transform:body-height-nameplate:v1..5-exact:no-fallback")
    } else if version == 5 {
        fingerprint(b"own-area-presentation-v5:explicit-interactable-cached-creature-identity:hostile-and-npc-roles-distinct:exact-active-area-registry:v1..4-exact:no-fallback")
    } else if version == 4 {
        fingerprint(b"own-area-presentation-v4:explicit-per-hostile-cached-creature-identity:exact-active-area-registry:legacy-models-compatible:no-fallback")
    } else if version == 3 {
        fingerprint(b"own-area-presentation-v3:explicit-cached-hume-fingerprint:independent-default-or-alternate-head:interactables-only:no-fallback:creature-v2-compatible")
    } else {
        fingerprint(b"own-area-presentation-v2:all-explicit-actor-ids:hostile-selected-cached-creature-fingerprint:one-rig:no-mixed-legacy-bat-kind:interactable-authored-book-v1:no-hume-fallback:scale0.1..4:yaw-pi")
    }
}
pub fn read(path: &Path, area: &Area) -> Result<Definition, String> {
    let mut b = Vec::new();
    File::open(path)
        .map_err(|e| format!("Open area presentation: {e}"))?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| format!("Read bounded area presentation: {e}"))?;
    Definition::decode(&b, area)
}
pub fn write(path: &Path, def: &Definition) -> Result<(), String> {
    crate::area::write_payload(path, &def.encode())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn area() -> Area {
        use world_core::area::{Actor, Binding};
        Area::new(
            Binding {
                scene: 71,
                area_ordinal: 110,
                entity_slot: 6830,
                entity_source: 91,
                area_source: 92,
            },
            [(11, Role::Hostile), (592, Role::Interactable)]
                .into_iter()
                .map(|(row, role)| Actor {
                    id: 0x0106e000 + row,
                    source_row: row,
                    name: format!("Fixture {row}"),
                    home: glam::Vec3::new(row as f32, 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role,
                })
                .collect(),
        )
        .unwrap()
    }
    fn bindings() -> Vec<Binding> {
        vec![
            Binding {
                id: 0x0106e00b,
                kind: Kind::BundledBat,
                model: 0,
                scale: 1.,
                yaw: 0.,
            },
            Binding {
                id: 0x0106e250,
                kind: Kind::AuthoredBook,
                model: 0,
                scale: 1.,
                yaw: 0.,
            },
        ]
    }
    #[test]
    fn landscape_anchor_is_explicit_role_bound_and_needs_no_stand_in_rig() {
        let prior = area();
        let a = Area::new(prior.binding(), vec![prior.actors()[1].clone()]).unwrap();
        let row = Binding {
            id: a.actors()[0].id,
            kind: Kind::LandscapeAnchor,
            model: 0,
            scale: 1.,
            yaw: 0.,
        };
        let p = Definition::new(&a, 0, vec![row]).unwrap();
        p.validate_content(&a, None).unwrap();
        let b = p.encode();
        assert_eq!(&b[8..12], &6u32.to_le_bytes());
        assert_eq!(Definition::decode(&b, &a).unwrap(), p);
        for bad in [
            Binding { model: 1, ..row },
            Binding { scale: 2., ..row },
            Binding { yaw: 1., ..row },
            Binding {
                id: prior.actors()[0].id,
                ..row
            },
        ] {
            assert!(Definition::new(&a, 0, vec![bad]).is_err());
        }
        let mut wrong = b.clone();
        wrong[8..12].copy_from_slice(&5u32.to_le_bytes());
        wrong[32..40].copy_from_slice(&version_rules(5).to_le_bytes());
        reseal(&mut wrong);
        assert!(Definition::decode(&wrong, &a).is_err());
        let old = Definition::new(&prior, 91, bindings()).unwrap().encode();
        assert_eq!(Definition::decode(&old, &prior).unwrap().encode(), old);
    }
    fn reseal(b: &mut [u8]) {
        let end = b.len() - 8;
        let hash = fingerprint(&b[..end]);
        b[end..].copy_from_slice(&hash.to_le_bytes());
    }
    #[test]
    fn registry_codec_preserves_old_versions_and_rejects_missing_or_wrong_role_models() {
        let area = area();
        let mut rows = bindings();
        rows[0].kind = Kind::RegisteredCreature;
        rows[0].model = 123;
        let def = Definition::new(&area, 0, rows.clone()).unwrap();
        let bytes = def.encode();
        assert_eq!(bytes[8], 4);
        assert_eq!(bytes.len(), 56 + 24 * 2);
        assert_eq!(Definition::decode(&bytes, &area).unwrap(), def);
        assert!(def.validate_content(&area, None).is_err());
        for end in 0..bytes.len() {
            assert!(Definition::decode(&bytes[..end], &area).is_err());
        }
        for offset in [8, 48 + 4, 48 + 5, 48 + 16, 72 + 16] {
            let mut corrupt = bytes.clone();
            // Zero the model or alter the kind/reserved/header fields.
            corrupt[offset] ^= if offset == 64 { 123 } else { 0x80 };
            reseal(&mut corrupt);
            assert!(
                Definition::decode(&corrupt, &area).is_err(),
                "offset {offset}"
            );
        }
        rows[0].model = 0;
        assert!(Definition::new(&area, 0, rows.clone()).is_err());
        rows[0].model = 123;
        rows[1].kind = Kind::RegisteredCreature;
        rows[1].model = 456;
        assert!(Definition::new(&area, 0, rows).is_err());
        for kind in [Kind::BundledBat, Kind::BundledCreature] {
            let mut rows = bindings();
            rows[0].kind = kind;
            let old = Definition::new(&area, 123, rows).unwrap().encode();
            assert_eq!(old.len(), 80);
            assert_eq!(Definition::decode(&old, &area).unwrap().encode(), old);
        }
    }
    #[test]
    fn beastman_npc_uses_explicit_role_and_rejects_downgrade() {
        let area = area();
        let mut rows = bindings();
        rows[0].kind = Kind::RegisteredCreature;
        rows[0].model = 123;
        rows[1].kind = Kind::RegisteredCreatureNpc;
        rows[1].model = 123;
        let def = Definition::new(&area, 0, rows.clone()).unwrap();
        let bytes = def.encode();
        assert_eq!(bytes[8], 5);
        assert_eq!(Definition::decode(&bytes, &area).unwrap(), def);
        // An absent shared rig cannot be substituted with a bundled creature.
        assert!(def.validate_content(&area, None).is_err());
        let mut downgraded = bytes;
        downgraded[8..12].copy_from_slice(&4u32.to_le_bytes());
        downgraded[32..40].copy_from_slice(&version_rules(4).to_le_bytes());
        reseal(&mut downgraded);
        assert!(Definition::decode(&downgraded, &area).is_err());
        rows[0].kind = Kind::RegisteredCreatureNpc;
        assert!(Definition::new(&area, 0, rows).is_err());
    }
    #[test]
    fn selected_creature_codec_preserves_legacy_and_rejects_version_downgrade() {
        let area = area();
        let legacy = Definition::new(&area, 123, bindings()).unwrap().encode();
        assert_eq!(u32::from_le_bytes(legacy[8..12].try_into().unwrap()), 1);
        assert_eq!(
            u64::from_le_bytes(legacy[32..40].try_into().unwrap()),
            rules_identity()
        );
        let mut selected = bindings();
        selected[0].kind = Kind::BundledCreature;
        let def = Definition::new(&area, 123, selected).unwrap();
        let bytes = def.encode();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 2);
        assert_eq!(Definition::decode(&bytes, &area).unwrap(), def);
        for end in 0..bytes.len() {
            assert!(Definition::decode(&bytes[..end], &area).is_err());
        }
        let mut downgraded = bytes.clone();
        downgraded[8..12].copy_from_slice(&1u32.to_le_bytes());
        downgraded[32..40].copy_from_slice(&rules_identity().to_le_bytes());
        reseal(&mut downgraded);
        assert!(Definition::decode(&downgraded, &area).is_err());
        let mut unknown = bytes;
        unknown[44] = 4;
        reseal(&mut unknown);
        assert!(Definition::decode(&unknown, &area).is_err());
        assert!(def.validate_content(&area, None).is_err());
        assert_eq!(Definition::decode(&legacy, &area).unwrap().encode(), legacy);
    }

    #[test]
    fn explicit_hume_hostile_placeholder_is_role_checked_and_roundtrips() {
        let area = area();
        let mut rows = bindings();
        rows[0].kind = Kind::BundledHumeHostile;
        let def = Definition::new_with_hume(&area, 0, 123, rows.clone()).unwrap();
        let bytes = def.encode();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 4);
        assert_eq!(Definition::decode(&bytes, &area).unwrap(), def);
        assert!(Definition::new(&area, 0, rows.clone()).is_err());
        rows[0].id = 0x0106e250;
        assert!(Definition::new_with_hume(&area, 0, 123, rows).is_err());
    }
    #[test]
    fn empty_explicit_entry_needs_no_actor_models() {
        let area = Area::new_with_spawn(area().binding(), Vec::new(), glam::Vec3::ZERO).unwrap();
        let def = Definition::new(&area, 0, Vec::new()).unwrap();
        assert_eq!(def.encode().len(), 48);
        assert_eq!(Definition::decode(&def.encode(), &area).unwrap(), def);
        def.validate_content(&area, None).unwrap();
        assert!(Definition::new(&area, 123, Vec::new()).is_err());
    }

    #[test]
    fn canonical_codec_rejects_resealed_context_rows_transforms_and_order() {
        let area = area();
        let def = Definition::new(&area, 123, bindings()).unwrap();
        let bytes = def.encode();
        assert_eq!(bytes.len(), 80);
        assert_eq!(Definition::decode(&bytes, &area).unwrap(), def);
        for end in 0..bytes.len() {
            assert!(Definition::decode(&bytes[..end], &area).is_err());
        }
        let mut extended = bytes.clone();
        extended.push(0);
        assert!(Definition::decode(&extended, &area).is_err());
        for offset in [0, 8, 12, 14, 16, 32, 40, 44, 45, 56, 60, 61] {
            let mut damaged = bytes.clone();
            damaged[offset] ^= 0x80;
            reseal(&mut damaged);
            assert!(
                Definition::decode(&damaged, &area).is_err(),
                "offset {offset}"
            );
        }
        for value in [f32::NAN, f32::INFINITY, -1., 0., 4.1] {
            let mut damaged = bytes.clone();
            damaged[48..52].copy_from_slice(&value.to_le_bytes());
            reseal(&mut damaged);
            assert!(Definition::decode(&damaged, &area).is_err());
        }
        for value in [f32::NAN, f32::INFINITY, -4., 4.] {
            let mut damaged = bytes.clone();
            damaged[52..56].copy_from_slice(&value.to_le_bytes());
            reseal(&mut damaged);
            assert!(Definition::decode(&damaged, &area).is_err());
        }
        let mut swapped = bytes.clone();
        swapped[40..56].copy_from_slice(&bytes[56..72]);
        swapped[56..72].copy_from_slice(&bytes[40..56]);
        reseal(&mut swapped);
        assert!(Definition::decode(&swapped, &area).is_err());
        let mut corrupt = bytes.clone();
        corrupt[24] ^= 1;
        assert!(Definition::decode(&corrupt, &area).is_err());
        assert!(def.validate_content(&area, None).is_err());
    }
    #[test]
    fn explicit_coverage_roles_and_rig_requirement_have_no_fallback() {
        let area = area();
        assert!(Definition::new(&area, 123, vec![]).is_err());
        assert!(Definition::new(&area, 123, vec![bindings()[0]; 2]).is_err());
        let mut unknown = bindings();
        unknown[0].id += 1;
        assert!(Definition::new(&area, 123, unknown).is_err());
        let mut wrong_role = bindings();
        wrong_role[0].kind = Kind::AuthoredBook;
        assert!(Definition::new(&area, 123, wrong_role).is_err());
        assert!(Definition::new(&area, 0, bindings()).is_err());
        let mut reversed = bindings();
        reversed.reverse();
        assert_eq!(
            Definition::new(&area, 123, reversed).unwrap(),
            Definition::new(&area, 123, bindings()).unwrap()
        );
    }
    #[test]
    fn bounded_reader_and_exclusive_writer_preserve_existing_file() {
        let area = area();
        let def = Definition::new(&area, 123, bindings()).unwrap();
        let dir = std::env::temp_dir().join(format!(
            "ffxi-presentation-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("area.presentation");
        write(&path, &def).unwrap();
        assert_eq!(read(&path, &area).unwrap(), def);
        assert!(write(&path, &def).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), def.encode());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        std::fs::write(&path, vec![0; MAX_BYTES + 1]).unwrap();
        assert!(read(&path, &area).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
