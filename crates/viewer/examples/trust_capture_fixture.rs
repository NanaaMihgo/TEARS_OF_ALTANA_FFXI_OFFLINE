//! re823: a fresh private saves folder for the Trust captures, played
//! through the production host on a package's own areas (no record
//! seeded): "Ayla", a White Mage (the character companion), then
//! "Pathfinder", a Warrior who takes "Trust: San d'Oria" (Gondebaud,
//! Excenmille, Trust: Excenmille cast in West Ronfaure, the permit),
//! Curilla's alter ego, "Trust: Windurst" (Wetata, Kupipi) and Nanaa
//! Mihgo's and Ajido-Marujido's, "Trust: Bastok" (Clarion Star, Naji) and
//! Ayame's, Volker's and Iron Eater's, and stands in West Ronfaure.
//!
//! trust_capture_fixture PACKAGE_DIR NEW_SAVES_ROOT [LEVEL [cipher|- [AREA [NEAR [METRES]]]]]
//!
//! re824: LEVEL (default 25) is Pathfinder's level (45 for Flash);
//! `cipher` then hands Pathfinder a Cipher: Halver (its in-engine source,
//! San d'Oria 2-3's start, needs rank 2) and trades it to Gondebaud through
//! the production host (LandSandBoat's onTradeCipher, event 3503), which
//! teaches Trust: Halver. AREA (default 100, West Ronfaure) is where
//! Pathfinder is saved.
//!
//! re836: `TRUST_FIXTURE_JOB=black` saves Pathfinder as a Black Mage of the
//! same level with Stone learned.
//!
//! re838: `TRUST_FIXTURE_AYLA_NEAR=<name>` saves Ayla a few yalms from that
//! Southern San d'Oria actor, facing it (a character without the Trust quest
//! beside Gondebaud, for an event answer capture).
//!
//! re875: `TRUST_FIXTURE_AYLA_SPARES=1` also gives Ayla a spare Robe, Circlet, Wool Robe and
//! Wool Hat in her own bag (unequipped: the Party window's companion
//! equipment screen equips them); `TRUST_FIXTURE_CALL_PARTY=1` saves
//! Pathfinder with Kupipi and Ayla called (seated in the save);
//! `TRUST_FIXTURE_CATALOG=<file>` reads that catalog of PACKAGE_DIR instead
//! of `world-field14.areas`.
//!
//! Never touches an existing folder: NEW_SAVES_ROOT must not exist.
use std::path::Path;
use viewer::{area_catalog, area_scene};
use world_core::{
    authority::{Authority, Command, Request, TrustIntent},
    campaign::Campaign,
    jobs::Job,
};
use world_host::{
    identity::{Appearance, CharacterEntry},
    save::{Camera, SaveStore},
    Host,
};

fn camera() -> Camera {
    Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}

fn load(catalog: &Path, ordinal: u16) -> Result<Authority, String> {
    for choice in area_catalog::read(catalog)? {
        let Some(paths) = choice.area_paths() else {
            continue;
        };
        let area = asset_cache::area::read(Path::new(&paths.population))?;
        if area.binding().area_ordinal != ordinal {
            continue;
        }
        let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&paths.bundle))?;
        let selection = world_core::WorldSelection::ordinary(bundle.zone);
        let content = area_scene::Content::read_selected(
            &paths,
            bundle.creature.as_ref(),
            Some(&bundle.character),
            selection,
        )?;
        return content.authority(&bundle.terrain, bundle.zone);
    }
    Err(format!("Catalog lacks ordinal {ordinal}"))
}

