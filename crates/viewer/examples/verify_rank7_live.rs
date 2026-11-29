//! Private advanced fixture for actual Marauder admission, effects and restart.
//! No earned-level tour, ordinary profile or full-route replay is used.
#[path = "support/stars_fixture.rs"]
mod fixture;
#[path = "support/rank7_fixture.rs"]
mod rank7_fixture;
use rank7_fixture::history;
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    jobs::Job,
    nation_mission::{self, rank_seven as rank},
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
fn world(base: &Path, stage: &Path) -> Result<Authority, String> {
    let b = asset_cache::bundle::ExplorationBundle::read(&base.join("ronfaure.bin"))?;
    let area = Arc::new(asset_cache::area::read(&stage.join("ronfaure-rank8.area"))?);
    let w = world_core::collision::CollisionWorld::new(
        b.terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
    );
    let objective = Arc::new(asset_cache::area_objective::read(
        &stage.join("ronfaure-rank8.objective"),
        &area,
    )?);
    let a =
        Authority::new_area_with_objective(w, glam::Vec2::ZERO, b.zone, area.clone(), objective)?
            .with_character_storage()?
            .with_clouds_content(true)?
            .with_control_content(true)?
            .with_royal_content(true)?
            .with_stars_content(true)?
            .with_steal_content(true)?
            .with_special_content(true)?
            .with_item_use_content(true)?
            .with_rank_seven_content(true)?;
    a.with_area_loot(Arc::new(asset_cache::area_loot::read(
        &stage.join("ronfaure-rank8.loot"),
        &area,
    )?))?
    .with_area_shop(Arc::new(asset_cache::area_shop::read(
        &stage.join("ronfaure-rank8.shop"),
        &area,
    )?))
}
// Isolated owned-area fixtures exercise nearby services; these placements do
// not establish that a human has walked the connecting routes.
fn town(base: &Path, ordinal: u16) -> Result<Authority, String> {
    let (bundle, population) = match ordinal {
        230 => ("sandoria.bin", "southern-sandoria-clouds.area"),
        231 => ("northern-sandoria.bin", "northern-sandoria-clouds.area"),
        233 => ("chateau-play.bin", "chateau-crystal.area"),
        _ => return Err("Unknown private town fixture".into()),
    };
    named_world(base, bundle, population)
}
fn named_world(base: &Path, bundle: &str, population: &str) -> Result<Authority, String> {
    let b = asset_cache::bundle::ExplorationBundle::read(&base.join(bundle))?;
    let area = Arc::new(asset_cache::area::read(&base.join(population))?);
    let collision = world_core::collision::CollisionWorld::new(
        b.terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
    );
    Authority::new_area(collision, glam::Vec2::ZERO, b.zone, area)?
        .with_character_storage()?
        .with_clouds_content(true)?
        .with_control_content(true)?
        .with_royal_content(true)?
        .with_stars_content(true)?
        .with_steal_content(true)?
        .with_special_content(true)?
        .with_item_use_content(true)?
        .with_rank_seven_content(true)
}
fn near(h: &mut Host, probe: &Authority, actor: u32) -> Result<(), String> {
    let home = h
        .state()
        .npcs
        .iter()
        .find(|n| n.id == actor)
        .ok_or("Missing service actor")?
        .position;
    let mut cp = h.checkpoint();
    cp.position = fixture::approach(probe, home)?;
    cp.motion = Default::default();
    h.restore(cp.clone())
}
fn warp_branch(
    base: &Path,
    stage: &Path,
    out: &Path,
    source: world_core::authority::Checkpoint,
    camera: Camera,
) -> Result<(), String> {
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let save = SaveStore::new(out, rank::WEST_RONFAURE);
    let mut entry = CharacterEntry::load(out);
    entry.enter("RankWarpTraveler".into())?;
    let mut h = Host::new(world(base, stage)?, entry.gate(), save);
    h.begin_shared_character(&entry)?;
    let mut cp = source.clone();
    require(
        cp.inventory
            .add(world_core::inventory::Item::InstantWarp, 1),
        "Private branch scroll capacity",
    )?;
    h.restore(cp.clone())?;
    require(
        send(&mut h, Command::UseInstantWarp)?,
        "Native mission Warp channel rejected",
    )?;
    step(&mut h, 600)?;
    let paid = h.checkpoint();
    require(
        paid.item_use.ready().is_some(),
        "Mission Warp did not finish its actual ten-second channel",
    )?;
    let home = SaveStore::new(out, world_host::home_point::SOUTHERN_SAN_DORIA);
    h.service_travel(town(base, 230)?, home.clone(), camera)?;
    let arrived = h.checkpoint();
    require(
        arrived.rank_seven.stage() == 1 && !arrived.marauder.active(),
        "Warp retained an active or unclaimed field victory",
    )?;
    require(
        arrived.health == paid.health
            && arrived.magic == paid.magic
            && arrived.special == paid.special
            && arrived.wallet == paid.wallet
            && arrived.career == paid.career
            && arrived.progression == paid.progression,
        "Mission Warp changed paid resources or awarded progression",
    )?;
    require(
        arrived
            .inventory
            .count(world_core::inventory::Item::InstantWarp)
            == 0
            && !arrived.item_use.busy(),
        "Mission Warp duplicated scroll payment",
    )?;
    h.save(&home, camera)?;
    h.load(&home)?;
    require(
        h.checkpoint() == arrived,
        "Mission Warp result changed after restart",
    )?;
    Ok(())
}
fn step(h: &mut Host, ticks: usize) -> Result<(), String> {
    for _ in 0..ticks {
        h.advance(1. / 60.)?;
    }
    Ok(())
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 3 {
        return Err("verify_rank7_live SERVICES_PACKAGE RANK8_STAGE NEW_PRIVATE_OUTPUT".into());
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
    if out
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?
        .starts_with(repo)
    {
        return Err("Keep private profiles outside repository".into());
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let save = SaveStore::new(out, rank::WEST_RONFAURE);
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    let mut entry = CharacterEntry::load(out);
    entry.enter("MarauderTraveler".into())?;
    let mut h = Host::new(world(base, stage)?, entry.gate(), save.clone());
    h.begin_shared_character(&entry)?;
    let (mut template, _) = fixture::load(base, base, &base.join("horlais.bin"), Job::Warrior)?;
    fixture::prepare(&mut template, Job::Warrior)?;
    let mut cp = template.checkpoint();
    let local = h.checkpoint();
    cp.area_identity = local.area_identity;
    cp.area_combat = local.area_combat;
    cp.area_motion = local.area_motion;
    cp.area_objective = local.area_objective;
    cp.area_loot = local.area_loot;
    cp.area_shop = local.area_shop;
    cp.loot = local.loot;
    cp.steal_claims = world_core::steal::Claims::new(h.state().area.as_ref().unwrap());
    let (previous, royal) = history()?;
    cp.nation_mission = previous;
    cp.royal_mission = royal;
    {
        let cp = cp.data_mut();
        cp.item_use.adopt(cp.career, true)
    }?;
    cp.rank_seven.adopt(royal, true)?;
    require(
        cp.rank_seven
            .accept(rank::Mission::PrestigeOfThePapsque, royal, previous),
        "Private earned history fixture",
    )?;
    require(
        {
            let portable_data = cp.data_mut();
            portable_data.rank_seven.visit(
                231,
                nation_mission::PAPAL_CHAMBERS,
                &mut portable_data.wallet,
            )
        },
        "Private Papal request fixture",
    )?;
    // Private earned proficiency and owned weapon fixture; ordinary play never
    // receives these grants. Use the public decoder to enforce earned caps.
    require(
        cp.inventory
            .add(world_core::inventory::Item::MythrilDegen, 1),
        "Fixture weapon capacity",
    )?;
    require(
        {
            let portable_data = cp.data_mut();
            portable_data.inventory.equip(
                Some(world_core::inventory::Item::MythrilDegen),
                portable_data.career,
            )
        },
        "Fixture weapon restriction",
    )?;
    let mut skills = cp.tactical.skills.encode();
    skills[24..26].copy_from_slice(&2u16.to_le_bytes());
    skills[32..].fill(0);
    for (i, skill) in [
        world_core::melee_skills::Skill::Sword,
        world_core::melee_skills::Skill::Evasion,
    ]
    .into_iter()
    .enumerate()
    {
        let at = 32 + i * 4;
        skills[at..at + 2].copy_from_slice(&(skill as u16).to_le_bytes());
        skills[at + 2..at + 4].copy_from_slice(&2000u16.to_le_bytes());
    }
    cp.tactical.skills = world_core::melee_skills::State::decode(&skills, cp.career)?;
    world_core::melee_skills::project_studies(&mut cp);
    cp.position = rank::world::LEDGE_ARRIVAL;
    cp.health.hp = world_core::resources::caps(cp.career).hp;
    cp.party_battle.arrive();
    require(
        cp.special.begin(
            0,
            world_core::special_abilities::Ability::MightyStrikes,
            Job::Warrior,
            true,
        ),
        "Private paid special fixture",
    )?;
    h.restore(cp.clone())?;
    require(
        !h.state().npc_visible(rank::MARAUDER),
        "Mission boss visible before admission",
    )?;
    require(
        !send(&mut h, Command::EnterBattlefield)?,
        "Field battle entered without actual cache dialogue",
    )?;
    require(
        send(&mut h, Command::Interact)?,
        "Owned cache dialogue failed",
    )?;
    require(
        h.state().battlefield_entry_blocker().is_none(),
        h.state().battlefield_entry_blocker().unwrap_or(""),
    )?;
    let resources = h.checkpoint();
    require(
        send(&mut h, Command::EnterBattlefield)?,
        "Native field admission failed",
    )?;
    require(
        h.state().rank_seven.stage() == 2
            && h.state().marauder.active()
            && h.state().npc_visible(rank::MARAUDER),
        "Field admission did not activate real group/controller",
    )?;
    require(
        h.state().health == resources.health
            && h.state().magic == resources.magic
            && h.state().special == resources.special,
        "Admission changed paid character resources",
    )?;
    let admitted = h.checkpoint();
    let mut half = h.checkpoint();
    half.practice
        .as_mut()
        .ok_or("No actual primary round")?
        .enemy_hp = 8000;
    h.restore(half.clone())?;
    step(&mut h, 1)?;
    require(
        h.state().marauder.triggered() && h.state().marauder.special().remaining() == 2700,
        "Actual opponent HP did not trigger shared Hundred Fists",
    )?;
    step(&mut h, 20)?;
    require(
        h.state().marauder.special().remaining() == 2680,
        "Host ticks did not pay down NPC effect",
    )?;
    require(send(&mut h, Command::TogglePause)?, "Pause failed")?;
    let frozen = h.checkpoint();
    step(&mut h, 60)?;
    require(
        h.checkpoint() == frozen,
        "Pause advanced mission/controller/resources",
    )?;
    require(send(&mut h, Command::TogglePause)?, "Resume failed")?;
    h.save(&save, camera)?;
    let before = h.checkpoint();
    let path = h
        .character_save_path()
        .ok_or("No character journal")?
        .to_path_buf();
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    require(
        bytes[8..12] == 60u32.to_le_bytes(),
        "Active field fight did not use journal60",
    )?;
    drop(h);
    let mut entry = CharacterEntry::load(out);
    let mut h = Host::new(world(base, stage)?, entry.gate(), save.clone());
    h.continue_character(&mut entry)?;
    require(
        h.checkpoint() == before,
        "Actual journal restart changed encounter/controller/paid resources",
    )?;
    // Private low HP fixture verifies the real attributed combat resolution,
    // rather than calling mission.victory or granting a quest item directly.
    let mut final_hit = h.checkpoint();
    final_hit.practice.as_mut().unwrap().enemy_hp = 1;
    final_hit.practice.as_mut().unwrap().cooldown = 0;
    let target = h
        .state()
        .npcs
        .iter()
        .find(|n| n.id == rank::MARAUDER)
        .ok_or("Actual Marauder pose")?
        .position;
    final_hit.position = fixture::approach(&world(base, stage)?, target)?;
    let mut skills = final_hit.tactical.skills.encode();
    skills[16..24].copy_from_slice(&1u64.to_le_bytes());
    final_hit.tactical.skills = world_core::melee_skills::State::decode(&skills, final_hit.career)?;
    h.restore(final_hit.clone())?;
    require(
        send(&mut h, Command::SelectTarget(Some(rank::MARAUDER)))?,
        "Restored fight target selection failed",
    )?;
    // Checked close-range fixture isolates attribution from pacing/balance.
    let blocker = h
        .state()
        .auto_attack_blocker()
        .unwrap_or("Auto-attack rejected");
    require(send(&mut h, Command::SetAutoAttack(true))?, blocker)?;
    for _ in 0..900 {
        h.advance(1. / 60.)?;
        if h.state().rank_seven.stage() != 2 {
            break;
        }
    }
    if h.state().rank_seven.stage() != 3 || h.state().marauder.active() {
        eprintln!("Combat failure: progress={:?}, round={:?}, hp={}, player={:?}, target={:?}, blocker={:?}", h.state().rank_seven, h.state().practice, h.state().health.hp, h.state().player.position, h.state().npcs.iter().find(|n| n.id == rank::MARAUDER).map(|n| n.position), h.state().auto_attack_blocker());
        for event in h.state().battle.entries() {
            eprintln!("{}", event.kind.line());
        }
    }
    require(
        h.state().rank_seven.stage() == 3 && !h.state().marauder.active(),
        "Actual strike did not credit/retire field opponent",
    )?;
    require(
        h.state().wallet == before.wallet && h.state().career == before.career,
        "Field boss granted ordinary gil/levels or changed job selection",
    )?;
    h.save(&save, camera)?;
    h.load(&save)?;
    require(
        h.state().rank_seven.stage() == 3,
        "Unclaimed field victory did not survive same-area restart",
    )?;
    let won = h.checkpoint();
    warp_branch(base, stage, &out.join("withdraw"), admitted, camera)?;
    warp_branch(base, stage, &out.join("unclaimed"), won.clone(), camera)?;
    // Leaving the actual ledge loses an unclaimed victory even without zoning.
    let mut off_ledge = won.clone();
    off_ledge.position = world(base, stage)?.state().spawn;
    h.restore(off_ledge.clone())?;
    step(&mut h, 1)?;
    require(
        h.state().rank_seven.stage() == 1,
        "Leaving ledge retained unclaimed victory",
    )?;
    h.restore(won.clone())?;
    near(&mut h, &world(base, stage)?, rank::FIELD_TRIGGER)?;
    require(
        send(&mut h, Command::Interact)? && h.state().rank_seven.has_tablet(),
        "Actual cache examination did not claim tablet",
    )?;
    let claimed = h.checkpoint();
    send(&mut h, Command::Interact)?;
    require(
        h.state().rank_seven == claimed.rank_seven && h.state().wallet == claimed.wallet,
        "Cache examination duplicated reward",
    )?;
    send(&mut h, Command::CloseDialogue)?;
    h.save(&save, camera)?;
    h.load(&save)?;
    require(
        h.state().rank_seven.has_tablet(),
        "Claimed tablet lost on restart",
    )?;
    let north = town(base, 231)?;
    let north_save = SaveStore::new(out, north.state().area.as_ref().unwrap().binding().scene);
    h.travel(north, north_save.clone(), camera)?;
    require(
        h.state().rank_seven.has_tablet(),
        "Claimed tablet lost on departure",
    )?;
    near(&mut h, &town(base, 231)?, nation_mission::PAPAL_CHAMBERS)?;
    require(
        send(&mut h, Command::Interact)?
            && h.state()
                .rank_seven
                .completed(rank::Mission::PrestigeOfThePapsque),
        "Native Papal report failed",
    )?;
    let finished = h.checkpoint();
    send(&mut h, Command::Interact)?;
    require(
        h.state().rank_seven == finished.rank_seven && h.state().wallet == finished.wallet,
        "Papal report repeated reward",
    )?;
    send(&mut h, Command::CloseDialogue)?;
    h.save(&north_save, camera)?;
    h.load(&north_save)?;
    require(
        h.state()
            .rank_seven
            .completed(rank::Mission::PrestigeOfThePapsque),
        "Papal completion lost on restart",
    )?;
    let south = town(base, 230)?;
    let south_save = SaveStore::new(out, world_host::home_point::SOUTHERN_SAN_DORIA);
    h.travel(south, south_save.clone(), camera)?;
    near(&mut h, &town(base, 230)?, nation_mission::ENDRACION)?;
    require(
        send(&mut h, Command::Interact)?
            && h.state().rank_seven.active() == Some(rank::Mission::TheSecretWeapon)
            && h.state().rank_seven.stage() == 0,
        "Mission guard did not offer earned Secret Weapon",
    )?;
    send(&mut h, Command::CloseDialogue)?;
    let garden = town(base, 233)?;
    let garden_save = SaveStore::new(out, garden.state().area.as_ref().unwrap().binding().scene);
    h.travel(garden, garden_save.clone(), camera)?;
    near(&mut h, &town(base, 233)?, nation_mission::royal::GARDENER)?;
    require(
        send(&mut h, Command::Interact)? && h.state().rank_seven.stage() == 1,
        "Native garden briefing failed",
    )?;
    send(&mut h, Command::CloseDialogue)?;
    h.save(&garden_save, camera)?;
    h.load(&garden_save)?;
    require(
        h.state().rank_seven.stage() == 1,
        "Garden briefing lost on restart",
    )?;
    h.travel(town(base, 230)?, south_save.clone(), camera)?;
    near(&mut h, &town(base, 230)?, nation_mission::ENDRACION)?;
    require(
        send(&mut h, Command::Interact)? && h.state().rank_seven.stage() == 2,
        "Native guard orders failed",
    )?;
    send(&mut h, Command::CloseDialogue)?;
    h.save(&south_save, camera)?;
    h.load(&south_save)?;
    require(
        h.state().rank_seven.stage() == 2 && h.state().wallet == claimed.wallet,
        "Orders lost or unearned rank reward granted",
    )?;
    let prison = named_world(stage, "bostaunieux-raw.bin", "bostaunieux.area")?;
    let prison_save = SaveStore::new(out, rank::BOSTAUNIEUX);
    h.travel(prison, prison_save.clone(), camera)?;
    for actor in [rank::SEWER_ATTENDANT, rank::SEWER_LID] {
        near(
            &mut h,
            &named_world(stage, "bostaunieux-raw.bin", "bostaunieux.area")?,
            actor,
        )?;
        let before = h.checkpoint();
        require(
            send(&mut h, Command::Interact)?,
            "Native sewer service rejected",
        )?;
        let after = h.checkpoint();
        require(
            (after.position - rank::world::LOWER_ARRIVAL).length() < 0.01,
            "Sewer service did not reach checked lower landing",
        )?;
        require(
            after.health == before.health
                && after.magic == before.magic
                && after.special == before.special
                && after.career == before.career
                && after.wallet == before.wallet
                && after.rank_seven == before.rank_seven,
            "Sewer descent changed paid resources or mission progress",
        )?;
        require(
            !send(&mut h, Command::Interact)?,
            "Sewer descent usable remotely from lower floor",
        )?;
        h.save(&prison_save, camera)?;
        h.load(&prison_save)?;
        require(h.checkpoint() == after, "Sewer landing changed on restart")?;
    }
    println!("PASS actual Marauder admission, hidden boss, shared halfHP Hundred Fists, pause, journal60/save74 paid-state restart, ordinary strike attribution, unclaimed victory restart/ledge-loss, active and unclaimed ten-second paid Warp withdrawal, cache tablet claim/repeat guard, departure/Papal completion/restart, Secret Weapon guard acceptance/garden briefing/orders with restart, nearby sewer services with retained resources and lower-floor restart; private output {}",out.display());
    Ok(())
}
