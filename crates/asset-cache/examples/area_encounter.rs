//! Headless integration evidence on private terrain/populations, not a renderer.
//! Uses authored encounter statistics; no source installation is read.
use asset_cache::{area, bundle::ExplorationBundle};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::{path::Path, sync::Arc};
use world_core::{
    area::{Definition, Role},
    authority::{Authority, Command, Request},
    collision::CollisionWorld,
    jobs::{Career, Job},
    practice::{Opponent, Outcome},
};
use world_host::{
    save::{Camera, SaveStore},
    Host,
};

fn authority(bundle: &ExplorationBundle, definition: Arc<Definition>) -> Result<Authority, String> {
    let bounds = bundle.terrain.bounds().ok_or("Empty terrain")?;
    let center = (Vec3::from(bounds.min) + Vec3::from(bounds.max)) * 0.5;
    let world = CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    Authority::new_area(world, center.xz(), bundle.zone, definition)
}
fn send(host: &mut Host, command: Command) -> Result<(), String> {
    if !host.receive(
        &Request {
            sequence: host.next_sequence(),
            command,
        }
        .encode()?,
    )? {
        return Err(format!("Rejected integration intent {command:?}"));
    }
    Ok(())
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 3 {
        return Err(
            "area_encounter <scene.bin> <area> <exclusive-private-output-directory>".into(),
        );
    }
    let bundle = ExplorationBundle::read(Path::new(&args[0]))?;
    let definition = Arc::new(area::read(Path::new(&args[1]))?);
    let mut host = Host::diagnostic(authority(&bundle, definition.clone())?);
    let directory = Path::new(&args[2]);
    let parent = directory
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(repo)
        || parent
            .ancestors()
            .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
        || std::env::var_os("FFXI_DATA_DIR")
            .and_then(|p| std::fs::canonicalize(p).ok())
            .is_some_and(|p| parent.starts_with(p))
    {
        return Err(
            "Integration output must be outside the repository and owned installation.".into(),
        );
    }
    std::fs::create_dir(directory).map_err(|e| format!("Exclusive integration directory: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| e.to_string())?;
    }
    let store = SaveStore::new(directory, bundle.zone);
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    let mut initial = host.checkpoint();
    initial.career = Career::start_timed(Job::Warrior)?;
    initial.magic.mana = world_core::resources::caps(initial.career).mp;
    if !initial
        .inventory
        .add(world_core::equipment::starter(Job::Warrior), 1)
        || !{
            let initial = initial.data_mut();
            initial.inventory.equip(
                Some(world_core::equipment::starter(Job::Warrior)),
                initial.career,
            )
        }
    {
        return Err("Cannot prepare the integration character's real starting weapon".into());
    }
    host.restore(initial.clone())?;
    let mut fought = 0;
    for actor in definition
        .actors()
        .iter()
        .filter(|a| a.role == Role::Hostile)
    {
        let mut ready = host.checkpoint();
        ready.health.hp = world_core::resources::caps(ready.career).hp;
        ready.practice = None;
        // Only this trusted tool selects a fixture pose; gameplay still uses normal intents.
        let mut placed = false;
        for offset in [Vec2::Y, Vec2::X, Vec2::NEG_Y, Vec2::NEG_X] {
            let xz = actor.home.xz() + offset * 1.2;
            if let Some(ground) = host.state().collision.ground(xz, actor.home.y + 0.6) {
                ready.position = Vec3::new(xz.x, ground.height, xz.y);
                if host.restore(ready.clone()).is_ok() {
                    placed = true;
                    break;
                }
            }
        }
        if !placed {
            return Err(format!(
                "No supported clear fixture pose for actor {:08x}",
                actor.id
            ));
        }
        send(&mut host, Command::SelectTarget(Some(actor.id)))?;
        send(&mut host, Command::Engage)?;
        for _ in 0..15 {
            host.advance(1. / 60.)?;
        }
        let hit = host.checkpoint();
        let round = hit.practice.ok_or("No actual encounter")?;
        if round.opponent != Opponent::Area(actor.id)
            || round.enemy_hp >= world_core::area_combat::HP
            || !round.active()
        {
            return Err("Actual-ID first melee impact missing".into());
        }
        host.save(&store, camera)?;
        std::fs::copy(
            &store.path,
            directory.join(format!("actor-{:08x}-midfight.save", actor.id)),
        )
        .map_err(|e| e.to_string())?;
        let saved = store.read()?;
        let mut resumed = Host::diagnostic(authority(&bundle, definition.clone())?);
        resumed.load(&store)?;
        if resumed.checkpoint() != hit
            || resumed.state().auto_attack.is_some()
            || store.read()? != saved
        {
            return Err("Mid-fight disk restart changed state or published input".into());
        }
        send(&mut resumed, Command::SelectTarget(Some(actor.id)))?;
        send(&mut resumed, Command::Engage)?;
        for _ in 0..1200 {
            if resumed.state().practice.is_some_and(|r| !r.active()) {
                break;
            }
            resumed.advance(1. / 60.)?;
        }
        let won = resumed.checkpoint();
        let rules = world_core::job_content::rules_for(won.career)?;
        if won.practice.is_none_or(|r| r.outcome != Outcome::Won)
            || won.progression.wins != hit.progression.wins + 1
            || won.career.progress(Job::Warrior, rules)?.total_xp
                != hit.career.progress(Job::Warrior, rules)?.total_xp + world_core::area_combat::XP
            || resumed.state().npc_visible(actor.id)
            || resumed.state().rival.is_some()
        {
            return Err("Actual-ID terminal reward/lifecycle mismatch".into());
        }
        resumed.save(&store, camera)?;
        std::fs::copy(
            &store.path,
            directory.join(format!("actor-{:08x}-won.save", actor.id)),
        )
        .map_err(|e| e.to_string())?;
        let mut fresh = Host::diagnostic(authority(&bundle, definition.clone())?);
        fresh.load(&store)?;
        if fresh.checkpoint() != won {
            return Err("Victory disk restart changed state".into());
        }
        for _ in 0..100 {
            fresh.advance(1. / 60.)?;
        }
        if fresh.state().progression != won.progression || fresh.state().career != won.career {
            return Err("Victory replayed rewards after disk restart".into());
        }
        println!("PASS id={:#010x} name={:?} midfight_hp={} hp_cap={} first_restart_exact=true victory_restart_exact=true reward_xp={} replay_reward=false remaining={} save_bytes={}", actor.id, actor.name, round.enemy_hp, world_core::area_combat::HP, world_core::area_combat::XP, fresh.state().area_combat.remaining(actor.id).unwrap(), std::fs::metadata(&store.path).map_err(|e| e.to_string())?.len());
        host = fresh;
        fought += 1;
    }
    if fought == 0 {
        return Err("No selected hostiles to exercise".into());
    }
    println!("PASS scene={:016x} population={:016x} authored_policy={:016x} actual_encounters={} source_reads=false; stationary authored encounters, no drops/objectives/model mapping or renderer acceptance claimed", bundle.zone, definition.identity(), world_core::area_combat::identity(), fought);
    Ok(())
}
