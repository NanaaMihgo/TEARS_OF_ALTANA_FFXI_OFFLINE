//! Owned-geometry special ability/save/packaged-upgrade check. Private fixtures
//! only: never opens ordinary profiles and never simulates earning levels.
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    jobs::{Career, Job, SpellId},
    special_abilities as sp,
    spellbook::Spell,
};
use world_host::{
    identity::Profile,
    journal::{Journal, Store},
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
fn make_authority(base: &Path, town: bool, special: bool) -> Result<(Authority, Vec<u8>), String> {
    let bundle = asset_cache::bundle::ExplorationBundle::read(&base.join(if town {
        "sandoria.bin"
    } else {
        "ronfaure.bin"
    }))?;
    let area = Arc::new(asset_cache::area::read(&base.join(if town {
        "southern-sandoria-clouds.area"
    } else {
        "ronfaure-mission1.area"
    }))?);
    let world = world_core::collision::CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    let a = Authority::new_area(world, glam::Vec2::ZERO, bundle.zone, area)?
        .with_character_storage()?
        .with_clouds_content(true)?
        .with_control_content(true)?
        .with_royal_content(true)?
        .with_special_content(special)?;
    Ok((a, bundle.font))
}
fn make(base: &Path, town: bool, special: bool) -> Result<(Host, Vec<u8>), String> {
    let (a, font) = make_authority(base, town, special)?;
    Ok((Host::diagnostic(a), font))
}
fn fixture(h: &mut Host, job: Job) -> Result<(), String> {
    let mut c = h.checkpoint();
    c.career = Career::start_campaign_encounters(job, world_core::campaign::Campaign::SanDoria)?;
    {
        let c = c.data_mut();
        c.career.award(
            world_core::campaign::progression()?
                .threshold(50)
                .ok_or("Level50 fixture")?,
            world_core::job_content::rules_for(c.career)?,
        )
    }?;
    c.wallet = c.wallet.prepare();
    {
        let portable_data = c.data_mut();
        portable_data
            .inventory
            .enable_loadout(portable_data.career, portable_data.journey)
    }?;
    {
        let c = c.data_mut();
        c.real_magic.adopt(c.career)
    }?;
    {
        let c = c.data_mut();
        c.real_magic.adopt_party(c.career)
    }?;
    c.party_battle.adopt_tiered_magic()?;
    c.tactical = world_core::tactical::Tactical::start(c.career)?;
    {
        let c = c.data_mut();
        c.tactical.adopt_melee(c.career, [0; 4])
    }?;
    world_core::melee_skills::project_studies(&mut c);
    {
        let c = c.data_mut();
        c.real_magic.adopt_support(c.career)
    }?;
    {
        let c = c.data_mut();
        c.tactical.abilities.adopt(c.career, true)
    }?;
    {
        let c = c.data_mut();
        c.real_magic.adopt_control(c.career, true)
    }?;
    c.royal_mission.adopt(true, true)?;
    c.health.hp = world_core::resources::caps(c.career).hp - 20;
    c.magic.mana = world_core::resources::caps(c.career).mp.saturating_sub(11);
    h.restore(c.clone())
}
fn capture(h: &Host, font: Vec<u8>, base: &Path, out: &Path) -> Result<(), String> {
    use ui::game::{AbilityChoice, GameHud, Hit, Modal, Model};
    let state = h.state();
    let rows = world_core::job_abilities::Ability::ALL
        .into_iter()
        .map(|a| AbilityChoice {
            id: a as u16,
            label: a.definition().label.into(),
            blocker: state.job_ability_blocker(a).map(str::to_owned),
            cancel_blocker: Some("Inactive".into()),
            details: vec![],
        })
        .chain([AbilityChoice {
            id: u16::from(world_core::steal::MENU_ID),
            label: "Steal".into(),
            blocker: Some("Unavailable in this checkpoint".into()),
            cancel_blocker: Some("No effect".into()),
            details: vec![],
        }])
        .chain(sp::Ability::ALL.into_iter().map(|a| AbilityChoice {
            id: u16::from(a.menu_id()),
            label: a.label().into(),
            blocker: state.special_ability_blocker(a).map(str::to_owned),
            cancel_blocker: Some("Recast retained".into()),
            details: vec![
                format!("{} 1 | Main job only", a.job().label()),
                format!("Duration {}s | Recast 2 hours", a.duration() / 60),
                "Rapid spells; ordinary MP cost".into(),
                "Prior recasts stay paid".into(),
                "Recovery between spells: 3s".into(),
            ],
        }))
        .collect();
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
                selected: u16::from(sp::Ability::Chainspell.menu_id()),
                rows,
            }),
            name: "Private special fixture".into(),
            job: "RDM50".into(),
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
        hud.hit_center(Hit::ChooseAbility(u16::from(
            sp::Ability::Chainspell.menu_id(),
        )))
        .is_some(),
        "Second ability page is inaccessible",
    )?;
    require(
        hud.hit_center(Hit::UseAbility(u16::from(
            sp::Ability::Chainspell.menu_id(),
        )))
        .is_some(),
        "Chainspell button is unavailable",
    )?;
    require(
        hud.hit_center(Hit::AbilitiesPage(false)).is_some(),
        "Mouse page control is missing",
    )?;
    let c = hud.canvas();
    renderer::OffscreenFrame {
        width: c.width,
        height: c.height,
        bytes_per_row: c.width * 4,
        pixels: c.pixels.clone(),
    }
    .write_png(&out.join("special-menu.png"))
    .map_err(|e| e.to_string())
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err("verify_special SPECIAL_PACKAGE NEW_PRIVATE_OUTPUT".into());
    }
    let (base, out) = (Path::new(&args[0]), Path::new(&args[1]));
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
        return Err("Private fixtures must remain outside repository".into());
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    let fresh_root = out.join("normal-creation");
    let (authority, _) = make_authority(base, true, true)?;
    let fresh_store = SaveStore::new(
        &fresh_root,
        authority.state().area.as_ref().unwrap().binding().scene,
    );
    let mut entry = world_host::identity::CharacterEntry::load(&fresh_root);
    let mut fresh = Host::new(authority, entry.gate(), fresh_store.clone());
    entry.enter_with_starting_job(
        "FreshSpecial".into(),
        world_host::identity::Appearance::Default,
        Some(Job::Warrior),
    )?;
    fresh.begin_campaign_character(&entry, Some(world_core::campaign::Campaign::SanDoria))?;
    require(
        fresh.state().special.enabled(),
        "Ordinary character creation omitted special rules",
    )?;
    require(
        world_core::melee_skills::career_level(fresh.state().career) == 1,
        "Normal creation granted levels",
    )?;
    require(
        send(&mut fresh, Command::UseSpecial(sp::Ability::MightyStrikes))?,
        "Level1 main ability unavailable through normal creation",
    )?;
    fresh.save(&fresh_store, camera)?;
    require(
        fresh.state().special.actor(0).recast() == sp::RECAST,
        "Fresh normal ability did not pay two hours",
    )?;
    let (mut town, _) = make(base, true, false)?;
    fixture(&mut town, Job::BlackMage)?;
    let mut c = town.checkpoint();
    require(c.career.begin_manafont(), "Legacy paid Manafont fixture")?;
    town.restore(c.clone())?;
    let saves = out.join("migration");
    let save = SaveStore::new(&saves, town.state().area.as_ref().unwrap().binding().scene);
    town.save(&save, camera)?;
    let snapshot = save.read()?;
    let profile = Profile::new("SpecialMigrationFixture".into())?;
    let store = Store::new(&saves, &profile)?;
    let old = Journal::new(&profile, snapshot.clone())?;
    store.commit(None, &old)?;
    let (mut field, _) = make(base, false, false)?;
    let field_save = SaveStore::new(
        &out.join("field-base"),
        field.state().area.as_ref().unwrap().binding().scene,
    );
    field.save(&field_save, camera)?;
    let arrival = old.arrive(snapshot.clone(), field_save.read()?)?;
    let old = old.travel(snapshot.clone(), arrival.clone())?;
    store.commit(Some(1), &old)?;
    let original = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    let run = || -> Result<(), String> {
        let result = std::process::Command::new(base.join("play-sandoria-special-abilities.sh"))
            .args(["--upgrade", &profile.name])
            .env("FFXI_SAVE_DIR", &saves)
            .output()
            .map_err(|e| e.to_string())?;
        require(
            result.status.success(),
            &format!(
                "Packaged upgrade failed: {} {}",
                String::from_utf8_lossy(&result.stdout),
                String::from_utf8_lossy(&result.stderr)
            ),
        )
    };
    run()?;
    let upgraded = store.load()?.ok_or("Missing upgraded journal")?;
    require(
        upgraded.world_count() == 2,
        "Migration lost a visited world",
    )?;
    for (before, after) in old.visited_worlds().zip(upgraded.visited_worlds()) {
        require(after.special.enabled(), "Migration omitted a visited world")?;
        require(
            after.special.actor(0).recast() == before.career.manafont_cooldown(),
            "Legacy paid remainder changed",
        )?;
        require(
            after.special.actor(0).remaining() == before.career.manafont_remaining(),
            "Active legacy duration changed",
        )?;
        let mut normalized = after.clone();
        normalized.special = before.special;
        require(
            normalized == before,
            "Migration changed earned/paid/world state",
        )?;
    }
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r{}-{:016x}.bak",
        old.revision(),
        world_host::save::fingerprint(&original)
    ));
    require(
        std::fs::read(backup).map_err(|e| e.to_string())? == original,
        "Exact legacy backup missing",
    )?;
    let bytes = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    run()?;
    require(
        std::fs::read(store.path()).map_err(|e| e.to_string())? == bytes,
        "Repeat upgrade changed bytes",
    )?;
    let (mut rdm, font) = make(base, true, true)?;
    fixture(&mut rdm, Job::RedMage)?;
    let mut c = rdm.checkpoint();
    {
        let c = c.data_mut();
        c.special.adopt(c.career, true)
    }?;
    {
        let portable_data = c.data_mut();
        portable_data.career.learn(
            SpellId::new(1)?,
            world_core::job_content::rules_for(portable_data.career)?,
        )
    }?;
    rdm.restore(c.clone())?;
    capture(&rdm, font, base, out)?;
    require(
        send(&mut rdm, Command::UseSpecial(sp::Ability::Chainspell))?,
        "Normal Chainspell action failed",
    )?;
    let mana = rdm.state().magic.mana;
    require(
        send(&mut rdm, Command::CastReal(Spell::Cure))?,
        "Normal rapid Cure failed",
    )?;
    require(
        rdm.state().magic.mana == mana - Spell::Cure.definition().mp,
        "Rapid cast did not pay ordinary MP",
    )?;
    let rapid_save = SaveStore::new(
        &out.join("rapid"),
        rdm.state().area.as_ref().unwrap().binding().scene,
    );
    rdm.save(&rapid_save, camera)?;
    let expected = rdm.checkpoint();
    let (mut resumed, _) = make(base, true, true)?;
    resumed.load(&rapid_save)?;
    require(
        resumed.checkpoint() == expected,
        "Paid rapid cast changed on save71 restart",
    )?;
    resumed.advance(1. / 60.)?;
    require(
        resumed.state().real_magic.cast().is_none(),
        "Rapid cast failed to resolve on the next tick",
    )?;
    require(
        resumed.state().health.hp == resumed.state().resource_caps().hp,
        "Rapid Cure did not heal actual HP",
    )?;
    require(
        resumed.state().real_magic.remaining(Spell::Cure) == 0,
        "New rapid spell recast was not zeroed",
    )?;
    require(
        resumed.state().real_spell_blocker(Spell::Cure) == Some("Recovering after spellcasting"),
        "Shared aftercast was bypassed",
    )?;
    require(
        !send(&mut resumed, Command::UseSpecial(sp::Ability::Chainspell))?,
        "Restart duplicated special activation",
    )?;
    require(send(&mut resumed, Command::TogglePause)?, "Pause failed")?;
    let frozen = resumed.checkpoint();
    resumed.advance(0.1)?;
    require(resumed.checkpoint() == frozen, "Pause advanced paid timers")?;
    println!("PASS owned city/field packaged two-record save68->71/journal54->57 upgrade: exact backup, byte-idempotence, earned/world state and active legacy Manafont remainder retained.");
    println!("PASS owned city normal Chainspell/Cure, paid save71 restart, one-tick actual healing, ordinary MP cost, zero new recast, shared aftercast, no duplicate special and pause. Owned UI second page captured. Advanced private fixtures; no earned leveling or complete Maat acceptance.");
    Ok(())
}
