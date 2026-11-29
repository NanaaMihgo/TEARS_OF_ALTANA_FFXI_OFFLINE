//! Native quest/migration/travel/restart transactions using private fixtures.
//! No ordinary saves, source install reads, full walks or earned-level grind.
use asset_cache::{area, area_objective, area_shop, bundle::ExplorationBundle};
use glam::{Vec2, Vec3};
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::{Career, Job},
    limit_break::{self as lb, mountains as m},
};
use world_host::{
    journal::{Journal, Store},
    save::{Camera, SaveStore, Snapshot},
    Host,
};
fn make(
    b: &ExplorationBundle,
    a: Arc<world_core::area::Definition>,
    o: Option<Arc<world_core::area_objective::Definition>>,
    s: Option<Arc<world_core::area_shop::Definition>>,
) -> Result<Host, String> {
    let c = CollisionWorld::new(
        b.terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
    );
    let h = match o {
        Some(o) => Authority::new_area_with_objective(c, Vec2::ZERO, b.zone, a, o)?,
        None => Authority::new_area(c, Vec2::ZERO, b.zone, a)?,
    };
    Ok(Host::diagnostic(match s {
        Some(s) => h.with_area_shop(s)?,
        None => h,
    }))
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
fn pose(h: &mut Host, p: Vec3) -> Result<(), String> {
    let mut cp = h.checkpoint();
    cp.position = p;
    cp.position.y = h
        .state()
        .collision
        .ground(Vec2::new(p.x, p.z), p.y + 1.)
        .ok_or("Native pose lacks support")?
        .height;
    h.restore(cp.clone())
}
fn save(h: &mut Host, s: &SaveStore) -> Result<Snapshot, String> {
    h.save(
        s,
        Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        },
    )?;
    h.saved_record(s)
}
fn commit(store: &Store, j: &mut Journal, next: Journal) -> Result<(), String> {
    store.commit(Some(j.revision()), &next)?;
    *j = next;
    Ok(())
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 7 {
        return Err("verify_mountains <Xarcabard bundle> <old area> <new area> <old objective> <old shop> <RuLude bundle> <RuLude area>".into());
    }
    let xb = ExplorationBundle::read(Path::new(&args[0]))?;
    let old = Arc::new(area::read(Path::new(&args[1]))?);
    let new = Arc::new(area::read(Path::new(&args[2]))?);
    let o = Arc::new(area_objective::read(Path::new(&args[3]), &old)?);
    let s = Arc::new(area_shop::read(Path::new(&args[4]), &old)?);
    let no = Arc::new(o.rebind(&new)?);
    let ns = Arc::new(s.rebind(&new)?);
    let rb = ExplorationBundle::read(Path::new(&args[5]))?;
    let ra = Arc::new(area::read(Path::new(&args[6]))?);
    let root = Path::new("target/owned-zone-discovery").join(format!(
        "mountains-native-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).map_err(|e| e.to_string())?;
    let xs = SaveStore::new(&root, xb.zone);
    let rs = SaveStore::new(&root, rb.zone);
    let mut previous = make(&xb, old.clone(), Some(o.clone()), Some(s.clone()))?;
    let mut cp = previous.checkpoint();
    cp.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria)?;
    {
        let cp = cp.data_mut();
        cp.career.award(
            world_core::campaign::progression()?.threshold(50).unwrap(),
            world_core::job_content::rules_for(cp.career)?,
        )
    }?;
    cp.inventory = Default::default();
    cp.health.hp = 17;
    cp.magic.mana = 0;
    {
        let cp = cp.data_mut();
        cp.limit_break.accept(cp.career)
    }?;
    for item in lb::ITEMS {
        cp.inventory.add(item, 1);
    }
    {
        let cp = cp.data_mut();
        cp.limit_break.hand_in(&mut cp.career, &mut cp.inventory)
    }?;
    let r = world_core::job_content::rules_for(cp.career)?;
    let xp = cp.career.progress(Job::Warrior, r)?.total_xp;
    cp.career.award(
        world_core::campaign::progression()?.threshold(51).unwrap() - xp,
        r,
    )?;
    previous.restore(cp.clone())?;
    let before = save(&mut previous, &xs)?;
    let profile = world_host::identity::Profile::new("MountainsFixture".into())?;
    let js = Store::new(&root, &profile)?;
    let first = Journal::new(&profile, before.clone())?;
    js.commit(None, &first)?;
    let original = std::fs::read(js.path()).map_err(|e| e.to_string())?;
    let change = world_host::population_migration::Change {
        expansion: Some(world_host::population_migration::Expansion::MountainGuardians),
        before: &old,
        after: &new,
        collision: &previous.state().collision,
        objective: Some(&o),
        loot: None,
        shop: Some(&s),
    };
    if (world_host::population_migration::Change {
        expansion: None,
        ..change
    })
    .validate()
    .is_ok()
        || !js.migrate_population(first.revision(), &change)?
    {
        return Err("Native guardians need explicit encounter migration".into());
    }
    let mut journal = js.load()?.ok_or("Missing migrated journal")?;
    let migrated = journal.active();
    if migrated.career != before.career
        || migrated.limit_break != before.limit_break
        || migrated.inventory != before.inventory
        || migrated.health != before.health
        || migrated.magic != before.magic
        || migrated.position != before.position
        || migrated.area_loot != before.area_loot
        || old
            .actors()
            .iter()
            .filter(|a| a.role == world_core::area::Role::Hostile)
            .any(|a| migrated.area_combat.remaining(a.id) != before.area_combat.remaining(a.id))
        || js.migrate_population(journal.revision(), &change)?
    {
        return Err("Native migration changed progress/timers or was not idempotent".into());
    }
    let has_backup = std::fs::read_dir(&root)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "bak"))
        .any(|p| std::fs::read(p).ok().as_deref() == Some(original.as_slice()));
    if !has_backup {
        return Err("Native migration lacks exact backup".into());
    }
    println!("PASS native exact Xarcabard guardian extension, old rewards/resources/timers retained, original backup and idempotence; no invented loot");
    let mut maat = make(&rb, ra.clone(), None, None)?;
    let blank = save(&mut maat, &rs)?;
    let arrival = journal.arrive(migrated.clone(), blank.clone())?;
    let next = journal.travel(migrated.clone(), arrival.clone())?;
    commit(&js, &mut journal, next)?;
    rs.write(arrival.clone())?;
    maat.load(&rs)?;
    pose(&mut maat, ra.actor(lb::MAAT).unwrap().home + Vec3::Z * 1.5)?;
    if !send(&mut maat, Command::Interact)? || !maat.state().limit_break.mountains.accepted() {
        return Err("Native Maat second quest acceptance".into());
    }
    let accepted = save(&mut maat, &rs)?;
    let next = journal.checkpoint(accepted.clone())?;
    commit(&js, &mut journal, next)?;
    let arrival = journal.arrive(accepted.clone(), migrated.clone())?;
    let next = journal.travel(accepted.clone(), arrival.clone())?;
    commit(&js, &mut journal, next)?;
    xs.write(arrival.clone())?;
    let mut field = make(&xb, new.clone(), Some(no.clone()), Some(ns.clone()))?;
    field.load(&xs)?;
    for (index, id) in m::POINTS.into_iter().enumerate() {
        let home = new.actor(id).ok_or("Native frigicite point missing")?.home;
        pose(&mut field, home + Vec3::Z * 1.5)?;
        if !send(&mut field, Command::Interact)? || !field.state().limit_break.mountains.has(index)
        {
            return Err(format!("Native frigicite{index} interaction failed"));
        }
        send(&mut field, Command::CloseDialogue)?;
        let checkpoint = field.checkpoint();
        save(&mut field, &xs)?;
        let mut restart = make(&xb, new.clone(), Some(no.clone()), Some(ns.clone()))?;
        restart.load(&xs)?;
        if restart.checkpoint() != checkpoint {
            return Err("Native partial frigicite restart changed".into());
        }
        field = restart;
    }
    let collected = save(&mut field, &xs)?;
    let next = journal.checkpoint(collected.clone())?;
    commit(&js, &mut journal, next)?;
    let arrival = journal.arrive(collected.clone(), accepted.clone())?;
    let next = journal.travel(collected.clone(), arrival.clone())?;
    commit(&js, &mut journal, next)?;
    rs.write(arrival.clone())?;
    maat.load(&rs)?;
    let career = maat.state().career;
    let prior = career.encode(world_core::job_content::rules_for(career)?)?;
    if !send(&mut maat, Command::Interact)? || !maat.state().limit_break.mountains.completed() {
        return Err("Native Maat second quest report".into());
    }
    let rules = world_core::job_content::rules_for(maat.state().career)?;
    let after = maat.state().career.encode(rules)?;
    if rules.level_cap() != 60
        || prior[..8] != after[..8]
        || prior[16..] != after[16..]
        || maat.state().health.hp != 17
        || maat.state().magic.mana != 0
    {
        return Err("Native cap60 granted unrelated progress/resources".into());
    }
    send(&mut maat, Command::CloseDialogue)?;
    send(&mut maat, Command::Interact)?;
    if send(&mut maat, Command::HandInQuest)? {
        return Err("Native duplicate second reward".into());
    }
    let done = save(&mut maat, &rs)?;
    let next = journal.checkpoint(done.clone())?;
    commit(&js, &mut journal, next)?;
    let mut restarted = make(&rb, ra, None, None)?;
    restarted.load(&rs)?;
    let encoded = std::fs::read(js.path()).map_err(|e| e.to_string())?;
    if restarted.checkpoint() != maat.checkpoint()
        || js.load()?.ok_or("Missing final journal")?.active() != done
        || encoded[8..12] != 44u32.to_le_bytes()
    {
        return Err("Native cap60 save58/journal44 restart changed".into());
    }
    let back = journal.arrive(done.clone(), collected.clone())?;
    if back.career != done.career || back.limit_break != done.limit_break {
        return Err("Earned60 not carried to visited Xarcabard".into());
    }
    std::fs::remove_dir_all(root).map_err(|e| e.to_string())?;
    println!("PASS native Maat accept51, three always-present frigicites, partial restart, journal travel both ways, E report60 once, EXP/HP17/MP0 retained and exact save58/journal44 Continue; trusted level/pose fixtures, no manual-route claim");
    Ok(())
}
