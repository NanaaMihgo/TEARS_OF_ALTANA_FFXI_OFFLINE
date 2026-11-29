//! Explicit authored actual-ID loot offers. Client names never imply drop tables.
//! The supported item identities are calibrated against owned localized data.
use crate::area::{fingerprint, Definition as Area, Role};
pub const MAX_BYTES: usize = 40 + crate::area::MAX_ACTORS * 12;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Material {
    BlackTigerFang = 884,
    TigerHide = 861,
    CoeurlMeat = 4377,
    YagudoFeather = 841,
    RockSalt = 936,
    RabbitHide = 856,
    BombAsh = 928,
    BatFang = 891,
    BatWing = 922,
    BirdFeather = 847,
    Sleepshroom = 4374,
    InsectWing = 846,
    LizardSkin = 852,
    LizardTail = 926,
    AnimalGlue = 937,
}
impl Material {
    pub fn item(self) -> crate::inventory::Item {
        match self {
            Self::BlackTigerFang => crate::inventory::Item::BlackTigerFang,
            Self::TigerHide => crate::inventory::Item::TigerHide,
            Self::CoeurlMeat => crate::inventory::Item::CoeurlMeat,
            Self::YagudoFeather => crate::inventory::Item::YagudoFeather,
            Self::RockSalt => crate::inventory::Item::RockSalt,
            Self::RabbitHide => crate::inventory::Item::RabbitHide,
            Self::BatFang => crate::inventory::Item::BatFang,
            Self::BatWing => crate::inventory::Item::BatWing,
            Self::BombAsh => crate::inventory::Item::BombAsh,
            Self::BirdFeather => crate::inventory::Item::BirdFeather,
            Self::Sleepshroom => crate::inventory::Item::Sleepshroom,
            Self::InsectWing => crate::inventory::Item::InsectWing,
            Self::LizardSkin => crate::inventory::Item::LizardSkin,
            Self::LizardTail => crate::inventory::Item::LizardTail,
            Self::AnimalGlue => crate::inventory::Item::AnimalGlue,
        }
    }
    pub fn decode(id: u32) -> Result<Self, String> {
        match id {
            884 => Ok(Self::BlackTigerFang),
            861 => Ok(Self::TigerHide),
            4377 => Ok(Self::CoeurlMeat),
            841 => Ok(Self::YagudoFeather),
            936 => Ok(Self::RockSalt),
            856 => Ok(Self::RabbitHide),
            891 => Ok(Self::BatFang),
            922 => Ok(Self::BatWing),
            928 => Ok(Self::BombAsh),
            847 => Ok(Self::BirdFeather),
            4374 => Ok(Self::Sleepshroom),
            846 => Ok(Self::InsectWing),
            852 => Ok(Self::LizardSkin),
            926 => Ok(Self::LizardTail),
            937 => Ok(Self::AnimalGlue),
            _ => Err("Unsupported authored area loot item.".into()),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::BlackTigerFang => "Blk. Tiger Fang",
            Self::TigerHide => "Tiger Hide",
            Self::CoeurlMeat => "Coeurl Meat",
            Self::YagudoFeather => "Yagudo Feather",
            Self::RockSalt => "Rock Salt",
            Self::RabbitHide => "Rabbit Hide",
            Self::BatFang => "Bat Fang",
            Self::BatWing => "Bat Wing",
            Self::BombAsh => "Bomb Ash",
            Self::BirdFeather => "Bird Feather",
            Self::Sleepshroom => "Sleepshroom",
            Self::InsectWing => "Insect Wing",
            Self::LizardSkin => "Lizard Skin",
            Self::LizardTail => "Lizard Tail",
            Self::AnimalGlue => "Animal Glue",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drop {
    pub actor: u32,
    pub material: Material,
    pub count: u16,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    population: u64,
    offers: Vec<Drop>,
    identity: u64,
}
impl Definition {
    pub fn new(area: &Area, mut offers: Vec<Drop>) -> Result<Self, String> {
        offers.sort_unstable_by_key(|d| d.actor);
        if offers.is_empty()
            || offers.len() > crate::area::MAX_ACTORS
            || offers.windows(2).any(|w| w[0].actor == w[1].actor)
            || offers.iter().any(|d| {
                !(1..=if matches!(
                    d.material,
                    Material::BlackTigerFang
                        | Material::TigerHide
                        | Material::YagudoFeather
                        | Material::RockSalt
                        | Material::CoeurlMeat
                ) {
                    12
                } else {
                    99
                })
                    .contains(&d.count)
                    || area.actor(d.actor).is_none_or(|a| a.role != Role::Hostile)
            })
        {
            return Err("Invalid authored area loot actors/counts.".into());
        }
        let mut value = Self {
            population: area.identity(),
            offers,
            identity: 0,
        };
        value.identity = fingerprint(&value.payload());
        if value.identity == 0 {
            return Err("Reserved zero area loot identity.".into());
        }
        Ok(value)
    }
    /// Preserve every offer while explicitly rebinding a validated population revision.
    pub fn rebind(&self, area: &Area) -> Result<Self, String> {
        Self::new(area, self.offers.clone())
    }
    pub fn identity(&self) -> u64 {
        self.identity
    }
    pub fn population(&self) -> u64 {
        self.population
    }
    pub fn offers(&self) -> &[Drop] {
        &self.offers
    }
    pub fn offer(&self, actor: u32) -> Option<Drop> {
        self.offers.iter().find(|d| d.actor == actor).copied()
    }
    pub fn validate_area(&self, area: &Area) -> Result<(), String> {
        if Self::new(area, self.offers.clone())? != *self {
            return Err("Area loot definition differs from loaded population.".into());
        }
        Ok(())
    }
    fn version(&self) -> u32 {
        if self
            .offers
            .iter()
            .any(|d| matches!(d.material, Material::BlackTigerFang | Material::TigerHide))
        {
            9
        } else if self
            .offers
            .iter()
            .any(|d| d.material == Material::CoeurlMeat)
        {
            8
        } else if self
            .offers
            .iter()
            .any(|d| matches!(d.material, Material::YagudoFeather | Material::RockSalt))
        {
            7
        } else if self.offers.iter().any(|d| {
            matches!(
                d.material,
                Material::InsectWing
                    | Material::LizardSkin
                    | Material::LizardTail
                    | Material::AnimalGlue
            )
        }) {
            6
        } else if self
            .offers
            .iter()
            .any(|d| d.material == Material::Sleepshroom)
        {
            5
        } else if self
            .offers
            .iter()
            .any(|d| d.material == Material::BirdFeather)
        {
            4
        } else if self.offers.iter().any(|d| d.material == Material::BombAsh) {
            3
        } else if self
            .offers
            .iter()
            .any(|d| d.material == Material::RabbitHide)
        {
            2
        } else {
            1
        }
    }
    pub fn prepare_pool(
        &self,
        pool: crate::loot::Pool,
        wins: u32,
    ) -> Result<crate::loot::Pool, String> {
        if self.version() == 9 {
            pool.prepare_northern(wins)
        } else if self.version() == 8 {
            pool.prepare_magicite(wins)
        } else if self.version() == 7 {
            pool.prepare_midgame(wins)
        } else if self.version() == 6 {
            pool.prepare_valkurm(wins)
        } else if self.version() == 5 {
            pool.prepare_sleepshroom(wins)
        } else if self.version() == 4 {
            pool.prepare_bird(wins)
        } else if self.version() == 3 {
            pool.prepare_bombash(wins)
        } else if self.version() == 2 {
            pool.prepare_rabbit(wins)
        } else {
            pool.prepare_materials(wins)
        }
    }
    fn payload(&self) -> Vec<u8> {
        let mut b = vec![0; 32];
        b[..8].copy_from_slice(b"FFXILOOT");
        b[8..12].copy_from_slice(&self.version().to_le_bytes());
        b[12..14].copy_from_slice(&(self.offers.len() as u16).to_le_bytes());
        b[16..24].copy_from_slice(&self.population.to_le_bytes());
        b[24..32].copy_from_slice(&rules_for(self.version()).to_le_bytes());
        for drop in &self.offers {
            b.extend(drop.actor.to_le_bytes());
            b.extend((drop.material as u32).to_le_bytes());
            b.extend(drop.count.to_le_bytes());
            b.extend([0; 2]);
        }
        b
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut b = self.payload();
        b.extend(self.identity.to_le_bytes());
        b
    }
    pub fn decode(bytes: &[u8], area: &Area) -> Result<Self, String> {
        if !(52..=MAX_BYTES).contains(&bytes.len())
            || &bytes[..8] != b"FFXILOOT"
            || !matches!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 1..=9)
            || bytes[14..16] != [0; 2]
            || u64::from_le_bytes(bytes[16..24].try_into().unwrap()) != area.identity()
            || u64::from_le_bytes(bytes[24..32].try_into().unwrap())
                != rules_for(u32::from_le_bytes(bytes[8..12].try_into().unwrap()))
        {
            return Err("Invalid area loot extent/header/population/rules.".into());
        }
        let count = u16::from_le_bytes(bytes[12..14].try_into().unwrap()) as usize;
        let tail = bytes.len() - 8;
        if count == 0
            || count > crate::area::MAX_ACTORS
            || bytes.len() != 40 + count * 12
            || fingerprint(&bytes[..tail]) != u64::from_le_bytes(bytes[tail..].try_into().unwrap())
        {
            return Err("Invalid area loot row extent/checksum.".into());
        }
        let mut offers = Vec::new();
        for row in bytes[32..tail].as_chunks::<12>().0 {
            if row[10..12] != [0; 2] {
                return Err("Nonzero area loot row padding.".into());
            }
            offers.push(Drop {
                actor: u32::from_le_bytes(row[..4].try_into().unwrap()),
                material: Material::decode(u32::from_le_bytes(row[4..8].try_into().unwrap()))?,
                count: u16::from_le_bytes(row[8..10].try_into().unwrap()),
            });
        }
        let value = Self::new(area, offers)?;
        if value.encode() != bytes {
            return Err("Noncanonical area loot offer order.".into());
        }
        Ok(value)
    }
}
fn rules_for(version: u32) -> u64 {
    match version {
        1 => rules_identity(),
        2 => fingerprint(
            &[
                b"own-area-loot-v2:owned856".as_slice(),
                &rules_identity().to_le_bytes(),
            ]
            .concat(),
        ),
        3 => fingerprint(
            &[
                b"own-area-loot-v3:owned928".as_slice(),
                &rules_for(2).to_le_bytes(),
            ]
            .concat(),
        ),
        4 => fingerprint(
            &[
                b"own-area-loot-v4:owned847".as_slice(),
                &rules_for(3).to_le_bytes(),
            ]
            .concat(),
        ),
        5 => fingerprint(
            &[
                b"own-area-loot-v5:documented-item4374".as_slice(),
                &rules_for(4).to_le_bytes(),
            ]
            .concat(),
        ),
        6 => fingerprint(
            &[
                b"own-area-loot-v6:owned846,852,926,937".as_slice(),
                &rules_for(5).to_le_bytes(),
            ]
            .concat(),
        ),
        7 => fingerprint(
            &[
                b"own-area-loot-v7:owned841,936:authored-guaranteed-one".as_slice(),
                &rules_for(6).to_le_bytes(),
            ]
            .concat(),
        ),
        8 => fingerprint(
            &[
                b"own-area-loot-v8:owned4377:authored-guaranteed-one:stack12".as_slice(),
                &rules_for(7).to_le_bytes(),
            ]
            .concat(),
        ),
        9 => fingerprint(
            &[
                b"own-area-loot-v9:owned884,861:authored-guaranteed-one:stack12".as_slice(),
                &rules_for(8).to_le_bytes(),
            ]
            .concat(),
        ),
        _ => 0,
    }
}
pub fn rules_identity() -> u64 {
    fingerprint(b"own-area-loot-v1:explicit-actor-item-count:one-offer-per-hostile:guaranteed-new-victory-only:auto-bag:overflow10:manual-collect:no-retroactive-grants:no-name-inference:no-gil")
}

pub const RECORD_SIZE: usize = 24;
/// World-local activation binds the loaded definition; overflow is character state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Binding {
    population: u64,
    definition: u64,
}
impl Binding {
    /// Explicit additive content revision. Existing prices/drops and policy stay exact.
    pub fn extend(self, before: &Definition, after: &Definition) -> Result<Self, String> {
        if self != Self::new(before)
            || before.version() > after.version()
            || before
                .offers
                .iter()
                .any(|o| after.offer(o.actor) != Some(*o))
        {
            return Err(
                "Population extension changed an existing reward, service or policy.".into(),
            );
        }
        Ok(Self::new(after))
    }

