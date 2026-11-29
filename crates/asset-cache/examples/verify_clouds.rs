//! Bounded native Clouds quest, migration and restart checks. Private trusted
//! prior-quest/level/pose fixtures; no ordinary profiles or leveling/full-route tour.
use asset_cache::{area, bundle::ExplorationBundle};
use glam::{Vec2, Vec3};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use world_core::{
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::{Career, Job},
    limit_break::{self as lb, clouds as cl},
};
use world_host::{
    journal::{Journal, Store},
    save::{Camera, SaveStore, Snapshot},
    Host,
};
fn names(name: &str) -> (&str, &str, &str) {
    match name {
        "southern-sandoria" => (
            "sandoria.bin",
            "sandoria-merchant.area",
            "sandoria-merchant.shop",
        ),
        "northern-sandoria" => ("northern-sandoria.bin", "northern-rank2.area", ""),
        "selbina" => (
            "selbina-corrected.bin",
            "selbina-crystal.area",
            "selbina-crystal.shop",
        ),
        "metalworks" => ("metalworks-play.bin", "metalworks.area", "metalworks.shop"),
        "windurst-woods" => ("windurst-woods-play.bin", "windurst-woods.area", ""),
        "bastok-markets" => ("bastok-markets-play.bin", "bastok-markets.area", ""),
        "port-bastok" => ("port-bastok-play.bin", "port-bastok-magicite.area", ""),
        "windurst-walls" => ("windurst-walls-play.bin", "windurst-walls.area", ""),
        "windurst-waters" => ("windurst-waters-play.bin", "windurst-waters.area", ""),
        "port-windurst" => ("port-windurst-play.bin", "port-windurst.area", ""),
        "port-sandoria" => ("port-sandoria-raw.bin", "", ""),
        "bastok-mines" => ("bastok-mines-raw.bin", "", ""),
        "mhaura" => ("mhaura-raw.bin", "", ""),
        "heavens-tower" => ("heavens-tower-play.bin", "heavens-tower.area", ""),
        "monastic" => ("monastic-play.bin", "monastic-crests.area", ""),
        "buburimu" => (
            "buburimu-raw.bin",
            "buburimu-clouds.area",
            "buburimu-clouds.shop",
        ),
        _ => ("rulude-raw.bin", "rulude-limit.area", ""),
    }
}
fn make(base: &Path, stage: &Path, name: &str, new: bool) -> Result<Host, String> {
    let (bundle, previous, shop) = names(name);
    let bp = if stage.join(bundle).exists() {
        stage.join(bundle)
    } else {
        base.join(bundle)
    };
    let b = ExplorationBundle::read(&bp)?;
    let changed = new && !matches!(name, "rulude" | "heavens-tower" | "monastic");
    let p = if changed {
        stage.join(format!("{name}-clouds.area"))
    } else {
        base.join(previous)
    };
    let a = Arc::new(area::read(&p)?);
    let c = CollisionWorld::new(
        b.terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
    );
    let mut authority = if name == "buburimu" {
        Authority::new_area_with_objective(
            c,
            Vec2::ZERO,
            b.zone,
            a.clone(),
            Arc::new(asset_cache::area_objective::read(
                &stage.join("buburimu-clouds.objective"),
                &a,
            )?),
        )?
        .with_area_loot(Arc::new(asset_cache::area_loot::read(
            &stage.join("buburimu-clouds.loot"),
            &a,
        )?))?
    } else {
        Authority::new_area(c, Vec2::ZERO, b.zone, a.clone())?
    };
    if !shop.is_empty() {
        let path = if changed {
            stage.join(format!("{name}-clouds.shop"))
        } else {
            base.join(shop)
        };
        authority = authority.with_area_shop(Arc::new(asset_cache::area_shop::read(&path, &a)?))?;
    }
    Ok(Host::diagnostic(authority.with_clouds_content(true)?))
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
fn interact(h: &mut Host, id: u32) -> Result<(), String> {
    send(h, Command::CloseDialogue)?;
    let home = h
        .state()
        .area
        .as_ref()
        .unwrap()
        .actor(id)
        .ok_or("Missing native interaction actor")?
        .home;
    let initial = h.checkpoint();
    let mut found = false;
    for radius in [1.2, 1.8, 2.2] {
        for n in 0..16 {
            let angle = n as f32 * std::f32::consts::TAU / 16.;
            let mut p = home + Vec3::new(angle.cos(), 0., angle.sin()) * radius;
            let Some(hit) = h.state().collision.ground(Vec2::new(p.x, p.z), home.y + 1.) else {
                continue;
            };
            p.y = hit.height;
            if (p.y - home.y).abs() > 1.2 || !h.state().collision.can_stand(p, 0.3) {
                continue;
            }
            let mut cp = initial.clone();
            cp.position = p;
            if h.restore(cp.clone()).is_err() {
                continue;
            }
            if world_core::interaction::Conversation::nearest(
                &h.state().collision,
                p,
                &h.state().npcs,
            )
            .is_some_and(|npc| npc.id == id)
            {
                found = true;
                break;
            }
        }
        if found {
            break;
        }
    }
    if !found {
        return Err(format!(
            "Native interaction {id:08x} lacks a supported visible approach"
        ));
    }
    if !send(h, Command::Interact)? {
        return Err(format!("Native interaction {id:08x} rejected"));
    }
    Ok(())
}
fn save(h: &mut Host, root: &Path) -> Result<Snapshot, String> {
    let scene = h.state().area.as_ref().unwrap().binding().scene;
    let s = SaveStore::new(root, scene);
    h.save(
        &s,
        Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        },
    )?;
    h.saved_record(&s)
}
fn seed(h: &mut Host) -> Result<(), String> {
    let mut c = Career::start_campaign_encounters(Job::WhiteMage, Campaign::SanDoria)?;
    let r = world_core::job_content::rules_for(c)?;
    let mut b = c.encode(r)?;
    let sixty = world_core::campaign::level_sixty_five_rules()?;
    b[8..16].copy_from_slice(&sixty.identity().to_le_bytes());
    c = Career::decode(&b, sixty)?;
    c.award(
        world_core::campaign::progression()?.threshold(61).unwrap(),
        sixty,
    )?;
    let mut q = [0u8; 32];
    q[..8].copy_from_slice(b"FFXILIMT");
    q[8..12].copy_from_slice(&3u32.to_le_bytes());
    q[12..16].copy_from_slice(&lb::QUEST_ID.to_le_bytes());
    q[16..24].copy_from_slice(
        &(lb::identity() ^ lb::mountains::identity() ^ lb::crests::identity()).to_le_bytes(),
    );
    q[24] = 2;
    q[25] = 30;
    q[26] = 190;
    q[27] = 15;
    q[28] = 128;
    let mut m = [0u8; 32];
    m[..8].copy_from_slice(b"FFXIMISS");
    m[8..12].copy_from_slice(&10u32.to_le_bytes());
    m[12..16].copy_from_slice(&2047u32.to_le_bytes());
    m[18..20].copy_from_slice(&11u16.to_le_bytes());
    m[23] = 1;
    m[26] = 1;
    m[27..29].copy_from_slice(&1663u16.to_le_bytes());
    m[29] = 7;
    let mut cp = h.checkpoint();
    cp.career = c;
    cp.limit_break = lb::Progress::decode(&q, c)?;
    cp.nation_mission = world_core::nation_mission::Progress::decode(&m)?;
    cp.inventory = Default::default();
    cp.wallet = cp.wallet.prepare();
    cp.health.hp = 17;
    cp.magic.mana = 0;
    h.restore(cp.clone())
}
fn checkpoint(
    h: &mut Host,
    root: &Path,
    j: &mut Journal,
    store: &Store,
) -> Result<Snapshot, String> {
    let s = save(h, root)?;
    let next = j.checkpoint(s.clone())?;
    store.commit(Some(j.revision()), &next)?;
    *j = next;
    Ok(s)
}
/// One finishing strike per selector outcome. Level, position and remaining
/// enemy HP are private fixtures; EXP and the seal still use the real authority
/// victory transaction. This is deliberately not an earned-level simulation.
fn seal_victories(base: &Path, stage: &Path, root: &Path) -> Result<(), String> {
    use world_core::{clock::WorldClock, inventory::Item};
    const ACTOR: u32 = 0x01096036;
    let enemies = world_core::enemies::builtin()?;
    let enemy = enemies.actor(ACTOR)?;
    for awarded in [false, true] {
        let mut h = make(base, stage, "monastic", false)?;
        seed(&mut h)?;
        let mut cp = h.checkpoint();
        let weapon = world_core::equipment::starter(cp.career.main().ok_or("Missing fixture job")?);
        if !cp.inventory.add(weapon, 1)
            || !{
                let cp = cp.data_mut();
                cp.inventory.equip(Some(weapon), cp.career)
            }
        {
            return Err("Cannot equip native seal fixture".into());
        }
        cp.health.hp = world_core::resources::caps(cp.career).hp;
        cp.position = h
            .state()
            .area
            .as_ref()
            .unwrap()
            .actor(ACTOR)
            .ok_or("Missing native seal enemy")?
            .home
            + Vec3::Z * 1.5;
        cp.position.y = h
            .state()
            .collision
            .ground(Vec2::new(cp.position.x, cp.position.z), cp.position.y + 1.)
            .ok_or("Missing native seal fixture floor")?
            .height;
        // The current strike lands at tick15; choose a frozen selector outcome,
        // not repeated kills until a lucky drop happens.
        let tick = (0..1000)
            .find(|t| cl::seal_drop(enemy, 61, t + 15, 1, ACTOR) == awarded)
            .ok_or("Missing deterministic seal selector fixture")?;
        cp.clock = WorldClock::decode(tick).ok_or("Invalid fixture clock")?;
        h.restore(cp.clone())?;
        send(&mut h, Command::SelectTarget(Some(ACTOR)))?;
        if !send(&mut h, Command::Engage)? || !send(&mut h, Command::Attack)? {
            return Err("Native seal finishing strike unavailable".into());
        }
        let mut finish = h.checkpoint();
        finish
            .practice
            .as_mut()
            .ok_or("Missing native seal round")?
            .enemy_hp = 1;
        h.restore(finish.clone())?;
        let directory = root.join(format!("seal-{awarded}"));
        std::fs::create_dir(&directory).map_err(|e| e.to_string())?;
        restart(&mut h, "monastic", base, stage, &directory)?;
        for _ in 0..31 {
            h.advance(1. / 60.)?;
        }
        if h.state().progression.wins != 1
            || h.state().inventory.count(Item::KindredSeal) != u16::from(awarded)
            || h.state().career == cp.career
            || h.state().limit_break.clouds.used()
        {
            return Err(format!(
                "Native seal victory mismatch: expected seal={awarded}, wins={}, seals={}",
                h.state().progression.wins,
                h.state().inventory.count(Item::KindredSeal)
            ));
        }
        restart(&mut h, "monastic", base, stage, &directory)?;
        for _ in 0..31 {
            h.advance(1. / 60.)?;
        }
        if h.state().progression.wins != 1
            || h.state().inventory.count(Item::KindredSeal) != u16::from(awarded)
        {
            return Err("Native seal victory duplicated after restart".into());
        }
        println!("PASS native earned EXP/seal selector={awarded}, before Clouds acceptance; restart cannot repeat victory");
    }
    Ok(())
}
fn field_transactions(base: &Path, stage: &Path, root: &Path) -> Result<(), String> {
    use world_core::{area_objective::Phase, inventory::Item};
    let mut h = make(base, stage, "buburimu", true)?;
    let mut cp = h.checkpoint();
    cp.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria)?;
    {
        let cp = cp.data_mut();
        cp.career.award(
            world_core::campaign::progression()?.threshold(20).unwrap(),
            world_core::job_content::rules_for(cp.career)?,
        )
    }?;
    cp.health.hp = world_core::resources::caps(cp.career).hp;
    cp.magic.mana = 0;
    cp.inventory = Default::default();
    cp.inventory.add(Item::Longsword, 1);
    {
        let cp = cp.data_mut();
        cp.inventory.equip(Some(Item::Longsword), cp.career)
    };
    h.restore(cp.clone())?;
    interact(&mut h, 0x0107625f)?;
    send(&mut h, Command::CloseDialogue)?;
    for actor in [0x0107600e, 0x0107600f, 0x01076010, 0x0107601e] {
        let mut cp = h.checkpoint();
        cp.practice = None;
        cp.position = h.state().area.as_ref().unwrap().actor(actor).unwrap().home + Vec3::Z * 1.5;
        cp.position.y = h
            .state()
            .collision
            .ground(Vec2::new(cp.position.x, cp.position.z), cp.position.y + 1.)
            .ok_or("Field finishing fixture floor")?
            .height;
        h.restore(cp.clone())?;
        send(&mut h, Command::SelectTarget(Some(actor)))?;
        if !send(&mut h, Command::Engage)? || !send(&mut h, Command::Attack)? {
            return Err("Field strike unavailable".into());
        }
        let mut cp = h.checkpoint();
        cp.practice.as_mut().unwrap().enemy_hp = 1;
        h.restore(cp.clone())?;
        for _ in 0..31 {
            h.advance(1. / 60.)?;
        }
        if h.state().inventory.count(Item::BirdFeather) != h.state().progression.wins as u16 {
            return Err(format!("Field feather delivery failed for {actor:08x}"));
        }
    }
    if h.state().inventory.count(Item::BirdFeather) != 4 {
        return Err("Field loot count mismatch".into());
    }
    let directory = root.join("field");
    std::fs::create_dir(&directory).map_err(|e| e.to_string())?;
    restart(&mut h, "buburimu", base, stage, &directory)?;
    interact(&mut h, 0x0107625f)?;
    if h.state().area_objective.phase() != Phase::Claimed {
        return Err("Field objective not claimed".into());
    }
    let earned = h.state().career;
    interact(&mut h, 0x0107625f)?;
    if h.state().career != earned {
        return Err("Field objective reward repeated".into());
    }
    interact(&mut h, 0x01076267)?;
    if !send(&mut h, Command::OpenShop(0x01076267))? {
        return Err("Field shop unavailable".into());
    }
    let buy = Command::BuyShop {
        actor: 0x01076267,
        item: Item::TrainingSalve,
        count: 1,
    };
    if send(&mut h, buy)? {
        return Err("Field purchase bypassed earned gil".into());
    }
    let salves_before = h.state().inventory.count(Item::TrainingSalve);
    if !send(
        &mut h,
        Command::SellShop {
            actor: 0x01076267,
            item: Item::BirdFeather,
            count: 4,
        },
    )? || !send(&mut h, buy)?
        || h.state().wallet.gil() != 2
        || h.state().inventory.count(Item::BirdFeather) != 0
        || h.state().inventory.count(Item::TrainingSalve) != salves_before + 1
    {
        return Err(format!("Field loot/sale/supply transaction mismatch: gil={}, feathers={}, salves={} (before={salves_before})",
            h.state().wallet.gil(), h.state().inventory.count(Item::BirdFeather), h.state().inventory.count(Item::TrainingSalve)));
    }
    send(&mut h, Command::CloseShop)?;
    restart(&mut h, "buburimu", base, stage, &directory)?;
    println!("PASS native Buburimu objective/restart/once-only reward, four finishing fixtures, earned feather sales and supply purchase; no leveling tour");
    Ok(())
}
fn travel(
    h: &mut Host,
    target: &str,
    base: &Path,
    stage: &Path,
    root: &Path,
    j: &mut Journal,
    store: &Store,
) -> Result<Host, String> {
    let outgoing = save(h, root)?;
    let mut incoming = make(base, stage, target, true)?;
    let blank = save(&mut incoming, root)?;
    let arrival = j.arrive(outgoing.clone(), blank.clone())?;
    let next = j.travel(outgoing.clone(), arrival.clone())?;
    store.commit(Some(j.revision()), &next)?;
    *j = next;
    let s = SaveStore::new(root, arrival.zone);
    s.write(arrival.clone())?;
    incoming.load(&s)?;
    Ok(incoming)
}
fn restart(h: &mut Host, name: &str, base: &Path, stage: &Path, root: &Path) -> Result<(), String> {
    let expected = h.checkpoint();
    let s = save(h, root)?;
    let mut next = make(base, stage, name, true)?;
    next.load(&SaveStore::new(root, s.zone))?;
    if expected != next.checkpoint() {
        return Err(format!("Native {name} exact restart changed"));
    }
    *h = next;
    Ok(())
}
fn launcher_upgrades(
    base: &Path,
    stage: &Path,
    root: &Path,
    launcher: &Path,
) -> Result<(), String> {
    for partial in [false, true] {
        let directory = root.join(format!("upgrade-{partial}"));
        std::fs::create_dir(&directory).map_err(|e| e.to_string())?;
        let profile = world_host::identity::Profile::new("CloudsUpgrade".into())?;
        let store = Store::new(&directory, &profile)?;
        let mut journal: Option<Journal> = None;
        for name in [
            "southern-sandoria",
            "northern-sandoria",
            "selbina",
            "metalworks",
            "windurst-woods",
            "bastok-markets",
            "port-bastok",
            "windurst-walls",
            "windurst-waters",
            "port-windurst",
        ] {
            let mut host = make(base, stage, name, false)?;
            seed(&mut host)?;
            let snapshot = save(&mut host, &directory)?;
            let previous_revision = journal.as_ref().map(Journal::revision);
            journal = Some(if let Some(j) = journal {
                j.travel(j.active(), j.arrive(j.active(), snapshot.clone())?)?
            } else {
                Journal::new(&profile, snapshot.clone())?
            });
            store.commit(previous_revision, journal.as_ref().unwrap())?;
        }
        let original = journal.unwrap();
        let original_bytes = std::fs::read(store.path()).map_err(|e| e.to_string())?;
        if partial {
            let host = make(base, stage, "southern-sandoria", false)?;
            let after = area::read(&stage.join("southern-sandoria-clouds.area"))?;
            store.migrate_population(
                original.revision(),
                &world_host::population_migration::Change {
                    expansion: None,
                    before: host.state().area.as_ref().unwrap(),
                    after: &after,
                    collision: &host.state().collision,
                    objective: None,
                    loot: None,
                    shop: host.state().area_shop_def.as_deref(),
                },
            )?;
        }
        let run = || -> Result<(), String> {
            let output = std::process::Command::new(launcher)
                .arg("--upgrade")
                .arg(&profile.name)
                .env("FFXI_SAVE_DIR", &directory)
                .output()
                .map_err(|e| e.to_string())?;
            if !output.status.success() {
                return Err(format!(
                    "Clouds launcher upgrade failed: {} {}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                ));
            }
            Ok(())
        };
        run()?;
        let upgraded = store.load()?.ok_or("Missing upgraded journal")?;
        for name in [
            "southern-sandoria",
            "northern-sandoria",
            "selbina",
            "metalworks",
            "windurst-woods",
            "bastok-markets",
            "port-bastok",
            "windurst-walls",
            "windurst-waters",
            "port-windurst",
        ] {
            let area = area::read(&stage.join(format!("{name}-clouds.area")))?;
            if upgraded.population_identity(area.binding().scene) != Some(area.identity()) {
                return Err(format!("Launcher missed {name}"));
            }
        }
        let before = original.active();
        let after = upgraded.active();
        if upgraded.world_count() != original.world_count()
            || after.career != before.career
            || after.limit_break != before.limit_break
            || after.inventory != before.inventory
            || after.health != before.health
            || after.magic != before.magic
            || after.position != before.position
        {
            return Err("Launcher upgrade changed earned character progress".into());
        }
        let bytes = std::fs::read(store.path()).map_err(|e| e.to_string())?;
        let package = launcher.parent().ok_or("Launcher parent missing")?;
        let rejected = std::process::Command::new(package.join("ffxi-migrate-party"))
            .arg("check-populations")
            .arg(&directory)
            .arg(&profile.name)
            .arg(package.join("world-crests.areas"))
            .arg(package.join("world-crests.areas"))
            .output()
            .map_err(|e| e.to_string())?;
        if rejected.status.success()
            || std::fs::read(store.path()).map_err(|e| e.to_string())? != bytes
        {
            return Err(
                "Population preflight accepted unknown revisions or modified the journal".into(),
            );
        }
        run()?;
        if std::fs::read(store.path()).map_err(|e| e.to_string())? != bytes {
            return Err("Repeated launcher upgrade changed journal".into());
        }
        if !std::fs::read_dir(&directory)
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .any(|e| {
                e.path().extension().is_some_and(|s| s == "bak")
                    && std::fs::read(e.path()).ok().as_deref() == Some(&original_bytes)
            })
        {
            return Err("Launcher failed to preserve original journal backup".into());
        }
        println!("PASS packaged launcher partial={partial}: all ten town bindings, original backup, earned progress and repeat-run byte identity");
    }
    Ok(())
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if !matches!(args.len(), 2 | 3) {
        return Err("verify_clouds <crests package> <Clouds staging> [packaged launcher]".into());
    }
    let base = Path::new(&args[0]);
    let stage = Path::new(&args[1]);
    let root = PathBuf::from("target/owned-zone-discovery").join(format!(
        "clouds-native-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).map_err(|e| e.to_string())?;
    // Validate the complete staged population set before enabling host capability.
    let mut populations = Vec::new();
    for entry in std::fs::read_dir(stage).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with("-clouds.area"))
        {
            populations.push(area::read(&path)?);
        }
    }
    populations.push(area::read(&base.join("heavens-tower.area"))?);
    populations.push(area::read(&base.join("rulude-limit.area"))?);
    if !cl::available_in(&populations)? {
        return Err("Complete Clouds capability missing".into());
    }
    let removed = populations.remove(0);
    if cl::available_in(&populations).is_ok() {
        return Err("Partial Clouds pack accepted".into());
    }
    populations.push(removed);
    seal_victories(base, stage, &root)?;
    field_transactions(base, stage, &root)?;
    if let Some(launcher) = args.get(2) {
        launcher_upgrades(base, stage, &root, Path::new(launcher))?;
    }
    // An old pack with Maat and Kupipi cannot offer Clouds or restore its progress.
    let maat = make(base, stage, "rulude", true)?;
    let bundle = ExplorationBundle::read(&base.join("rulude-raw.bin"))?;
    let collision = CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    let authority = Authority::new_area(
        collision,
        Vec2::ZERO,
        lb::RULUDE,
        maat.state().area.clone().unwrap(),
    )?;
    let mut unavailable = Host::diagnostic(authority);
    seed(&mut unavailable)?;
    interact(&mut unavailable, lb::MAAT)?;
    if unavailable.state().limit_break.clouds.used()
        || send(&mut unavailable, Command::HandInQuest)?
    {
        return Err("Old pack offered Clouds".into());
    }
    println!("PASS complete-pack availability, incomplete-pack rejection and old-pack Maat gate");
    for (name, ordinal) in [
        ("southern-sandoria", 230),
        ("northern-sandoria", 231),
        ("selbina", 248),
        ("metalworks", 237),
        ("windurst-woods", 241),
        ("bastok-markets", 235),
        ("port-bastok", 236),
        ("windurst-walls", 239),
        ("windurst-waters", 238),
        ("port-windurst", 240),
    ] {
        let mut old = make(base, stage, name, false)?;
        seed(&mut old)?;
        let before = save(&mut old, &root)?;
        let profile = world_host::identity::Profile::new(format!(
            "Clouds{}",
            char::from(b'A' + (ordinal - 230) as u8)
        ))?;
        let store = Store::new(&root, &profile)?;
        let journal = Journal::new(&profile, before.clone())?;
        store.commit(None, &journal)?;
        let original = std::fs::read(store.path()).map_err(|e| e.to_string())?;
        let after = area::read(&stage.join(format!("{name}-clouds.area")))?;
        let change = world_host::population_migration::Change {
            expansion: None,
            before: old.state().area.as_ref().unwrap(),
            after: &after,
            collision: &old.state().collision,
            objective: None,
            loot: None,
            shop: old.state().area_shop_def.as_deref(),
        };
        if !store.migrate_population(journal.revision(), &change)? {
            return Err("Clouds migration did not apply".into());
        }
        let next = store.load()?.ok_or("Missing migrated journal")?;
        let a = next.active();
        if a.career != before.career
            || a.limit_break != before.limit_break
            || a.inventory != before.inventory
            || a.health != before.health
            || a.magic != before.magic
            || a.position != before.position
            || store.migrate_population(next.revision(), &change)?
        {
            return Err("Clouds migration lost progress or repeated".into());
        }
        let backup = std::fs::read_dir(&root)
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "bak"))
            .any(|p| std::fs::read(p).ok().as_deref() == Some(original.as_slice()));
        if !backup {
            return Err("Missing exact backup".into());
        }
        let save = SaveStore::new(&root, a.zone);
        save.write(a.clone())?;
        make(base, stage, name, true)?.load(&save)?;
        println!("PASS {name}: additive migration, exact backup, idempotence, shop binding and native restart");
    }
    for option in 0..8u32 {
        let mut h = make(base, stage, "rulude", true)?;
        seed(&mut h)?;
        interact(&mut h, lb::MAAT)?;
        if !h.state().limit_break.clouds.accepted() {
            return Err("Maat did not accept Clouds".into());
        }
        if unavailable.restore(h.checkpoint()).is_ok() {
            return Err("Old pack restored Clouds progress".into());
        }
        // Trusted assignment and inventory fixtures exercise every recipient, not earned leveling.
        let mut cp = h.checkpoint();
        let mut q = cp.limit_break.encode();
        let choices = option | option << 3 | option << 6 | option << 9;
        q[12..16].copy_from_slice(&(lb::QUEST_ID | 1 << 8 | choices << 14).to_le_bytes());
        cp.limit_break = lb::Progress::decode(&q, cp.career)?;
        if !cp
            .inventory
            .add(world_core::inventory::Item::KindredSeal, 4)
        {
            return Err("Seal fixture".into());
        }
        h.restore(cp.clone())?;
        let profile = world_host::identity::Profile::new(format!(
            "CloudsOption{}",
            char::from(b'A' + option as u8)
        ))?;
        let store = Store::new(&root, &profile)?;
        let mut journal = Journal::new(&profile, save(&mut h, &root)?)?;
        store.commit(None, &journal)?;
        for group in [2, 0, 3, 1] {
            let r = &cl::recipients()?[group * 8 + option as usize];
            let name = match r.ordinal {
                230 => "southern-sandoria",
                231 => "northern-sandoria",
                248 => "selbina",
                237 => "metalworks",
                241 => "windurst-woods",
                235 => "bastok-markets",
                236 => "port-bastok",
                239 => "windurst-walls",
                238 => "windurst-waters",
                240 => "port-windurst",
                232 => "port-sandoria",
                234 => "bastok-mines",
                249 => "mhaura",
                242 => "heavens-tower",
                _ => return Err("Unknown recipient town".into()),
            };
            h = travel(&mut h, name, base, stage, &root, &mut journal, &store)?;
            interact(&mut h, r.actor)?;
            let before = h
                .state()
                .inventory
                .count(world_core::inventory::Item::KindredSeal);
            if !send(&mut h, Command::HandInQuest)?
                || !h.state().limit_break.clouds.has(group)
                || h.state()
                    .inventory
                    .count(world_core::inventory::Item::KindredSeal)
                    != before - 1
                || send(&mut h, Command::HandInQuest)?
            {
                return Err(format!("Recipient {} transaction/repeat", r.name));
            }
            checkpoint(&mut h, &root, &mut journal, &store)?;
            restart(&mut h, name, base, stage, &root)?;
        }
        h = travel(&mut h, "rulude", base, stage, &root, &mut journal, &store)?;
        let before = h
            .state()
            .career
            .encode(world_core::job_content::rules_for(h.state().career)?)?;
        interact(&mut h, lb::MAAT)?;
        let rules = world_core::job_content::rules_for(h.state().career)?;
        let after = h.state().career.encode(rules)?;
        if !h.state().limit_break.clouds.completed()
            || rules.level_cap() != 70
            || before[..8] != after[..8]
            || before[16..] != after[16..]
            || h.state().health.hp != 17
            || h.state().magic.mana != 0
            || send(&mut h, Command::HandInQuest)?
        {
            return Err("Maat70 report changed resources/EXP or repeated".into());
        }
        checkpoint(&mut h, &root, &mut journal, &store)?;
        restart(&mut h, "rulude", base, stage, &root)?;
        println!("PASS assignment option{option}: native E/G four recipients, once-only seals, partial restart/journal transfer and earned70 without grants");
    }
    std::fs::remove_dir_all(root).map_err(|e| e.to_string())?;
    Ok(())
}
