//! Lightbringer content dependencies. These checks do not enable the mission:
//! live encounters, earned key acquisition and migration are separate gates.
use crate::area::{Definition, Role};
pub mod access;
pub mod combat;

pub const KAZHAM: u64 = 0x801b308e3376f92b;
pub const YUHTUNGA: u64 = 0x9f415bf6bd030ef9;
pub const YHOATOR: u64 = 0xbb3e532dd5cd2cbb;
pub const TEMPLE: u64 = 0xfcd4da5f7e9ee3ec;
// Inspected authored entrances: main, central terrace, west terrace. A
// scene-level edge alone cannot prove access to the Temple's split sections.
pub const TEMPLE_ARRIVALS: [glam::Vec3; 1] = [glam::Vec3::new(180., 8., 38.)];
pub const JUNGLE_ARRIVALS: [glam::Vec3; 1] = [glam::Vec3::new(-378., -8.3, 160.)];
pub const JOURNEY: [(u16, u64, &str); 4] = [
    (250, KAZHAM, "Kazham"),
    (123, YUHTUNGA, "Yuhtunga Jungle"),
    (124, YHOATOR, "Yhoator Jungle"),
    (159, TEMPLE, "Temple of Uggalepih"),
];
pub const PACK_MARKER: &str = "LIGHTBRINGER_PACK_V1\nowned Temple/jungle areas, live encounters, key acquisition and reversible exits\n";

/// Earn the carried key from the selected owned Stabber after an attributed
/// victory. The 25% rate is offline authoring, not a decoded retail loot rate.
/// Full inventory reports a failed delivery without changing quest state;
/// another ordinary victory may retry. Ownership in home storage counts too.
pub fn award_prelate_key(
    progress: super::Progress,
    scene: u64,
    actor: u32,
    roll: u8,
    bag: &mut crate::inventory::Bag,
    storage: crate::storage::Storage,
) -> Option<bool> {
    use crate::inventory::Item::PrelateKey;
    if !progress.enabled()
        || progress.active() != Some(super::Mission::Lightbringer)
        || !(2..=5).contains(&progress.stage())
        || scene != TEMPLE
        || actor != super::PRELATE_SUPPLIER
        || roll >= 25
        || bag.count(PrelateKey) != 0
        || storage.count(PrelateKey) != 0
    {
        return None;
    }
    Some(bag.add(PrelateKey, 1))
}

/// Report all missing dependencies, including the key supplier. A landscape
/// or a similarly named actor cannot satisfy an owned scene/role requirement.
pub fn content_gaps(areas: &[Definition]) -> Vec<String> {
    let mut gaps = Vec::new();
    for (ordinal, scene, name) in JOURNEY {
        let matching = areas
            .iter()
            .filter(|a| a.binding().area_ordinal == ordinal)
            .collect::<Vec<_>>();
        if matching.len() != 1 || matching[0].binding().scene != scene {
            gaps.push(format!(
                "area {ordinal} {name}: requires one owned scene {scene:016x}"
            ));
        }
    }
    for (ordinal, actor, role) in required_actors() {
        let valid = areas
            .iter()
            .filter(|a| {
                a.binding().area_ordinal == ordinal
                    && crate::landscapes::VERIFIED
                        .iter()
                        .any(|l| l.area == ordinal && l.scene == a.binding().scene)
                    && a.actor(actor).is_some_and(|a| a.role == role)
            })
            .count()
            == 1;
        if !valid {
            gaps.push(format!(
                "actor {actor:#010x} in area {ordinal}: requires {role:?}"
            ));
        }
    }
    gaps
}

pub fn required_actors() -> Vec<(u16, u32, Role)> {
    use Role::{Hostile, Interactable};
    let mut actors = vec![
        (230, super::super::ENDRACION, Interactable),
        (233, super::RAHAL, Interactable),
        (233, super::super::shadow_lord::GREAT_HALL[0], Interactable),
        (159, super::GUARDIAN, Hostile),
        (159, super::PRELATE_SUPPLIER, Hostile),
        (159, super::GUARDIAN_DOOR, Interactable),
        (159, super::PRELATE_DOOR, Interactable),
        (159, super::NIO_TRIGGER, Interactable),
    ];
    actors.extend(super::NIOS.map(|id| (159, id, Hostile)));
    actors.extend(super::FRAGMENTS.map(|id| (159, id, Interactable)));
    actors.extend(access::DOORS.map(|d| (159, d.back, Interactable)));
    actors
}

