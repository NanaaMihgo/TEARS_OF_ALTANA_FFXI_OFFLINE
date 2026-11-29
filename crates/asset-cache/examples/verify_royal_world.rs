//! Private native-geometry checks, using trusted advanced states instead of grinding.
//! Does not establish human pacing, complete walks or full battle acceptance.
use glam::{Vec2, Vec3};
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::{Career, Job},
    nation_mission::{
        self,
        royal::{self, Mission},
    },
};
use world_host::{
    save::{Camera, SaveStore},
    Host,
};
#[path = "support/population_catalog.rs"]
mod population_catalog;
fn require(ok: bool, reason: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(reason.into())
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
fn make(base: &Path, stage: &Path) -> Result<Host, String> {
    let bundle = asset_cache::bundle::ExplorationBundle::read(&base.join("ranperre-tomb.bin"))?;
    let area = Arc::new(asset_cache::area::read(
        &stage.join("ranperre-royal-v2.area"),
    )?);
    let collision = CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    let a = Authority::new_area(collision, Vec2::ZERO, bundle.zone, area)?
        .with_character_storage()?
        .with_control_content(true)?
        .with_royal_content(true)?;
    Ok(Host::diagnostic(a))
}
fn rank_six() -> Result<nation_mission::Progress, String> {
    let mut b = [0; 32];
    b[..8].copy_from_slice(b"FFXIMISS");
    b[8..12].copy_from_slice(&11u32.to_le_bytes());
    b[12..16].copy_from_slice(&0xfffu32.to_le_bytes());
    b[18..20].copy_from_slice(&12u16.to_le_bytes());
    b[23] = 1;
    b[26] = 1;
    b[27..29].copy_from_slice(&1663u16.to_le_bytes());
    b[29] = 7;
    b[30] = 3;
    nation_mission::Progress::decode(&b)
}
fn fixture(h: &mut Host) -> Result<(), String> {
    let mut cp = h.checkpoint();
    cp.career = Career::start_campaign_encounters(Job::RedMage, Campaign::SanDoria)?;
    {
        let cp = cp.data_mut();
        cp.career.award(
            world_core::campaign::progression()?
                .threshold(50)
                .ok_or("Missing level50 threshold")?,
            world_core::job_content::rules_for(cp.career)?,
        )
    }?;
    cp.wallet = cp.wallet.prepare();
    {
        let cp = cp.data_mut();
        cp.inventory.enable_loadout(cp.career, cp.journey)
    }?;
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt(cp.career)
    }?;
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_party(cp.career)
    }?;
    cp.party_battle.adopt_tiered_magic()?;
    cp.tactical = world_core::tactical::Tactical::start(cp.career)?;
    {
        let cp = cp.data_mut();
        cp.tactical.adopt_melee(cp.career, [0; 4])
    }?;
    world_core::melee_skills::project_studies(&mut cp);
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_support(cp.career)
    }?;
    {
        let cp = cp.data_mut();
        cp.tactical.abilities.adopt(cp.career, true)
    }?;
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_control(cp.career, true)
    }?;
    cp.royal_mission.adopt(true, true)?;
    cp.nation_mission = rank_six()?;
    let caps = world_core::resources::caps(cp.career);
    cp.health.hp = caps.hp - 20;
    cp.magic.mana = caps.mp - 12;
    cp.walked = 123.;
    // Private prerequisite fixture, never a player-facing grant or acceptance claim.
    require(
        {
            let cp = cp.data_mut();
            cp.royal_mission
                .accept(Mission::LeautesLastWishes, cp.nation_mission)
        },
        "6-1 fixture prerequisite",
    )?;
    for id in [
        nation_mission::journey::HALVER,
        nation_mission::shadow_lord::GREAT_HALL[0],
        nation_mission::journey::HALVER,
    ] {
        require(
            {
                let cp = cp.data_mut();
                cp.royal_mission.visit(233, id, &mut cp.wallet)
            },
            "Royal briefing fixture",
        )?;
    }
    cp.royal_mission.enter_battle(125, royal::DREAMROSE);
    cp.royal_mission.victory(125, royal::SABOTENDER);
    {
        let cp = cp.data_mut();
        cp.royal_mission
            .visit(125, royal::DREAMROSE, &mut cp.wallet)
    };
    {
        let cp = cp.data_mut();
        cp.royal_mission
            .visit(233, nation_mission::journey::HALVER, &mut cp.wallet)
    };
    require(
        cp.royal_mission.garden_event(),
        "Garden prerequisite fixture",
    )?;
    require(
        {
            let cp = cp.data_mut();
            cp.royal_mission
                .accept(Mission::RanperresFinalRest, cp.nation_mission)
        },
        "6-2 fixture prerequisite",
    )?;
    {
        let cp = cp.data_mut();
        cp.royal_mission
            .visit(233, nation_mission::rank_three::PRINCE_DOOR, &mut cp.wallet)
    };
    cp.position = royal::TOMB_OUTER_ENTRY;
    cp.position.y = h
        .state()
        .collision
        .ground(Vec2::new(cp.position.x, cp.position.z), cp.position.y + 1.)
        .ok_or("No outer floor")?
        .height;
    h.restore(cp.clone())
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 3 {
        return Err("verify_royal_world PREDECESSOR_PACKAGE ROYAL_STAGE NEW_PRIVATE_OUTPUT".into());
    }
    let (base, stage, out) = (
        Path::new(&args[0]),
        Path::new(&args[1]),
        Path::new(&args[2]),
    );
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let parent = out
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(repo) {
        return Err("Private fixture saves must be outside the repository".into());
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let areas = population_catalog::areas(&stage.join("world-royal.areas"))?;
    require(royal::available_in(&areas)?, "Complete Royal pack")?;
    let graph = world_host::connections::Graph::read(&stage.join("royal.connections"))?;
    let scenes = areas.iter().map(|a| a.binding().scene).collect::<Vec<_>>();
    graph.validate_catalog(&scenes)?;
    graph.validate_royal_pack(&scenes)?;
    let mut h = make(base, stage)?;
    fixture(&mut h)?;
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    let disk = SaveStore::new(out, nation_mission::TOMB_SCENE);
    let resources = (
        h.state().career,
        h.state().inventory,
        h.state().health,
        h.state().magic.mana,
    );
    // Normal movement cannot simply walk through the closed door or evade the quest.
    for _ in 0..90 {
        send(
            &mut h,
            Command::Input {
                movement: Vec2::NEG_X,
                yaw: 0.,
            },
        )?;
        h.advance(1. / 60.)?;
    }
    send(
        &mut h,
        Command::Input {
            movement: Vec2::ZERO,
            yaw: 0.,
        },
    )?;
    require(
        h.state().player.position.x > -76.,
        "Physical door did not stop ordinary walking",
    )?;
    require(
        h.state().royal_mission.stage() == 1,
        "Walking advanced the mission",
    )?;
    let blocked = h.checkpoint();
    require(send(&mut h, Command::Interact)?, "Closed-door dialogue")?;
    require(
        h.state().player.position.distance(blocked.position) < 0.01,
        "Unwon door admitted the player",
    )?;
    require(
        h.state().royal_mission.stage() == 1,
        "Closed door advanced mission",
    )?;
    send(&mut h, Command::CloseDialogue)?;
    h.save(&disk, camera)?;
    let profile = world_host::identity::Profile::new("RoyalGateFixture".into())?;
    let journal = world_host::journal::Journal::new(&profile, disk.read()?)?;
    population_catalog::check(&journal, &[&stage.join("world-royal.areas")])?;
    require(
        disk.read()?.royal_mission == blocked.royal_mission,
        "Closed-door save mismatch",
    )?;
    let mut resumed = make(base, stage)?;
    resumed.load(&disk)?;
    require(
        resumed.state().royal_mission == blocked.royal_mission,
        "Closed-door restart mismatch",
    )?;
    // Trusted terminal fixture; actual battle execution is verified separately.
    let mut won = resumed.checkpoint();
    require(
        won.royal_mission.enter_battle(190, royal::STONE_DOOR),
        "Guardian fixture admission",
    )?;
    for id in royal::SKELETONS {
        require(won.royal_mission.victory(190, id), "Guardian fixture claim")?;
    }
    resumed.restore(won.clone())?;
    let before = resumed.checkpoint();
    require(
        send(&mut resumed, Command::Interact)?,
        "Earned door interaction",
    )?;
    require(
        resumed.state().royal_mission.stage() == 4,
        "Door event did not advance",
    )?;
    require(
        resumed
            .state()
            .player
            .position
            .distance(royal::TOMB_INNER_ENTRY)
            < 0.01,
        "Door did not reach native chamber",
    )?;
    require(
        resumed.state().player.distance_walked == before.walked,
        "Door reset walked distance",
    )?;
    require(
        (
            resumed.state().career,
            resumed.state().inventory,
            resumed.state().health,
            resumed.state().magic.mana,
        ) == resources,
        "Door changed resources/progression",
    )?;
    resumed.save(&disk, camera)?;
    let mut inside = make(base, stage)?;
    inside.load(&disk)?;
    require(
        inside.state().royal_mission.tomb_passage_open(),
        "Earned passage lost on restart",
    )?;
    // Reach the actual inner actor with normal interaction, not a direct quest-stage call.
    let home = inside
        .state()
        .area
        .as_ref()
        .unwrap()
        .actor(royal::TOMB)
        .unwrap()
        .home;
    let mut near = inside.checkpoint();
    near.position = home + Vec3::X * 1.2;
    inside.restore(near.clone())?;
    require(
        send(&mut inside, Command::Interact)?,
        "Inner Tombstone interaction",
    )?;
    require(
        inside.state().royal_mission.stage() == 5,
        "Inner book not obtained",
    )?;
    require(
        inside
            .state()
            .royal_mission
            .keys()
            .contains(&"Ancient San d'Orian book"),
        "Book key missing",
    )?;
    inside.save(&disk, camera)?;
    let mut reloaded = make(base, stage)?;
    reloaded.load(&disk)?;
    require(
        reloaded.state().royal_mission == inside.state().royal_mission,
        "Book claim lost or replayed on restart",
    )?;
    println!("PASS native Royal world:68-area actors/routes; physical blocked door; earned E passage; native inner Tombstone; save68/restart; resources and travelled distance preserved. Private advanced/terminal fixtures; complete walks, full battles and pacing remain manual.");
    Ok(())
}