fn scene(a: &Authority) -> u64 {
    a.state().area.as_ref().map_or(0, |a| a.binding().scene)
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

fn step(h: &mut Host, n: usize) -> Result<(), String> {
    for _ in 0..n {
        h.advance(1. / 60.)?;
    }
    Ok(())
}

fn level(h: &mut Host, level: u8) -> Result<(), String> {
    let mut cp = h.checkpoint();
    let rules = world_core::job_content::rules_for(cp.career)?;
    let job = cp.career.main().ok_or("no job")?;
    let progression = world_core::campaign::progression()?;
    let xp = progression
        .threshold(level)
        .ok_or("level")?
        .saturating_sub(cp.career.xp_of(job));
    cp.career.award(xp, rules)?;
    {
        let d = cp.data_mut();
        d.inventory.reconcile_loadout(d.career);
        d.party_battle.reconcile_level(d.career);
    }
    h.restore(cp)
}

/// Stand beside `name` and talk: the owned event it played, if one.
fn talk(h: &mut Host, name: &str) -> Result<Option<u16>, String> {
    let npc = h
        .state()
        .npcs
        .iter()
        .find(|n| n.name == name)
        .ok_or_else(|| format!("{name} is not in this area"))?;
    let (id, at) = (npc.id, npc.position);
    // Clear spots beside the NPC (counters and bodies block some, and a
    // counter may hide it): talk from each until it answers.
    let mut played = None;
    let mut tried = 0;
    'spots: for r in [1.0f32, 1.5, 2.2, 3.0] {
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            let mut cp = h.checkpoint();
            cp.position = at + glam::Vec3::new(a.cos() * r, 0., a.sin() * r);
            if h.restore(cp).is_err() {
                continue;
            }
            tried += 1;
            let before = h.state().maw_event.map(|(_, _, s, _)| s);
            send(h, Command::SelectTarget(Some(id)))?;
            send(h, Command::Interact)?;
            played = h
                .state()
                .maw_event
                .filter(|(_, _, s, _)| Some(*s) != before)
                .map(|(_, e, _, _)| e);
            let spoke = h.state().conversation.is_open();
            send(h, Command::CloseDialogue)?;
            if played.is_some() || (spoke && tried > 12) {
                break 'spots;
            }
        }
    }
    let p = h.state().player.position;
    let near: Vec<String> = h
        .state()
        .npcs
        .iter()
        .filter(|n| n.position.distance(p) < 4.)
        .map(|n| format!("{}@{:.1}", n.name, n.position.distance(p)))
        .collect();
    println!("TALK {name}: {played:?} near {near:?}");
    Ok(played)
}

/// re838: stand on the first clear spot about `rings` yalms from the first
/// actor called `name`, facing it (nothing is said or played).
fn stand_facing(h: &mut Host, name: &str, rings: &[f32]) -> Result<bool, String> {
    let at = h
        .state()
        .npcs
        .iter()
        .find(|n| n.name == name)
        .map(|n| n.position)
        .ok_or_else(|| format!("{name} is not in this area"))?;
    for &r in rings {
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            let (x, z) = (at.x + a.cos() * r, at.z + a.sin() * r);
            let Some(y) = h
                .state()
                .collision
                .ground(glam::Vec2::new(x, z), at.y + 4.)
                .map(|g| g.height)
            else {
                continue;
            };
            let mut cp = h.checkpoint();
            cp.position = glam::Vec3::new(x, y, z);
            let d = at - cp.position;
            cp.heading = (-d.x).atan2(-d.z);
            if h.restore(cp).is_ok() {
                println!(
                    "STAND {name} at {at:?} from {:?} ({r} yalms)",
                    h.state().player.position
                );
                return Ok(true);
            }
        }
    }
    println!("STAND {name} at {at:?}: no clear spot");
    Ok(false)
}

