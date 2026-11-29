//! Optional actual earned-profile/menu/host proof. CPU HUD, not world GPU.
use super::*;
use crate::play::PlayState;
use std::path::{Path, PathBuf};
use ui::game::{Hit, Modal};
use winit::keyboard::KeyCode;
use world_core::promathia_zones::{self as pz, ArenaPassage};

fn prepared(
    choices: &[viewer::catalog_choice::Choice],
    scene: u64,
    root: &Path,
    graph: Arc<world_host::connections::Graph>,
) -> Result<(PlayState, crate::session::Session, SaveStore), String> {
    let paths = choices
        .iter()
        .find_map(|choice| {
            let paths = choice.area_paths()?;
            asset_cache::area::read(Path::new(&paths.population))
                .is_ok_and(|a| a.binding().scene == scene)
                .then_some(paths)
        })
        .ok_or("Actual Holla world absent from catalog")?;
    let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&paths.bundle))?;
    if bundle.zone != scene {
        return Err("Actual Holla bundle/area identity mismatch".into());
    }
    let content = crate::area_scene::Content::read(
        &paths,
        bundle.creature.as_ref(),
        Some(&bundle.character),
    )?;
    let authority = content.authority(&bundle.terrain, scene)?;
    let store = SaveStore::new(root, scene);
    let (play, session) =
        PlayState::connect_shared_configured(authority, root.to_path_buf(), store.clone(), graph)?;
    Ok((play, session, store))
}

fn saved(root: &Path) -> Result<world_host::save::Snapshot, String> {
    let entry = world_host::identity::CharacterEntry::load(root);
    let profile = entry
        .view()
        .profile
        .as_ref()
        .ok_or("Selected source profile absent")?;
    Ok(world_host::journal::Store::new(root, profile)?
        .load()?
        .ok_or("Selected source journal absent")?
        .active())
}

