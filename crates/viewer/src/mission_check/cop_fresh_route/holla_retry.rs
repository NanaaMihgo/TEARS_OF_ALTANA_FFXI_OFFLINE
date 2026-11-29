//! Actual admitted earned-profile timeout and reentry, never a seeded timer.
use super::*;

#[test]
fn cop_holla_actual_timeout_departure_and_ordinary_retry_without_timer_rewrite() {
    let Some(output) = std::env::var_os("FFXI_COP_HOLLA_TIMEOUT_OUTPUT") else {
        return;
    };
    let source = std::path::PathBuf::from(
        std::env::var_os("FFXI_COP_HOLLA_TIMEOUT_PROFILE")
            .expect("actual admitted earned profile required"),
    );
    let output = std::path::PathBuf::from(output);
    super::super::saved_battlefield::new_fenrir_output(&output, &source).unwrap();
    std::fs::create_dir(&output).expect("exclusive new output");
    let root = output.join("profile-copy");
    let originals = super::super::saved_battlefield::copy_profile(&source, &root).unwrap();
    let report = output.join("report.txt");
    let mut lines = vec![format!("INCOMPLETE actual Holla timeout/retry; source={source:?}. Earned prior history requires preserved re170..re237/re285 reports and hashes. Normal host clock/Input/Interact/transport/save only; no timer, position, level, party, HP or result injection. Authored arrival/placement/stats. The30-minute simulated wait remains30minutes in real play; no Wreaker victory or native geometry lifecycle claim.")];
    std::fs::write(&report, lines.join("\n") + "\n").unwrap();
    let result = (|| -> Result<(), String> {
        use world_core::{
            jobs::Job,
            promathia_zones::{self as pz, ArenaPassage},
        };
        let graph = Arc::new(world_host::connections::Graph::read(Path::new(
            &std::env::var_os("FFXI_COP_FRESH_CONNECTIONS").ok_or("actual connections required")?,
        ))?);
        let mut areas = Areas {
            choices: crate::area_catalog::read(Path::new(
                &std::env::var_os("FFXI_COP_FRESH_CATALOG").ok_or("actual catalog required")?,
            ))?,
            by_zone: HashMap::new(),
            graph: graph.clone(),
            outfit: false,
        };
        let spire = pz::SPIRE_OF_HOLLA;
        let mut pair = areas.continued(&root, spire.area)?;
        let (mut host, mut entry) = pair;
        let xp = host.state().career.progress(
            Job::Warrior,
            world_core::job_content::rules_for(host.state().career)?,
        )?;
        if (
            host.state().cop.completed(),
            xp.level,
            xp.total_xp,
            host.state().cop_battlefields.active_index(),
        ) != (2, 12, 18842, Some(0))
            || host
                .state()
                .player
                .position
                .distance(pz::HOLLA_ADMISSION_ARRIVAL)
                > 0.2
            || host.state().practice.is_some_and(|round| round.active())
            || host.state().health.hp == 0
        {
            return Err(
                "source is not the actual live interior admitted WAR12 pre-fight profile".into(),
            );
        }
        let starting = host.checkpoint();
        let starting_keys = host.state().key_items;
        let starting_wins = host.state().progression.wins;
        let starting_xp = xp.total_xp;
        let starting_wallet = host.state().wallet;
        let (field, remaining) = host
            .state()
            .cop_battlefields
            .active()
            .ok_or("no active battlefield")?;
        if field.arena != Some(spire.area) || remaining > field.limit {
            return Err("wrong Holla timer policy".into());
        }
        let initial_tick = host.state().clock.ticks();
        let camera = world_host::save::Camera {
            yaw: std::f32::consts::PI,
            pitch: 0.35,
            distance: 6.,
        };
        if !send(
            &mut host,
            Command::Input {
                movement: Vec2::ZERO,
                yaw: 0.,
            },
        )? {
            return Err("neutral input refused".into());
        }
        let mut cold_checked = false;
        // advance(0.1) is the actual host's capped six-tick update. Count the
        // observed clock, not a fabricated deadline or overwritten ledger.
        for _ in 0..=(remaining / 5 + 120) {
            if host.state().cop_battlefields.active_index().is_none() {
                break;
            }
            let before = host.state().clock.ticks();
            host.advance(0.1)?;
            let advanced = host.state().clock.ticks() - before;
            if advanced == 0
                || advanced > 7
                || host.state().health.hp == 0
                || host.state().practice.is_some_and(|round| round.active())
            {
                return Err("idle timeout did not remain live, safe and ordinarily clocked".into());
            }
            if !cold_checked
                && host.state().clock.ticks() - initial_tick >= u64::from(remaining / 2)
            {
                let checkpoint = host.checkpoint();
                host.save(&SaveStore::new(&root, spire.scene), camera)?;
                drop(host);
                drop(entry);
                pair = areas.continued(&root, spire.area)?;
                (host, entry) = pair;
                if host.checkpoint() != checkpoint {
                    return Err("half-time exact cold Continue mismatch".into());
                }
                cold_checked = true;
            }
        }
        if !cold_checked
            || host.state().cop_battlefields.active_index().is_some()
            || host.state().clock.ticks() - initial_tick < u64::from(remaining)
        {
            return Err(
                "normal battlefield deadline did not expire within real host tick bound".into(),
            );
        }
        if host.state().cop.completed() != 2
            || host.state().key_items != starting_keys
            || host.state().progression.wins != starting_wins
            || host.state().wallet != starting_wallet
            || host
                .state()
                .career
                .progress(
                    Job::Warrior,
                    world_core::job_content::rules_for(host.state().career)?,
                )?
                .total_xp
                != starting_xp
            || host.state().cop_battlefields.won(0)
        {
            return Err("timeout altered reward/progression instead of ordinary failure".into());
        }
        let outward = graph
            .typed_edge(&ArenaPassage::SpireToHolla.row())
            .ok_or("unchanged outward edge absent")?;
        if host.pending_exit() != Some(outward) {
            return Err("ordinary timed-out Spire departure permit absent".into());
        }
        lines.push(format!("PASS real host deadline expired after{} ticks (initial remaining{remaining}); exact half-time cold Continue; no win, key, XP, currency or mission advancement; original entry checkpoint {:?}",host.state().clock.ticks()-initial_tick,starting.position));
        let holla = world_core::zilart_zones::HOLLA;
        let destination = {
            let zone = areas.zone(holla.area)?;
            zone.content.authority(&zone.terrain, zone.scene)?
        };
        host.cross_world(
            outward,
            destination,
            SaveStore::new(&root, holla.scene),
            camera,
        )?;
        let checkpoint = host.checkpoint();
        host.save(&SaveStore::new(&root, holla.scene), camera)?;
        drop(host);
        drop(entry);
        pair = areas.continued(&root, holla.area)?;
        (host, entry) = pair;
        if host.checkpoint() != checkpoint {
            return Err("ordinary departure cold Continue mismatch".into());
        }
        let flux = world_core::cop_missions::SPIRE_ENTRANCES[0];
        let before_walk = host.state().player.distance_walked;
        crate::mission_check::fresh_route::near(&mut host, flux.id, &graph)?;
        let walked = host.state().player.distance_walked - before_walk;
        if !send(&mut host, Command::Interact)?
            || host.state().conversation.npc_id() != Some(flux.id)
            || host.state().cop_battlefields.active_index() != Some(0)
        {
            return Err("ordinary Memory Flux retry refused".into());
        }
        if !send(&mut host, Command::CloseDialogue)? {
            return Err("retry page did not close".into());
        }
        host.advance(1. / 60.)?;
        let inward = graph
            .typed_edge(&ArenaPassage::HollaToSpire.row())
            .ok_or("unchanged inward edge absent")?;
        if host.pending_exit() != Some(inward) {
            return Err("normal retry passage permit absent".into());
        }
        let destination = {
            let zone = areas.zone(spire.area)?;
            zone.content.authority(&zone.terrain, zone.scene)?
        };
        host.cross_world(
            inward,
            destination,
            SaveStore::new(&root, spire.scene),
            camera,
        )?;
        if host
            .state()
            .player
            .position
            .distance(pz::HOLLA_ADMISSION_ARRIVAL)
            > 0.2
            || !host
                .state()
                .collision
                .can_stand(host.state().player.position, 0.3)
            || !host.state().npc_visible(pz::HOLLA_SPIRE_FOES[0].id)
        {
            return Err("retry did not arrive safely inside actual boss component".into());
        }
        let checkpoint = host.checkpoint();
        host.save(&SaveStore::new(&root, spire.scene), camera)?;
        drop(host);
        drop(entry);
        pair = areas.continued(&root, spire.area)?;
        (host, entry) = pair;
        if host.checkpoint() != checkpoint {
            return Err("normal retry exact cold Continue mismatch".into());
        }
        if host.state().cop.completed() != 2
            || host.state().key_items != starting_keys
            || host.state().wallet != starting_wallet
            || host.state().cop_battlefields.won(0)
        {
            return Err("retry granted a reward".into());
        }
        lines.push(format!("PASS unchanged typed departure, exact field cold Continue, ordinary{walked:.3}m Flux approach/Interact/reentry, actual grounded interior {:?}, visible Wreaker and exact retry cold Continue; no victory or grants",host.state().player.position));
        drop(entry);
        Ok(())
    })();
    for (name, bytes) in originals {
        assert_eq!(
            std::fs::read(source.join(name)).unwrap(),
            bytes,
            "source unchanged"
        );
    }
    match &result {
        Ok(()) => {
            lines[0] = lines[0].replacen("INCOMPLETE", "PASS", 1);
            lines.push(
                "PASS source bytes unchanged; timed failure/retry only, no Wreaker victory".into(),
            );
        }
        Err(error) => lines.push(format!("STOP {error}; no fallback")),
    }
    std::fs::write(&report, lines.join("\n") + "\n").unwrap();
    result.unwrap();
}
