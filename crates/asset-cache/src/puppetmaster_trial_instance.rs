//! Explicit derived PUP mentor presentation from the frozen Horlais cache.
//! The hostile Hume is an authored stand-in, not owned Shamarhaan appearance.
use crate::area_presentation::{Binding, Definition, Kind};
use world_core::{area::Definition as Area, puppetmaster_trial_instance as instance};
pub const BASE_PRESENTATION: u64 = 0x303563ab562c8fce;
pub const HUME: u64 = 0x48aec8257a94ba47;
pub fn derive(
    base_area: &Area,
    base: &Definition,
    derived: &instance::Instance,
) -> Result<Definition, String> {
    instance::validate_base(base_area)?;
    derived.validate()?;
    Definition::decode(&base.encode(), base_area)?;
    if base.identity() != BASE_PRESENTATION || base.hume() != HUME || base.creature() != 0 {
        return Err(
            "PUP mentor presentation requires the exact retained Horlais presentation".into(),
        );
    }
    let template = base
        .binding(instance::TEMPLATE_ACTOR)
        .ok_or("Native WAR presentation is absent")?;
    if template.kind != Kind::BundledHumeHostile
        || template.model != 0
        || template.scale != 1.
        || template.yaw != 0.
    {
        return Err("PUP mentor template appearance/transform differs".into());
    }
    let mut bindings = Vec::new();
    for id in instance::CIRCLE_ACTORS {
        let binding = base
            .binding(id)
            .ok_or("Native circle presentation is absent")?;
        if binding.kind != Kind::LandscapeAnchor
            || binding.model != 0
            || binding.scale != 1.
            || binding.yaw != 0.
        {
            return Err("PUP native circle anchor differs".into());
        }
        bindings.push(binding);
    }
    bindings.push(Binding {
        id: instance::MENTOR_ACTOR,
        ..template
    });
    Definition::new_with_hume(&derived.population, 0, HUME, bindings)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn puppetmaster_instance_presentation_requires_exact_owned_base_before_remapping() {
        let area = Area::new_with_spawn(
            world_core::area::Binding {
                scene: instance::SCENE,
                area_ordinal: instance::AREA,
                entity_slot: 6859,
                entity_source: 1,
                area_source: 2,
            },
            vec![],
            glam::Vec3::ZERO,
        )
        .unwrap();
        let presentation = Definition::new(&area, 0, vec![]).unwrap();
        let derived = instance::Instance {
            population: area.clone(),
            provenance: instance::Provenance {
                base_population: instance::BASE_POPULATION,
                native_interactables: instance::CIRCLE_ACTORS,
                authored: instance::AuthoredMentor {
                    actor: instance::MENTOR_ACTOR,
                    virtual_row: instance::VIRTUAL_ROW,
                    appearance_template_actor: instance::TEMPLATE_ACTOR,
                },
            },
        };
        assert!(derive(&area, &presentation, &derived).is_err());
    }
}
