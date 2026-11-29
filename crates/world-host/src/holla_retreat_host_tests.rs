//! Controlled host fixture; not earned progression evidence.
use super::*;

#[test]
fn holla_retreat_pending_failure_cancel_commit_cold_and_retry_are_atomic() {
    let root = std::env::temp_dir().join(format!(
        "ffxi-holla-retreat-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let rows = [
        ArenaPassage::HollaToSpire,
        ArenaPassage::SpireToHolla,
        ArenaPassage::HollaSpireToLufaise,
    ]
    .map(|p| p.row())
    .join("\n");
    let routes = graph(&rows);
    let field = save::SaveStore::new(&root, pz::PROMYVIONS[0].scene);
    let arena = save::SaveStore::new(&root, pz::SPIRE_OF_HOLLA.scene);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(holla(true), entry.gate(), field.clone(), routes.clone());
    entry
        .enter_with_starting_job(
            "RetreatFixture".into(),
            Appearance::Default,
            Some(Job::Warrior),
        )
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let profile = entry.view().profile.clone().unwrap();
    let journal = crate::journal::Store::new(&root, &profile)
        .unwrap()
        .path()
        .to_path_buf();
    let mut cp = host.checkpoint();
    let (mut progress, mut keys) = (cp.cop, cp.key_items);
    while progress.completed() < 2 {
        assert!(progress
            .complete(&mut keys, &Ledger::<Promathia>::default())
            .unwrap());
    }
    cp.cop = progress;
    cp.key_items = keys;
    cp.position = cm::SPIRE_ENTRANCES[0].home + Vec3::Z * 1.5;
    host.restore(cp).unwrap();
    assert!(send(&mut host, Command::Interact));
    assert!(send(&mut host, Command::CloseDialogue));
    host.advance(1. / 60.).unwrap();
    host.cross_world(
        host.pending_exit().unwrap(),
        spire(),
        arena.clone(),
        camera(),
    )
    .unwrap();
    assert!(send(
        &mut host,
        Command::SelectTarget(Some(pz::HOLLA_SPIRE_FOES[0].id))
    ));
    assert!(send(&mut host, Command::Engage));
    assert!(send(&mut host, Command::TogglePause));
    host.save(&arena, camera()).unwrap();
    let before = host.checkpoint();
    let disk = std::fs::read(&journal).unwrap();
    let request = |host: &mut Host, epoch| {
        send(
            host,
            Command::RequestHollaRetreat {
                epoch,
                resume: true,
            },
        )
    };
    let epoch = host.presentation_epoch();
    // Same disk state, same tick and ledger, but a new ordinary Host lifetime.
    // Its process-unique published epoch must reject the old menu intent.
    {
        let mut cold_entry = CharacterEntry::load(&root);
        let mut cold_host =
            Host::with_connections(spire(), cold_entry.gate(), arena.clone(), routes.clone());
        cold_host.continue_character(&mut cold_entry).unwrap();
        assert_eq!(cold_host.checkpoint(), before);
        assert_ne!(cold_host.presentation_epoch(), epoch);
        assert!(!request(&mut cold_host, epoch));
        assert!(!cold_host.holla_retreat_pending());
        assert_eq!(cold_host.checkpoint(), before);
    }
    assert!(!request(&mut host, epoch + 1));
    assert_eq!(host.checkpoint(), before);
    assert!(request(&mut host, epoch));
    assert_eq!(
        host.checkpoint(),
        before,
        "intent must not lose the live fight"
    );
    assert!(host.holla_retreat_pending());
    host.advance(600.).unwrap();
    assert_eq!(host.checkpoint(), before);
    assert!(host.save(&arena, camera()).is_err());
    assert!(host.load(&arena).is_err());
    assert_eq!(host.checkpoint(), before);
    assert!(host
        .service_travel(
            lufaise(),
            save::SaveStore::new(&root, pz::LUFAISE_MEADOWS.scene),
            camera()
        )
        .is_err());
    assert_eq!(host.checkpoint(), before);
    assert_eq!(std::fs::read(&journal).unwrap(), disk);
    // A correct world identity/capability is insufficient: the exact typed
    // return must still have supported floor in its calibrated height band.
    let zone = pz::PROMYVIONS[0];
    let missing_return_floor = policies(
        Authority::new_area(
            // Same valid spawn/Flux floors and population, but no supported
            // floor under the exact typed return point (-118,0,-32).
            CollisionWorld::new([
                [[-150., 0., -60.], [-90., 0., -33.], [-90., 0., -60.]],
                [[-150., 0., -60.], [-150., 0., -33.], [-90., 0., -33.]],
                [[-150., 0., -30.], [-90., 0., 0.], [-90., 0., -30.]],
                [[-150., 0., -30.], [-150., 0., 0.], [-90., 0., 0.]],
            ]),
            Vec2::new(-118., -20.),
            zone.scene,
            Arc::new(
                Definition::new_with_spawn(binding(zone), vec![], Vec3::new(-118., 0., -20.))
                    .unwrap(),
            ),
        )
        .unwrap(),
        true,
    );
    let error = host
        .service_travel(missing_return_floor, field.clone(), camera())
        .unwrap_err();
    assert!(error.contains("ground"), "actual ground refusal: {error}");
    assert!(host.holla_retreat_pending());
    assert_eq!(host.checkpoint(), before);
    assert_eq!(std::fs::read(&journal).unwrap(), disk);
    host.cancel_exit();
    assert_eq!(host.checkpoint(), before);
    assert!(request(&mut host, epoch));
    // A genuine external writer invalidates the ordinary journal CAS. No
    // rollback may overwrite those bytes or publish the candidate loss.
    let mut changed = disk.clone();
    changed.push(1);
    std::fs::write(&journal, &changed).unwrap();
    assert!(host
        .service_travel(holla(true), field.clone(), camera())
        .is_err());
    assert_eq!(host.checkpoint(), before);
    assert_eq!(std::fs::read(&journal).unwrap(), changed);
    std::fs::write(&journal, &disk).unwrap();
    host.service_travel(holla(true), field.clone(), camera())
        .unwrap();
    let after = host.checkpoint();
    assert_eq!(host.state().player.position, Vec3::new(-118., 0., -32.));
    assert!(!host.state().paused, "menu resumes only after commit");
    assert_eq!(after.cop, before.cop);
    assert_eq!(after.key_items, before.key_items);
    assert_eq!(after.wallet, before.wallet);
    assert_eq!(after.career, before.career);
    assert_eq!(after.inventory, before.inventory);
    assert_eq!(after.health.hp, before.health.hp);
    assert_eq!(after.magic.mana, before.magic.mana);
    assert!(!after.cop_battlefields.won(0));
    assert!(after.cop_battlefields.active().is_none());
    assert!(after.practice.is_none());
    assert!(host.pending_service().is_none());
    assert!(!request(&mut host, epoch));
    host.save(&field, camera()).unwrap();
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(holla(true), entry.gate(), field.clone(), routes.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.checkpoint(), after);
    // Reach the real ordinary interaction range without a new setup pose.
    for _ in 0..60 {
        if cm::SPIRE_ENTRANCES[0]
            .home
            .distance(host.state().player.position)
            <= 2.
        {
            break;
        }
        let delta = cm::SPIRE_ENTRANCES[0].home - host.state().player.position;
        assert!(send(
            &mut host,
            Command::Input {
                movement: Vec2::Y,
                yaw: (-delta.x).atan2(-delta.z)
            }
        ));
        host.advance(1. / 60.).unwrap();
    }
    send(
        &mut host,
        Command::Input {
            movement: Vec2::ZERO,
            yaw: 0.,
        },
    );
    host.advance(1. / 60.).unwrap();
    assert!(send(&mut host, Command::Interact));
    assert_eq!(host.state().cop_battlefields.active_index(), Some(0));
    send(
        &mut host,
        Command::Input {
            movement: Vec2::ZERO,
            yaw: 0.,
        },
    );
    send(&mut host, Command::CloseDialogue);
    host.advance(1. / 60.).unwrap();
    host.cross_world(
        host.pending_exit().unwrap(),
        spire(),
        arena.clone(),
        camera(),
    )
    .unwrap();
    assert_eq!(host.state().player.position, Vec3::new(0., -1.2, 5.));
    assert!(!host.state().cop_battlefields.won(0));
    std::fs::remove_dir_all(root).unwrap();
}
