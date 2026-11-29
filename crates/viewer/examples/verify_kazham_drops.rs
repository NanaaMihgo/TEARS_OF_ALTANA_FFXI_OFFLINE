//! Private one-victory-per-source correctness checks in actual cached camps.
//! Near-defeat/impact-roll fixtures; not earned farming or a route/balance test.
#[path = "support/stars_fixture.rs"]
mod fixture;
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    inventory::Item,
    jobs::Job,
};
fn send(a: &mut Authority, c: Command) -> Result<bool, String> {
    a.receive(
        &Request {
            sequence: a.next_sequence(),
            command: c,
        }
        .encode()?,
    )
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err("verify_kazham_drops FOUNTAIN_PACKAGE KAZHAM_STAGE".into());
    }
    let base = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let stage = Path::new(&args[1])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let catalog =
        std::fs::read_to_string(stage.join("world-kazham.areas")).map_err(|e| e.to_string())?;
    let mut areas = Vec::new();
    for row in catalog
        .lines()
        .skip(1)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let f = row.split('\t').collect::<Vec<_>>();
        if f.len() != 8 {
            return Err("Invalid private catalog".into());
        }
        let area = asset_cache::area::read(&stage.join(f[2]))?;
        areas.push(area);
    }
    world_core::kazham::validate_acquisition(&areas)?;
    for (ordinal, id, key) in [
        (141, 0x0108d071, Item::GhelsbaChestKey),
        (143, 0x0108f134, Item::PalboroughChestKey),
        (145, 0x01091191, Item::GiddeusChestKey),
    ] {
        let mut chosen = None;
        for row in catalog
            .lines()
            .skip(1)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let f = row.split('\t').collect::<Vec<_>>();
            let area = asset_cache::area::read(&stage.join(f[2]))?;
            if area.binding().area_ordinal == ordinal {
                chosen = Some((stage.join(f[1]), area));
                break;
            }
        }
        let (file, area) = chosen.ok_or("Missing key source")?;
        let b = asset_cache::bundle::ExplorationBundle::read(&file)?;
        let w = world_core::collision::CollisionWorld::new(
            b.terrain
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
        );
        let mut a = Authority::new_area(w, glam::Vec2::ZERO, b.zone, Arc::new(area))?
            .with_clouds_content(true)?
            .with_control_content(true)?
            .with_royal_content(true)?
            .with_stars_content(true)?
            .with_steal_content(true)?
            .with_special_content(true)?
            .with_kazham_content(true)?;
        let (mut advanced, _) =
            fixture::load(&base, &base, &base.join("horlais.bin"), Job::Warrior)?;
        fixture::prepare(&mut advanced, Job::Warrior)?;
        let mut cp = advanced.checkpoint();
        let local = a.checkpoint();
        cp.area_identity = local.area_identity;
        cp.area_combat = local.area_combat;
        cp.area_motion = local.area_motion;
        cp.area_objective = local.area_objective;
        cp.area_loot = local.area_loot;
        cp.area_shop = local.area_shop;
        cp.loot = local.loot;
        cp.steal_claims = world_core::steal::Claims::new(a.state().area.as_ref().unwrap());
        {
            let cp = cp.data_mut();
            cp.kazham.adopt(cp.career, true)
        }?;
        if !cp.inventory.add(Item::OnionSword, 1)
            || !{
                let cp = cp.data_mut();
                cp.inventory.equip(Some(Item::OnionSword), cp.career)
            }
        {
            return Err("Private weapon fixture".into());
        }
        let target = a
            .state()
            .area
            .as_ref()
            .unwrap()
            .actor(id)
            .ok_or("Actual key actor absent")?
            .home;
        cp.position = fixture::approach(&a, target)?;
        cp.health.hp = world_core::resources::caps(cp.career).hp;
        a.restore(cp.clone())?;
        if !send(&mut a, Command::SelectTarget(Some(id)))? || !send(&mut a, Command::Engage)? {
            return Err("Actual key camp target/engage failed".into());
        }
        let mut cp = a.checkpoint();
        cp.practice.as_mut().ok_or("Missing actual round")?.enemy_hp = 1;
        a.restore(cp.clone())?;
        if !send(&mut a, Command::SelectTarget(Some(id)))?
            || !send(&mut a, Command::SetAutoAttack(true))?
        {
            return Err("Reacquire actual target after private checkpoint restore".into());
        }
        for _ in 0..1200 {
            if a.state()
                .practice
                .is_some_and(|r| r.player_swing == Some(14))
            {
                let mut cp = a.checkpoint();
                let wins = cp.progression.wins + 1;
                let impact = (1u64..10000)
                    .find(|t| {
                        ((t.wrapping_mul(0x9e3779b97f4a7c15)
                            ^ u64::from(wins).rotate_left(23)
                            ^ u64::from(id))
                            % 100)
                            < 25
                    })
                    .ok_or("Private successful drop-roll fixture")?;
                cp.clock = world_core::clock::WorldClock::decode(impact - 1)
                    .ok_or("Private impact clock")?;
                a.restore(cp.clone())?;
            }
            a.advance(1. / 60.)?;
            if a.state().practice.is_some_and(|r| !r.active()) {
                break;
            }
            if a.state().auto_attack.is_none() {
                send(&mut a, Command::SelectTarget(Some(id)))?;
                send(&mut a, Command::SetAutoAttack(true))?;
            }
        }
        if a.state().inventory.count(key) != 1
            || a.state().kazham.pending_count() != 0
            || a.state().progression.wins != 1
        {
            return Err(format!(
                "Actual key victory did not produce one attributed key: area{ordinal} {:?}",
                a.state().practice
            ));
        }
        let claimed = a.checkpoint();
        a.restore(claimed.clone())?;
        for _ in 0..30 {
            a.advance(1. / 60.)?;
        }
        if a.state().inventory.count(key) != 1 || a.state().progression.wins != 1 {
            return Err("Repeated victory/restore duplicated key credit".into());
        }
        println!("PASS actual owned camp area{ordinal} actor{id:08x}: normal target/engage, one attributed victory/key, restore/no repeat. Private near-defeat/successful-roll fixture.");
    }
    Ok(())
}
