//! Immutable catalog capability on initial and every destination authority.
//! A malformed/partial opt-in blocks content admission; it never enables the
//! old arrival shortcut or silently uses the negative-X N6 entrance.
use crate::Host;
use world_core::authority::Authority;

fn adopted_snapshot(
    authority: &mut Authority,
    saved: &crate::save::Snapshot,
) -> Result<Option<crate::save::Snapshot>, String> {
    let enabled = authority.state().windurst_experiment_capability.is_some();
    saved.windurst_experiment.require_capability(enabled)?;
    if !enabled {
        return Ok(None);
    }
    let mut next = saved.clone();
    let nations = next.other_nations;
    if !next.windurst_experiment.adopt(nations) {
        return Ok(None);
    }
    next.validate()?;
    authority.state().validate_area_scene(next.zone)?;
    authority.preflight_restore(crate::checkpoint_ref(&next))?;
    Ok(Some(next))
}

/// Adoption precedes entry publication. Preflight is read-only; a failed CAS
/// leaves the authority, original journal and character mode unchanged. Only
/// WHE1 metadata changes, so an existing validated opaque payload is rebound
/// atomically with the same world/clock/body records and the new digest.
pub(super) fn prepare_character(
    authority: &mut Authority,
    character: &mut crate::character::Character,
    saved: crate::save::Snapshot,
) -> Result<crate::save::Snapshot, String> {
    let Some(next) = adopted_snapshot(authority, &saved)? else {
        return Ok(saved);
    };
    next.validate_profile(character.profile())?;
    let capsule = character.presentation_checkpoint();
    if let Some(capsule) = &capsule {
        capsule.validate(&saved, capsule.revision())?;
    }
    let payload = capsule.map(|c| c.payload().to_vec());
    character.save_presented(next.clone(), payload)?;
    Ok(next)
}

/// The explicit unbound predecessor loader has no shared character journal.
/// Preserve its existing Hume-only gate and commit one complete SaveBundle;
/// no gameplay or capsule is published on a failed validation/write.
pub(super) fn prepare_legacy(
    authority: &mut Authority,
    store: &crate::save::SaveStore,
    saved: crate::presentation::SavedBundle,
    selection: Option<world_core::WorldSelection>,
    allow_non_hume: bool,
) -> Result<crate::presentation::SavedBundle, String> {
    let Some(next) = adopted_snapshot(authority, &saved.gameplay)? else {
        return Ok(saved);
    };
    // Ordinary unbound diagnostic saves predate host world selection. They
    // need no adoption; never manufacture a selection from the loaded file.
    // A genuine Horutoto adoption still requires the independently pinned one.
    let selection = selection.ok_or("Missing current world selection for Horutoto adoption")?;
    if next.world_selection()? != selection {
        return Err("Saved character variant/attempt differs from selected content".into());
    }
    if !allow_non_hume
        && next
            .party_battle
            .race_attributes
            .race()
            .is_some_and(|r| r != world_core::attributes::Race::Hume)
    {
        return Err(
            "Unbound legacy Horutoto adoption requires its supported Hume context; preserve save"
                .into(),
        );
    }
    let presentation = saved
        .presentation
        .as_ref()
        .map(|capsule| {
            capsule.validate(&saved.gameplay, 0)?;
            crate::presentation::Capsule::new(&next, 0, capsule.payload().to_vec())
        })
        .transpose()?;
    let next = crate::presentation::SavedBundle {
        gameplay: next,
        presentation,
    };
    store.write_bundle(&next)?;
    Ok(next)
}

