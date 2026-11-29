//! Private owned-world timed item and living return transactions. No ordinary
//! profiles or automated earning/grinding. Source/time and costs are explicit.
#[path = "support/stars_fixture.rs"]
mod fixture;
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    inventory::Item,
    jobs::Job,
};
use world_host::{
    identity::CharacterEntry,
    save::{Camera, SaveStore},
    Host,
};
fn require(ok: bool, why: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(why.into())
    }
}
fn send(h: &mut Host, c: Command) -> Result<bool, String> {
    h.receive(
        &Request {
            sequence: h.next_sequence(),
            command: c,
        }
        .encode()?,
    )
}
fn world(base: &Path, town: bool) -> Result<Authority, String> {
    let bundle = asset_cache::bundle::ExplorationBundle::read(&base.join(if town {
        "sandoria.bin"
    } else {
        "ronfaure.bin"
    }))?;
    let area = Arc::new(asset_cache::area::read(&base.join(if town {
        "southern-sandoria-clouds.area"
    } else {
        "ronfaure-mission1.area"
    }))?);
    let collision = world_core::collision::CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    Authority::new_area(collision, glam::Vec2::ZERO, bundle.zone, area)?
        .with_character_storage()?
        .with_clouds_content(true)?
        .with_control_content(true)?
        .with_royal_content(true)?
        .with_stars_content(true)?
        .with_steal_content(true)?
        .with_special_content(true)?
        .with_item_use_content(true)
}
fn advance(h: &mut Host, n: usize) -> Result<(), String> {
    for _ in 0..n {
        h.advance(1. / 60.)?;
    }
    Ok(())
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err("verify_item_use STARS_PREVIEW NEW_PRIVATE_OUTPUT".into());
    }
    let (base, out) = (Path::new(&args[0]), Path::new(&args[1]));
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if out
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?
        .starts_with(repo)
    {
        return Err("Keep private profiles outside repository".into());
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    let a = world(base, false)?;
    let source = SaveStore::new(out, a.state().area.as_ref().unwrap().binding().scene);
    let mut entry = CharacterEntry::load(out);
    let mut host = Host::new(a, entry.gate(), source.clone());
    entry.enter("WarpTraveler".into())?;
    host.begin_shared_character(&entry)?;
    let (mut advanced, _) = fixture::load(base, base, &base.join("horlais.bin"), Job::RedMage)?;
    fixture::prepare(&mut advanced, Job::RedMage)?;
    let mut cp = advanced.checkpoint();
    let area = host.state().area.as_ref().unwrap();
    cp.area_identity = area.identity();
    cp.area_combat = world_core::area_combat::Population::new(area);
    cp.area_motion = world_core::area_motion::Motion::from_population(area, &cp.area_combat, None);
    cp.steal_claims = world_core::steal::Claims::new(area);
    cp.position = host.state().spawn;
    {
        let cp = cp.data_mut();
        cp.item_use.adopt(cp.career, true)
    }?;
    require(
        cp.inventory.add(Item::InstantWarp, 1),
        "Private scroll fixture",
    )?;
    require(
        cp.special.begin(
            0,
            world_core::special_abilities::Ability::Chainspell,
            Job::RedMage,
            true,
        ),
        "Paid SP fixture",
    )?;
    host.restore(cp.clone())?;
    require(
        send(&mut host, Command::UseInstantWarp)?,
        "Normal item activation failed",
    )?;
    advance(&mut host, 239)?;
    require(
        host.state().item_use.remaining() == 361,
        "Item timing is not600ticks",
    )?;
    require(
        !send(
            &mut host,
            Command::DiscardItem {
                item: Item::InstantWarp,
                count: 1,
                expected: 1,
            },
        )?,
        "Reserved scroll was discarded",
    )?;
    require(send(&mut host, Command::TogglePause)?, "Pause failed")?;
    let paused = host.checkpoint();
    advance(&mut host, 60)?;
    require(
        host.checkpoint() == paused,
        "Paused item activation advanced",
    )?;
    send(
        &mut host,
        Command::Input {
            movement: glam::Vec2::X,
            yaw: 0.,
        },
    )?;
    require(
        host.checkpoint() == paused,
        "Paused input changed saved gameplay state",
    )?;
    require(
        host.state().item_use.remaining() == 361,
        "Rejected paused movement cancelled item",
    )?;
    require(send(&mut host, Command::TogglePause)?, "Unpause failed")?;
    host.save(&source, camera)?;
    let saved = host.checkpoint();
    drop(host);
    let mut entry = CharacterEntry::load(out);
    let mut host = Host::new(world(base, false)?, entry.gate(), source.clone());
    host.continue_character(&mut entry)?;
    require(
        host.checkpoint() == saved,
        "save73/journal59 restart changed channel or costs",
    )?;
    require(
        send(
            &mut host,
            Command::Input {
                movement: glam::Vec2::X,
                yaw: 0.,
            },
        )?,
        "Movement input rejected",
    )?;
    require(
        !host.state().item_use.busy() && host.state().inventory.count(Item::InstantWarp) == 1,
        "Movement cancellation spent the scroll",
    )?;
    require(
        send(
            &mut host,
            Command::Input {
                movement: glam::Vec2::ZERO,
                yaw: 0.,
            },
        )?,
        "Stop input rejected",
    )?;
    advance(&mut host, 2)?;
    require(
        send(&mut host, Command::UseInstantWarp)?,
        "Retry activation failed",
    )?;
    advance(&mut host, 600)?;
    require(
        host.pending_service() == Some(world_host::home_point::SOUTHERN_SAN_DORIA),
        "Completed item lacks host home permit",
    )?;
    let ready = host.checkpoint();
    let target = SaveStore::new(out, world_host::home_point::SOUTHERN_SAN_DORIA);
    let path = host
        .character_save_path()
        .ok_or("No private journal")?
        .to_path_buf();
    let original = std::fs::read(&path).map_err(|e| e.to_string())?;
    require(
        host.service_travel(world(base, false)?, source.clone(), camera)
            .is_err(),
        "Item Warp accepted arbitrary area",
    )?;
    require(
        host.service_travel(
            world(base, true)?,
            SaveStore::new(&out.join("another-character"), target.zone),
            camera,
        )
        .is_err(),
        "Item Warp accepted another directory",
    )?;
    require(
        std::fs::read(&path).map_err(|e| e.to_string())? == original,
        "Failed item arrival changed journal",
    )?;
    require(
        host.checkpoint() == ready,
        "Failed item arrival changed live costs",
    )?;
    host.save(&source, camera)?;
    drop(host);
    let mut entry = CharacterEntry::load(out);
    let mut host = Host::new(world(base, false)?, entry.gate(), source.clone());
    host.continue_character(&mut entry)?;
    require(
        host.state().item_use.ready() == ready.item_use.ready(),
        "Ready nonce lost on restart",
    )?;
    host.advance(0.)?;
    let before = host.checkpoint();
    // Hold the actual private journal advisory lock in a separate process.
    // Failure must leave the paid candidate uncommitted and the live nonce ready.
    let mut locker = std::process::Command::new("python3")
        .args(["-c", "import fcntl,sys; f=open(sys.argv[1], 'a+'); fcntl.flock(f, fcntl.LOCK_EX|fcntl.LOCK_NB); print('locked', flush=True); sys.stdin.read(1)"])
        .arg(path.with_extension("journeys.lock"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn().map_err(|e| e.to_string())?;
    let mut line = String::new();
    use std::io::BufRead;
    std::io::BufReader::new(locker.stdout.take().ok_or("Lock output")?)
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    if line.trim() != "locked" {
        drop(locker.stdin.take());
        let _ = locker.wait();
        return Err("Private lock holder did not become ready".into());
    }
    let disk_before = std::fs::read(&path).map_err(|e| e.to_string())?;
    let rejected = host.service_travel(world(base, true)?, target.clone(), camera);
    drop(locker.stdin.take());
    require(
        locker.wait().map_err(|e| e.to_string())?.success(),
        "Lock holder failed",
    )?;
    require(
        rejected.is_err_and(|e| e.contains("busy")),
        "Busy journal accepted Warp commit",
    )?;
    require(
        host.checkpoint() == before,
        "Failed commit spent live scroll/resources",
    )?;
    require(
        std::fs::read(&path).map_err(|e| e.to_string())? == disk_before,
        "Failed commit changed journal",
    )?;
    host.service_travel(world(base, true)?, target.clone(), camera)?;
    let arrived = host.checkpoint();
    require(
        arrived.inventory.count(Item::InstantWarp) == 0 && !arrived.item_use.busy(),
        "Warp did not spend exactly one scroll",
    )?;
    require(
        arrived.position.to_array() == world_host::home_point::POSITION,
        "Wrong checked home arrival",
    )?;
    require(
        arrived.health == before.health
            && arrived.magic == before.magic
            && arrived.special == before.special
            && arrived.career == before.career
            && arrived.progression == before.progression
            && arrived.wallet == before.wallet,
        "Living Warp refilled/reset paid state or granted progression",
    )?;
    require(
        host.service_travel(world(base, true)?, target.clone(), camera)
            .is_err(),
        "Consumed warp permit replayed",
    )?;
    host.save(&target, camera)?;
    let saved = host.checkpoint();
    host.load(&target)?;
    require(
        host.checkpoint() == saved,
        "Home restart changed paid state",
    )?;
    let mut next = host.checkpoint();
    require(
        next.inventory.add(Item::InstantWarp, 1),
        "Private same-area scroll fixture",
    )?;
    host.restore(next.clone())?;
    require(
        send(&mut host, Command::UseInstantWarp)?,
        "Same-town activation failed",
    )?;
    advance(&mut host, 600)?;
    host.service_travel(world(base, true)?, target, camera)?;
    require(
        host.state().inventory.count(Item::InstantWarp) == 0,
        "Same-area Warp duplicated scroll",
    )?;

    // A bounded ordinary encounter continues while the item is read; no grind.
    host.travel(world(base, false)?, source.clone(), camera)?;
    let actor = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == 0x01064006)
        .ok_or("Native rabbit missing")?
        .position;
    let mut cp = host.checkpoint();
    cp.health.hp = 100;
    let probe = world(base, false)?;
    cp.position = fixture::approach(&probe, actor)?;
    require(
        cp.inventory.add(Item::InstantWarp, 1),
        "Private combat scroll fixture",
    )?;
    host.restore(cp.clone())?;
    require(
        send(&mut host, Command::SelectTarget(Some(0x01064006)))?,
        "Combat target failed",
    )?;
    require(send(&mut host, Command::Engage)?, "Native encounter failed")?;
    require(
        send(&mut host, Command::SetAutoAttack(false))?,
        "Auto-attack stop failed",
    )?;
    require(
        send(&mut host, Command::UseInstantWarp)?,
        "Item was incorrectly blocked during ordinary combat",
    )?;
    advance(&mut host, 600)?;
    require(
        host.state().practice.is_some_and(|r| r.active()),
        "Combat was stopped before item completion",
    )?;
    let before = host.checkpoint();
    host.service_travel(
        world(base, true)?,
        SaveStore::new(out, world_host::home_point::SOUTHERN_SAN_DORIA),
        camera,
    )?;
    require(
        host.state().health == before.health
            && host.state().magic == before.magic
            && host.state().special == before.special,
        "Combat Warp refilled/reset paid resources",
    )?;
    require(
        host.state().progression == before.progression,
        "Combat Warp granted a victory",
    )?;

    // Prepare and leave a real solo room through the timed item, preserving the
    // paid testimony and recording withdrawal rather than a concession.
    let (mut trial, _) = fixture::load(base, base, &base.join("horlais.bin"), Job::RedMage)?;
    trial = trial.with_item_use_content(true)?;
    let layout = world_core::limit_break::stars::world::for_job(Job::RedMage);
    let approach = fixture::approach(&trial, layout.circle_home)?;
    let arena_store = SaveStore::new(out, layout.scene);
    host.travel(trial, arena_store, camera)?;
    let mut cp = host.checkpoint();
    cp.position = approach;
    require(
        cp.inventory.add(Item::InstantWarp, 1),
        "Private solo scroll fixture",
    )?;
    host.restore(cp.clone())?;
    require(
        send(&mut host, Command::Interact)?,
        "Solo circle dialogue failed",
    )?;
    require(
        send(&mut host, Command::UseStarsCircle)?,
        "Solo circle admission failed",
    )?;
    require(
        host.state().stars.inside() && host.state().career.solo_trial(),
        "Missing solo context",
    )?;
    require(
        send(&mut host, Command::UseInstantWarp)?,
        "Solo item activation failed",
    )?;
    advance(&mut host, 600)?;
    let before = host.checkpoint();
    host.service_travel(
        world(base, true)?,
        SaveStore::new(out, world_host::home_point::SOUTHERN_SAN_DORIA),
        camera,
    )?;
    require(
        !host.state().stars.inside() && !host.state().career.solo_trial(),
        "Warp left solo restrictions enabled",
    )?;
    require(
        host.state().stars.reason() == world_core::limit_break::stars::Reason::Withdraw,
        "Warp granted or lost the wrong trial outcome",
    )?;
    require(
        host.state().inventory.count(Item::RedMageTestimony) == 0
            && host.state().inventory.count(Item::InstantWarp) == 0,
        "Solo Warp refunded a testimony or duplicated payment",
    )?;
    require(
        host.state().health == before.health
            && host.state().magic == before.magic
            && host.state().special == before.special,
        "Solo Warp refilled/reset resources",
    )?;
    for member in world_core::party::Member::ALL {
        let a = before.party_battle.actor(member);
        let b = host.state().party_battle.actor(member);
        require(
            (a.hp, a.mp, a.tp) == (b.hp, b.mp, b.tp),
            "Solo Warp refilled companion resources",
        )?;
    }
    println!("PASS owned field, town, combat and solo-trial item Warp:600ticks, pause/cancel, charging/ready save73+journal59 restart, reserved-item guard, wrong destination/directory and busy-commit rollback, single payment, retained player/companion resources, no progression grant or permit replay; private fixture {}",out.display());
    Ok(())
}
