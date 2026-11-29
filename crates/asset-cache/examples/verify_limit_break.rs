//! Bounded native-cache drop/trade/restart transaction check. Trusted level/pose/
//! finishing-HP fixtures; no earned-level grind and no ordinary player profiles.
use asset_cache::{area, bundle::ExplorationBundle};
use glam::{Vec2, Vec3};
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    inventory::{Bag, Item},
    jobs::{Career, Job},
    limit_break as lb,
};
fn make(b: &ExplorationBundle, a: Arc<world_core::area::Definition>) -> Result<Authority, String> {
    let c = CollisionWorld::new(
        b.terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
    );
    Authority::new_area(c, Vec2::ZERO, b.zone, a)
}
fn send(h: &mut Authority, command: Command) -> Result<bool, String> {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 9 {
        return Err("verify_limit_break <Eldieme bundle/area> <Crawlers bundle/area> <Garlaige bundle/area> <RuLude bundle/area> <previous RuLude area>".into());
    }
    let mut career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria)?;
    career.award(
        world_core::campaign::progression()?.threshold(50).unwrap(),
        world_core::job_content::rules_for(career)?,
    )?;
    let mut bag = Bag::default();
    bag.add(Item::Longsword, 1);
    bag.equip(Some(Item::Longsword), career);
    for (n, (actor, material)) in [
        (0x010c3056, Item::AncientPapyrus),
        (0x010c504c, Item::ExorayMold),
        (0x010c8063, Item::BombCoal),
    ]
    .into_iter()
    .enumerate()
    {
        let b = ExplorationBundle::read(Path::new(&args[n * 2]))?;
        let a = Arc::new(area::read(Path::new(&args[n * 2 + 1]))?);
        world_core::landscapes::validate(&a)?;
        for enemy in a
            .actors()
            .iter()
            .filter(|a| a.role == world_core::area::Role::Hostile)
        {
            if lb::drop_for(&a, enemy.id) != Some(material) {
                return Err("Native selected source binding mismatch".into());
            }
        }
        let mut h = make(&b, a.clone())?;
        let mut cp = h.checkpoint();
        cp.career = career;
        cp.inventory = bag;
        cp.health.hp = world_core::resources::caps(career).hp;
        cp.magic.mana = 0;
        cp.position = a.actor(actor).ok_or("Missing selected enemy")?.home + Vec3::Z * 1.5;
        let ground = h
            .state()
            .collision
            .ground(Vec2::new(cp.position.x, cp.position.z), cp.position.y + 1.)
            .ok_or("Native finishing fixture support missing")?;
        cp.position.y = ground.height;
        h.restore(cp.clone())?;
        send(&mut h, Command::SelectTarget(Some(actor)))?;
        if !send(&mut h, Command::Engage)? {
            return Err(format!(
                "Native engagement unavailable: {:?}",
                h.state()
                    .action_blocker(world_core::authority::Action::Engage)
            ));
        }
        if !send(&mut h, Command::Attack)? {
            return Err(format!(
                "Native attack unavailable: {:?}",
                h.state()
                    .action_blocker(world_core::authority::Action::Strike)
            ));
        }
        let mut finish = h.checkpoint();
        finish.practice.as_mut().ok_or("No native round")?.enemy_hp = 1;
        h.restore(finish.clone())?;
        for _ in 0..31 {
            h.advance(1. / 60.)?;
        }
        if h.state().inventory.count(material) != 1 || h.state().progression.wins != 1 {
            return Err(format!(
                "Native material acquisition failed: {:?}",
                h.state().practice
            ));
        }
        bag = h.state().inventory;
        career = h.state().career;
        println!(
            "PASS native area{} owned source {actor:08x} → {material:?}; one finishing transaction",
            a.binding().area_ordinal
        );
    }
    let b = ExplorationBundle::read(Path::new(&args[6]))?;
    let a = Arc::new(area::read(Path::new(&args[7]))?);
    let mut h = make(&b, a.clone())?;
    let mut cp = h.checkpoint();
    cp.career = career;
    cp.inventory = bag;
    cp.health.hp = 17;
    cp.magic.mana = 0;
    cp.position = a.actor(lb::MAAT).ok_or("Missing native Maat")?.home + Vec3::Z * 1.5;
    h.restore(cp.clone())?;
    let old = career.encode(world_core::job_content::rules_for(career)?)?;
    if !send(&mut h, Command::Interact)?
        || !h.state().limit_break.accepted()
        || !send(&mut h, Command::HandInQuest)?
        || !h.state().limit_break.completed()
    {
        return Err("Native Maat acceptance/trade failed".into());
    }
    let rules = world_core::job_content::rules_for(h.state().career)?;
    let new = h.state().career.encode(rules)?;
    if rules.level_cap() != 55
        || old[..8] != new[..8]
        || old[16..] != new[16..]
        || h.state().health.hp != 17
        || h.state().magic.mana != 0
        || lb::ITEMS.iter().any(|i| h.state().inventory.count(*i) != 0)
        || send(&mut h, Command::HandInQuest)?
    {
        return Err("Native unlock changed unrelated resources/EXP or repeated".into());
    }
    let root = Path::new("target/owned-zone-discovery").join(format!(
        "limit-native-check-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).map_err(|e| e.to_string())?;
    let store = world_host::save::SaveStore::new(&root, b.zone);
    let camera = world_host::save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    let done = h.checkpoint();
    let mut host = world_host::Host::diagnostic(h);
    host.save(&store, camera)?;
    let bytes = std::fs::read(&store.path).map_err(|e| e.to_string())?;
    if bytes[8..12] != 58u32.to_le_bytes() {
        return Err("Expected save58".into());
    }
    let saved = host.saved_record(&store)?;
    let profile = world_host::identity::Profile::new("LimitFixture".into())?;
    let journal = world_host::journal::Journal::new(&profile, saved.clone())?;
    let js = world_host::journal::Store::new(&root, &profile)?;
    js.commit(None, &journal)?;
    let bytes = std::fs::read(js.path()).map_err(|e| e.to_string())?;
    if bytes[8..12] != 44u32.to_le_bytes() || js.load()?.ok_or("Missing journal")?.active() != saved
    {
        return Err("Native journal44 unlock changed".into());
    }
    let mut restarted = world_host::Host::diagnostic(make(&b, a.clone())?);
    restarted.load(&store)?;
    if restarted.checkpoint() != done {
        return Err("Native unlock restart changed".into());
    }
    // Exercise the actual owned Ru'Lude extension against a private legacy
    // journal fixture. The migration must preserve progress and exact backup bytes.
    let before = Arc::new(area::read(Path::new(&args[8]))?);
    let mut previous = make(&b, before.clone())?;
    let mut cp = previous.checkpoint();
    cp.career = career;
    cp.health.hp = 17;
    cp.magic.mana = 0;
    previous.restore(cp.clone())?;
    let mut previous = world_host::Host::diagnostic(previous);
    let upgrade_root = root.join("upgrade");
    std::fs::create_dir(&upgrade_root).map_err(|e| e.to_string())?;
    let old_store = world_host::save::SaveStore::new(&upgrade_root, b.zone);
    previous.save(&old_store, camera)?;
    let old = previous.saved_record(&old_store)?;
    let profile = world_host::identity::Profile::new("UpgradeFixture".into())?;
    let journal = world_host::journal::Journal::new(&profile, old.clone())?;
    let js = world_host::journal::Store::new(&upgrade_root, &profile)?;
    js.commit(None, &journal)?;
    let original = std::fs::read(js.path()).map_err(|e| e.to_string())?;
    let predecessor_version = u32::from_le_bytes(original[8..12].try_into().unwrap());
    if !(1..=43).contains(&predecessor_version) {
        return Err("Expected a pre-limit-break predecessor journal".into());
    }
    let change = world_host::population_migration::Change {
        expansion: None,
        before: &before,
        after: &a,
        collision: &previous.state().collision,
        objective: None,
        loot: None,
        shop: None,
    };
    if !js.migrate_population(journal.revision(), &change)? {
        return Err("Native Maat extension was not adopted".into());
    }
    let next = js.load()?.ok_or("Missing upgraded journal")?;
    let migrated = next.active();
    if migrated.area_identity != a.identity()
        || migrated.career != old.career
        || migrated.inventory != old.inventory
        || migrated.health != old.health
        || migrated.magic != old.magic
        || migrated.position != old.position
        || js.migrate_population(next.revision(), &change)?
    {
        return Err(
            "Native population extension changed earned progress or was not idempotent".into(),
        );
    }
    let backup = std::fs::read_dir(&upgrade_root)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|p| p.extension().is_some_and(|e| e == "bak"))
        .any(|p| std::fs::read(p).ok().as_deref() == Some(original.as_slice()));
    if !backup {
        return Err("Native population migration lacks exact predecessor backup".into());
    }
    old_store.write(migrated.clone())?;
    let mut upgraded = world_host::Host::diagnostic(make(&b, a)?);
    upgraded.load(&old_store)?;
    println!("PASS native Ru'Lude extension, journal{predecessor_version} progress/position retained, exact backup, idempotent migration and new-population restart");
    std::fs::remove_dir_all(root).map_err(|e| e.to_string())?;
    println!("PASS native Maat E/G trade, three items consumed once, cap55, all job EXP/HP17/MP0 retained, exact save58/journal44 restart; trusted fixtures, no ordinary profiles");
    Ok(())
}
