//! Focused private owned-geometry Steal/save/UI check. No normal profiles or grinding.
use glam::{Vec2, Vec3};
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    jobs::{Career, Job},
    steal,
};
use world_host::{
    save::{Camera, SaveStore},
    Host,
};
fn require(ok: bool, message: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(message.into())
    }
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
fn make(base: &Path, stage: &Path, predecessor: bool) -> Result<(Host, Vec<u8>), String> {
    let bundle = asset_cache::bundle::ExplorationBundle::read(&base.join("beadeaux-play.bin"))?;
    let area = Arc::new(asset_cache::area::read(&if predecessor {
        base.join("beadeaux-magicite.area")
    } else {
        stage.join("beadeaux-stars.area")
    })?);
    let world = world_core::collision::CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    let a = Authority::new_area(world, Vec2::ZERO, bundle.zone, area)?
        .with_character_storage()?
        .with_control_content(true)?
        .with_royal_content(true)?
        .with_stars_content(true)?
        .with_steal_content(true)?;
    Ok((Host::diagnostic(a), bundle.font))
}
fn ui_capture(h: &Host, font: Vec<u8>, base: &Path, out: &Path) -> Result<(), String> {
    use ui::game::{AbilityChoice, GameHud, Hit, Modal, Model};
    let state = h.state();
    let mut rows = world_core::job_abilities::Ability::ALL
        .into_iter()
        .map(|a| AbilityChoice {
            id: a as u16,
            label: a.definition().label.into(),
            blocker: Some("Job restricted".into()),
            cancel_blocker: Some("Inactive".into()),
            details: vec![],
        })
        .collect::<Vec<_>>();
    rows.push(AbilityChoice {
        id: u16::from(steal::MENU_ID),
        label: "Steal".into(),
        blocker: state.steal_blocker().map(str::to_owned),
        cancel_blocker: Some("No timed effect".into()),
        details: vec![
            "THF5 | Main or support".into(),
            "Steal an item; no damage".into(),
            "Recast300s | Range4.4m".into(),
            format!("Ready in{}s", state.steal.recast(0).div_ceil(60)),
            "Target: Platinum Quadav".into(),
            "Claim lasts until defeat/respawn".into(),
        ],
    });
    let mut hud = GameHud::new(font)?;
    let skin = asset_cache::ui_skin::read(&base.join("window.skin"))?;
    hud.set_window_skin(Some(Arc::new(ui::skin::WindowSkin::new(
        skin.images.map(|i| i.rgba),
    )?)));
    let art = asset_cache::ui_art::read(&base.join("menu.art"))?;
    hud.set_ui_art(Some(Arc::new(ui::art::UiArt::new(
        art.glyphs,
        art.pointer,
    )?)));
    hud.update(
        Model {
            gil: Some(state.wallet.gil()),
            modal: Some(Modal::Abilities {
                selected: u16::from(steal::MENU_ID),
                rows,
            }),
            name: "Private Steal fixture".into(),
            job: "THF50".into(),
            hp: (state.health.hp, state.resource_caps().hp),
            mp: (state.magic.mana, state.resource_caps().mp),
            tp: state.tactical.amount(),
            exp: None,
            status: "".into(),
            message: None,
            target: None,
            objective: "".into(),
            objective_detail: "".into(),
            chat: vec![],
        },
        (1280, 720),
        1.,
    );
    require(
        hud.hit_center(Hit::ChooseAbility(u16::from(steal::MENU_ID)))
            .is_some(),
        "Sixth ability row is inaccessible",
    )?;
    require(
        hud.hit_center(Hit::UseAbility(u16::from(steal::MENU_ID)))
            .is_some(),
        "Steal action button unavailable",
    )?;
    let c = hud.canvas();
    renderer::OffscreenFrame {
        width: c.width,
        height: c.height,
        bytes_per_row: c.width * 4,
        pixels: c.pixels.clone(),
    }
    .write_png(&out.join("steal-menu.png"))
    .map_err(|e| e.to_string())?;
    Ok(())
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 3 {
        return Err("verify_steal ROYAL_PACKAGE STARS_BEADEAUX_STAGE NEW_PRIVATE_OUTPUT".into());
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
        return Err("Private saves/captures belong outside repository".into());
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let (mut h, font) = make(base, stage, false)?;
    let mut cp = h.checkpoint();
    cp.career =
        Career::start_campaign_encounters(Job::Thief, world_core::campaign::Campaign::SanDoria)?;
    {
        let cp = cp.data_mut();
        cp.career.award(
            world_core::campaign::progression()?
                .threshold(50)
                .ok_or("Level50 fixture")?,
            world_core::job_content::rules_for(cp.career)?,
        )
    }?;
    cp.wallet = cp.wallet.prepare();
    {
        let data = cp.data_mut();
        data.inventory.enable_loadout(data.career, data.journey)?;
    }
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt(cp.career)
    }?;
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_party(cp.career)
    }?;
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_support(cp.career)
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
        cp.tactical.abilities.adopt(cp.career, true)
    }?;
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_control(cp.career, true)
    }?;
    cp.royal_mission.adopt(true, true)?;
    {
        let cp = cp.data_mut();
        cp.stars.adopt(cp.career, true, true)
    }?;
    {
        let cp = cp.data_mut();
        cp.steal.adopt(cp.career, true)
    }?;
    let area = h.state().area.as_ref().ok_or("Area absent")?;
    cp.steal_claims = steal::Claims::new(area);
    let target = 0x01093199;
    let home = area.actor(target).ok_or("Platinum source absent")?.home;
    cp.position = [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z]
        .into_iter()
        .find_map(|offset| {
            let mut p = home + offset * 2.;
            p.y = h
                .state()
                .collision
                .ground(Vec2::new(p.x, p.z), home.y + 0.6)?
                .height;
            h.state().collision.can_stand(p, 0.3).then_some(p)
        })
        .ok_or("No local native Steal approach")?;
    cp.health.hp = 17;
    cp.magic.mana = 0;
    let tick = (0..1000)
        .find(|tick| {
            let mut b = cp.steal;
            b.begin(0, true, target, *tick) == Some(true)
        })
        .ok_or("Private roll fixture")?;
    cp.clock = world_core::clock::WorldClock::decode(tick).ok_or("Fixture clock")?;
    h.restore(cp.clone())?;
    require(
        send(&mut h, Command::SelectTarget(Some(target)))?,
        "Native target selection failed",
    )?;
    ui_capture(&h, font, base, out)?;
    let before = h.checkpoint();
    require(
        send(&mut h, Command::Steal)?,
        "Normal Steal command rejected",
    )?;
    require(
        h.state()
            .inventory
            .count(world_core::inventory::Item::ThiefTestimony)
            == 1,
        "Real testimony not received",
    )?;
    require(
        h.state().steal_claims.spent(target),
        "NPC item claim absent",
    )?;
    require(
        (
            h.state().career,
            h.state().health,
            h.state().magic.mana,
            h.state().tactical.amount(),
        ) == (
            before.career,
            before.health,
            before.magic.mana,
            before.tactical.amount(),
        ),
        "Steal changed resources/progression",
    )?;
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    let save = SaveStore::new(out, h.state().area.as_ref().unwrap().binding().scene);
    h.save(&save, camera)?;
    let expected = h.checkpoint();
    let (mut resumed, _) = make(base, stage, false)?;
    resumed.load(&save)?;
    require(
        resumed.checkpoint() == expected,
        "Native save70 restart changed state",
    )?;
    send(&mut resumed, Command::SelectTarget(Some(target)))?;
    require(
        !send(&mut resumed, Command::Steal)?,
        "Restart duplicated Steal",
    )?;
    require(send(&mut resumed, Command::TogglePause)?, "Pause failed")?;
    let frozen = resumed.checkpoint();
    resumed.advance(0.1)?;
    require(resumed.checkpoint() == frozen, "Pause advanced costs/claim")?;
    let migration = out.join("migration");
    std::fs::create_dir(&migration).map_err(|e| e.to_string())?;
    let (mut old, _) = make(base, stage, true)?;
    let old_world = old.checkpoint();
    let mut predecessor = before.clone();
    predecessor.area_identity = old_world.area_identity;
    predecessor.area_combat = old_world.area_combat;
    predecessor.area_motion = old_world.area_motion;
    predecessor.steal_claims = steal::Claims::new(old.state().area.as_ref().unwrap());
    {
        let data = predecessor.data_mut();
        data.steal.begin(0, true, 0x01093111, data.clock.ticks())
    }
    .ok_or("Paid private cooldown fixture")?;
    old.restore(predecessor.clone())?;
    let save = SaveStore::new(
        &migration,
        old.state().area.as_ref().unwrap().binding().scene,
    );
    old.save(&save, camera)?;
    let snapshot = save.read()?;
    let profile = world_host::identity::Profile::new("StealMigrationFixture".into())?;
    let store = world_host::journal::Store::new(&migration, &profile)?;
    let journal = world_host::journal::Journal::new(&profile, snapshot.clone())?;
    store.commit(None, &journal)?;
    let original = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    let migrate = || -> Result<(), String> {
        let status = std::process::Command::new(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../target/release/examples/migrate_population"),
        )
        .arg("add-stars")
        .arg(&migration)
        .arg(&profile.name)
        .arg(base.join("beadeaux-play.bin"))
        .arg(base.join("beadeaux-magicite.area"))
        .arg(stage.join("beadeaux-stars.area"))
        .args(["-", "-", "-"])
        .output()
        .map_err(|e| e.to_string())?;
        if !status.status.success() {
            return Err(format!(
                "Stars population migration failed: {} {}",
                String::from_utf8_lossy(&status.stdout),
                String::from_utf8_lossy(&status.stderr)
            ));
        }
        Ok(())
    };
    migrate()?;
    let migrated = store.load()?.ok_or("Missing migrated journal")?;
    let mut normalized = migrated.active();
    normalized.area_identity = snapshot.area_identity;
    normalized.area_combat = snapshot.area_combat;
    normalized.area_motion = snapshot.area_motion;
    normalized.steal_claims = snapshot.steal_claims;
    require(
        normalized == snapshot,
        "Population migration changed existing character/world data",
    )?;
    for id in snapshot.area_combat.ids() {
        require(
            migrated.active().area_combat.remaining(id) == snapshot.area_combat.remaining(id),
            "Old enemy respawn changed",
        )?;
        require(
            migrated.active().area_motion.pose(id) == snapshot.area_motion.pose(id),
            "Old enemy pose changed",
        )?;
    }
    migrated.active().steal_claims.validate(
        true,
        migrated.active().area_identity,
        migrated.active().area_combat,
    )?;
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r1-{:016x}.bak",
        world_host::save::fingerprint(&original)
    ));
    require(
        std::fs::read(backup).map_err(|e| e.to_string())? == original,
        "Exact original backup missing",
    )?;
    let bytes = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    migrate()?;
    require(
        std::fs::read(store.path()).map_err(|e| e.to_string())? == bytes,
        "Repeated population migration rewrote progress",
    )?;
    println!("PASS native16->19 population migration: exact backup/idempotence; old actors/respawns/poses and paid Steal recast retained.");
    println!("PASS native source-bound Platinum: normal Steal item, no damage/refills/EXP grant, save70 exact restart, no repeat claim, pause and owned UI sixth-row/action. Private RNG/advanced fixture; no earned leveling or complete trial acceptance.");
    Ok(())
}
