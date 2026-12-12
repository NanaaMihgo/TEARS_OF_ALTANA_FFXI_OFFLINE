//! A synthesis's crystal effect through the owned presenter.
use super::*;
use asset_cache::action_effects::{synthesis, SYNTHESIS_CATEGORY};
use formats::pc_tables::LookRace;

/// Owned data: the fire crystal's work and success schedulers, baked for
/// the Hume male body, start on the player with launches of their own, are
/// measured for the show, and stop when the show is cut short.
#[test]
fn owned_crystal_effects_run_on_the_player_and_stop() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let root = std::path::Path::new(&root);
    let effect = synthesis::effect(0).unwrap();
    let (mut owned, poses, _) = tests::hold_fixture();
    let mut entries = Vec::new();
    for stage in [synthesis::Stage::Work, synthesis::Stage::Success] {
        entries.push(
            synthesis::bake(root, LookRace::HumeMale, effect, stage)
                .unwrap()
                .0,
        );
    }
    entries.sort_by_key(|e| e.key);
    owned.cache = std::sync::Arc::new(Cache { entries });
    owned.root_points = px::Point::root_table();
    owned.reconcile_lives(&poses);
    let request = crate::synth_show::Request {
        element: 0,
        result: synthesis::Stage::Success,
    };
    let (work, result) = owned.synthesis_lengths(request, &poses).unwrap();
    assert_eq!(work, 630);
    assert!(result > 30);
    // A result the cache lacks gives no lengths.
    let missing = crate::synth_show::Request {
        result: synthesis::Stage::Failure,
        ..request
    };
    assert_eq!(owned.synthesis_lengths(missing, &poses), None);
    let action = synthesis::action(effect, synthesis::Stage::Work).unwrap();
    owned.present_ability(SYNTHESIS_CATEGORY, action, 100, None);
    for ability in std::mem::take(&mut owned.abilities) {
        owned.add(ability, &poses);
    }
    assert_eq!(owned.running.len(), 1);
    let running = &owned.running[0];
    assert_eq!(running.accepted.source, ActorId::Player);
    assert!(
        running
            .tracks
            .iter()
            .map(|t| t.schedule.launches().len())
            .sum::<usize>()
            > 0,
        "the work scheduler launches its generators"
    );
    // Cutting the show short ends what runs and what waits.
    owned.present_ability(SYNTHESIS_CATEGORY, action, 200, None);
    owned.stop_show(SYNTHESIS_CATEGORY);
    assert!(owned.running.is_empty() && owned.abilities.is_empty());
}