fn cold(
    choices: &[viewer::catalog_choice::Choice],
    root: &Path,
    graph: Arc<world_host::connections::Graph>,
    expected: &world_host::save::Snapshot,
) -> Result<(PlayState, SaveStore), String> {
    let (mut play, mut session, store) = prepared(choices, expected.zone, root, graph)?;
    session.key(Some(KeyCode::F9), false, None);
    if !session.pending() {
        return Err("Ordinary Continue did not start".into());
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while session.pending() {
        session.poll_entry();
        if std::time::Instant::now() > deadline {
            return Err("Ordinary Continue timed out".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    session.sync_presentation(&mut play)?;
    if !session.playing || play.snapshot(store.zone) != *expected {
        return Err("Actual Holla cold Continue changed complete saved gameplay".into());
    }
    Ok((play, store))
}

fn travel(
    play: &mut PlayState,
    choices: &[viewer::catalog_choice::Choice],
    root: &Path,
    graph: Arc<world_host::connections::Graph>,
    scene: u64,
    exit: Option<world_host::connections::Exit>,
) -> Result<(PlayState, SaveStore), String> {
    let (mut destination, _, store) = prepared(choices, scene, root, graph)?;
    let mut request = play.begin_enter_prepared(&mut destination, store.clone(), false, exit)?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        if let Some(result) = play.poll_enter_prepared(&mut request, store.clone()) {
            return result.map(|(next, _)| (next, store));
        }
        if std::time::Instant::now() > deadline {
            return Err("Ordinary typed Holla travel timed out".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

fn capture(
    hud: &mut ui::game::GameHud,
    play: &PlayState,
    output: &Path,
    name: &str,
    hit: Option<Hit>,
) -> Result<Option<(Modal, Hit)>, String> {
    let size = (1280, 720);
    hud.set_field(play.field_hud("Earned Holla traveler"));
    hud.update(play.game_ui_model("Earned Holla traveler"), size, 1.);
    let c = hud.canvas();
    renderer::OffscreenFrame {
        width: c.width,
        height: c.height,
        bytes_per_row: c.width * 4,
        pixels: c.pixels.clone(),
    }
    .write_png(&output.join(format!("{name}.png")))
    .map_err(|e| e.to_string())?;
    std::fs::write(
        output.join(format!("{name}.txt")),
        hud.visible_lines().join("\n"),
    )
    .map_err(|e| e.to_string())?;
    hit.map(|hit| {
        let point = hud
            .hit_center(hit)
            .ok_or("Actual requested menu button is not painted")?;
        hud.modal_hit(point, size, 1.)
            .ok_or_else(|| "Actual painted menu hit absent".into())
    })
    .transpose()
}

#[test]
fn holla_retreat_earned_profile_owned_menu_cold_and_retry_without_grants() {
    let Some(output) = std::env::var_os("FFXI_HOLLA_RETREAT_OUTPUT") else {
        return;
    };
    let source = PathBuf::from(
        std::env::var_os("FFXI_HOLLA_RETREAT_PROFILE").expect("earned admitted profile required"),
    );
    let output = PathBuf::from(output);
    saved_battlefield::new_fenrir_output(&output, &source).unwrap();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let parent = output.parent().unwrap().canonicalize().unwrap();
    assert!(
        !parent.starts_with(&repo) || parent.starts_with(repo.join("target/re-proofs")),
        "in-repository captures belong only in ignored target/re-proofs"
    );
    std::fs::create_dir(&output).unwrap();
    let root = output.join("profile-copy");
    let originals = saved_battlefield::copy_profile(&source, &root).unwrap();
    let report = output.join("report.txt");
    let mut lines = vec![format!("INCOMPLETE actual earned-profile Holla menu withdrawal/cold/retry. source={source:?}. Earlier earnings require preserved re170..re237/re285 evidence. Authored retreat/arrival/encounter policies; no timer, position, level, roster, HP or result grants. CPU owned-menu captures only; no world GPU, manual-window, native-rule, rebalance or victory claim.")];
    for (name, bytes) in &originals {
        lines.push(format!(
            "source {} {} {:016x}",
            name.display(),
            bytes.len(),
            world_host::save::fingerprint(bytes)
        ));
    }
    std::fs::write(&report, lines.join("\n") + "\n").unwrap();
    let result = (|| -> Result<(), String> {
        let choices = crate::area_catalog::read(Path::new(
            &std::env::var_os("FFXI_COP_FRESH_CATALOG").ok_or("actual catalog required")?,
        ))?;
        let graph = Arc::new(world_host::connections::Graph::read(Path::new(
            &std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").ok_or("actual connections required")?,
        ))?);
        let expected = saved(&root)?;
        let (mut play, _) = cold(&choices, &root, graph.clone(), &expected)?;
        let xp = play.career.progress(
            world_core::jobs::Job::Warrior,
            world_core::job_content::rules_for(play.career)?,
        )?;
        if expected.zone != pz::SPIRE_OF_HOLLA.scene
            || play.cop.completed() != 2
            || (xp.level, xp.total_xp) != (12, 18842)
            || play.cop_battlefields.active_index() != Some(0)
            || play.cop_battlefields.won(0)
            || play.health.hp == 0
            || play.practice.is_some_and(|r| r.active())
        {
            return Err("Source is not the preserved live earned WAR12 Holla admission".into());
        }
        let start = play.snapshot(expected.zone);
        let hud_path = std::env::var_os("FFXI_UI_HUD").ok_or("owned HUD required")?;
        let cache = asset_cache::ui_hud::read(Path::new(&hud_path))?;
        let art = Arc::new(viewer::lobby_art::hud_art(&cache)?);
        play.set_field_art(Some(art.clone()));
        let mut hud = ui::game::GameHud::new(crate::load_font()?)?;
        hud.set_field_art(Some(art.clone()));
        hud.set_ui_art(crate::load_ui_art()?);
        hud.set_window_skin(crate::load_ui_skin()?);
        play.key(KeyCode::Escape, false);
        let (shown, hit) = capture(
            &mut hud,
            &play,
            &output,
            "00-game-menu",
            Some(Hit::PauseChoice(4)),
        )?
        .unwrap();
        if !play.modal_input(&shown, hit) {
            return Err("Actual painted withdrawal choice refused".into());
        }
        let (shown, hit) = capture(
            &mut hud,
            &play,
            &output,
            "01-default-cancel",
            Some(Hit::HollaRetreatCancel),
        )?
        .unwrap();
        if !play.modal_input(&shown, hit) || play.snapshot(expected.zone) != start {
            return Err("Ordinary menu cancellation mutated gameplay".into());
        }
        let (shown, hit) = capture(
            &mut hud,
            &play,
            &output,
            "02-menu-after-cancel",
            Some(Hit::PauseChoice(4)),
        )?
        .unwrap();
        if !play.modal_input(&shown, hit) {
            return Err("Reopened painted withdrawal choice refused".into());
        }
        let (shown, hit) = capture(
            &mut hud,
            &play,
            &output,
            "03-confirm-withdraw",
            Some(Hit::HollaRetreatConfirm),
        )?
        .unwrap();
        if !play.modal_input(&shown, hit)
            || play.pending_service() != Some(pz::PROMYVIONS[0].scene)
            || play.snapshot(expected.zone) != start
        {
            return Err("Confirmed intent did not preserve exact pending attempt".into());
        }
        if play.modal_input(&shown, hit) {
            return Err("Stale painted confirmation submitted twice".into());
        }
        capture(&mut hud, &play, &output, "04-pending-return", None)?;
        let before_return = play.snapshot(expected.zone);
        (play, _) = travel(
            &mut play,
            &choices,
            &root,
            graph.clone(),
            pz::PROMYVIONS[0].scene,
            None,
        )?;
        if play.cop_battlefields.active_index().is_some()
            || play.cop_battlefields.won(0)
            || play.paused
            || play.health.hp != before_return.health.hp
            || play.magic.mana != before_return.magic.mana
            || play.career != before_return.career
            || play.wallet != before_return.wallet
            || play.key_items != before_return.key_items
            || play.cop != before_return.cop
            || play.inventory != before_return.inventory
        {
            return Err(
                "Committed withdrawal changed resources/rewards or retained active attempt".into(),
            );
        }
        play.set_field_art(Some(art.clone()));
        capture(&mut hud, &play, &output, "05-field-return", None)?;
        let field_saved = saved(&root)?;
        if play.snapshot(field_saved.zone) != field_saved {
            return Err("Committed field journal differs from live arrival".into());
        }
        let return_point = play.player.position;
        drop(play);
        let (mut play, _) = cold(&choices, &root, graph.clone(), &field_saved)?;
        play.set_field_art(Some(art.clone()));
        capture(&mut hud, &play, &output, "06-field-cold", None)?;
        let flux = world_core::cop_missions::SPIRE_ENTRANCES[0].id;
        let walked_before = play.player.distance_walked;
        for _ in 0..180 {
            let target = play
                .npcs
                .iter()
                .find(|n| n.id == flux)
                .ok_or("Actual field Flux absent")?
                .position;
            if target.distance(play.player.position) <= 2. {
                break;
            }
            if play.pending_exit().is_some() || play.health.hp == 0 {
                return Err("Flux approach left its live ordinary context".into());
            }
            let delta = target - play.player.position;
            play.yaw = (-delta.x).atan2(-delta.z);
            play.update(Vec2::Y, 1. / 60.);
        }
        play.update(Vec2::ZERO, 1. / 60.);
        let walked = play.player.distance_walked - walked_before;
        play.key(KeyCode::KeyE, false);
        if play.conversation.npc_id() != Some(flux)
            || play.cop_battlefields.active_index() != Some(0)
        {
            return Err(
                "Bounded ordinary physical Flux approach/Interact refused; no pose fallback".into(),
            );
        }
        capture(&mut hud, &play, &output, "07-flux-retry-dialogue", None)?;
        play.key(KeyCode::Enter, false);
        play.update(Vec2::ZERO, 1. / 60.);
        let inward = graph
            .typed_edge(&ArenaPassage::HollaToSpire.row())
            .ok_or("Normal typed retry edge absent")?;
        if play.pending_exit() != Some(inward) {
            return Err("Ordinary Flux retry did not authorize typed entry".into());
        }
        (play, _) = travel(
            &mut play,
            &choices,
            &root,
            graph.clone(),
            pz::SPIRE_OF_HOLLA.scene,
            Some(inward),
        )?;
        if play.player.position.distance(pz::HOLLA_ADMISSION_ARRIVAL) > 0.2
            || !play.collision.can_stand(play.player.position, 0.3)
            || !play.npc_visible(pz::HOLLA_SPIRE_FOES[0].id)
            || play.cop_battlefields.active_index() != Some(0)
            || play.cop_battlefields.won(0)
            || play.cop != start.cop
            || play.key_items != start.key_items
            || play.wallet != start.wallet
            || play.career != start.career
        {
            return Err(
                "Normal retry changed rewards or failed grounded visible-Wreaker admission".into(),
            );
        }
        let retry = saved(&root)?;
        if play.snapshot(retry.zone) != retry {
            return Err("Retry journal differs from actual admission".into());
        }
        drop(play);
        let (mut play, _) = cold(&choices, &root, graph, &retry)?;
        play.set_field_art(Some(art));
        capture(&mut hud, &play, &output, "08-spire-retry-cold", None)?;
        lines.push(format!("PASS exact initial Continue; actual owned painted choice/default Cancel/reopen/Confirm; pending intent unchanged and stale hit rejected; atomic typed withdrawal to {return_point:?}; exact fresh field Continue; {walked:.3}m real ordinary Input/Interact Flux retry; typed grounded interior {:?}, visible Wreaker, exact fresh Spire Continue; no win/reward/resource refill or setup grants", play.player.position));
        Ok(())
    })();
    for (name, bytes) in &originals {
        assert_eq!(
            std::fs::read(source.join(name)).unwrap(),
            *bytes,
            "source unchanged"
        );
    }
    match &result {
        Ok(()) => {
            lines[0] = lines[0].replacen("INCOMPLETE", "PASS", 1);
            lines.push("PASS source bytes unchanged; CPU HUD/actual host transport only, no world GPU or victory".into());
        }
        Err(error) => lines.push(format!("STOP {error}; no fallback")),
    }
    let pending_report = output.join("report.pending");
    std::fs::write(&pending_report, lines.join("\n") + "\n").unwrap();
    std::fs::rename(pending_report, report).unwrap();
    result.unwrap();
}
