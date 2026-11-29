//! Item-driven composition for the closed original-body wardrobe.
//! Retail joins remain unavailable until original evidence is supplied. Authored
//! rewards have explicit policies; none of these APIs grant gameplay admission.
use crate::{
    original_body,
    original_gear::{self, Outfit},
    original_weapon::{self, DrawState, Pose, Weapon},
};
use engine::{mesh::MeshData, surface::MeshSurface};
use formats::pc_tables::{LookRace, ModelSlot};
use std::{collections::BTreeMap, fmt::Write, path::Path, sync::Arc};
use world_core::{
    equipment_mods,
    inventory::{Bag, Item},
    loadout::Slot,
};

type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Assignment {
    /// Explicit design choice for an authored reward, not retail invisibility.
    AuthoredInvisible,
    AuthoredModels(Vec<(ModelSlot, u16)>),
    MissingOriginalJoin,
    MissingAuthoredAmmo,
}

pub fn assignment(item: Item) -> Assignment {
    if let Some(pair) = original_gear::artifact_armor_model(item) {
        return Assignment::AuthoredModels(vec![pair]);
    }
    if let Some(models) = original_weapon::artifact_weapon_models(item) {
        let mut result = vec![(ModelSlot::Main, models.main)];
        if let Some(model) = models.paired {
            result.push((ModelSlot::Sub, model));
        }
        return Assignment::AuthoredModels(result);
    }
    if let Some(row) = equipment_mods::tables().iter().find(|row| row.item == item) {
        return match row.kind {
            equipment_mods::Kind::RangedWeapon => Assignment::AuthoredModels(vec![(
                ModelSlot::Ranged,
                original_weapon::AUTHORED_RANGED_MODEL,
            )]),
            equipment_mods::Kind::RangedAmmo => Assignment::MissingAuthoredAmmo,
            _ => Assignment::AuthoredInvisible,
        };
    }
    Assignment::MissingOriginalJoin
}

/// Every required item/slot remains in the report, including missing and
/// invisible entries. Model assignment does not claim action/render readiness.
pub fn coverage_tsv() -> Result<String> {
    let mut out =
        "body\titem\tequip_slot\tassignment\tmodel_slot\tmodel\tsource\tbytes\tsha256\n".to_owned();
    for (race, _) in original_body::CANDIDATES {
        for (item, slot) in world_core::wardrobe::required_slots()? {
            let policy = assignment(item);
            if let Assignment::AuthoredModels(models) = policy {
                for (model_slot, model) in models {
                    let s = if (model_slot as u8) < ModelSlot::Main as u8 {
                        original_gear::source(race, &(model_slot as u8).to_string(), model)?
                    } else {
                        original_weapon::source(race, model_slot, model)?
                    };
                    writeln!(
                        out,
                        "{}\t{}\t{}\tauthored-model\t{}\t{model}\t{}\t{}\t{}",
                        race as u8,
                        item as u32,
                        slot as u8,
                        model_slot as u8,
                        s.path,
                        s.bytes,
                        s.sha256
                    )
                    .unwrap();
                }
            } else {
                let status = match policy {
                    Assignment::AuthoredInvisible => "authored-invisible",
                    Assignment::MissingOriginalJoin => "missing-original-join",
                    Assignment::MissingAuthoredAmmo => "missing-authored-ammo",
                    Assignment::AuthoredModels(_) => unreachable!(),
                };
                writeln!(
                    out,
                    "{}\t{}\t{}\t{status}\t-\t-\t-\t-\t-",
                    race as u8, item as u32, slot as u8
                )
                .unwrap();
            }
        }
    }
    Ok(out)
}

#[derive(Debug, PartialEq, Eq)]
struct Plan {
    items: [Option<Item>; 16],
    outfit: Outfit,
    weapons: [Option<u16>; 3],
}
impl Plan {
    fn from_bag(bag: &Bag) -> Result<Self> {
        let items = Slot::ALL.map(|slot| bag.equipped(slot));
        let requirements = world_core::wardrobe::requirements()?;
        let mut models = [None; 8];
        for (slot, item) in Slot::ALL.into_iter().zip(items) {
            let Some(item) = item else { continue };
            if !requirements
                .iter()
                .any(|r| r.item == item && r.slots & (1 << slot as u8) != 0)
            {
                return Err(format!(
                    "Invalid wardrobe item/slot: {} / {}",
                    item.label(),
                    slot.label()
                ));
            }
            match assignment(item) {
                Assignment::AuthoredInvisible => (),
                Assignment::AuthoredModels(parts) => {
                    for (part, model) in parts {
                        if models[part as usize - 1].replace(model).is_some() {
                            return Err("Conflicting wardrobe model occupancy".into());
                        }
                    }
                }
                Assignment::MissingOriginalJoin => {
                    return Err(format!(
                        "Missing verified original item/model join: {} ({})",
                        item.label(),
                        item as u32
                    ))
                }
                Assignment::MissingAuthoredAmmo => {
                    return Err("Authored ammunition presentation is unresolved".into())
                }
            }
        }
        Ok(Self {
            items,
            outfit: Outfit {
                models: std::array::from_fn(|i| models[i].unwrap_or(0)),
            },
            weapons: std::array::from_fn(|i| models[i + 5]),
        })
    }
}