    pub fn migrate_population(
        self,
        before: &Definition,
        after: &Definition,
    ) -> Result<Self, String> {
        if self != Self::new(before) || before.offers != after.offers {
            return Err("Population migration changed saved service or rewards.".into());
        }
        Ok(Self::new(after))
    }
    pub fn new(def: &Definition) -> Self {
        Self {
            population: def.population(),
            definition: def.identity(),
        }
    }
    pub fn enabled(self) -> bool {
        self.definition != 0
    }
    pub fn identity(self) -> u64 {
        self.definition
    }
    pub fn validate(self, area: u64) -> Result<(), String> {
        if self == Self::default() || (area != 0 && self.population == area && self.definition != 0)
        {
            Ok(())
        } else {
            Err("Invalid area loot binding context.".into())
        }
    }
    /// Legacy activation is in memory only and never grants past rewards.
    pub fn prepare(self, def: Option<&Definition>, area: u64) -> Result<Self, String> {
        self.validate(area)?;
        match def {
            Some(def)
                if def.population() == area && (!self.enabled() || self == Self::new(def)) =>
            {
                Ok(Self::new(def))
            }
            None if !self.enabled() => Ok(self),
            _ => Err("Saved area loot differs from the loaded definition.".into()),
        }
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if self.enabled() {
            b[..4].copy_from_slice(b"ALR1");
            b[8..16].copy_from_slice(&self.population.to_le_bytes());
            b[16..24].copy_from_slice(&self.definition.to_le_bytes());
        }
        b
    }
    pub fn decode(bytes: &[u8], area: u64) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid area loot record extent.".into());
        }
        if bytes == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        if &bytes[..4] != b"ALR1" || bytes[4..8] != [0; 4] {
            return Err("Invalid area loot record header.".into());
        }
        let value = Self {
            population: u64::from_le_bytes(bytes[8..16].try_into().unwrap()),
            definition: u64::from_le_bytes(bytes[16..24].try_into().unwrap()),
        };
        if !value.enabled() {
            return Err("Noncanonical area loot record.".into());
        }
        value.validate(area)?;
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rabbit_definition_versions_do_not_reinterpret_old_material_tables() {
        let area = area();
        let old = definition(&area);
        let old_bytes = old.encode();
        let new = Definition::new(
            &area,
            vec![Drop {
                actor: old.offers()[0].actor,
                material: Material::RabbitHide,
                count: 1,
            }],
        )
        .unwrap();
        assert_eq!(Definition::decode(&new.encode(), &area).unwrap(), new);
        assert_eq!(
            Definition::decode(&old_bytes, &area).unwrap().encode(),
            old_bytes
        );
        assert_eq!(&old_bytes[8..12], &1u32.to_le_bytes());
        assert_eq!(&new.encode()[8..12], &2u32.to_le_bytes());
        let mut bad = new.encode();
        bad[8..12].copy_from_slice(&1u32.to_le_bytes());
        bad[24..32].copy_from_slice(&rules_identity().to_le_bytes());
        reseal(&mut bad);
        assert!(Definition::decode(&bad, &area).is_err());
        let pool = new.prepare_pool(crate::loot::Pool::start(), 0).unwrap();
        assert!(pool.rabbit_enabled());
        assert_eq!(old.prepare_pool(pool, 0).unwrap(), pool);
        let expanded = Definition::new(
            &area,
            vec![
                new.offers()[0],
                Drop {
                    actor: 0x106e00c,
                    material: Material::BombAsh,
                    count: 1,
                },
            ],
        )
        .unwrap();
        assert_eq!(&expanded.encode()[8..12], &3u32.to_le_bytes());
        assert_eq!(
            Definition::decode(&expanded.encode(), &area).unwrap(),
            expanded
        );
        Binding::new(&new).extend(&new, &expanded).unwrap();
        let mut expanded_pool = expanded.prepare_pool(pool, 0).unwrap();
        assert!(expanded_pool.rabbit_enabled() && expanded_pool.bombash_enabled());
        let mut bag = crate::inventory::Bag::default();
        let ash = expanded
            .offer(0x106e00c)
            .filter(|drop| drop.material == Material::BombAsh)
            .unwrap();
        assert_eq!(
            expanded_pool.deliver_area(ash, &mut bag),
            crate::loot::Delivery::Inventory
        );
        assert_eq!(bag.count(crate::inventory::Item::BombAsh), 1);

        let birds = Definition::new(
            &area,
            vec![Drop {
                actor: 0x106e00b,
                material: Material::BirdFeather,
                count: 1,
            }],
        )
        .unwrap();
        let bytes = birds.encode();
        assert_eq!(&bytes[8..12], &4u32.to_le_bytes());
        assert_eq!(Definition::decode(&bytes, &area).unwrap(), birds);
        let mut feather_pool = birds.prepare_pool(expanded_pool, 1).unwrap();
        assert!(feather_pool.bird_enabled());
        assert_eq!(feather_pool.encode()[..4], *b"LTP4");
        let drop = birds.offer(0x106e00b).unwrap();
        assert_eq!(
            feather_pool.deliver_area(drop, &mut bag),
            crate::loot::Delivery::Inventory
        );
        assert_eq!(bag.count(crate::inventory::Item::BirdFeather), 1);

        let fungi = Definition::new(
            &area,
            vec![
                Drop {
                    actor: 0x106e00b,
                    material: Material::BirdFeather,
                    count: 1,
                },
                Drop {
                    actor: 0x106e00c,
                    material: Material::Sleepshroom,
                    count: 1,
                },
            ],
        )
        .unwrap();
        let bytes = fungi.encode();
        assert_eq!(&bytes[8..12], &5u32.to_le_bytes());
        assert_eq!(Definition::decode(&bytes, &area).unwrap(), fungi);
        let mut fungi_pool = fungi.prepare_pool(feather_pool, 2).unwrap();
        assert!(fungi_pool.bird_enabled() && fungi_pool.sleepshroom_enabled());
        assert_eq!(fungi_pool.encode()[..4], *b"LTP5");
        let mushroom = fungi.offer(0x106e00c).unwrap();
        assert_eq!(mushroom.material, Material::Sleepshroom);
        assert_eq!(
            fungi_pool.deliver_area(mushroom, &mut bag),
            crate::loot::Delivery::Inventory
        );
        assert_eq!(bag.count(crate::inventory::Item::Sleepshroom), 1);
    }