impl Host {
    pub(super) fn require_content_configuration(&self) -> Result<(), String> {
        if let Some(error) = &self.content_configuration_error {
            return Err(error.clone());
        }
        Ok(())
    }
    pub(super) fn configure_experiment_destination(
        &self,
        destination: &mut Authority,
    ) -> Result<(), String> {
        self.require_content_configuration()?;
        destination
            .configure_windurst_experiment(self.connections.windurst_experiment_capability()?)?;
        destination
            .configure_windurst_charge(self.connections.selected_windurst_charge_capability()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        identity::{CharacterEntry, Profile},
        journal::{Journal, Store},
        presentation::{Capsule, SavedBundle},
        save::{Camera, SaveStore},
    };
    use std::sync::Arc;
    use world_core::{
        area::{Binding, Definition},
        collision::CollisionWorld,
        other_nations::Nation,
        windurst_experiment::{Capability, Phase, EAST_SCENE, INNER_SCENE},
    };
    const WOODS: u64 = 0xb282_724e_22d9_7505;
    fn area(scene: u64, ordinal: u16) -> Definition {
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: ordinal,
                entity_slot: 1,
                entity_source: 2,
                area_source: 3,
            },
            vec![],
            glam::Vec3::ZERO,
        )
        .unwrap()
    }
    fn areas() -> [Definition; 3] {
        [
            area(EAST_SCENE, 116),
            area(INNER_SCENE, 192),
            area(WOODS, 241),
        ]
    }
    fn authority(enabled: bool) -> Authority {
        let world = CollisionWorld::new([
            [[-256., 0., -256.], [256., 0., 256.], [256., 0., -256.]],
            [[-256., 0., -256.], [-256., 0., 256.], [256., 0., 256.]],
        ]);
        let mut h =
            Authority::new_area(world, glam::Vec2::ZERO, WOODS, Arc::new(areas()[2].clone()))
                .unwrap();
        if enabled {
            h.configure_windurst_experiment(Some(Capability::from_populations(&areas()).unwrap()))
                .unwrap();
        }
        h
    }
    fn camera() -> Camera {
        Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        }
    }
    /// Explicit metadata fixture, not earned acceptance/level/position proof.
    fn legacy(a: &Authority, stage: u8) -> crate::save::Snapshot {
        let mut s = crate::snapshot(a.state(), WOODS, camera());
        s.other_nations.adopt(Nation::Windurst).unwrap();
        assert!(s.other_nations.accept(Nation::Windurst));
        for _ in 0..stage {
            assert!(s.other_nations.perform_step(Nation::Windurst).is_some());
        }
        s.validate().unwrap();
        s
    }
    #[test]
    fn unbound_legacy_load_without_adoption_needs_no_world_selection() {
        let root = crate::mixed_native_record_tests::Temporary::new();
        let collision = CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]);
        let authority = Authority::new(collision, glam::Vec2::ZERO).unwrap();
        let mut host = Host::diagnostic(authority);
        assert_eq!(host.world_selection(), None);
        let store = SaveStore::new(&root.0, 42);
        let camera = Camera {
            yaw: 0.8,
            pitch: 0.6,
            distance: 8.,
        };
        host.save(&store, camera).unwrap();
        let saved = host.checkpoint();
        let bytes = std::fs::read(&store.path).unwrap();
        host.advance(0.1).unwrap();
        assert_ne!(host.checkpoint(), saved);
        assert_eq!(host.load(&store).unwrap(), camera);
        assert_eq!(
            host.checkpoint(),
            saved,
            "unbound load must restore actual saved gameplay"
        );
        assert_eq!(
            host.world_selection(),
            None,
            "never infer a selected world from file contents"
        );
        assert_eq!(std::fs::read(&store.path).unwrap(), bytes);
    }

    #[test]
    fn windurst_legacy_adoption_still_requires_exact_host_world_selection() {
        let root = crate::mixed_native_record_tests::Temporary::new();
        let mut authority = authority(true);
        let saved = legacy(&authority, 1);
        let store = SaveStore::new(&root.0, WOODS);
        let bundle = SavedBundle {
            gameplay: saved.clone(),
            presentation: Some(Capsule::new(&saved, 0, vec![2, 4, 6]).unwrap()),
        };
        store.write_bundle(&bundle).unwrap();
        let bytes = std::fs::read(&store.path).unwrap();
        let before = authority.checkpoint();
        for selection in [
            None,
            Some(world_core::WorldSelection::ordinary(INNER_SCENE)),
        ] {
            assert!(
                prepare_legacy(&mut authority, &store, bundle.clone(), selection, true).is_err()
            );
            assert_eq!(authority.checkpoint(), before);
            assert_eq!(std::fs::read(&store.path).unwrap(), bytes);
            assert_eq!(store.read_bundle().unwrap(), bundle);
        }
    }
    #[test]
    fn fresh_restart_checks_captured_horutoto_history_after_preflight_read() {
        let root = crate::mixed_native_record_tests::Temporary::new();
        let mut entry = CharacterEntry::load(&root.0);
        entry.create("CapturedHistory".into()).unwrap();
        let profile = entry.view().profile.clone().unwrap();
        let legacy_store = SaveStore::new(&root.0, WOODS);
        let host = Host::new(authority(false), entry.gate(), legacy_store.clone());
        // The earlier content read sees no history. A second writer then
        // publishes a valid used objective before fresh captures its ticket.
        host.initial_content_preflight(&profile).unwrap();
        let enabled = authority(true);
        let mut saved = legacy(&enabled, 1);
        let nations = saved.other_nations;
        assert!(saved.windurst_experiment.adopt(nations));
        saved.validate().unwrap();
        let journal = Journal::new(&profile, saved).unwrap();
        let disk = Store::new(&root.0, &profile).unwrap();
        disk.commit(None, &journal).unwrap();
        let bytes = std::fs::read(disk.path()).unwrap();
        let checkpoint = host.checkpoint();
        assert!(
            host.initial_content_preflight(&profile).is_err(),
            "valid known history still requires complete content"
        );
        let error = crate::character::Character::fresh(&legacy_store, &profile, false, false)
            .err()
            .unwrap();
        assert!(error.contains("Captured Horutoto history"));
        assert_eq!(host.checkpoint(), checkpoint);
        assert_eq!(std::fs::read(disk.path()).unwrap(), bytes);
        assert_eq!(disk.load().unwrap().unwrap(), journal);
        // Preserve existing explicit reset semantics with complete content;
        // constructing a fresh ticket itself never overwrites the old data.
        let _supported =
            crate::character::Character::fresh(&legacy_store, &profile, true, false).unwrap();
        assert_eq!(std::fs::read(disk.path()).unwrap(), bytes);
    }

    #[test]
    fn fresh_restart_unknown_bytes_remain_explicit_and_continue_stays_strict() {
        let root = crate::mixed_native_record_tests::Temporary::new();
        let mut entry = CharacterEntry::load(&root.0);
        entry.create("ExplicitRestart".into()).unwrap();
        let profile = entry.view().profile.clone().unwrap();
        let legacy_store = SaveStore::new(&root.0, WOODS);
        let host = Host::new(authority(false), entry.gate(), legacy_store.clone());
        let disk = Store::new(&root.0, &profile).unwrap();
        std::fs::write(disk.path(), b"broken").unwrap();
        assert!(disk.load().is_err());
        assert!(crate::character::Character::continued(&legacy_store, &profile, false).is_err());
        host.initial_content_preflight(&profile).unwrap();
        let mut fresh =
            crate::character::Character::fresh(&legacy_store, &profile, false, false).unwrap();
        assert_eq!(std::fs::read(disk.path()).unwrap(), b"broken");
        // An ordinary fresh ticket cannot erase bytes changed after capture,
        // even when neither version is decodable history.
        std::fs::write(disk.path(), b"concurrently replaced unknown bytes").unwrap();
        let bytes = std::fs::read(disk.path()).unwrap();
        let snapshot = crate::snapshot(host.state(), WOODS, camera());
        assert!(fresh.save(snapshot).is_err());
        assert_eq!(std::fs::read(disk.path()).unwrap(), bytes);
    }

    #[test]
    fn windurst_experiment_public_continue_commits_marker_and_preserves_opaque_capsule_before_entry(
    ) {
        let root = crate::mixed_native_record_tests::Temporary::new();
        let mut entry = CharacterEntry::load(&root.0);
        entry.create("HorutotoContinue".into()).unwrap();
        let profile = entry.view().profile.as_ref().unwrap().clone();
        let a = authority(false);
        let saved = legacy(&a, 1);
        let original = Journal::new(&profile, saved.clone())
            .unwrap()
            .with_presentation(vec![1, 3, 5, 7])
            .unwrap();
        let disk = Store::new(&root.0, &profile).unwrap();
        disk.commit(None, &original).unwrap();
        let graph = crate::connections::Graph::parse(
            format!(
                "FFXI_CONNECTIONS_V1\n{}\n",
                crate::connections::windurst_experiment::ROWS.join("\n")
            )
            .as_bytes(),
        )
        .unwrap()
        .with_windurst_experiment_catalog(&areas())
        .unwrap();
        let mut host = Host::with_connections(
            a,
            entry.gate(),
            SaveStore::new(&root.0, WOODS),
            Arc::new(graph),
        );
        assert!(!entry.view().playing);
        host.continue_character(&mut entry).unwrap();
        assert!(entry.view().playing);
        assert_eq!(host.state().windurst_experiment.phase(), Phase::Required);
        assert_eq!(host.state().other_nations, saved.other_nations);
        let stored = disk.load().unwrap().unwrap();
        assert_eq!(stored.revision(), original.revision() + 1);
        assert_eq!(stored.active().windurst_experiment.phase(), Phase::Required);
        let capsule = stored.active_presentation().unwrap();
        assert_eq!(capsule.payload(), [1, 3, 5, 7]);
        capsule
            .validate(&stored.active(), stored.revision())
            .unwrap();
        assert_eq!(
            host.restored_presentation.as_ref().unwrap().payload(),
            [1, 3, 5, 7]
        );
        let after = crate::snapshot(host.state(), WOODS, camera());
        let mut expected = saved;
        expected.windurst_experiment = after.windurst_experiment;
        assert_eq!(after, expected, "adoption changes only experiment metadata");
    }
    #[test]
    fn windurst_experiment_adoption_failed_journal_cas_leaves_authority_and_disk_unchanged() {
        let root = crate::mixed_native_record_tests::Temporary::new();
        let profile = Profile::new("HorutotoCas".into()).unwrap();
        let mut a = authority(true);
        let saved = legacy(&a, 1);
        let original = Journal::new(&profile, saved.clone())
            .unwrap()
            .with_presentation(vec![2, 4, 6])
            .unwrap();
        let disk = Store::new(&root.0, &profile).unwrap();
        disk.commit(None, &original).unwrap();
        let (mut character, loaded) = crate::character::Character::continued(
            &SaveStore::new(&root.0, WOODS),
            &profile,
            false,
        )
        .unwrap();
        let concurrent = original.checkpoint(saved).unwrap();
        disk.commit(Some(original.revision()), &concurrent).unwrap();
        let bytes = std::fs::read(disk.path()).unwrap();
        let before = a.checkpoint();
        assert!(prepare_character(&mut a, &mut character, loaded).is_err());
        assert_eq!(a.checkpoint(), before);
        assert_eq!(std::fs::read(disk.path()).unwrap(), bytes);
        assert_eq!(disk.load().unwrap().unwrap(), concurrent);
        assert_eq!(
            character.presentation_checkpoint().unwrap().payload(),
            [2, 4, 6]
        );
    }
    #[test]
    fn windurst_experiment_legacy_bundle_adoption_is_atomic_with_capsule_and_met_stage_keeps_bytes()
    {
        let root = crate::mixed_native_record_tests::Temporary::new();
        let mut a = authority(true);
        let store = SaveStore::new(&root.0, WOODS);
        let saved = legacy(&a, 1);
        let bundle = SavedBundle {
            gameplay: saved.clone(),
            presentation: Some(Capsule::new(&saved, 0, vec![8, 6, 4]).unwrap()),
        };
        store.write_bundle(&bundle).unwrap();
        let before = a.checkpoint();
        let prepared = prepare_legacy(
            &mut a,
            &store,
            bundle,
            Some(world_core::WorldSelection::ordinary(WOODS)),
            false,
        )
        .unwrap();
        assert_eq!(
            prepared.gameplay.windurst_experiment.phase(),
            Phase::Required
        );
        assert_eq!(prepared.presentation.as_ref().unwrap().payload(), [8, 6, 4]);
        assert_eq!(store.read_bundle().unwrap(), prepared);
        assert_eq!(a.checkpoint(), before);
        let met = legacy(&a, 2);
        let bundle = SavedBundle {
            gameplay: met.clone(),
            presentation: None,
        };
        store.write_bundle(&bundle).unwrap();
        let bytes = std::fs::read(&store.path).unwrap();
        assert_eq!(
            prepare_legacy(
                &mut a,
                &store,
                bundle,
                Some(world_core::WorldSelection::ordinary(WOODS)),
                false
            )
            .unwrap()
            .gameplay,
            met
        );
        assert_eq!(std::fs::read(&store.path).unwrap(), bytes);
    }
}