/// Mission text is shown only after the host has verified the complete pack and
/// the character has adopted it. Examining pages does not advance progression.
pub fn pages(
    progress: super::Progress,
    ordinal: u16,
    actor: u32,
    bag: crate::inventory::Bag,
) -> Option<Vec<String>> {
    use super::{Mission, FRAGMENTS, GUARDIAN_DOOR, NIO_TRIGGER, PRELATE_DOOR, RAHAL};
    if access::door(if ordinal == 159 { TEMPLE } else { 0 }, actor).is_some_and(|d| d.back == actor)
    {
        return Some(vec![
            "Inside latch".into(),
            "Examine the latch to return through this door. No key is required to leave.".into(),
        ]);
    }
    if !progress.enabled()
        || !progress.ceremony_done()
        || !(progress.active() == Some(Mission::Lightbringer)
            || progress.completed(Mission::Lightbringer)
            || progress.active().is_none())
    {
        return None;
    }
    let relevant = ordinal == 230 && actor == super::super::ENDRACION
        || ordinal == 233
            && (actor == RAHAL
                || actor == super::super::journey::HALVER
                || super::super::shadow_lord::GREAT_HALL.contains(&actor))
        || ordinal == 159
            && ([GUARDIAN_DOOR, PRELATE_DOOR, NIO_TRIGGER].contains(&actor)
                || FRAGMENTS.contains(&actor));
    if !relevant {
        return None;
    }
    if progress.completed(Mission::Lightbringer) {
        return Some(vec!["Lightbringer — report complete".into(), "Rank 9 and the 80,000 gil reward have been recorded. This report cannot be claimed again.".into()]);
    }
    if progress.active().is_none() {
        return Some(vec!["Lightbringer".into(), "Speak with Endracion to accept the mission, then visit the Great Hall in Chateau d'Oraguille.".into()]);
    }
    let mut result = vec!["Lightbringer".into(), progress.objective().into()];
    match (ordinal, actor, progress.stage()) {
        (233, RAHAL, _) => result.push("Take the earned Kazham passage, cross Yuhtunga and Yhoator, and enter the Temple of Uggalepih. The Temple's route also passes outside through Yhoator. Defeat a Tonberry Stabber for a Prelate Key and carry it to the locked door.".into()),
        (159, GUARDIAN_DOOR, 2) => result.push("Enter the battlefield when ready, defeat the Temple Guardian, then examine this door. Entering does not restore HP, MP, TP or ability recasts.".into()),
        (159, PRELATE_DOOR, 5) => result.push(if bag.count(crate::inventory::Item::PrelateKey) > 0 { "Examine this door to spend one carried Prelate Key and record passage." } else { "A carried Prelate Key is required. Defeat the Tonberry Stabber; a key in home storage must be withdrawn before use." }.into()),
        (159, NIO_TRIGGER, 7) => result.push("Enter when ready. Both Nio-A and Nio-Hum must be defeated, then examine this chamber again. Spent resources are retained on failure.".into()),
        (159, a, 2..=6) if FRAGMENTS.contains(&a) => result.push("Examine each of the three distinct fragment rooms. Revisiting one room cannot replace another fragment.".into()),
        _ => {},
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key_progress() -> super::super::Progress {
        let p = super::super::Progress {
            enabled: true,
            completed: 1,
            active: Some(super::super::Mission::Lightbringer),
            stage: 2,
            ceremony: true,
            keys: super::super::DOWSER,
            ..Default::default()
        };
        p.validate().unwrap();
        p
    }
    #[test]
    fn prelate_key_requires_owned_supplier_mission_and_roll_and_preserves_unique_ownership() {
        use crate::{
            inventory::{Bag, Item},
            storage::Storage,
        };
        let p = key_progress();
        let mut bag = Bag::default();
        let mut storage = Storage::default();
        for (progress, scene, actor, roll) in [
            (
                Default::default(),
                TEMPLE,
                super::super::PRELATE_SUPPLIER,
                0,
            ),
            (p, YHOATOR, super::super::PRELATE_SUPPLIER, 0),
            (p, TEMPLE, super::super::GUARDIAN, 0),
            (p, TEMPLE, super::super::PRELATE_SUPPLIER, 25),
            (p, TEMPLE, super::super::PRELATE_SUPPLIER, 255),
        ] {
            let before = bag;
            assert_eq!(
                award_prelate_key(progress, scene, actor, roll, &mut bag, storage),
                None
            );
            assert_eq!(bag, before);
        }
        assert_eq!(
            award_prelate_key(
                p,
                TEMPLE,
                super::super::PRELATE_SUPPLIER,
                24,
                &mut bag,
                storage
            ),
            Some(true)
        );
        assert_eq!(
            award_prelate_key(
                p,
                TEMPLE,
                super::super::PRELATE_SUPPLIER,
                0,
                &mut bag,
                storage
            ),
            None
        );
        assert!(storage.transfer(&mut bag, Item::PrelateKey, 1, 1, true));
        assert_eq!(bag.count(Item::PrelateKey), 0);
        assert_eq!(
            award_prelate_key(
                p,
                TEMPLE,
                super::super::PRELATE_SUPPLIER,
                0,
                &mut bag,
                storage
            ),
            None
        );
        let restored = super::super::Progress::decode(&p.encode().unwrap()).unwrap();
        assert_eq!(
            award_prelate_key(
                restored,
                TEMPLE,
                super::super::PRELATE_SUPPLIER,
                0,
                &mut bag,
                storage
            ),
            None
        );
    }
    #[test]
    fn full_bag_key_delivery_is_atomic_and_retries_without_advancing_mission() {
        use crate::{
            inventory::{Bag, Item},
            storage::Storage,
        };
        let p = key_progress();
        let mut bag = Bag::default();
        for item in (1..23040)
            .filter_map(|id| Item::decode(id).ok())
            .filter(|i| {
                *i != Item::PrelateKey
                    && *i != Item::TrainingSalve
                    && crate::loadout::definition(*i).is_none()
            })
            .take(7)
        {
            assert!(bag.add(item, 1));
        }
        let before = bag;
        assert_eq!(
            award_prelate_key(
                p,
                TEMPLE,
                super::super::PRELATE_SUPPLIER,
                0,
                &mut bag,
                Storage::default()
            ),
            Some(false)
        );
        assert_eq!(bag, before);
        assert!(bag.remove(Item::TrainingSalve, 3));
        assert_eq!(
            award_prelate_key(
                p,
                TEMPLE,
                super::super::PRELATE_SUPPLIER,
                0,
                &mut bag,
                Storage::default()
            ),
            Some(true)
        );
        assert_eq!(bag.count(Item::PrelateKey), 1);
        assert_eq!(p, key_progress());
    }
    fn populations() -> Vec<Definition> {
        let mut ordinals = JOURNEY.map(|(ordinal, _, _)| ordinal).to_vec();
        ordinals.extend([230, 233]);
        ordinals
            .into_iter()
            .map(|ordinal| {
                let scene = crate::landscapes::VERIFIED
                    .iter()
                    .find(|l| l.area == ordinal)
                    .unwrap()
                    .scene;
                Definition::new_with_spawn(
                    crate::area::Binding {
                        scene,
                        area_ordinal: ordinal,
                        entity_slot: 6720 + u32::from(ordinal),
                        entity_source: 1,
                        area_source: 2,
                    },
                    required_actors()
                        .into_iter()
                        .filter(|(o, _, _)| *o == ordinal)
                        .enumerate()
                        .map(|(i, (_, id, role))| crate::area::Actor {
                            id,
                            source_row: i as u32 + 1,
                            name: "Private fixture".into(),
                            home: glam::Vec3::new(i as f32 * 3., 0., 0.),
                            radius: 0.3,
                            height: 1.8,
                            role,
                        })
                        .collect(),
                    glam::Vec3::ZERO,
                )
                .unwrap()
            })
            .collect()
    }
    #[test]
    fn lightbringer_detects_missing_supplier_wrong_roles_scenes_and_duplicates() {
        let areas = populations();
        assert!(content_gaps(&areas).is_empty());
        let index = areas
            .iter()
            .position(|a| a.binding().area_ordinal == 159)
            .unwrap();
        for mode in 0..3 {
            let mut changed = areas.clone();
            let mut binding = changed[index].binding();
            let mut actors = changed[index].actors().to_vec();
            match mode {
                0 => actors.retain(|a| a.id != super::super::PRELATE_SUPPLIER),
                1 => {
                    actors
                        .iter_mut()
                        .find(|a| a.id == super::super::PRELATE_SUPPLIER)
                        .unwrap()
                        .role = Role::Interactable
                }
                _ => binding.scene = YHOATOR,
            }
            changed[index] = Definition::new_with_spawn(binding, actors, glam::Vec3::ZERO).unwrap();
            assert!(content_gaps(&changed)
                .iter()
                .any(|g| g.contains("0x0109f0c0")));
        }
        let mut duplicate = areas.clone();
        duplicate.push(areas[index].clone());
        assert!(!content_gaps(&duplicate).is_empty());
    }
    #[test]
    fn lightbringer_reports_every_missing_dependency_without_short_circuiting() {
        let gaps = content_gaps(&[]);
        assert_eq!(gaps.len(), JOURNEY.len() + required_actors().len());
        assert!(gaps.iter().any(|g| g.contains("0x0109f0c0")));
        assert!(gaps.iter().any(|g| g.contains("Yhoator Jungle")));
        let actors = required_actors();
        assert!(actors
            .iter()
            .enumerate()
            .all(|(i, a)| !actors[..i].contains(a)));
        for (ordinal, scene, _) in JOURNEY {
            assert!(crate::landscapes::VERIFIED
                .iter()
                .any(|l| l.area == ordinal && l.scene == scene));
        }
    }
}
