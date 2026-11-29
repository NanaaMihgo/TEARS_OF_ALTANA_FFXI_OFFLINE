//! Complete-pack admission metadata, independent of earned progress and owned
//! appearance decoding. A true catalog result never enables the authored job gate.
use crate::area::{Definition, Role};

/// Exact existing acquisition bindings only. Missing sources are unavailable;
/// included ambiguous populations or wrong source metadata are errors. Geometry,
/// original source-row provenance and owned appearance bodies are separate proof.
pub fn acquisition_available_in(areas: &[Definition]) -> Result<bool, String> {
    crate::puppetmaster_gear::validate_runtime()?;
    let mut complete = crate::puppetmaster_trial_witness::available_in(areas)?;
    let expected = std::iter::once((
        crate::puppetmaster_gear::SUPPLIER_AREA,
        crate::puppetmaster_gear::STATION,
        "Endracion",
        Role::Interactable,
    ))
    .chain(crate::puppetmaster_gear::tables().iter().map(|row| {
        (
            row.area,
            row.actor,
            row.source,
            if matches!(
                row.piece,
                crate::artifact_chains::Piece::Weapon
                    | crate::artifact_chains::Piece::Legs
                    | crate::artifact_chains::Piece::Head
            ) {
                Role::Hostile
            } else {
                Role::Interactable
            },
        )
    }));
    for (ordinal, actor, name, role) in expected {
        let mut landscapes = crate::landscapes::VERIFIED
            .iter()
            .filter(|r| r.area == ordinal);
        let scene = landscapes
            .next()
            .ok_or("PUP acquisition lacks verified landscape binding")?
            .scene;
        if landscapes.next().is_some() {
            return Err("Ambiguous PUP acquisition landscape binding".into());
        }
        let mut candidates = areas.iter().filter(|area| {
            area.binding().area_ordinal == ordinal
                || area.binding().scene == scene
                || area.actor(actor).is_some()
        });
        let Some(area) = candidates.next() else {
            complete = false;
            continue;
        };
        if candidates.next().is_some() {
            return Err("Ambiguous PUP acquisition catalog population".into());
        }
        if area.binding().area_ordinal != ordinal || area.binding().scene != scene {
            return Err("PUP acquisition catalog scene identity differs".into());
        }
        match area.actor(actor) {
            None => complete = false,
            Some(row) if row.name == name && row.role == role => {}
            Some(_) => return Err("PUP acquisition catalog actor identity differs".into()),
        }
    }
    Ok(complete)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area::{Actor, Binding};
    use glam::Vec3;
    fn area(ordinal: u16, actors: &[(u32, &str, Role)]) -> Definition {
        // Bounded metadata fixture only, not native source/geometry/asset proof.
        Definition::new_with_spawn(
            Binding {
                scene: crate::landscapes::VERIFIED
                    .iter()
                    .find(|r| r.area == ordinal)
                    .unwrap()
                    .scene,
                area_ordinal: ordinal,
                entity_slot: 6720 + u32::from(ordinal),
                entity_source: 91,
                area_source: 92,
            },
            actors
                .iter()
                .enumerate()
                .map(|(i, (id, name, role))| Actor {
                    id: *id,
                    source_row: *id & 0xfff,
                    name: (*name).into(),
                    home: Vec3::new(i as f32 * 2., 0., 2.),
                    radius: 0.3,
                    height: 1.8,
                    role: *role,
                })
                .collect(),
            Vec3::ZERO,
        )
        .unwrap()
    }
    fn complete() -> Vec<Definition> {
        vec![
            area(
                230,
                &[
                    (0x010e6061, "Endracion", Role::Interactable),
                    (0x010e6080, "Valeriano", Role::Interactable),
                ],
            ),
            area(
                162,
                &[
                    (0x010a2007, "Demon Knight", Role::Hostile),
                    (0x010a20bf, "Demon Knight", Role::Hostile),
                ],
            ),
            area(195, &[(0x010c3059, "Lich", Role::Hostile)]),
        ]
    }
    #[test]
    fn puppetmaster_acquisition_requires_all_exact_existing_sources_without_row_provenance_invention(
    ) {
        let full = complete();
        assert!(acquisition_available_in(&full).unwrap());
        assert!(!acquisition_available_in(&[]).unwrap());
        for omitted in 0..full.len() {
            let mut partial = full.clone();
            partial.remove(omitted);
            assert!(!acquisition_available_in(&partial).unwrap());
        }
        let mut partial = full.clone();
        partial[1] = area(162, &[(0x010a2007, "Demon Knight", Role::Hostile)]);
        assert!(!acquisition_available_in(&partial).unwrap());
        let mut rows = full[2].actors().to_vec();
        rows[0].source_row = 777;
        let mut metadata = full.clone();
        metadata[2] = Definition::new_with_spawn(full[2].binding(), rows, Vec3::ZERO).unwrap();
        assert!(acquisition_available_in(&metadata).unwrap());
    }
    #[test]
    fn puppetmaster_acquisition_refuses_ambiguous_misbound_and_misnamed_included_sources() {
        let full = complete();
        let mut duplicate = full.clone();
        duplicate.push(full[2].clone());
        assert!(acquisition_available_in(&duplicate).is_err());
        for (name, role) in [("Wrong Lich", Role::Hostile), ("Lich", Role::Interactable)] {
            let mut wrong = full.clone();
            wrong[2] = area(195, &[(0x010c3059, name, role)]);
            assert!(acquisition_available_in(&wrong).is_err());
        }
        let mut wrong = full.clone();
        let mut binding = full[2].binding();
        binding.scene ^= 1;
        wrong[2] =
            Definition::new_with_spawn(binding, full[2].actors().to_vec(), Vec3::ZERO).unwrap();
        assert!(acquisition_available_in(&wrong).is_err());
        let mut misplaced = full.clone();
        misplaced.push(area(100, &[(0x010c3059, "Lich", Role::Hostile)]));
        assert!(acquisition_available_in(&misplaced).is_err());
    }
}
