//! Private native-cache fixture for additive campaign upgrades. Never opens
//! ordinary profiles, runs earned leveling, or enters a renderer/audio device.
use asset_cache::{area, bundle::ExplorationBundle};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use world_core::{
    authority::Authority,
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::{Career, Job},
    nation_mission::Progress,
};
use world_host::{
    identity::{CharacterEntry, Profile},
    save::{Camera, SaveStore},
    Host,
};
fn authority(base: &Path, bundle: &str, area_file: &str) -> Result<Authority, String> {
    let b = ExplorationBundle::read(&base.join(bundle))?;
    let a = Arc::new(area::read(&base.join(area_file))?);
    let collision = CollisionWorld::new(
        b.terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
    );
    Authority::new_area(collision, glam::Vec2::ZERO, b.zone, a)
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err("verify_magicite_upgrade <Magicite package> <NEW private output>".into());
    }
    let base = PathBuf::from(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let output = PathBuf::from(&args[1]);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let parent = output
        .parent()
        .ok_or("Output needs parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(repo) || parent.ancestors().any(|p| p.join("FTABLE.DAT").is_file()) {
        return Err("Output must be outside repository and owned install".into());
    }
    std::fs::create_dir(&output).map_err(|e| e.to_string())?;
    let root = output.join("profiles");
    std::fs::create_dir(&root).map_err(|e| e.to_string())?;
    let name = "MagiciteLegacy";
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    let visits = [
        (
            "rulude-raw.bin",
            "rulude-appointment.area",
            0x6939162fc69bc198,
        ),
        (
            "upper-jeuno-play.bin",
            "upper-jeuno-midgame.area",
            0x111d066161cdef72,
        ),
        (
            "lower-jeuno-play.bin",
            "lower-jeuno.area",
            0x2a9eea5c12d29aea,
        ),
        (
            "port-bastok-play.bin",
            "port-bastok.area",
            0x661a45b82e2cbb74,
        ),
        ("rank2-davoi.bin", "davoi-rank3.area", 0x5b81d2fa1503f56c),
        (
            "meriphataud-play.bin",
            "meriphataud.area",
            0xdb606760aaa4ce4f,
        ),
    ];
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::with_connections(
        authority(&base, visits[0].0, visits[0].1)?,
        entry.gate(),
        SaveStore::new(&root, visits[0].2),
        Arc::new(Default::default()),
    );
    entry.enter_with_starting_job(
        name.into(),
        world_host::identity::Appearance::Default,
        Some(Job::Warrior),
    )?;
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))?;
    let mut cp = host.checkpoint();
    let mut c = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria)?;
    let current = world_core::job_content::rules_for(c)?;
    let old = world_core::campaign::level_forty_rules()?;
    let mut encoded = c.encode(current)?;
    encoded[8..16].copy_from_slice(&old.identity().to_le_bytes());
    c = Career::decode(&encoded, old)?;
    c.award(1500, old)?;
    cp.career = c;
    cp.magic.mana = 0;
    cp.health.hp = world_core::resources::caps(c).hp - 3;
    let mut money = cp.wallet.prepare().encode();
    money[16..20].copy_from_slice(&321u32.to_le_bytes());
    cp.wallet = world_core::currency::Wallet::decode(&money)?;
    let mut story = [0; 32];
    story[..8].copy_from_slice(b"FFXIMISS");
    story[8..12].copy_from_slice(&8u32.to_le_bytes());
    story[12..16].copy_from_slice(&511u32.to_le_bytes());
    story[18..20].copy_from_slice(&12u16.to_le_bytes());
    story[21..23].copy_from_slice(&1u16.to_le_bytes());
    story[23] = 1;
    story[24..26].copy_from_slice(&1u16.to_le_bytes());
    story[26] = 1;
    cp.nation_mission = Progress::decode(&story)?;
    host.restore(cp.clone())?;
    host.save(&SaveStore::new(&root, visits[0].2), camera)?;
    for &(bundle, area, scene) in &visits[1..] {
        let store = SaveStore::new(&root, scene);
        host.travel(authority(&base, bundle, area)?, store.clone(), camera)?;
        host.save(&store, camera)?;
    }
    let profile = Profile::new(name.into())?;
    let store = world_host::journal::Store::new(&root, &profile)?;
    let before = store.load()?.ok_or("Missing fixture journal")?;
    let original = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    let old_active = before.active();
    let run = || -> Result<(), String> {
        let result = std::process::Command::new(base.join("play-sandoria-magicite.sh"))
            .args(["--upgrade", name])
            .env("FFXI_SAVE_DIR", &root)
            .output()
            .map_err(|e| e.to_string())?;
        if !result.status.success() {
            return Err(String::from_utf8_lossy(&result.stderr).into());
        }
        Ok(())
    };
    run()?;
    let after = store.load()?.ok_or("Missing upgraded journal")?;
    let active = after.active();
    assert_eq!(active.nation_mission, old_active.nation_mission);
    assert_eq!(active.inventory, old_active.inventory);
    assert_eq!(active.wallet, old_active.wallet);
    assert_eq!(active.storage, old_active.storage);
    assert_eq!(active.health, old_active.health);
    assert_eq!(active.progression, old_active.progression);
    assert_eq!(active.clock, old_active.clock);
    assert_eq!(
        active
            .career
            .progress(
                Job::Warrior,
                world_core::job_content::rules_for(active.career)?
            )?
            .total_xp,
        1500
    );
    assert_eq!(
        world_core::job_content::rules_for(active.career)?.level_cap(),
        50
    );
    for &(zone, _, scene) in &visits {
        let name = if zone == "rank2-davoi.bin" {
            "davoi"
        } else if zone == "rulude-raw.bin" {
            "rulude"
        } else {
            zone.trim_end_matches("-play.bin")
        };
        let wanted = area::read(&base.join(format!("{name}-magicite.area")))?;
        assert_eq!(after.population_identity(scene), Some(wanted.identity()));
    }
    assert!(std::fs::read_dir(&root)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|e| e == "bak"))
        .any(|e| std::fs::read(e.path()).is_ok_and(|b| b == original)));
    let bytes = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    run()?;
    assert_eq!(
        std::fs::read(store.path()).map_err(|e| e.to_string())?,
        bytes
    );
    println!("PASS real six-area cap40 profile -> Magicite cap50; exact backup, progress and repeated upgrade unchanged; no ordinary profile or earned grind");
    Ok(())
}