    #[test]
    fn valkurm_material_definitions_use_new_revision_and_policy() {
        let area = area();
        let def = Definition::new(
            &area,
            vec![
                Drop {
                    actor: 0x106e00b,
                    material: Material::AnimalGlue,
                    count: 1,
                },
                Drop {
                    actor: 0x106e00c,
                    material: Material::InsectWing,
                    count: 1,
                },
            ],
        )
        .unwrap();
        let bytes = def.encode();
        assert_eq!(&bytes[8..12], &6u32.to_le_bytes());
        assert_eq!(Definition::decode(&bytes, &area).unwrap(), def);
        let pool = def.prepare_pool(crate::loot::Pool::start(), 0).unwrap();
        assert!(pool.valkurm_enabled());
        assert_eq!(pool.encode()[..4], *b"LTP6");
    }

    #[test]
    fn world_binding_adopts_only_absent_or_exact_definition_and_rejects_disable_or_change() {
        let area = area();
        let def = definition(&area);
        let binding = Binding::default()
            .prepare(Some(&def), area.identity())
            .unwrap();
        assert_eq!(
            Binding::decode(&binding.encode(), area.identity()).unwrap(),
            binding
        );
        assert_eq!(
            binding.prepare(Some(&def), area.identity()).unwrap(),
            binding
        );
        assert!(binding.prepare(None, area.identity()).is_err());
        let mut offers = def.offers().to_vec();
        offers[0].count += 1;
        let changed = Definition::new(&area, offers).unwrap();
        assert!(binding.prepare(Some(&changed), area.identity()).is_err());
        assert!(binding.validate(0).is_err());
        for at in [0, 4, 8, 16] {
            let mut bytes = binding.encode();
            bytes[at] ^= 255;
            if at == 16 {
                bytes[16..24].fill(0);
            }
            assert!(Binding::decode(&bytes, area.identity()).is_err());
        }
        assert_eq!(
            Binding::decode(&[0; RECORD_SIZE], 0).unwrap(),
            Binding::default()
        );
    }
    pub(crate) fn area() -> Area {
        use crate::area::{Actor, Binding};
        Area::new(
            Binding {
                scene: 71,
                area_ordinal: 110,
                entity_slot: 6830,
                entity_source: 91,
                area_source: 92,
            },
            [
                (0x106e00b, Role::Hostile),
                (0x106e00c, Role::Hostile),
                (0x106e25a, Role::Interactable),
            ]
            .into_iter()
            .enumerate()
            .map(|(row, (id, role))| Actor {
                id,
                source_row: row as u32 + 1,
                name: format!("Fixture{row}"),
                home: glam::Vec3::new(row as f32 * 4., 0., 0.),
                radius: 0.3,
                height: 1.8,
                role,
            })
            .collect(),
        )
        .unwrap()
    }
    fn definition(area: &Area) -> Definition {
        Definition::new(
            area,
            vec![
                Drop {
                    actor: 0x106e00c,
                    material: Material::BatFang,
                    count: 1,
                },
                Drop {
                    actor: 0x106e00b,
                    material: Material::BatWing,
                    count: 2,
                },
            ],
        )
        .unwrap()
    }
    fn reseal(bytes: &mut [u8]) {
        let tail = bytes.len() - 8;
        let hash = fingerprint(&bytes[..tail]);
        bytes[tail..].copy_from_slice(&hash.to_le_bytes());
    }
    #[test]
    fn exact_bound_actor_offers_preserve_ids_items_counts_without_name_inference() {
        let area = area();
        let def = definition(&area);
        assert_eq!(Definition::decode(&def.encode(), &area).unwrap(), def);
        assert_eq!(def.offer(0x106e00b).unwrap().material, Material::BatWing);
        assert_eq!(def.offer(0x106e00b).unwrap().count, 2);
        assert!(def.offer(0x106e25a).is_none());
        assert!(def.offer(17).is_none());
        assert_eq!(def.encode().len(), 64);
        let mut changed = area.actors().to_vec();
        changed[0].name = "Bat Wing".into();
        let changed = Area::new(area.binding(), changed).unwrap();
        assert!(def.validate_area(&changed).is_err());
        assert!(Definition::decode(&def.encode(), &changed).is_err());
        let renamed = Definition::new(&changed, def.offers().to_vec()).unwrap();
        assert_eq!(renamed.offers(), def.offers());
        assert_ne!(renamed.identity(), def.identity());
    }
    #[test]
    fn malformed_resealed_definitions_and_nonhostile_duplicate_unknown_rows_reject() {
        let area = area();
        let def = definition(&area);
        let bytes = def.encode();
        for at in [0, 8, 12, 14, 16, 24, 36, 40, 42, 54] {
            let mut b = bytes.clone();
            b[at] ^= 255;
            reseal(&mut b);
            assert!(Definition::decode(&b, &area).is_err(), "offset{at}");
        }
        let mut b = bytes.clone();
        let (left, right) = b[32..56].split_at_mut(12);
        left.swap_with_slice(right);
        reseal(&mut b);
        assert!(Definition::decode(&b, &area).is_err());
        for length in [0, 1, 31, 51, 63] {
            assert!(Definition::decode(&bytes[..length], &area).is_err());
        }
        assert!(Definition::new(&area, vec![]).is_err());
        for actor in [3, 99, 0x106e25a] {
            assert!(Definition::new(
                &area,
                vec![Drop {
                    actor,
                    material: Material::BatWing,
                    count: 1
                }]
            )
            .is_err());
        }
        for count in [0, 100, u16::MAX] {
            assert!(Definition::new(
                &area,
                vec![Drop {
                    actor: 0x106e00b,
                    material: Material::BatWing,
                    count
                }]
            )
            .is_err());
        }
        assert!(Definition::new(&area, vec![def.offers()[0]; 2]).is_err());
        assert!(Material::decode(923).is_err());
    }
}
