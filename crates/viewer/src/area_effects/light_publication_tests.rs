use super::*;

#[test]
fn owned_light_publication_acknowledgment_requires_exact_serviced_snapshot() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let mut cache = ev::bake(std::path::Path::new(&root)).unwrap();
    // Synthetic consumer fixture over the owned cache's exact retained-light
    // registry: force one finite nonzero strength without depending on beam's
    // later 6F timer. This does not claim a native scene intensity.
    let index = 0;
    cache.lights[index].init58[3] = 0f32.to_bits();
    cache.lights[index].update.clear();
    let mut effects = AreaEffects::new(cache).unwrap();
    let scope = ev::Scope {
        scene: world_core::windurst_charge::OUTER_SCENE,
        population: 2,
        epoch: 9,
    };
    effects.sync_scope(Some(scope), 40, None).unwrap();
    assert!(effects.light_submissions().is_none());
    assert!(effects.acknowledge_light(scope, 1, 0, index).is_err());
    let eye = Vec3::new(620., 5., -645.);
    let vp = Mat4::perspective_rh(0.8, 1., 0.1, 100.)
        * Mat4::look_at_rh(eye, Vec3::new(620., 5., -660.), Vec3::Y);
    effects.advance(41, vp, eye, None).unwrap();
    let zero = effects.light_submissions().unwrap();
    assert_eq!(zero.scope, scope);
    assert_eq!(zero.service, 1);
    let submission = zero.lights.iter().find(|(i, _, _)| *i == index).unwrap().2;
    assert!(submission.first_registration);
    assert_eq!(submission.strength, 0.);
    let mut foreign = scope;
    foreign.population += 1;
    assert!(effects
        .acknowledge_light(foreign, zero.generation, zero.service, index)
        .is_err());
    assert!(effects
        .acknowledge_light(scope, zero.generation, zero.service + 1, index)
        .is_err());
    effects
        .acknowledge_light(scope, zero.generation, zero.service, index)
        .unwrap();
    assert_eq!(
        effects.light_submissions().unwrap(),
        zero,
        "ack must not rewrite published values"
    );
    effects.advance(41, vp, eye, None).unwrap();
    assert_eq!(
        effects.light_submissions().unwrap(),
        zero,
        "paused redraw is not a service"
    );
    effects.advance(42, vp, eye, None).unwrap();
    let lit = effects.light_submissions().unwrap();
    let submission = lit.lights.iter().find(|(i, _, _)| *i == index).unwrap().2;
    assert!(!submission.first_registration);
    assert!(submission.strength > 0.);
    assert_eq!(lit.service, 2);
    assert!(effects
        .acknowledge_light(scope, zero.generation, zero.service, index)
        .is_err());
    effects.retire(None);
    assert!(effects.light_submissions().is_none());
    // Reusing an identical scope after genuine retirement still changes the
    // generation; an old queued submission cannot register a new runtime.
    effects.sync_scope(Some(scope), 42, None).unwrap();
    effects.advance(43, vp, eye, None).unwrap();
    let fresh = effects.light_submissions().unwrap();
    assert!(fresh.generation > lit.generation);
    assert_eq!(fresh.service, 1);
    assert!(effects
        .acknowledge_light(scope, lit.generation, fresh.service, index)
        .is_err());
    assert!(
        fresh
            .lights
            .iter()
            .find(|(i, _, _)| *i == index)
            .unwrap()
            .2
            .first_registration
    );
}