fn travel(h: &mut Host, catalog: &Path, root: &Path, ordinal: u16) -> Result<(), String> {
    let a = load(catalog, ordinal)?;
    let store = SaveStore::new(root, scene(&a));
    h.travel(a, store, camera())?;
    step(h, 2)?;
    println!("AREA {ordinal}");
    Ok(())
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage =
        "trust_capture_fixture PACKAGE_DIR NEW_SAVES_ROOT [LEVEL [cipher|- [AREA [NEAR [METRES]]]]]";
    let (package, root, rest) = match args.as_slice() {
        [p, r, rest @ ..] if rest.len() <= 5 => (p, r, rest),
        _ => return Err(usage.into()),
    };
    let pathfinder_level = match rest.first() {
        Some(l) => l.parse::<u8>().map_err(|_| usage)?,
        None => 25,
    };
    let cipher = rest.get(1).is_some_and(|c| c == "cipher");
    let last_area = match rest.get(2) {
        Some(a) => a.parse::<u16>().map_err(|_| usage)?,
        None => 100,
    };
    let package = Path::new(package)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let root = Path::new(root);
    if root.exists() {
        return Err(format!("{} must be new", root.display()));
    }
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    // re875: TRUST_FIXTURE_CATALOG names another of the package's area
    // catalogs (a later package plays world-field18.areas).
    let catalog = package.join(
        std::env::var("TRUST_FIXTURE_CATALOG").unwrap_or_else(|_| "world-field14.areas".into()),
    );
    // The companion: Ayla, a White Mage.
    {
        let mut entry = CharacterEntry::load(root);
        let start = load(&catalog, 230)?;
        let store = SaveStore::new(root, scene(&start));
        let mut h = Host::new(start, entry.gate(), store.clone());
        entry.create_with_starting_job(
            "Ayla".into(),
            Appearance::Alternate,
            Some(Job::WhiteMage),
        )?;
        entry.enter_with_starting_job(
            "Ayla".into(),
            Appearance::Alternate,
            Some(Job::WhiteMage),
        )?;
        h.begin_campaign_character(&entry, Some(Campaign::SanDoria))?;
        level(&mut h, 30)?;
        // Her own gear: a linen robe, cuffs and slops, equipped as any
        // character equips them.
        use world_core::{inventory::Item, loadout::Slot};
        let mut cp = h.checkpoint();
        let spares = std::env::var("TRUST_FIXTURE_AYLA_SPARES").is_ok_and(|v| v == "1");
        let spare: &[Item] = if spares {
            &[Item::Robe, Item::Circlet, Item::WoolRobe, Item::WoolHat]
        } else {
            &[]
        };
        for item in [Item::LinenRobe, Item::LinenCuffs, Item::LinenSlops]
            .iter()
            .chain(spare)
        {
            if !cp.inventory.add(*item, 1) {
                return Err("Ayla's bag is full".into());
            }
        }
        h.restore(cp)?;
        for (slot, item) in [
            (Slot::Body, Item::LinenRobe),
            (Slot::Hands, Item::LinenCuffs),
            (Slot::Legs, Item::LinenSlops),
        ] {
            let ok = send(
                &mut h,
                Command::EquipSlot {
                    slot,
                    item: Some(item),
                },
            )?;
            println!("EQUIP Ayla {item:?}: {ok}");
        }
        // re838: TRUST_FIXTURE_AYLA_NEAR=<name> saves Ayla (no Trust quest)
        // a few yalms from that Southern San d'Oria actor, facing it: an
        // event capture's offer (Gondebaud's Trust: San d'Oria, 230/3500).
        if let Some(near) = std::env::var("TRUST_FIXTURE_AYLA_NEAR")
            .ok()
            .filter(|n| !n.is_empty())
        {
            stand_facing(&mut h, &near, &[2.5, 3.0, 3.5, 4.0, 5.0])?;
        }
        h.save(&store, camera())?;
        println!("SAVED Ayla");
    }
    let mut entry = CharacterEntry::load(root);
    let start = load(&catalog, 230)?;
    let store = SaveStore::new(root, scene(&start));
    let mut h = Host::new(start, entry.gate(), store);
    entry.create_with_starting_job("Pathfinder".into(), Appearance::Default, Some(Job::Warrior))?;
    entry.enter_with_starting_job("Pathfinder".into(), Appearance::Default, Some(Job::Warrior))?;
    if entry.name() != Some("Pathfinder") {
        return Err("Pathfinder was not entered".into());
    }
    h.begin_campaign_character(&entry, Some(Campaign::SanDoria))?;
    level(&mut h, pathfinder_level)?;

    // Trust: San d'Oria.
    if talk(&mut h, "Gondebaud")? != Some(3500) {
        return Err("Gondebaud did not start Trust: San d'Oria".into());
    }
    travel(&mut h, &catalog, root, 231)?;
    if talk(&mut h, "Excenmille")? != Some(893) {
        return Err("Excenmille did not teach his alter ego".into());
    }
    travel(&mut h, &catalog, root, 100)?;
    if !send(&mut h, Command::Trust(TrustIntent::Call(899)))? {
        return Err("Trust: Excenmille was refused in West Ronfaure".into());
    }
    step(&mut h, 200)?;
    println!("CALLED {:?}", h.state().trust.seat_of(899));
    travel(&mut h, &catalog, root, 231)?;
    if talk(&mut h, "Excenmille")? != Some(895) {
        return Err("Excenmille did not hand the permit".into());
    }
    travel(&mut h, &catalog, root, 233)?;
    talk(&mut h, "Curilla")?;
    // Trust: Windurst (another nation's permit held: Kupipi's 439).
    travel(&mut h, &catalog, root, 241)?;
    talk(&mut h, "Wetata")?;
    travel(&mut h, &catalog, root, 242)?;
    talk(&mut h, "Kupipi")?;
    travel(&mut h, &catalog, root, 241)?;
    talk(&mut h, "Nanaa Mihgo")?;
    talk(&mut h, "Apururu")?;
    // Trust: Bastok (Clarion Star, Naji's 984), then Ayame, Lucius (Volker)
    // and Iron Eater.
    travel(&mut h, &catalog, root, 236)?;
    talk(&mut h, "Clarion Star")?;
    travel(&mut h, &catalog, root, 237)?;
    talk(&mut h, "Naji")?;
    talk(&mut h, "Ayame")?;
    talk(&mut h, "Lucius")?;
    talk(&mut h, "Iron Eater")?;
    if cipher {
        // re824: the cipher trade at Gondebaud.
        travel(&mut h, &catalog, root, 230)?;
        let mut cp = h.checkpoint();
        if !cp
            .inventory
            .add(world_core::inventory::Item::CipherHalver, 1)
        {
            return Err("Pathfinder's bag is full".into());
        }
        h.restore(cp)?;
        let gondebaud = h
            .state()
            .npcs
            .iter()
            .find(|n| n.name == "Gondebaud")
            .map(|n| (n.id, n.position))
            .ok_or("Gondebaud is not in this area")?;
        let mut traded = false;
        'spots: for r in [1.0f32, 1.5, 2.2, 3.0] {
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::FRAC_PI_4;
                let mut cp = h.checkpoint();
                cp.position = gondebaud.1 + glam::Vec3::new(a.cos() * r, 0., a.sin() * r);
                if h.restore(cp).is_err() {
                    continue;
                }
                send(&mut h, Command::SelectTarget(Some(gondebaud.0)))?;
                send(&mut h, Command::Interact)?;
                if h.state().cipher_trade().is_some() {
                    traded = send(&mut h, Command::Trust(TrustIntent::TradeCipher))?;
                }
                send(&mut h, Command::CloseDialogue)?;
                if traded {
                    break 'spots;
                }
            }
        }
        println!(
            "CIPHER traded={traded} event={:?} halver={}",
            h.state().maw_event.map(|(z, e, _, p)| (z, e, p)),
            h.state().trust.learned(972)
        );
        if !h.state().trust.learned(972) {
            return Err("Gondebaud did not take Cipher: Halver".into());
        }
    }
    // re836: TRUST_FIXTURE_JOB=black makes Pathfinder a Black Mage of the
    // same level with Stone learned and full MP (a caster-only capture).
    if std::env::var("TRUST_FIXTURE_JOB").is_ok_and(|j| j == "black") {
        black_mage(&mut h, pathfinder_level)?;
    }
    travel(&mut h, &catalog, root, last_area)?;
    // re830: NEAR (the sixth argument) saves Pathfinder about 12-24 yalms from
    // the first actor of that name in the area (a capture's opponent), on
    // the first spot the host's restore accepts.
    if let Some(near) = rest.get(3) {
        let at = h
            .state()
            .npcs
            .iter()
            .find(|n| n.name == *near)
            .map(|n| n.position)
            .ok_or_else(|| format!("{near} is not in area {last_area}"))?;
        let mut placed = false;
        // re833: METRES (the seventh argument) tries that distance first,
        // then a little farther, facing the actor (an engage from there).
        let first: Option<f32> = rest.get(4).and_then(|m| m.parse().ok());
        let rings: Vec<f32> = match first {
            Some(m) => (0..6).map(|k| m + k as f32 * 0.5).collect(),
            None => vec![12.0, 14.0, 16.0, 18.0, 21.0, 24.0],
        };
        'near: for r in rings {
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::FRAC_PI_4;
                let (x, z) = (at.x + a.cos() * r, at.z + a.sin() * r);
                // The ground there (slopes: the actor's own height is not it).
                let Some(y) = h
                    .state()
                    .collision
                    .ground(glam::Vec2::new(x, z), at.y + 8.)
                    .map(|g| g.height)
                else {
                    continue;
                };
                let mut cp = h.checkpoint();
                cp.position = glam::Vec3::new(x, y, z);
                if first.is_some() {
                    // The engine's heading: yaw = atan2(-dx, -dz).
                    let d = at - cp.position;
                    cp.heading = (-d.x).atan2(-d.z);
                    // A Shadowreign area keeps a character only with the
                    // Pure White Feather (a capture's fixture grants it).
                    if world_core::shadowreign::is_past(last_area) {
                        cp.key_items
                            .grant(world_core::key_items::KeyItem::PureWhiteFeather);
                    }
                }
                if h.restore(cp).is_ok() {
                    placed = true;
                    break 'near;
                }
            }
        }
        println!("NEAR {near} at {at:?} placed={placed}");
    }
    if std::env::var("TRUST_FIXTURE_CALL_PARTY").is_ok_and(|v| v == "1") {
        let calls = [
            TrustIntent::Call(898),
            TrustIntent::CallCharacter {
                row: 0,
                preset: world_core::gambit::Preset::Healer,
            },
        ];
        for intent in calls {
            let ok = send(&mut h, Command::Trust(intent))?;
            step(&mut h, 200)?;
            println!("CALL {intent:?}: {ok}");
        }
    }
    let store = SaveStore::new(root, scene_of(&h));
    h.save(&store, camera())?;
    let t = h.state().trust;
    println!(
        "SAVED Pathfinder permit={} learned={:?}",
        t.permit(),
        t.learned_spells().collect::<Vec<_>>()
    );
    // re833: TRUST_ENGAGE_PROBE=<monster name> (after the save, nothing
    // saved): call Kupipi, Excenmille and Ayame where Pathfinder stands,
    // then for each such monster within 30 m stand beside it, engage, and
    // print where the alter egos are each second for 20 s.
    if let Ok(name) = std::env::var("TRUST_ENGAGE_PROBE") {
        engage_probe(&mut h, &name)?;
    }
    Ok(())
}

