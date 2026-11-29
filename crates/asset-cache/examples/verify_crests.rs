//! Bounded native crest quest, migration and restart checks. Private trusted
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
    limit_break::{self as lb, crests as cr},
};
use world_host::{
    journal::{Journal, Store},
    save::{Camera, SaveStore, Snapshot},
    Host,
};
fn names(name: &str) -> (&str, &str) {
    match name {
        "davoi" => ("rank2-davoi.bin", "davoi-magicite.area"),
        "monastic" => ("monastic-play.bin", "monastic-magicite.area"),
        "qulun" => ("qulun-play.bin", "qulun-magicite.area"),
        "oztroja" => ("oztroja-play.bin", "oztroja-magicite.area"),
        _ => ("rulude-raw.bin", "rulude-limit.area"),
    }
}
fn make(base: &Path, stage: &Path, name: &str, new: bool) -> Result<Host, String> {
    let (bundle, previous) = names(name);
    let b = ExplorationBundle::read(&base.join(bundle))?;
    let p = if new && name != "rulude" {
        stage.join(format!("{name}-crests.area"))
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
    Ok(Host::diagnostic(Authority::new_area(
        c,
        Vec2::ZERO,
        b.zone,
        a,
    )?))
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
    let sixty = world_core::campaign::level_sixty_rules()?;
    b[8..16].copy_from_slice(&sixty.identity().to_le_bytes());
    c = Career::decode(&b, sixty)?;
    c.award(
        world_core::campaign::progression()?.threshold(56).unwrap(),
        sixty,
    )?;
    let mut q = [0u8; 32];
    q[..8].copy_from_slice(b"FFXILIMT");
    q[8..12].copy_from_slice(&2u32.to_le_bytes());
    q[12..16].copy_from_slice(&lb::QUEST_ID.to_le_bytes());
    q[16..24].copy_from_slice(&(lb::identity() ^ lb::mountains::identity()).to_le_bytes());
    q[24] = 2;
    q[25] = 2;
    q[26] = 7;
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
    cp.health.hp = world_core::resources::caps(c).hp;
    cp.magic.mana = world_core::resources::caps(c).mp;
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
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err("verify_crests <previous mountains package> <crest staging>".into());
    }
    let base = Path::new(&args[0]);
    let stage = Path::new(&args[1]);
    let root = PathBuf::from("target/owned-zone-discovery").join(format!(
        "crests-native-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).map_err(|e| e.to_string())?;
    for name in ["davoi", "monastic", "qulun", "oztroja"] {
        let mut old = make(base, stage, name, false)?;
        seed(&mut old)?;
        let before = save(&mut old, &root)?;
        let profile = world_host::identity::Profile::new(format!("Crests{}", name))?;
        let js = Store::new(&root, &profile)?;
        let journal = Journal::new(&profile, before.clone())?;
        js.commit(None, &journal)?;
        let original = std::fs::read(js.path()).map_err(|e| e.to_string())?;
        let after = area::read(&stage.join(format!("{name}-crests.area")))?;
        let change = world_host::population_migration::Change {
            expansion: if name == "davoi" {
                None
            } else {
                Some(world_host::population_migration::Expansion::CrestGuardians)
            },
            before: old.state().area.as_ref().unwrap(),
            after: &after,
            collision: &old.state().collision,
            objective: None,
            loot: None,
            shop: None,
        };
        if !js.migrate_population(journal.revision(), &change)? {
            return Err("Crest population not adopted".into());
        }
        let new = js.load()?.ok_or("Missing migrated journal")?;
        let a = new.active();
        if a.career != before.career
            || a.limit_break != before.limit_break
            || a.nation_mission != before.nation_mission
            || a.inventory != before.inventory
            || a.health != before.health
            || a.magic != before.magic
            || a.position != before.position
            || js.migrate_population(new.revision(), &change)?
        {
            return Err("Native migration changed character progress or repeated".into());
        }
        let backup = std::fs::read_dir(&root)
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "bak"))
            .any(|p| std::fs::read(p).ok().as_deref() == Some(original.as_slice()));
        if !backup {
            return Err("Native crest migration lacks exact backup".into());
        }
        let s = SaveStore::new(&root, a.zone);
        s.write(a.clone())?;
        let mut loaded = make(base, stage, name, true)?;
        loaded.load(&s)?;
        println!("PASS native {name} extension, exact backup, character/quest/resources/position preserved, idempotence and new-population load");
    }
    let mut h = make(base, stage, "rulude", true)?;
    seed(&mut h)?;
    let profile = world_host::identity::Profile::new("CrestsQuest".into())?;
    let js = Store::new(&root, &profile)?;
    let mut journal = Journal::new(&profile, save(&mut h, &root)?)?;
    js.commit(None, &journal)?;
    interact(&mut h, lb::MAAT)?;
    if !h.state().limit_break.crests.accepted() {
        return Err("Native Maat crest acceptance".into());
    }
    checkpoint(&mut h, &root, &mut journal, &js)?;
    h = travel(&mut h, "davoi", base, stage, &root, &mut journal, &js)?;
    interact(&mut h, cr::SEDAL)?;
    interact(&mut h, cr::WALL)?;
    interact(&mut h, cr::SEDAL)?;
    for id in &cr::PONDS[..3] {
        interact(&mut h, *id)?;
    }
    restart(&mut h, "davoi", base, stage, &root)?;
    let caps = h.state().resource_caps();
    interact(&mut h, cr::PONDS[3])?;
    if !h.state().limit_break.crests.cursed()
        || h.state().resource_caps().hp != caps.hp / 2
        || h.state().resource_caps().mp != caps.mp / 2
        || h.state().health.hp != caps.hp / 2
        || h.state().magic.mana != caps.mp / 2
    {
        return Err("Native orb curse did not clamp resource caps".into());
    }
    restart(&mut h, "davoi", base, stage, &root)?;
    let spent = (h.state().health.hp, h.state().magic.mana);
    interact(&mut h, cr::SEDAL)?;
    if !h.state().limit_break.crests.crimson()
        || h.state().limit_break.crests.cursed()
        || (h.state().health.hp, h.state().magic.mana) != spent
    {
        return Err("Native Crimson orb/removal refilled resources".into());
    }
    h = travel(&mut h, "monastic", base, stage, &root, &mut journal, &js)?;
    interact(&mut h, cr::CRESTS[0].1)?;
    h = travel(&mut h, "qulun", base, stage, &root, &mut journal, &js)?;
    interact(&mut h, world_core::nation_mission::magicite::QULUN_DOOR)?;
    interact(&mut h, cr::CRESTS[1].1)?;
    h = travel(&mut h, "oztroja", base, stage, &root, &mut journal, &js)?;
    for id in cr::INSCRIPTIONS {
        interact(&mut h, id)?;
    }
    interact(&mut h, cr::HINT)?;
    let combo = cr::combination(h.state().clock);
    for (i, id) in cr::LEVERS.into_iter().enumerate() {
        if combo & (1 << i) != 0 {
            interact(&mut h, id)?;
        }
    }
    interact(&mut h, cr::COMBINATION_DOOR)?;
    interact(&mut h, cr::UPPER_TORCH)?;
    interact(&mut h, cr::PASSWORD_STATUE)?;
    if h.state().player.position.distance(cr::COURTYARD_ARRIVAL) > 0.01 {
        return Err("Native password floor arrival failed".into());
    }
    interact(&mut h, cr::CRESTS[2].1)?;
    restart(&mut h, "oztroja", base, stage, &root)?;
    if (0..3).any(|i| !h.state().limit_break.crests.has(i)) {
        return Err("Native crest collection incomplete".into());
    }
    h = travel(&mut h, "rulude", base, stage, &root, &mut journal, &js)?;
    let before = h
        .state()
        .career
        .encode(world_core::job_content::rules_for(h.state().career)?)?;
    interact(&mut h, lb::MAAT)?;
    let rules = world_core::job_content::rules_for(h.state().career)?;
    let after = h.state().career.encode(rules)?;
    if !h.state().limit_break.crests.completed()
        || rules.level_cap() != 65
        || before[..8] != after[..8]
        || before[16..] != after[16..]
        || (h.state().health.hp, h.state().magic.mana) != spent
    {
        return Err("Native report did not unlock65 without grants".into());
    }
    interact(&mut h, lb::MAAT)?;
    if send(&mut h, Command::HandInQuest)? {
        return Err("Native repeated crest report".into());
    }
    checkpoint(&mut h, &root, &mut journal, &js)?;
    restart(&mut h, "rulude", base, stage, &root)?;
    let bytes = std::fs::read(js.path()).map_err(|e| e.to_string())?;
    if bytes[8..12] != 44u32.to_le_bytes() {
        return Err("Native journal44 crest format".into());
    }
    println!("PASS native Maat56 acceptance, wall/White orb/four ponds, exact curse restart/clamp/removal without refill, three crests/access/password services, journal travel and once-only report65 with unchanged EXP; save58/journal44 restart");
    std::fs::remove_dir_all(root).map_err(|e| e.to_string())?;
    Ok(())
}