/// Own one cache across prepared worlds. Weapon wrappers, decoded textures,
/// rigs and armor are shared; NPC and companion render state is not referenced.
pub struct Cache {
    armor: original_gear::Cache,
    weapons: BTreeMap<(u8, u8, u16), Arc<Weapon>>,
}
impl Cache {
    pub fn open(root: &Path) -> Result<Self> {
        Ok(Self {
            armor: original_gear::Cache::open(root)?,
            weapons: BTreeMap::new(),
        })
    }
    pub fn prepare(&mut self, race: LookRace, bag: &Bag) -> Result<Arc<Prepared>> {
        // Resolve the entire item snapshot first. Missing joins cannot silently
        // substitute a base outfit or partially publish known equipment.
        let plan = Plan::from_bag(bag)?;
        let body = self.armor.prepare(race, plan.outfit)?;
        let mut weapons = Vec::new();
        for (slot, model) in [ModelSlot::Main, ModelSlot::Sub, ModelSlot::Ranged]
            .into_iter()
            .zip(plan.weapons)
        {
            let Some(model) = model else { continue };
            let key = (race as u8, slot as u8, model);
            let weapon = if let Some(weapon) = self.weapons.get(&key) {
                Arc::clone(weapon)
            } else {
                let weapon = Arc::new(Weapon::load(&mut self.armor, &body, slot, model)?);
                self.weapons.insert(key, Arc::clone(&weapon));
                weapon
            };
            weapons.push(weapon);
        }
        Ok(Arc::new(Prepared {
            items: plan.items,
            body,
            weapons,
        }))
    }
}

pub struct Prepared {
    items: [Option<Item>; 16],
    body: Arc<original_gear::Prepared>,
    weapons: Vec<Arc<Weapon>>,
}
impl Prepared {
    pub fn race(&self) -> LookRace {
        self.body.race()
    }
    pub fn equipped(&self, slot: Slot) -> Option<Item> {
        self.items[slot as usize]
    }
    /// The caller must supply a verified action/draw schedule. Unknown ranged
    /// draw states still fail; this does not invent a default schedule.
    pub fn mesh(
        &self,
        pose: Pose<'_>,
        phase: f32,
        draw: [DrawState; 3],
    ) -> Result<(MeshData, MeshSurface)> {
        let weapons: Vec<_> = self
            .weapons
            .iter()
            .map(|w| {
                (
                    w.as_ref(),
                    draw[w.slot() as usize - ModelSlot::Main as usize],
                )
            })
            .collect();
        original_weapon::compose(&self.body, &weapons, pose, phase)
    }
}

/// Publish the complete armor, weapon and renderer pair only after upload
/// succeeds. This owns no inventory, profile or paid-state mutation authority.
pub struct Presentation<T> {
    current: Arc<Prepared>,
    render: T,
}
impl<T> Presentation<T> {
    pub fn new(current: Arc<Prepared>, render: T) -> Self {
        Self { current, render }
    }
    pub fn current(&self) -> &Arc<Prepared> {
        &self.current
    }
    pub fn render(&self) -> &T {
        &self.render
    }
    pub fn render_mut(&mut self) -> &mut T {
        &mut self.render
    }
    pub fn replace(
        &mut self,
        cache: &mut Cache,
        bag: &Bag,
        upload: impl FnOnce(&Prepared) -> Result<T>,
    ) -> Result<()> {
        let prepared = cache.prepare(self.current.race(), bag)?;
        let render = upload(&prepared)?;
        self.current = prepared;
        self.render = render;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retail_and_ammo_remain_missing_and_authored_accessories_are_explicit() {
        let rows = world_core::wardrobe::requirements().unwrap();
        let mut resolved = 0;
        for row in rows {
            let policy = assignment(row.item);
            if !row.authored {
                assert_eq!(policy, Assignment::MissingOriginalJoin);
            }
            if matches!(
                policy,
                Assignment::AuthoredInvisible | Assignment::AuthoredModels(_)
            ) {
                resolved += 1;
            }
        }
        assert_eq!(resolved, 41);
        let table = coverage_tsv().unwrap();
        assert_eq!(
            table
                .lines()
                .filter(|l| l.contains("missing-original-join"))
                .count(),
            4 * (world_core::wardrobe::required_slots().unwrap().len() - 42)
        );
        assert_eq!(
            table
                .lines()
                .filter(|l| l.contains("missing-authored-ammo"))
                .count(),
            4
        );
        assert_eq!(
            table
                .lines()
                .filter(|l| l.contains("authored-invisible"))
                .count(),
            16
        );
    }
    #[test]
    fn equipped_snapshot_rejects_missing_and_wrong_slot_without_mutating_bag() {
        let mut bag = Bag::default();
        assert_eq!(Plan::from_bag(&bag).unwrap().outfit, Outfit::BASE);
        bag.weapon = Some(Item::BronzeSword);
        let before = bag;
        assert!(Plan::from_bag(&bag)
            .unwrap_err()
            .contains("Missing verified original"));
        assert_eq!(bag, before);
        bag.weapon = Some(Item::TrainingSalve);
        assert!(Plan::from_bag(&bag)
            .unwrap_err()
            .contains("Invalid wardrobe item/slot"));
    }
}