fn engage_probe(h: &mut Host, name: &str) -> Result<(), String> {
    for spell in [898, 899, 900] {
        let ok = send(h, Command::Trust(TrustIntent::Call(spell)))?;
        step(h, 150)?;
        println!("CALL {spell}: {ok}");
    }
    step(h, 300)?;
    let start = h.checkpoint();
    let origin = h.state().player.position;
    let mut targets: Vec<(u32, glam::Vec3)> = h
        .state()
        .npcs
        .iter()
        .filter(|n| n.name == name && n.position.distance(origin) < 30.)
        .map(|n| (n.id, n.position))
        .collect();
    targets.sort_by(|a, b| a.1.distance(origin).total_cmp(&b.1.distance(origin)));
    for (id, at) in targets.into_iter().take(4) {
        h.restore(start.clone())?;
        let mut placed = false;
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            let mut cp = h.checkpoint();
            let (x, z) = (at.x + a.cos() * 1.6, at.z + a.sin() * 1.6);
            let Some(y) = h
                .state()
                .collision
                .ground(glam::Vec2::new(x, z), at.y + 4.)
                .map(|g| g.height)
            else {
                continue;
            };
            cp.position = glam::Vec3::new(x, y, z);
            if h.restore(cp).is_ok() {
                placed = true;
                break;
            }
        }
        send(h, Command::SelectTarget(Some(id)))?;
        let engaged = send(h, Command::Engage)?;
        println!(
            "PROBE {name} {id:#x} at {at:?} ({:.1} m, {:+.1} m high from the call spot) placed={placed} engaged={engaged}",
            at.distance(origin),
            at.y - origin.y
        );
        for t in 0..20 {
            step(h, 60)?;
            let s = h.state();
            let e = s
                .npcs
                .iter()
                .find(|n| n.id == id)
                .map_or(at, |n| n.position);
            let mut line = format!("  t={t:2} player {:.1}", s.player.position.distance(e));
            for m in world_core::party::Member::ALL {
                let a = s.party_battle.actor(m);
                if let (true, Some(t)) = (a.placed, s.party_battle.seat(m).trust) {
                    line += &format!(
                        " | {t} d={:.1} dy={:+.1}{}",
                        a.position.distance(e),
                        a.position.y - e.y,
                        if a.moving { " moving" } else { "" }
                    );
                }
            }
            println!("{line}");
            if s.practice.is_none_or(|r| !r.active()) {
                println!("  fight over");
                break;
            }
        }
    }
    Ok(())
}

