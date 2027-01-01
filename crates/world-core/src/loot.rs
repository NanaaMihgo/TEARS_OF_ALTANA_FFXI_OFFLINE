//! Authored enemy-drop rules and character-owned overflow pool. Retail drop
//! tables, random rolls and party lot/pass distribution remain separate work.
use crate::{
    inventory::{Bag, Item, Stack},
    practice::Opponent,
};
pub const CAPACITY: usize = 10;
pub const RECORD_SIZE: usize = 16 + CAPACITY * 8;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drop {
    pub opponent: Opponent,
    pub item: Item,
    pub count: u16,
}
const DROPS: [Drop; 1] = [Drop {
    opponent: Opponent::Rival,
    item: Item::TrainingSalve,
    count: 1,
}];
pub fn drops(opponent: Opponent) -> impl Iterator<Item = Drop> {
    DROPS
        .into_iter()
        .filter(move |drop| drop.opponent == opponent)
}
pub fn identity() -> u64 {
    static ID: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *ID.get_or_init(|| {
        let mut bytes =
            b"enemy-loot-v1:guaranteed:auto-bag:overflow10:manual-collect:no-offline-replay"
                .to_vec();
        for drop in DROPS {
            bytes.extend(drop.opponent.tag().to_le_bytes());
            bytes.extend((drop.item as u32).to_le_bytes());
            bytes.extend(drop.count.to_le_bytes());
        }
        bytes.iter().fold(0xcbf29ce484222325, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
        })
    })
}
pub fn material_identity() -> u64 {
    static ID: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *ID.get_or_init(|| crate::area::fingerprint(&[b"enemy-loot-v2:legacy-salve1:owned-material891,922:quantity1..99:stack99-authored:auto-bag:overflow10:one-entry-per-victory:manual-collect:no-offline-replay".as_slice(), &identity().to_le_bytes()].concat()))
}
pub fn rabbit_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"enemy-loot-v3:owned-material856:quantity1..99:stack99-authored".as_slice(),
            &material_identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub fn bombash_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"enemy-loot-v4:owned-material928:quantity1..99:stack99-authored".as_slice(),
            &rabbit_identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub fn bird_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"enemy-loot-v5:owned-material847:quantity1..99:stack99-authored".as_slice(),
            &bombash_identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub fn sleepshroom_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"enemy-loot-v6:documented-item4374:quantity1..99:stack99-authored".as_slice(),
            &bird_identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub fn valkurm_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"enemy-loot-v7:owned-material846,852,926,937:quantity1..99:stack99-authored"
                .as_slice(),
            &sleepshroom_identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub fn midgame_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"enemy-loot-v8:owned841,936:bag-stack12:overflow10:one-entry-per-victory".as_slice(),
            &valkurm_identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub fn appointment_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"enemy-loot-v9:unique-owned549:pending-key:preserve-midgame".as_slice(),
            &midgame_identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub fn magicite_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"enemy-loot-v10:owned4377:stack12:unique495,494:preserve-appointment".as_slice(),
            &appointment_identity().to_le_bytes(),
        ]
        .concat(),
    )
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pool {
    rules: u64,
    slots: [Stack; CAPACITY],
}
pub fn northern_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"enemy-loot-v11:owned884,861:stack12:preserve-magicite".as_slice(),
            &magicite_identity().to_le_bytes(),
        ]
        .concat(),
    )
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    Inventory,
    Pending,
    Lost,
}
impl Pool {
    pub fn start() -> Self {
        Self {
            rules: identity(),
            ..Default::default()
        }
    }
    pub fn enabled(self) -> bool {
        self.rules == identity() || self.materials_enabled()
    }
    pub fn materials_enabled(self) -> bool {
        self.rules == material_identity() || self.rabbit_enabled()
    }
    pub fn rabbit_enabled(self) -> bool {
        self.rules == rabbit_identity() || self.bombash_enabled()
    }
    pub fn bombash_enabled(self) -> bool {
        self.rules == bombash_identity() || self.bird_enabled()
    }
    pub fn bird_enabled(self) -> bool {
        self.rules == bird_identity() || self.sleepshroom_enabled()
    }
    pub fn sleepshroom_enabled(self) -> bool {
        self.rules == sleepshroom_identity() || self.valkurm_enabled()
    }
    pub fn valkurm_enabled(self) -> bool {
        self.rules == valkurm_identity() || self.midgame_enabled()
    }
    pub fn midgame_enabled(self) -> bool {
        self.rules == midgame_identity() || self.appointment_enabled()
    }
    pub fn appointment_enabled(self) -> bool {
        self.rules == appointment_identity() || self.magicite_enabled()
    }
    pub fn magicite_enabled(self) -> bool {
        self.rules == magicite_identity() || self.northern_enabled()
    }
    pub fn northern_enabled(self) -> bool {
        self.rules == northern_identity()
    }
    /// The pool with the policy its character's items ask for. Any source may
    /// hand these items over (a casket, a quest, a shop, a kill in an area
    /// whose own table never names them), so the policy follows what is
    /// carried or stored; a save refuses the items without it. Pending drops
    /// stay, and a policy never goes back.
    pub fn for_holdings(self, bag: &Bag, stored: &crate::storage::Storage, wins: u32) -> Self {
        let held = |items: &[Item]| {
            items
                .iter()
                .any(|i| bag.count(*i) > 0 || stored.count(*i) > 0)
        };
        let next = if !self.northern_enabled() && held(&[Item::BlackTigerFang, Item::TigerHide]) {
            self.prepare_northern(wins)
        } else if !self.midgame_enabled() && held(&[Item::YagudoFeather, Item::RockSalt]) {
            self.prepare_midgame(wins)
        } else if !self.sleepshroom_enabled() && stored.count(Item::Sleepshroom) > 0 {
            self.prepare_sleepshroom(wins)
        } else if !self.rabbit_enabled() && held(&[Item::RabbitHide, Item::BombAsh]) {
            self.prepare_rabbit(wins)
        } else if !self.materials_enabled()
            && (bag.requires_material_format() || held(&[Item::BatFang, Item::BatWing]))
        {
            self.prepare_materials(wins)
        } else {
            return self;
        };
        next.unwrap_or(self)
    }
    pub fn prepare_northern(self, wins: u32) -> Result<Self, String> {
        self.validate(wins)?;
        let next = Self {
            rules: northern_identity(),
            ..self
        };
        next.validate(wins)?;
        Ok(next)
    }
    pub fn prepare_magicite(self, wins: u32) -> Result<Self, String> {
        self.validate(wins)?;
        let next = Self {
            rules: if self.northern_enabled() {
                self.rules
            } else {
                magicite_identity()
            },
            ..self
        };
        next.validate(wins)?;
        Ok(next)
    }
    pub(crate) fn deliver_magicite_item(&mut self, item: Item, bag: &mut Bag) -> Delivery {
        assert!(
            self.magicite_enabled()
                && matches!(item, Item::QuadavCharm | Item::QuadavAuguryShell)
                && self.item_count(item) == 0
        );
        self.deliver_stack(item, 1, bag)
    }
    pub fn item_count(self, item: Item) -> u16 {
        self.slots
            .iter()
            .filter(|s| s.item == Some(item))
            .fold(0u16, |n, s| n.saturating_add(s.count))
    }
    pub fn prepare_appointment(self, wins: u32) -> Result<Self, String> {
        self.validate(wins)?;
        let next = Self {
            rules: if self.magicite_enabled() {
                self.rules
            } else {
                appointment_identity()
            },
            ..self
        };
        next.validate(wins)?;
        Ok(next)
    }
    pub(crate) fn deliver_delkfutt_key(&mut self, bag: &mut Bag) -> Delivery {
        assert!(self.appointment_enabled() && self.item_count(Item::DelkfuttKey) == 0);
        self.deliver_stack(Item::DelkfuttKey, 1, bag)
    }
    pub fn prepare_midgame(self, wins: u32) -> Result<Self, String> {
        self.validate(wins)?;
        let next = Self {
            rules: if self.appointment_enabled() {
                self.rules
            } else {
                midgame_identity()
            },
            ..self
        };
        next.validate(wins)?;
        Ok(next)
    }
    pub fn prepare_rabbit(self, wins: u32) -> Result<Self, String> {
        self.validate(wins)?;
        let next = Self {
            rules: if self.bombash_enabled() {
                self.rules
            } else {
                rabbit_identity()
            },
            ..self
        };
        next.validate(wins)?;
        Ok(next)
    }
    fn accepts_material(self, item: Item) -> bool {
        self.northern_enabled() && matches!(item, Item::BlackTigerFang | Item::TigerHide)
            || self.magicite_enabled()
                && matches!(
                    item,
                    Item::CoeurlMeat | Item::QuadavCharm | Item::QuadavAuguryShell
                )
            || self.appointment_enabled() && item == Item::DelkfuttKey
            || self.midgame_enabled() && matches!(item, Item::YagudoFeather | Item::RockSalt)
            || self.materials_enabled() && matches!(item, Item::BatFang | Item::BatWing)
            || self.rabbit_enabled() && item == Item::RabbitHide
            || self.bombash_enabled() && item == Item::BombAsh
            || self.bird_enabled() && item == Item::BirdFeather
            || self.sleepshroom_enabled() && item == Item::Sleepshroom
            || self.valkurm_enabled()
                && matches!(
                    item,
                    Item::InsectWing | Item::LizardSkin | Item::LizardTail | Item::AnimalGlue
                )
    }
    /// Trusted activation keeps every pending entry and grants no items.
    pub fn prepare_materials(self, wins: u32) -> Result<Self, String> {
        self.validate(wins)?;
        let next = Self {
            rules: if self.rabbit_enabled() {
                self.rules
            } else {
                material_identity()
            },
            ..self
        };
        next.validate(wins)?;
        Ok(next)
    }
    /// Add owned Bomb Ash support without changing saved drops or granting
    /// past rewards. Existing material and overflow entries remain intact.
    pub fn prepare_bombash(self, wins: u32) -> Result<Self, String> {
        self.validate(wins)?;
        let next = Self {
            rules: if self.bird_enabled() {
                self.rules
            } else {
                bombash_identity()
            },
            ..self
        };
        next.validate(wins)?;
        Ok(next)
    }
    /// Add owned Bird Feather support without changing saved drops or granting
    /// past rewards. Existing material and overflow entries remain intact.
    pub fn prepare_bird(self, wins: u32) -> Result<Self, String> {
        self.validate(wins)?;
        let next = Self {
            rules: if self.sleepshroom_enabled() {
                self.rules
            } else {
                bird_identity()
            },
            ..self
        };
        next.validate(wins)?;
        Ok(next)
    }
    /// Preserve every prior item rule while adding the documented item ID4374.
    pub fn prepare_sleepshroom(self, wins: u32) -> Result<Self, String> {
        self.validate(wins)?;
        let next = Self {
            rules: if self.valkurm_enabled() {
                self.rules
            } else {
                sleepshroom_identity()
            },
            ..self
        };
        next.validate(wins)?;
        Ok(next)
    }
    /// Add owned Valkurm field materials without changing earlier rewards.
    pub fn prepare_valkurm(self, wins: u32) -> Result<Self, String> {
        self.validate(wins)?;
        let next = Self {
            rules: if self.midgame_enabled() {
                self.rules
            } else {
                valkurm_identity()
            },
            ..self
        };
        next.validate(wins)?;
        Ok(next)
    }
    /// Safe context is checked by the host. No items or past kill credit granted.
    pub(crate) fn enable(&mut self) -> bool {
        if self.enabled() {
            return false;
        }
        *self = Self::start();
        true
    }
    pub fn slots(&self) -> &[Stack; CAPACITY] {
        &self.slots
    }
    pub fn pending(self) -> u16 {
        self.slots
            .iter()
            .fold(0u16, |n, s| n.saturating_add(s.count))
    }
    pub fn validate(self, wins: u32) -> Result<(), String> {
        if self.rules == 0 && self == Self::default() {
            return Ok(());
        }
        let entries = self.slots.iter().filter(|s| s.item.is_some()).count() as u32;
        if !self.enabled()
            || entries > wins
            || (!self.materials_enabled() && u32::from(self.pending()) > wins)
        {
            return Err("Invalid enemy loot rules/victory context.".into());
        }
        if [
            Item::DelkfuttKey,
            Item::QuadavCharm,
            Item::QuadavAuguryShell,
        ]
        .into_iter()
        .any(|i| self.item_count(i) > 1)
        {
            return Err("Duplicate pending mission key material".into());
        }
        let mut empty = false;
        for slot in self.slots {
            if slot == Stack::default() {
                empty = true;
            } else if empty
                || !(slot.item.is_some_and(|item| self.accepts_material(item))
                    && (1..=if matches!(
                        slot.item,
                        Some(Item::DelkfuttKey | Item::QuadavCharm | Item::QuadavAuguryShell)
                    ) {
                        1
                    } else if matches!(
                        slot.item,
                        Some(
                            Item::BlackTigerFang
                                | Item::TigerHide
                                | Item::YagudoFeather
                                | Item::RockSalt
                                | Item::CoeurlMeat
                        )
                    ) {
                        12
                    } else {
                        99
                    })
                        .contains(&slot.count))
                    && !DROPS
                        .iter()
                        .any(|d| Some(d.item) == slot.item && d.count == slot.count)
            {
                return Err("Invalid pending enemy drop or noncanonical pool.".into());
            }
        }
        Ok(())
    }
    /// Called only on a fresh host victory edge, after rule validation.
    pub(crate) fn deliver(&mut self, drop: Drop, bag: &mut Bag) -> Delivery {
        assert!(self.enabled() && DROPS.contains(&drop));
        self.deliver_stack(drop.item, drop.count, bag)
    }
    pub(crate) fn deliver_area(&mut self, drop: crate::area_loot::Drop, bag: &mut Bag) -> Delivery {
        assert!(self.accepts_material(drop.material.item()) && (1..=99).contains(&drop.count));
        self.deliver_stack(drop.material.item(), drop.count, bag)
    }
    fn deliver_stack(&mut self, item: Item, count: u16, bag: &mut Bag) -> Delivery {
        if bag.add(item, count) {
            return Delivery::Inventory;
        }
        if let Some(slot) = self.slots.iter_mut().find(|s| s.item.is_none()) {
            *slot = Stack {
                item: Some(item),
                count,
            };
            Delivery::Pending
        } else {
            Delivery::Lost
        }
    }
    /// Transfer every drop that fits. Unclaimed entries retain their order.
    pub(crate) fn collect(&mut self, bag: &mut Bag) -> u16 {
        if !self.enabled() {
            return 0;
        }
        let mut next = *self;
        let mut inventory = *bag;
        let mut kept = 0;
        let mut collected = 0;
        next.slots.fill(Stack::default());
        for slot in self.slots {
            let Some(item) = slot.item else {
                continue;
            };
            if inventory.add(item, slot.count) {
                collected += slot.count;
            } else {
                next.slots[kept] = slot;
                kept += 1;
            }
        }
        if collected > 0 {
            *self = next;
            *bag = inventory;
        }
        collected
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut bytes = [0; RECORD_SIZE];
        if !self.enabled() {
            return bytes;
        }
        bytes[..4].copy_from_slice(if self.northern_enabled() {
            b"LTPA"
        } else if self.magicite_enabled() {
            b"LTP9"
        } else if self.appointment_enabled() {
            b"LTP8"
        } else if self.midgame_enabled() {
            b"LTP7"
        } else if self.valkurm_enabled() {
            b"LTP6"
        } else if self.sleepshroom_enabled() {
            b"LTP5"
        } else if self.bird_enabled() {
            b"LTP4"
        } else if self.rabbit_enabled() {
            b"LTP3"
        } else if self.materials_enabled() {
            b"LTP2"
        } else {
            b"LTP1"
        });
        bytes[8..16].copy_from_slice(&self.rules.to_le_bytes());
        for (slot, row) in self
            .slots
            .iter()
            .zip(bytes[16..].as_chunks_mut::<8>().0.iter_mut())
        {
            row[..4].copy_from_slice(&slot.item.map_or(0, |i| i as u32).to_le_bytes());
            row[4..6].copy_from_slice(&slot.count.to_le_bytes());
        }
        bytes
    }
    pub fn decode(bytes: &[u8], wins: u32) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid loot record size.".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(Self::default());
        }
        if !matches!(
            &bytes[..4],
            b"LTP1"
                | b"LTP2"
                | b"LTP3"
                | b"LTP4"
                | b"LTP5"
                | b"LTP6"
                | b"LTP7"
                | b"LTP8"
                | b"LTP9"
                | b"LTPA"
        ) || bytes[4..8] != [0; 4]
        {
            return Err("Invalid loot schema/reserved bytes.".into());
        }
        let mut pool = Self::start();
        pool.rules = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
        if (&bytes[..4] == b"LTP1") != (pool.rules == identity())
            || (&bytes[..4] == b"LTP2") != (pool.rules == material_identity())
            || (&bytes[..4] == b"LTP3")
                != (pool.rules == rabbit_identity() || pool.rules == bombash_identity())
            || (&bytes[..4] == b"LTP4") != (pool.bird_enabled() && !pool.sleepshroom_enabled())
            || (&bytes[..4] == b"LTP5") != (pool.sleepshroom_enabled() && !pool.valkurm_enabled())
            || (&bytes[..4] == b"LTP6") != (pool.valkurm_enabled() && !pool.midgame_enabled())
            || (&bytes[..4] == b"LTP7") != (pool.midgame_enabled() && !pool.appointment_enabled())
            || (&bytes[..4] == b"LTP8") != (pool.appointment_enabled() && !pool.magicite_enabled())
            || (&bytes[..4] == b"LTP9") != (pool.magicite_enabled() && !pool.northern_enabled())
            || (&bytes[..4] == b"LTPA") != pool.northern_enabled()
        {
            return Err("Loot version/rules mismatch.".into());
        }
        for (slot, row) in pool
            .slots
            .iter_mut()
            .zip(bytes[16..].as_chunks::<8>().0.iter())
        {
            if row[6..] != [0; 2] {
                return Err("Invalid loot slot reserved bytes.".into());
            }
            let id = u32::from_le_bytes(row[..4].try_into().unwrap());
            *slot = Stack {
                item: if id == 0 {
                    None
                } else {
                    Some(Item::recorded(id)?)
                },
                count: u16::from_le_bytes(row[4..6].try_into().unwrap()),
            };
        }
        pool.validate(wins)?;
        Ok(pool)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_policy_follows_the_items_a_character_holds() {
        let stored = crate::storage::Storage::default();
        let bare = Bag::default();
        let start = Pool::start();
        assert_eq!(start.for_holdings(&bare, &stored, 0), start);
        for (item, enabled) in [
            (
                Item::BlackTigerFang,
                Pool::northern_enabled as fn(Pool) -> bool,
            ),
            (Item::TigerHide, Pool::northern_enabled),
            (Item::YagudoFeather, Pool::midgame_enabled),
            (Item::RockSalt, Pool::midgame_enabled),
            (Item::RabbitHide, Pool::rabbit_enabled),
            (Item::BombAsh, Pool::rabbit_enabled),
            (Item::BatFang, Pool::materials_enabled),
            (Item::LizardSkin, Pool::materials_enabled),
        ] {
            let mut bag = Bag::default();
            assert!(bag.add(item, 1), "{item:?}");
            let next = start.for_holdings(&bag, &stored, 0);
            assert!(enabled(next), "{item:?}");
            next.validate(0).unwrap();
            // Never back down, and nothing more once it is there.
            assert_eq!(next.for_holdings(&bag, &stored, 0), next);
            let northern = start.prepare_northern(0).unwrap();
            assert_eq!(northern.for_holdings(&bag, &stored, 0), northern);
        }
    }
    #[test]
    fn northern_materials_keep_old_rewards_overflow_and_stack_limits_across_policy_revisits() {
        let mut pool = Pool::default().prepare_magicite(0).unwrap();
        let old = pool.encode();
        let mut bag = Bag::default();
        assert!(bag.add(Item::BlackTigerFang, 99));
        pool = pool.prepare_northern(1).unwrap();
        assert_eq!(
            pool.deliver_area(
                crate::area_loot::Drop {
                    actor: 0x0106f006,
                    material: crate::area_loot::Material::BlackTigerFang,
                    count: 1
                },
                &mut bag
            ),
            Delivery::Pending
        );
        let bytes = pool.encode();
        assert_eq!(&bytes[..4], b"LTPA");
        assert_eq!(Pool::decode(&bytes, 1).unwrap(), pool);
        assert_eq!(Pool::decode(&old, 0).unwrap().encode(), old);
        assert_eq!(pool.prepare_magicite(1).unwrap(), pool);
        assert_eq!(pool.prepare_appointment(1).unwrap(), pool);
        assert_eq!(pool.prepare_midgame(1).unwrap(), pool);
        assert_eq!(pool.prepare_materials(1).unwrap(), pool);
        let mut down = bytes;
        down[..4].copy_from_slice(b"LTP9");
        assert!(Pool::decode(&down, 1).is_err());
        assert_eq!(pool.collect(&mut bag), 0);
        assert!(bag.remove(Item::BlackTigerFang, 1));
        assert_eq!(pool.collect(&mut bag), 1);
        assert_eq!(pool.collect(&mut bag), 0);
        assert_eq!(bag.count(Item::BlackTigerFang), 99);
        assert!(!bag.add(Item::BlackTigerFang, 1));
        assert!(bag.add(Item::TigerHide, 99));
        assert!(!bag.add(Item::TigerHide, 1));
        assert_eq!(
            Bag::decode(&bag.encode(), crate::journey::Journey::default()).unwrap(),
            bag
        );
    }
    #[test]
    fn magicite_pool_preserves_old_rules_and_unique_materials_across_restart() {
        let mut pool = Pool::default().prepare_magicite(1).unwrap();
        let mut bag = Bag::default();
        assert_eq!(pool.prepare_appointment(1).unwrap(), pool);
        assert_eq!(pool.prepare_midgame(1).unwrap(), pool);
        assert_eq!(
            pool.deliver_magicite_item(Item::QuadavCharm, &mut bag),
            Delivery::Inventory
        );
        let bytes = pool.encode();
        assert_eq!(&bytes[..4], b"LTP9");
        assert_eq!(Pool::decode(&bytes, 1).unwrap(), pool);
        let mut pending = bytes;
        pending[16..20].copy_from_slice(&(Item::QuadavAuguryShell as u32).to_le_bytes());
        pending[20..22].copy_from_slice(&1u16.to_le_bytes());
        let loaded = Pool::decode(&pending, 1).unwrap();
        assert_eq!(loaded.item_count(Item::QuadavAuguryShell), 1);
        for count in [2u16, u16::MAX] {
            let mut invalid = pending;
            invalid[20..22].copy_from_slice(&count.to_le_bytes());
            assert!(Pool::decode(&invalid, 1).is_err());
        }
        let mut old = pending;
        old[..4].copy_from_slice(b"LTP8");
        assert!(Pool::decode(&old, 1).is_err());
    }
    #[test]
    fn unique_delkfutt_key_overflow_survives_older_area_policies_and_collects_once() {
        let mut bag = Bag::default();
        for item in [
            Item::TrainingSalve,
            Item::CureScroll,
            Item::StoneScroll,
            Item::OnionSword,
            Item::BronzeSword,
            Item::OnionDagger,
            Item::OnionRod,
            Item::OnionStaff,
        ] {
            assert!(bag.add(item, 1));
        }
        let mut pool = Pool::default().prepare_appointment(1).unwrap();
        assert_eq!(pool.deliver_delkfutt_key(&mut bag), Delivery::Pending);
        assert_eq!(pool.item_count(Item::DelkfuttKey), 1);
        let bytes = pool.encode();
        assert_eq!(&bytes[..4], b"LTP8");
        pool = Pool::decode(&bytes, 1).unwrap();
        assert_eq!(pool.prepare_midgame(1).unwrap(), pool);
        assert_eq!(pool.prepare_valkurm(1).unwrap(), pool);
        assert!(bag.remove(Item::TrainingSalve, bag.count(Item::TrainingSalve)));
        assert_eq!(pool.collect(&mut bag), 1);
        assert_eq!(bag.count(Item::DelkfuttKey), 1);
        assert_eq!(pool.collect(&mut bag), 0);
        let mut corrupt = bytes;
        corrupt[20..22].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(Pool::decode(&corrupt, 1).is_err());
    }
    #[test]
    fn rabbit_policy_preserves_overflow_and_never_downgrades() {
        let old = Pool::start().prepare_materials(0).unwrap();
        let old_bytes = old.encode();
        let mut pool = old.prepare_rabbit(0).unwrap();
        let mut bag = Bag::default();
        assert!(bag.add(Item::RabbitHide, 99));
        assert_eq!(
            pool.deliver_area(
                crate::area_loot::Drop {
                    actor: 17,
                    material: crate::area_loot::Material::RabbitHide,
                    count: 2
                },
                &mut bag
            ),
            Delivery::Pending
        );
        assert_eq!(pool.prepare_materials(1).unwrap(), pool);
        assert_eq!(Pool::decode(&pool.encode(), 1).unwrap(), pool);
        assert_eq!(Pool::decode(&old_bytes, 0).unwrap().encode(), old_bytes);
        for magic in [b"LTP1", b"LTP2"] {
            let mut bad = pool.encode();
            bad[..4].copy_from_slice(magic);
            assert!(Pool::decode(&bad, 1).is_err());
        }
        let mut bad = pool.encode();
        bad[..4].copy_from_slice(b"LTP2");
        bad[8..16].copy_from_slice(&material_identity().to_le_bytes());
        assert!(Pool::decode(&bad, 1).is_err());
        let before = (pool, bag);
        assert_eq!(pool.collect(&mut bag), 0);
        assert_eq!((pool, bag), before);
        assert!(bag.remove(Item::RabbitHide, 2));
        assert_eq!(pool.collect(&mut bag), 2);
        assert_eq!(bag.count(Item::RabbitHide), 99);
        assert_eq!(pool.pending(), 0);
    }

    #[test]
    fn bird_feather_policy_extends_bombash_without_rewriting_pending_rewards() {
        let mut pool = Pool::start().prepare_bombash(0).unwrap();
        let mut bag = Bag::default();
        assert!(bag.add(Item::BirdFeather, 99));
        let pending = crate::area_loot::Drop {
            actor: 23,
            material: crate::area_loot::Material::BirdFeather,
            count: 1,
        };
        assert!(pool.prepare_bird(0).unwrap().bird_enabled());
        pool = pool.prepare_bird(0).unwrap();
        assert_eq!(pool.deliver_area(pending, &mut bag), Delivery::Pending);
        let encoded = pool.encode();
        assert_eq!(&encoded[..4], b"LTP4");
        assert_eq!(Pool::decode(&encoded, 1).unwrap(), pool);
        assert!(pool.prepare_bombash(1).unwrap().bird_enabled());
        assert_eq!(pool.slots()[0].item, Some(Item::BirdFeather));
        assert!(bag.remove(Item::BirdFeather, 1));
        assert_eq!(pool.collect(&mut bag), 1);
        assert_eq!(bag.count(Item::BirdFeather), 99);
    }

    #[test]
    fn valkurm_material_policy_preserves_prior_rewards_and_roundtrips_new_items() {
        let mut pool = Pool::start()
            .prepare_rabbit(0)
            .unwrap()
            .prepare_bombash(0)
            .unwrap()
            .prepare_bird(0)
            .unwrap()
            .prepare_sleepshroom(0)
            .unwrap();
        let mut bag = Bag::default();
        assert!(bag.add(Item::BatWing, 99));
        let old = crate::area_loot::Drop {
            actor: 1,
            material: crate::area_loot::Material::BatWing,
            count: 1,
        };
        assert_eq!(pool.deliver_area(old, &mut bag), Delivery::Pending);
        let prior = *pool.slots();
        pool = pool.prepare_valkurm(1).unwrap();
        assert!(pool.valkurm_enabled() && pool.sleepshroom_enabled());
        assert_eq!(*pool.slots(), prior);
        for item in [
            Item::InsectWing,
            Item::LizardSkin,
            Item::LizardTail,
            Item::AnimalGlue,
        ] {
            assert!(bag.add(item, 99));
            let material = crate::area_loot::Material::decode(item as u32).unwrap();
            assert_eq!(
                pool.deliver_area(
                    crate::area_loot::Drop {
                        actor: item as u32,
                        material,
                        count: 1
                    },
                    &mut bag
                ),
                Delivery::Pending
            );
        }
        let encoded = pool.encode();
        assert_eq!(&encoded[..4], b"LTP6");
        assert_eq!(Pool::decode(&encoded, 5).unwrap(), pool);
        assert_eq!(pool.prepare_sleepshroom(5).unwrap(), pool);
    }

    #[test]
    fn material_upgrade_preserves_training_entries_and_bounded_quantity_collection_is_atomic() {
        let mut bag = Bag::default();
        assert!(bag.add(Item::TrainingSalve, 96));
        let mut old = Pool::start();
        assert_eq!(
            old.deliver(drops(Opponent::Rival).next().unwrap(), &mut bag),
            Delivery::Pending
        );
        let old_bytes = old.encode();
        let before_bag = bag;
        let mut pool = old.prepare_materials(1).unwrap();
        assert_eq!(pool.slots(), old.slots());
        assert_eq!(bag, before_bag);
        assert_eq!(&old_bytes[..4], b"LTP1");
        assert_eq!(&pool.encode()[..4], b"LTP2");
        assert_eq!(Pool::decode(&old_bytes, 1).unwrap(), old);
        assert!(bag.add(Item::BatWing, 99));
        let drop = crate::area_loot::Drop {
            actor: 17,
            material: crate::area_loot::Material::BatWing,
            count: 2,
        };
        assert_eq!(pool.deliver_area(drop, &mut bag), Delivery::Pending);
        assert!(Pool::decode(&pool.encode(), 1).is_err());
        assert_eq!(Pool::decode(&pool.encode(), 2).unwrap(), pool);
        for _ in 0..8 {
            assert_eq!(
                pool.deliver_area(crate::area_loot::Drop { count: 1, ..drop }, &mut bag),
                Delivery::Pending
            );
        }
        let full = pool;
        assert_eq!(pool.deliver_area(drop, &mut bag), Delivery::Lost);
        assert_eq!(pool, full);
        assert!(bag.remove(Item::BatWing, 3));
        assert_eq!(pool.collect(&mut bag), 3);
        assert_eq!(bag.count(Item::BatWing), 99);
        assert_eq!(bag.count(Item::TrainingSalve), 99);
        assert_eq!(pool.slots()[0].item, Some(Item::TrainingSalve));
        assert_eq!(pool.pending(), 8);
        let before = (pool, bag);
        assert_eq!(pool.collect(&mut bag), 0);
        assert_eq!((pool, bag), before);
        let mut downgrade = pool.encode();
        downgrade[..4].copy_from_slice(b"LTP1");
        assert!(Pool::decode(&downgrade, 10).is_err());
        let mut wrong = pool.encode();
        wrong[8..16].copy_from_slice(&identity().to_le_bytes());
        assert!(Pool::decode(&wrong, 10).is_err());
        let mut quantity = pool.encode();
        quantity[28..30].copy_from_slice(&100u16.to_le_bytes());
        assert!(Pool::decode(&quantity, 10).is_err());
    }
    #[test]
    fn full_bag_escrow_retry_overflow_and_codec() {
        assert_eq!(drops(Opponent::Scout).count(), 0);
        let drop = drops(Opponent::Rival).next().unwrap();
        let mut pool = Pool::start();
        let mut bag = Bag::default();
        assert!(bag.add(Item::TrainingSalve, 96));
        for wins in 1..=10 {
            assert_eq!(pool.deliver(drop, &mut bag), Delivery::Pending);
            assert_eq!(Pool::decode(&pool.encode(), wins).unwrap(), pool);
        }
        assert_eq!(pool.deliver(drop, &mut bag), Delivery::Lost);
        assert_eq!(pool.pending(), 10);
        let before = (pool, bag);
        assert_eq!(pool.collect(&mut bag), 0);
        assert_eq!((pool, bag), before);
        assert!(bag.remove(Item::TrainingSalve, 2));
        assert_eq!(pool.collect(&mut bag), 2);
        assert_eq!((pool.pending(), bag.count(Item::TrainingSalve)), (8, 99));
        assert_eq!(pool.collect(&mut bag), 0);
        let mut bytes = pool.encode();
        bytes[16..20].copy_from_slice(&(Item::TrailToken as u32).to_le_bytes());
        assert!(Pool::decode(&bytes, 11).is_err());
        let mut bytes = pool.encode();
        bytes[8] ^= 1;
        assert!(Pool::decode(&bytes, 11).is_err());
        assert!(Pool::decode(&pool.encode(), 0).is_err());
        let mut bytes = pool.encode();
        bytes[20..22].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(Pool::decode(&bytes, u32::MAX).is_err());
        let mut bytes = pool.encode();
        bytes[16..24].fill(0);
        assert!(Pool::decode(&bytes, 11).is_err());
        let mut bytes = pool.encode();
        bytes[3] = b'2';
        assert!(Pool::decode(&bytes, 11).is_err());
    }
    #[test]
    fn occupied_bag_slots_hold_new_item_until_space_is_freed_without_unequipping() {
        let mut bag = Bag::default();
        assert!(bag.remove(Item::TrainingSalve, 3));
        for item in [
            Item::TrailToken,
            Item::TrainingBlade,
            Item::HealingPrimer,
            Item::ElementalPrimer,
            Item::CureScroll,
            Item::StoneScroll,
            Item::OnionSword,
            Item::BronzeSword,
        ] {
            assert!(bag.add(item, 1));
        }
        bag.weapon = Some(Item::OnionSword);
        bag.validate(crate::journey::Journey::Complete).unwrap();
        let mut pool = Pool::start();
        assert_eq!(
            pool.deliver(drops(Opponent::Rival).next().unwrap(), &mut bag),
            Delivery::Pending
        );
        assert_eq!(bag.count(Item::TrainingSalve), 0);
        assert_eq!(pool.collect(&mut bag), 0);
        assert!(bag.remove(Item::HealingPrimer, 1));
        assert_eq!(pool.collect(&mut bag), 1);
        assert_eq!(bag.count(Item::TrainingSalve), 1);
        assert_eq!(bag.weapon, Some(Item::OnionSword));
        assert_eq!(bag.count(Item::StoneScroll), 1);
        assert_eq!(pool.pending(), 0);
        bag.validate(crate::journey::Journey::Complete).unwrap();
    }
    #[test]
    fn immediate_delivery_and_explicit_enable_do_not_grant_items() {
        assert_eq!(identity(), 0x6cde027ce6caf187);
        let mut pool = Pool::default();
        assert!(!pool.enabled());
        assert_eq!(Pool::decode(&pool.encode(), 0).unwrap(), pool);
        assert!(pool.enable());
        assert!(!pool.enable());
        assert_eq!(pool.pending(), 0);
        let mut bag = Bag::default();
        assert_eq!(
            pool.deliver(drops(Opponent::Rival).next().unwrap(), &mut bag),
            Delivery::Inventory
        );
        assert_eq!(bag.count(Item::TrainingSalve), 4);
        assert_eq!(pool.collect(&mut bag), 0);
    }
}
