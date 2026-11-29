//! Authored PUP instance projection over the frozen owned Horlais terrain.
//! Virtual mentor row 1000 is an engine row, never a native DAT association.
//! PPI1 is fixed512: header0..16; base scene16/base population24/derived32;
//! return scene40/population48; attempt56u32/mentor60u32; zero64..512.
use crate::{
    area::{Actor, Binding as AreaBinding, Definition, Role},
    puppetmaster_trial::{self as trial, progress::Attempt},
};
use glam::Vec3;
pub const RECORD_SIZE: usize = 512;
pub const SCENE: u64 = trial::ARENA_SCENE;
pub const AREA: u16 = trial::ARENA_AREA;
pub const BASE_POPULATION: u64 = 0x2403634aecf8347c;
pub const MENTOR_ACTOR: u32 = trial::MENTOR_ACTOR;
pub const TEMPLATE_ACTOR: u32 = 0x0108b019;
pub const VIRTUAL_ROW: u32 = 1000;
pub const CIRCLE_ACTORS: [u32; 2] = [0x0108b224, 0x0108b223];
pub const RETURN_SCENE: u64 = 0x6ed946f79fedf682;
const POLICY: &[u8] = b"PPI1:rev1:512:header16:baseScene16:basePop24:derived32:returnScene40:returnPop48:attempt56:mentor60:zero64..512:exact-rank8-only:keep-original-interactables-and-spawn:filter-all-original-hostiles:authored-mentor-virtual1000-WAR-template25:not-native-DAT-row";
fn base_binding() -> AreaBinding {
    AreaBinding {
        scene: SCENE,
        area_ordinal: AREA,
        entity_slot: 6859,
        entity_source: 0x2667ffb395626ba2,
        area_source: 0xb297813519156883,
    }
}
fn spawn() -> Vec3 {
    Vec3::new(-531., -160.25124, -211.)
}
fn mentor() -> Actor {
    Actor {
        id: MENTOR_ACTOR,
        source_row: VIRTUAL_ROW,
        name: "Puppetmaster Mentor".into(),
        home: Vec3::new(-156., 25.250616, 118.),
        radius: 0.3,
        height: 1.8,
        role: Role::Hostile,
    }
}
fn circles() -> [Actor; 2] {
    [
        Actor {
            id: CIRCLE_ACTORS[0],
            source_row: 544,
            name: "Burning Circle".into(),
            home: Vec3::new(-156., 26.666868, 135.),
            radius: 0.1,
            height: 0.8,
            role: Role::Interactable,
        },
        Actor {
            id: CIRCLE_ACTORS[1],
            source_row: 543,
            name: "Burning Circle".into(),
            home: Vec3::new(-520., -160., -210.),
            radius: 0.1,
            height: 0.8,
            role: Role::Interactable,
        },
    ]
}
fn canonical_population() -> Definition {
    let mut actors = circles().to_vec();
    actors.push(mentor());
    Definition::new_with_spawn(base_binding(), actors, spawn()).expect("canonical PUP instance")
}
pub fn derived_population() -> u64 {
    canonical_population().identity()
}
pub fn identity() -> u64 {
    let mut bytes = POLICY.to_vec();
    bytes.extend(BASE_POPULATION.to_le_bytes());
    bytes.extend(canonical_population().encode());
    bytes.extend(RETURN_SCENE.to_le_bytes());
    bytes.extend(TEMPLATE_ACTOR.to_le_bytes());
    crate::area::fingerprint(&bytes)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuthoredMentor {
    pub actor: u32,
    pub virtual_row: u32,
    pub appearance_template_actor: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Provenance {
    pub base_population: u64,
    pub native_interactables: [u32; 2],
    pub authored: AuthoredMentor,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Instance {
    pub population: Definition,
    pub provenance: Provenance,
}
fn provenance() -> Provenance {
    Provenance {
        base_population: BASE_POPULATION,
        native_interactables: CIRCLE_ACTORS,
        authored: AuthoredMentor {
            actor: MENTOR_ACTOR,
            virtual_row: VIRTUAL_ROW,
            appearance_template_actor: TEMPLATE_ACTOR,
        },
    }
}
pub fn validate_base(base: &Definition) -> Result<(), String> {
    if base.identity() != BASE_POPULATION
        || base.binding() != base_binding()
        || base.spawn() != Some(spawn())
        || base.actor(TEMPLATE_ACTOR).is_none_or(|a| {
            a.id != TEMPLATE_ACTOR
                || a.source_row != 25
                || a.name != "Maat"
                || a.role != Role::Hostile
                || a.home != mentor().home
                || a.radius != 0.3
                || a.height != 1.8
        })
        || circles().iter().any(|a| base.actor(a.id) != Some(a))
    {
        return Err("PUP instance requires the exact retained Horlais rank8 population".into());
    }
    crate::landscapes::validate(base)
}
pub fn derive(base: &Definition) -> Result<Instance, String> {
    validate_base(base)?;
    let mut actors = base
        .actors()
        .iter()
        .filter(|a| a.role == Role::Interactable)
        .cloned()
        .collect::<Vec<_>>();
    actors.push(mentor());
    let population = Definition::new_with_spawn(
        base.binding(),
        actors,
        base.spawn().ok_or("Missing original Horlais spawn")?,
    )?;
    validate_derived(&population)?;
    Ok(Instance {
        population,
        provenance: provenance(),
    })
}
pub fn validate_derived(population: &Definition) -> Result<(), String> {
    if *population != canonical_population() {
        return Err("PUP instance population/provenance projection differs".into());
    }
    crate::landscapes::validate(population)
}
impl Instance {
    pub fn validate(&self) -> Result<(), String> {
        validate_derived(&self.population)?;
        if self.provenance != provenance() {
            return Err("PUP authored/native provenance differs".into());
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    pub attempt: Attempt,
    pub base_population: u64,
    pub return_scene: u64,
    pub return_population: u64,
}
impl Binding {
    pub fn validate(self) -> Result<(), String> {
        self.attempt.validate()?;
        if self.base_population != BASE_POPULATION
            || self.attempt.population != derived_population()
            || self.return_scene != RETURN_SCENE
            || self.return_population == 0
        {
            return Err(
                "PUP active instance binding differs from canonical projection/return".into(),
            );
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    enabled: bool,
    binding: Option<Binding>,
}
impl Field {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn adopted(self) -> bool {
        self.enabled
    }
    pub fn active(self) -> bool {
        self.binding.is_some()
    }
    pub fn binding(self) -> Option<Binding> {
        self.binding
    }
    pub fn adopt(&mut self) -> bool {
        if self.used() {
            return false;
        }
        self.enabled = true;
        true
    }
    pub fn bind(&mut self, binding: Binding) -> Result<bool, String> {
        self.validate()?;
        binding.validate()?;
        if !self.enabled || self.active() {
            return Ok(false);
        }
        self.binding = Some(binding);
        Ok(true)
    }
    pub fn leave(&mut self) -> bool {
        if self.binding.is_none() {
            return false;
        }
        self.binding = None;
        true
    }
    pub fn validate(self) -> Result<(), String> {
        if !self.enabled && self.binding.is_some() {
            return Err("PUP instance lacks explicit policy adoption".into());
        }
        if let Some(b) = self.binding {
            b.validate()?;
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return Ok(b);
        }
        b[..4].copy_from_slice(b"PPI1");
        b[4] = 1;
        b[5] = 1;
        b[6] = u8::from(self.active());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        if let Some(v) = self.binding {
            for (at, value) in [
                (16, v.attempt.scene),
                (24, v.base_population),
                (32, v.attempt.population),
                (40, v.return_scene),
                (48, v.return_population),
            ] {
                b[at..at + 8].copy_from_slice(&value.to_le_bytes());
            }
            b[56..60].copy_from_slice(&v.attempt.number.to_le_bytes());
            b[60..64].copy_from_slice(&v.attempt.owner.to_le_bytes());
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("PUP instance extent differs".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"PPI1"
            || b[4] != 1
            || b[5] != 1
            || b[6] > 1
            || b[7] != 0
            || b[8..16] != identity().to_le_bytes()
        {
            return Err("PUP instance revision/identity/header differs".into());
        }
        let u64_at = |at| u64::from_le_bytes(b[at..at + 8].try_into().unwrap());
        let value = Self {
            enabled: true,
            binding: (b[6] == 1).then(|| Binding {
                attempt: Attempt {
                    number: u32::from_le_bytes(b[56..60].try_into().unwrap()),
                    scene: u64_at(16),
                    population: u64_at(32),
                    owner: u32::from_le_bytes(b[60..64].try_into().unwrap()),
                },
                base_population: u64_at(24),
                return_scene: u64_at(40),
                return_population: u64_at(48),
            }),
        };
        value.validate()?;
        if value.encode()?.as_slice() != b {
            return Err("PUP instance noncanonical padding/idle binding".into());
        }
        Ok(value)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn binding() -> Binding {
        Binding {
            attempt: Attempt {
                number: 1,
                scene: SCENE,
                population: derived_population(),
                owner: MENTOR_ACTOR,
            },
            base_population: BASE_POPULATION,
            return_scene: RETURN_SCENE,
            return_population: 17,
        }
    }
    #[test]
    fn puppetmaster_instance_policy_is_explicit_and_binding_canonical() {
        let mut f = Field::default();
        assert!(!f.bind(binding()).unwrap());
        assert!(!f.used());
        assert!(f.adopt());
        assert!(!f.adopt());
        assert!(!f.active());
        assert!(f.bind(binding()).unwrap());
        let before = f;
        assert!(!f.bind(binding()).unwrap());
        assert_eq!(f, before);
        assert!(f.leave());
        assert!(f.adopted());
        assert!(!f.active());
        assert!(!f.leave());
    }
    #[test]
    fn puppetmaster_instance_rejects_forged_attempt_population_and_return_without_mutation() {
        for case in 0..7 {
            let mut f = Field::default();
            f.adopt();
            let before = f;
            let mut b = binding();
            match case {
                0 => b.attempt.population ^= 1,
                1 => b.base_population ^= 1,
                2 => b.return_scene = SCENE,
                3 => b.return_population = 0,
                4 => b.attempt.owner = TEMPLATE_ACTOR,
                5 => b.attempt.scene = RETURN_SCENE,
                6 => b.attempt.number = 0,
                _ => unreachable!(),
            }
            assert!(f.bind(b).is_err());
            assert_eq!(f, before);
        }
    }
    #[test]
    fn puppetmaster_instance_codec_preserves_empty_adopted_and_active_and_refuses_forgery() {
        for active in [false, true] {
            let mut f = Field::default();
            f.adopt();
            if active {
                f.bind(binding()).unwrap();
            }
            let bytes = f.encode().unwrap();
            assert_eq!(Field::decode(&bytes).unwrap(), f);
            for at in [4, 5, 6, 7, 8, 15, 24, 32, 40, 60, 64, 511] {
                let mut bad = bytes;
                bad[at] ^= 0x80;
                assert!(Field::decode(&bad).is_err(), "offset{at}");
            }
        }
        assert_eq!(Field::default().encode().unwrap(), [0; RECORD_SIZE]);
        assert_eq!(Field::decode(&[0; RECORD_SIZE]).unwrap(), Field::default());
        assert!(Field::decode(&[0; RECORD_SIZE - 1]).is_err());
    }
    #[test]
    fn puppetmaster_instance_projection_rejects_native_population_replacement_or_moved_circle() {
        let original = canonical_population();
        // Independent projection of the retained rank8 bytes fixes this ID.
        assert_eq!(derived_population(), 0xffabfe336b352a7c);
        validate_derived(&original).unwrap();
        assert!(validate_base(&original).is_err());
        for case in 0..3 {
            let mut actors = original.actors().to_vec();
            match case {
                0 => actors[0].home.x += 1.,
                1 => actors[2].id = TEMPLATE_ACTOR,
                2 => actors[2].source_row = 25,
                _ => unreachable!(),
            }
            let changed = Definition::new_with_spawn(original.binding(), actors, spawn()).unwrap();
            assert!(validate_derived(&changed).is_err());
        }
        assert_eq!(
            original
                .actors()
                .iter()
                .filter(|a| a.role == Role::Hostile)
                .count(),
            1
        );
        assert_eq!(
            provenance().authored.appearance_template_actor,
            TEMPLATE_ACTOR
        );
        assert_ne!(provenance().authored.virtual_row, 25);
        let mut projected = Instance {
            population: original,
            provenance: provenance(),
        };
        projected.validate().unwrap();
        projected.provenance.authored.virtual_row = 25;
        assert!(projected.validate().is_err());
    }
}
