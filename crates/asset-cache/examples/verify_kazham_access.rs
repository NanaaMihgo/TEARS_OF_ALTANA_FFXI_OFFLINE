//! Private actual-cache creation/CLI-upgrade/pass/voyage check. Materials/gil
//! are private fixtures, not proof of earned farming, walking or economy.
use std::{
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};
use world_core::{
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    inventory::Item,
    jobs::Job,
    kazham::{Route, FLIGHT, KEYS},
};
use world_host::{
    identity::{Appearance, CharacterEntry},
    save::{Camera, SaveStore},
    Host,
};
fn require(b: bool, s: &str) -> Result<(), String> {
    if b {
        Ok(())
    } else {
        Err(s.into())
    }
}
fn rows(catalog: &Path) -> Result<Vec<Vec<String>>, String> {
    let mut s = String::new();
    std::fs::File::open(catalog)
        .map_err(|e| e.to_string())?
        .take(1_048_577)
        .read_to_string(&mut s)
        .map_err(|e| e.to_string())?;
    if s.len() > 1_048_576 || s.lines().next() != Some("FFXI_AREAS_V1") {
        return Err("Invalid bounded private catalog".into());
    }
    let parent = catalog.parent().ok_or("Catalog parent")?;
    s.lines()
        .skip(1)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let f = l.split('\t').collect::<Vec<_>>();
            if f.len() != 8 {
                return Err("Invalid private catalog columns".into());
            }
            let mut r = vec![f[0].to_owned()];
            for p in &f[1..] {
                r.push(if *p == "-" {
                    "-".into()
                } else {
                    parent.join(p).to_str().ok_or("UTF8 path")?.to_owned()
                });
            }
            Ok(r)
        })
        .collect()
}
fn world(catalog: &Path, ordinal: u16, kazham: bool) -> Result<Authority, String> {
    for f in rows(catalog)? {
        let area = asset_cache::area::read(Path::new(&f[2]))?;
        if area.binding().area_ordinal != ordinal {
            continue;
        }
        let b = asset_cache::bundle::ExplorationBundle::read(Path::new(&f[1]))?;
        let w = CollisionWorld::new(
            b.terrain
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
        );
        let a = Authority::new_area(w, glam::Vec2::ZERO, b.zone, Arc::new(area))?
            .with_clouds_content(true)?
            .with_control_content(true)?
            .with_royal_content(true)?
            .with_stars_content(true)?
            .with_steal_content(true)?
            .with_special_content(true)?
            .with_item_use_content(true)?
            .with_rank_seven_content(true)?
            .with_additional_content(true)?
            .with_medicine_content(true)?
            .with_fountain_content(true)?
            .with_kazham_content(kazham)?;
        return Ok(a);
    }
    Err(format!("Missing private fixture area{ordinal}"))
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
fn camera() -> Camera {
    Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn main() -> Result<(), String> {
    let a = std::env::args().skip(1).collect::<Vec<_>>();
    if a.len() != 5 {
        return Err("verify_kazham_access BEFORE_CATALOG AFTER_CATALOG CONNECTIONS UPGRADE_BINARY NEW_PRIVATE_ROOT".into());
    }
    let before = Path::new(&a[0]).canonicalize().map_err(|e| e.to_string())?;
    let after = Path::new(&a[1]).canonicalize().map_err(|e| e.to_string())?;
    let connections = Path::new(&a[2]).canonicalize().map_err(|e| e.to_string())?;
    let binary = Path::new(&a[3]).canonicalize().map_err(|e| e.to_string())?;
    let out = PathBuf::from(&a[4]);
    let parent = out
        .parent()
        .ok_or("Private output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if (!parent.starts_with("/tmp") && !parent.starts_with(repo.join("target")))
        || !binary.starts_with(repo.join("target"))
        || out.exists()
    {
        return Err("Use NEW private output and explicit external target upgrade binary".into());
    }
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let name = "KazhamNative";
    let scene = Route::ToKazham.source_scene();
    let mut entry = CharacterEntry::load(&out);
    let store = SaveStore::new(&out, scene);
    let mut host = Host::new(world(&before, 246, false)?, entry.gate(), store.clone());
    entry.enter_with_starting_job(name.into(), Appearance::Default, Some(Job::WhiteMage))?;
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))?;
    require(
        host.state().stars.enabled() && host.state().item_use.enabled(),
        "Full checkpoint fresh initialization",
    )?;
    let mut cp = host.checkpoint();
    cp.health.hp = 17;
    cp.magic.mana = 5;
    let mut money = cp.wallet.prepare().encode();
    money[16..20].copy_from_slice(&501u32.to_le_bytes());
    cp.wallet = world_core::currency::Wallet::decode(&money)?; // explicit private economy fixture
    host.restore(cp.clone())?;
    host.save(&store, camera())?;
    for ordinal in [143, 145, 246] {
        let target = world(&before, ordinal, false)?;
        let scene = target.state().area.as_ref().unwrap().binding().scene;
        host.travel(target, SaveStore::new(&out, scene), camera())?;
    }
    let profile = entry
        .view()
        .profile
        .as_ref()
        .ok_or("Private profile")?
        .clone();
    let disk = world_host::journal::Store::new(&out, &profile)?;
    let old = disk.load()?.ok_or("Private journal missing")?;
    require(old.world_count() == 3, "Three real predecessor visits")?;
    let original = std::fs::read(disk.path()).map_err(|e| e.to_string())?;
    require(
        original[8..12] == 65u32.to_le_bytes(),
        "Published predecessor journal65",
    )?;
    drop(host);
    drop(entry);
    let upgrade = || -> Result<(), String> {
        let r = std::process::Command::new(&binary)
            .args([
                out.as_os_str(),
                std::ffi::OsStr::new(name),
                before.as_os_str(),
                after.as_os_str(),
                connections.as_os_str(),
            ])
            .output()
            .map_err(|e| e.to_string())?;
        print!("{}", String::from_utf8_lossy(&r.stdout));
        if !r.status.success() {
            return Err(format!(
                "Upgrade failed: {}",
                String::from_utf8_lossy(&r.stderr)
            ));
        }
        Ok(())
    };
    upgrade()?;
    let next = disk.load()?.ok_or("Migrated journal missing")?;
    require(
        next.revision() == old.revision() + 1 && next.world_count() == 3,
        "Single migration revision preserves visits",
    )?;
    for current in next.visited_worlds() {
        let prior = old
            .visited_worlds()
            .find(|r| r.zone == current.zone)
            .ok_or("Lost predecessor visit")?;
        require(
            current.kazham.enabled()
                && !current.kazham.accepted()
                && !current.kazham.has_pass()
                && current.kazham.pending_count() == 0,
            "No migration pass/material grant",
        )?;
        let mut same = current.clone();
        same.area_identity = prior.area_identity;
        same.area_combat = prior.area_combat;
        same.area_motion = prior.area_motion;
        same.steal_claims = prior.steal_claims;
        same.kazham = prior.kazham;
        require(
            same == prior,
            "Migration changed resources, timers or progress",
        )?;
        for f in rows(&before)? {
            let area = asset_cache::area::read(Path::new(&f[2]))?;
            if area.binding().scene != current.zone {
                continue;
            }
            for actor in area.actors() {
                require(
                    current.area_combat.remaining(actor.id)
                        == prior.area_combat.remaining(actor.id)
                        && current.area_motion.pose(actor.id) == prior.area_motion.pose(actor.id),
                    "Historical actor state changed",
                )?;
            }
        }
    }
    let backup = disk.path().with_extension(format!(
        "journeys.before-migration-r{}-{:016x}.bak",
        old.revision(),
        world_host::save::fingerprint(&original)
    ));
    require(
        std::fs::read(backup).map_err(|e| e.to_string())? == original,
        "Exact predecessor backup",
    )?;
    let upgraded = std::fs::read(disk.path()).map_err(|e| e.to_string())?;
    upgrade()?;
    require(
        std::fs::read(disk.path()).map_err(|e| e.to_string())? == upgraded,
        "Repeat upgrade changed bytes",
    )?;
    let mut entry = CharacterEntry::load(&out);
    let mut host = Host::new(world(&after, 246, true)?, entry.gate(), store.clone());
    host.continue_character(&mut entry)?;
    let (p, heading, _) = Host::airship_arrival_hint(&world(&after, 246, true)?, Route::ToJeuno)?;
    let mut cp = host.checkpoint();
    cp.position = p;
    cp.motion = Default::default();
    cp.heading = heading;
    // Only this private fixture supplies materials. Earned key farming remains
    // manual; actual-source hostile/drop correctness is a separate check.
    for key in KEYS {
        require(cp.inventory.add(key, 1), "Private key fixture capacity")?;
    }
    cp.clock = world_core::clock::WorldClock::decode(u64::from(Route::ToKazham.departure()) - 1)
        .ok_or("Private clock")?;
    host.restore(cp.clone())?;
    require(
        send(&mut host, Command::Interact)?,
        "Actual Guddal approach/dialogue",
    )?;
    require(
        send(&mut host, Command::AcceptKazhamPass)?,
        "Actual pass request",
    )?;
    require(
        send(&mut host, Command::TradeKazhamKeys)?,
        "Actual atomic key trade",
    )?;
    require(
        KEYS.into_iter()
            .all(|k| host.state().inventory.count(k) == 0)
            && host.state().wallet.gil() == 501,
        "Trade cost/no gil grant",
    )?;
    require(
        send(&mut host, Command::BoardKazhamAirship)?,
        "Actual voyage booking",
    )?;
    require(
        host.state().kazham.remaining() == 1,
        "Reference departure wait",
    )?;
    host.advance(1. / 60.)?;
    require(
        host.state().kazham.remaining() == FLIGHT,
        "Reference full flight",
    )?;
    for _ in 0..144 {
        host.advance(1. / 60.)?;
    }
    require(
        host.state().kazham.remaining() == FLIGHT - 144,
        "One Vana minute consumes144ticks",
    )?;
    host.save(&store, camera())?;
    let saved = host.checkpoint();
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&out);
    let mut host = Host::new(world(&after, 246, true)?, entry.gate(), store);
    host.continue_character(&mut entry)?;
    require(host.checkpoint() == saved, "Midflight Continue differs")?;
    for _ in 0..FLIGHT - 144 {
        host.advance(1. / 60.)?;
    }
    require(
        host.pending_service() == Some(Route::ToKazham.destination_scene()),
        "Completed timed route permit",
    )?;
    let paid_before = host.checkpoint();
    let target = SaveStore::new(&out, Route::ToKazham.destination_scene());
    host.service_travel(world(&after, 250, true)?, target.clone(), camera())?;
    require(
        host.state().wallet.gil() == 301
            && host.state().kazham.has_pass()
            && !host.state().kazham.busy(),
        "Single arrival fare/permanent pass",
    )?;
    require(
        host.state().health == paid_before.health
            && host.state().magic == paid_before.magic
            && host.state().career == paid_before.career
            && host.state().inventory == paid_before.inventory,
        "Arrival refilled resources or changed earnings",
    )?;
    require(
        !KEYS
            .into_iter()
            .any(|k| host.state().inventory.count(k) > 0)
            && host.state().inventory.count(Item::EchoDrops) == 0,
        "No new arrival supplies",
    )?;
    let arrival = host.checkpoint();
    require(
        host.service_travel(world(&after, 250, true)?, target, camera())
            .is_err(),
        "Reused arrival permit",
    )?;
    require(
        host.checkpoint() == arrival,
        "Duplicate arrival changed state",
    )?;
    println!("PASS actual-cache fresh creation, CLI migration/backup/repeat, Guddal request/key trade, full reference wait+flight/midflight Continue and one paid Kazham arrival. Seeded materials/gil; no earned farming/full walk/balance acceptance.");
    Ok(())
}