fn black_mage(h: &mut Host, at: u8) -> Result<(), String> {
    use world_core::{loadout::Slot, spellbook::Scroll};
    // The Warrior's weapons first (a Black Mage cannot equip them).
    for slot in [Slot::Main, Slot::Sub, Slot::Range, Slot::Ammo] {
        send(h, Command::EquipSlot { slot, item: None })?;
    }
    let mut cp = h.checkpoint();
    {
        let d = cp.data_mut();
        let rules = world_core::job_content::rules_for(d.career)?;
        d.career.change_main(
            Job::BlackMage,
            world_core::jobs::ChangeContext {
                at_job_change_location: true,
                alive: true,
                ..Default::default()
            },
            rules,
        )?;
        if !d.inventory.add(Scroll::Stone.item(), 1) {
            return Err("Pathfinder's bag is full".into());
        }
    }
    h.restore(cp)?;
    level(h, at)?;
    let learned = send(h, Command::LearnRealScroll(Scroll::Stone))?;
    let caps = h.state().resource_caps();
    let mut cp = h.checkpoint();
    cp.health.hp = caps.hp;
    cp.magic.mana = caps.mp;
    h.restore(cp)?;
    println!(
        "BLACK MAGE {:?} level {at} Stone learned={learned} blocker={:?} mp={}",
        h.state().career.main(),
        h.state().real_scroll_learning_blocker(Scroll::Stone),
        h.state().magic.mana
    );
    Ok(())
}

fn scene_of(h: &Host) -> u64 {
    h.state().area.as_ref().map_or(0, |a| a.binding().scene)
}

fn main() {
    if let Err(e) = run() {
        eprintln!("FAIL {e}");
        std::process::exit(1);
    }
}
