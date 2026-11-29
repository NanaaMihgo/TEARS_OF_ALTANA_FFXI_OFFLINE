//! Private owned-geometry NPC transport transactions. Three arena destinations,
//! not earned leveling or full routes. Never opens ordinary profiles.
#[path = "support/stars_fixture.rs"]
mod fixture;
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    jobs::Job,
    limit_break::stars,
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
fn send(h: &mut Host, command: Command) -> Result<bool, String> {
    h.receive(
        &Request {
            sequence: h.next_sequence(),
            command,
        }
        .encode()?,
    )
}
fn rulu(base: &Path) -> Result<Authority, String> {
    let bundle = asset_cache::bundle::ExplorationBundle::read(&base.join("rulude-raw.bin"))?;
    let area = Arc::new(asset_cache::area::read(&base.join("rulude-limit.area"))?);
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
        .with_maat_transport_content(true)
}
fn arena(base: &Path, job: Job) -> Result<Authority, String> {
    fixture::load(base, base, &base.join("horlais.bin"), job)?
        .0
        .with_maat_transport_content(true)
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err("verify_maat_transport STARS_PREVIEW NEW_PRIVATE_OUTPUT".into());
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
        return Err("Private fixtures belong outside repository".into());
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    for job in [Job::Warrior, Job::Monk, Job::RedMage] {
        let root = out.join(format!("job{}", job as u8));
        std::fs::create_dir(&root).map_err(|e| e.to_string())?;
        let source = SaveStore::new(&root, world_core::limit_break::RULUDE);
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(rulu(base)?, entry.gate(), source.clone());
        entry.enter("MaatTraveler".into())?;
        host.begin_shared_character(&entry)?;
        let mut prepared = arena(base, job)?;
        fixture::prepare(&mut prepared, job)?;
        let mut cp = prepared.checkpoint();
        let area = host.state().area.as_ref().unwrap();
        cp.area_identity = area.identity();
        cp.area_combat = world_core::area_combat::Population::new(area);
        cp.area_motion =
            world_core::area_motion::Motion::from_population(area, &cp.area_combat, None);
        cp.steal_claims = world_core::steal::Claims::new(area);
        cp.position = fixture::approach(
            &rulu(base)?,
            area.actor(world_core::limit_break::MAAT)
                .ok_or("Maat missing")?
                .home,
        )?;
        require(
            cp.special.begin(
                0,
                world_core::special_abilities::Ability::ALL[job as usize - 1],
                job,
                true,
            ),
            "Paid special fixture",
        )?;
        for _ in 0..19 {
            cp.special.tick();
        }
        host.restore(cp.clone())?;
        host.save(&source, camera)?;
        let path = host
            .character_save_path()
            .ok_or("Private journal absent")?
            .to_path_buf();
        let original = std::fs::read(&path).map_err(|e| e.to_string())?;
        let target = stars::world::for_job(job);
        let target_store = SaveStore::new(source.path.parent().unwrap(), target.scene);
        require(
            host.service_travel(arena(base, job)?, target_store.clone(), camera)
                .is_err(),
            "Transport worked without dialogue permit",
        )?;
        require(
            !send(&mut host, Command::MaatTransport)?,
            "Transport worked without Maat dialogue",
        )?;
        require(
            send(&mut host, Command::Interact)?,
            "Native Maat dialogue failed",
        )?;
        require(
            host.state().maat_transport_blocker().is_none(),
            host.state().maat_transport_blocker().unwrap_or(""),
        )?;
        let before = host.checkpoint();
        require(
            send(&mut host, Command::MaatTransport)?,
            "Normal transport intent rejected",
        )?;
        require(
            host.pending_service() == Some(target.scene),
            "Host selected wrong destination",
        )?;
        require(
            host.checkpoint() == before,
            "Transport intent changed resources/progress",
        )?;
        let tick = host.state().clock.ticks();
        host.advance(1.)?;
        require(
            host.state().clock.ticks() == tick,
            "Loading permit advanced clock",
        )?;
        let wrong = if job == Job::Monk {
            Job::RedMage
        } else {
            Job::Monk
        };
        let wrong_store = SaveStore::new(
            source.path.parent().unwrap(),
            stars::world::for_job(wrong).scene,
        );
        require(
            host.service_travel(arena(base, wrong)?, wrong_store, camera)
                .is_err(),
            "Wrong arena accepted",
        )?;
        require(
            host.service_travel(
                arena(base, job)?,
                SaveStore::new(&out.join("another-character"), target.scene),
                camera,
            )
            .is_err(),
            "NPC service accepted another character directory",
        )?;
        require(
            std::fs::read(&path).map_err(|e| e.to_string())? == original,
            "Failed transport changed journal",
        )?;
        host.cancel_exit();
        require(
            host.pending_service().is_none(),
            "Cancelled permit survived",
        )?;
        require(
            host.service_travel(arena(base, job)?, target_store.clone(), camera)
                .is_err(),
            "Cancelled permit was reusable",
        )?;
        require(
            send(&mut host, Command::Interact)?,
            "Maat retry dialogue failed",
        )?;
        require(
            send(&mut host, Command::MaatTransport)?,
            "Maat retry intent failed",
        )?;
        host.service_travel(arena(base, job)?, target_store.clone(), camera)?;
        let arrived = host.checkpoint();
        require(
            arrived.position.distance(target.lobby) < 0.02,
            "Wrong service arrival",
        )?;
        require(
            arrived.inventory == before.inventory
                && arrived.health == before.health
                && arrived.magic == before.magic
                && arrived.special == before.special
                && arrived.career == before.career
                && arrived.stars == before.stars
                && arrived.wallet == before.wallet
                && arrived.progression == before.progression,
            "Maat transport changed paid state/testimony/roster/progression",
        )?;
        require(
            !arrived.stars.inside() && !arrived.career.solo_trial(),
            "Transport prematurely applied solo restrictions",
        )?;
        require(
            host.pending_service().is_none(),
            "Committed permit survived",
        )?;
        require(
            host.service_travel(arena(base, job)?, target_store.clone(), camera)
                .is_err(),
            "Committed NPC permit was replayable",
        )?;
        host.save(&target_store, camera)?;
        let after = host.checkpoint();
        host.load(&target_store)?;
        require(host.checkpoint() == after, "Arrival restart changed state")?;
        println!("PASS {:?}: native Maat permit -> assigned lobby, cancellation/wrong-arena rollback, loading freeze, testimony/paid resources retained, no premature solo restrictions, arrival save/load",job);
    }
    println!("PASS three native transport destinations; private advanced fixtures, not full walks or earned trial acceptance");
    Ok(())
}
