//! Private native control-magic acquisition, paid casts and backed-up migration.
use glam::{Vec2, Vec3};
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::{Career, Job},
    spellbook::{Scroll, Spell},
};
use world_host::{
    identity::Profile,
    journal::{Journal, Store},
    save::{Camera, SaveStore},
    Host,
};
fn make(base: &Path, stage: &Path, location: &str, control: bool) -> Result<Host, String> {
    let (raw, pop, shop) = match location {
        "town" => (
            "mhaura-raw.bin",
            "mhaura-clouds.area",
            Some(if control {
                stage.join("mhaura-control-magic.shop")
            } else {
                base.join("mhaura-support-magic.shop")
            }),
        ),
        "field" => ("ronfaure.bin", "ronfaure-mission1.area", None),
        "qulun" => ("qulun-play.bin", "qulun-crests.area", None),
        _ => return Err("Unknown fixture location".into()),
    };
    let b = asset_cache::bundle::ExplorationBundle::read(&base.join(raw))?;
    let area = Arc::new(asset_cache::area::read(&base.join(pop))?);
    let c = CollisionWorld::new(
        b.terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
    );
    let mut a = Authority::new_area(c, Vec2::ZERO, b.zone, area.clone())?
        .with_character_storage()?
        .with_control_content(control)?;
    if let Some(shop) = shop {
        a = a.with_area_shop(Arc::new(asset_cache::area_shop::read(&shop, &area)?))?;
    }
    Ok(Host::diagnostic(a))
}
fn send(host: &mut Host, command: Command) -> Result<bool, String> {
    host.receive(
        &Request {
            sequence: host.next_sequence(),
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

fn advance(h: &mut Host, ticks: u32) -> Result<(), String> {
    for _ in 0..ticks {
        h.advance(1. / 60.)?;
    }
    Ok(())
}
fn require(value: bool, message: &str) -> Result<(), String> {
    if value {
        Ok(())
    } else {
        Err(message.into())
    }
}

fn approach(h: &mut Host, id: u32, range: f32) -> Result<(), String> {
    let initial = h.checkpoint();
    let home = h
        .state()
        .area
        .as_ref()
        .unwrap()
        .actor(id)
        .ok_or("Missing battle actor")?
        .home;
    for n in 0..32 {
        let angle = n as f32 * std::f32::consts::TAU / 32.;
        let mut p = home + Vec3::new(angle.cos(), 0., angle.sin()) * range;
        let Some(g) = h.state().collision.ground(Vec2::new(p.x, p.z), home.y + 1.) else {
            continue;
        };
        p.y = g.height;
        if (p.y - home.y).abs() > 1.2
            || !h.state().collision.can_stand(p, 0.3)
            || h.state()
                .collision
                .segment_hit(p + Vec3::Y, home + Vec3::Y)
                .is_some()
        {
            continue;
        }
        let mut cp = initial.clone();
        cp.position = p;
        if h.restore(cp.clone()).is_ok() {
            return Ok(());
        }
    }
    Err("No clear native battle approach".into())
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !(3..=4).contains(&args.len()) {
        return Err("verify_control_magic PREVIOUS_PACKAGE STAGE MIGRATOR [LAUNCHER]".into());
    }
    let base = Path::new(&args[0]);
    let stage = Path::new(&args[1]);
    let migrator = Path::new(&args[2])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let root = std::env::temp_dir().join(format!(
        "ffxi-control-native-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos()
    ));
    std::fs::create_dir(&root).map_err(|e| e.to_string())?;
    let mut h = make(base, stage, "town", false)?;
    let mut cp = h.checkpoint();
    cp.career = Career::start_campaign_encounters(Job::BlackMage, Campaign::SanDoria)?;
    {
        let cp = cp.data_mut();
        cp.career.award(
            world_core::campaign::progression()?.threshold(50).unwrap(),
            world_core::job_content::rules_for(cp.career)?,
        )
    }?;
    cp.career
        .recruit_companion(world_core::party::Member::SanDoriaHealer)?;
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
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_support(cp.career)
    }?;
    cp.party_battle = world_core::party_battle::State::adopt(cp.career)?;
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
    // Private advanced fixture only: never evidence of earned leveling or economy.
    let mut money = cp.wallet.prepare().encode();
    money[16..20].copy_from_slice(&100000u32.to_le_bytes());
    cp.wallet = world_core::currency::Wallet::decode(&money)?;
    cp.magic.mana = world_core::resources::caps(cp.career).mp;
    cp.health.hp = world_core::resources::caps(cp.career).hp - 100;
    cp.tactical.skills.roll(100); // Skip the known initial99 for the positive branch.
    h.restore(cp.clone())?;
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    let save = SaveStore::new(&root, world_core::support_magic::MHAURA);
    h.save(&save, camera)?;
    let before = save.read()?;
    let profile = Profile::new("ControlFixture".into())?;
    let store = Store::new(&root, &profile)?;
    store.commit(None, &Journal::new(&profile, before.clone())?)?;
    let original = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    require(
        original[8..12] == 52u32.to_le_bytes(),
        "Expected predecessor journal52",
    )?;
    let area = base.join("mhaura-clouds.area");
    let shop_path = stage.join("mhaura-control-magic.shop");
    let upgrade = || -> Result<(), String> {
        let o = if let Some(launcher) = args.get(3) {
            std::process::Command::new(
                Path::new(launcher)
                    .canonicalize()
                    .map_err(|e| e.to_string())?,
            )
            .args(["--upgrade", &profile.name])
            .env("FFXI_SAVE_DIR", &root)
            .output()
        } else {
            std::process::Command::new(&migrator)
                .arg("adopt-control-magic")
                .arg(&root)
                .arg(&profile.name)
                .arg(&area)
                .arg(&shop_path)
                .output()
        }
        .map_err(|e| e.to_string())?;
        if !o.status.success() {
            return Err(format!(
                "Native adoption failed: {} {}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            ));
        }
        Ok(())
    };
    upgrade()?;
    let migrated = store.load()?.ok_or("Missing upgraded journal")?;
    let definition = asset_cache::area::read(&area)?;
    let shop = asset_cache::area_shop::read(&shop_path, &definition)?;
    let mut expected = before.clone();
    {
        let expected = expected.data_mut();
        expected.real_magic.adopt_control(expected.career, true)
    }?;
    expected.area_shop = world_core::area_shop::Binding::new(&shop);
    require(
        migrated.active() == expected,
        "Adoption changed earned state/resources",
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
    upgrade()?;
    require(
        std::fs::read(store.path()).map_err(|e| e.to_string())? == bytes,
        "Repeat adoption rewrote state",
    )?;
    h = make(base, stage, "town", true)?;
    save.write(migrated.active())?;
    h.load(&save)?;
    let actor = world_core::support_magic::SUPPLIER;
    interact(&mut h, actor)?;
    require(
        send(&mut h, Command::OpenShop(actor))?,
        "Cannot open real supplier",
    )?;
    let gil = h.state().wallet.gil();
    let mut spent = 0;
    for scroll in [Scroll::Sleep, Scroll::Drain, Scroll::Aspir] {
        spent += shop
            .offer(scroll.item())
            .ok_or("Missing control offer")?
            .buy;
        require(
            send(
                &mut h,
                Command::BuyShop {
                    actor,
                    item: scroll.item(),
                    count: 1,
                },
            )?,
            "Control purchase failed",
        )?;
    }
    require(
        h.state().wallet.gil() == gil - spent,
        "Purchase costs mismatch",
    )?;
    send(&mut h, Command::CloseShop)?;
    send(&mut h, Command::CloseDialogue)?;
    for scroll in [Scroll::Sleep, Scroll::Drain, Scroll::Aspir] {
        require(
            send(&mut h, Command::LearnRealScroll(scroll))?,
            "Cannot learn purchased control scroll",
        )?;
        require(
            h.state().inventory.count(scroll.item()) == 0,
            "Control scroll not consumed",
        )?;
    }
    h.save(&save, camera)?;
    let town = save.read()?;
    let current = migrated.checkpoint(town.clone())?;
    let mut field = make(base, stage, "field", true)?;
    let field_save = SaveStore::new(
        &root.join("field"),
        field.state().area.as_ref().unwrap().binding().scene,
    );
    field.save(&field_save, camera)?;
    let arrived = current.arrive(town.clone(), field_save.read()?)?;
    field_save.write(arrived.clone())?;
    field.load(&field_save)?;
    require(
        field.state().real_magic == town.real_magic,
        "Travel lost learned magic",
    )?;
    let rabbit = 0x01064007;
    approach(&mut field, rabbit, 13.)?;
    require(
        send(&mut field, Command::SelectTarget(Some(rabbit)))?,
        "Cannot select rabbit",
    )?;
    let mp = field.state().magic.mana;
    require(
        send(&mut field, Command::CastReal(Spell::Sleep))?,
        "Sleep rejected beyond old10m range",
    )?;
    require(field.state().magic.mana == mp - 19, "Sleep cost mismatch")?;
    advance(&mut field, 37)?;
    field.save(&field_save, camera)?;
    let mut resumed = make(base, stage, "field", true)?;
    resumed.load(&field_save)?;
    for _ in 37..150 {
        advance(&mut field, 1)?;
        advance(&mut resumed, 1)?;
        require(
            field.checkpoint() == resumed.checkpoint(),
            "Paid control cast diverged after restart",
        )?;
    }
    require(
        field.state().battle_group.controls.asleep(rabbit),
        "Native Sleep missing",
    )?;
    let position = field
        .state()
        .area_motion
        .pose(rabbit)
        .ok_or("Missing rabbit pose")?
        .position;
    advance(&mut field, 90)?;
    require(
        field.state().area_motion.pose(rabbit).unwrap().position == position,
        "Sleeping native enemy moved",
    )?;
    send(&mut field, Command::TogglePause)?;
    let frozen = field.checkpoint();
    field.advance(0.5)?;
    require(field.checkpoint() == frozen, "Pause advanced control state")?;
    send(&mut field, Command::TogglePause)?;
    let hp = field.state().health.hp;
    let enemy_hp = field.state().practice.ok_or("Missing encounter")?.enemy_hp;
    require(
        send(&mut field, Command::CastReal(Spell::Drain))?,
        "Native Drain rejected",
    )?;
    advance(&mut field, 180)?;
    require(
        field.state().health.hp == hp + enemy_hp,
        "Drain healed more/less than actual removed HP",
    )?;
    let earned = field.state().career;
    advance(&mut field, 90)?;
    require(field.state().career == earned, "Drain reward duplicated")?;
    field.save(&field_save, camera)?;
    resumed.load(&field_save)?;
    // Transfer the same purchased book to the actual Ruby Quadav population.
    let finished = field_save.read()?;
    let traveled = current
        .travel(town.clone(), arrived.clone())?
        .checkpoint(finished.clone())?;
    let mut qul = make(base, stage, "qulun", true)?;
    let qul_save = SaveStore::new(
        &root.join("qulun"),
        qul.state().area.as_ref().unwrap().binding().scene,
    );
    qul.save(&qul_save, camera)?;
    let next = traveled.arrive(finished.clone(), qul_save.read()?)?;
    qul_save.write(next.clone())?;
    qul.load(&qul_save)?;
    let ruby = 0x01094009;
    approach(&mut qul, ruby, 13.)?;
    require(
        send(&mut qul, Command::SelectTarget(Some(ruby)))?,
        "Cannot select Ruby Quadav",
    )?;
    // Explicit positive-branch private fixture. A separate host test verifies
    // paid resistance; no normal-play RNG/levels or source rules are altered.
    let mut positive = qul.checkpoint();
    loop {
        let mut probe = positive.tactical.skills;
        if probe.roll(1) {
            break;
        }
        positive.tactical.skills.roll(100);
    }
    qul.restore(positive.clone())?;
    require(
        send(&mut qul, Command::SelectTarget(Some(ruby)))?,
        "Cannot reselect Ruby after private RNG fixture",
    )?;
    require(
        send(&mut qul, Command::CastReal(Spell::Aspir))?,
        "Native Aspir rejected",
    )?;
    let paid = qul.state().magic.mana;
    let pool = qul
        .state()
        .battle_group
        .controls
        .mp(ruby)
        .ok_or("Ruby finite pool missing")?;
    require(pool == 500, "Ruby pool initial cap mismatch")?;
    advance(&mut qul, 37)?;
    qul.save(&qul_save, camera)?;
    let mut resumed = make(base, stage, "qulun", true)?;
    resumed.load(&qul_save)?;
    for _ in 37..180 {
        advance(&mut qul, 1)?;
        advance(&mut resumed, 1)?;
        require(
            qul.checkpoint() == resumed.checkpoint(),
            "Native Aspir restart diverged",
        )?;
    }
    let remaining = qul
        .state()
        .battle_group
        .controls
        .mp(ruby)
        .ok_or("Ruby pool lost")?;
    require(
        qul.state().magic.mana - paid == pool - remaining,
        "Aspir failed exact MP conservation",
    )?;
    require(remaining < pool, "Positive native Aspir removed no MP")?;
    advance(&mut qul, 60)?;
    require(
        qul.state().battle_group.controls.mp(ruby) == Some(remaining),
        "Finite enemy MP silently refilled",
    )?;
    qul.save(&qul_save, camera)?;
    resumed.load(&qul_save)?;
    require(
        qul.checkpoint() == resumed.checkpoint(),
        "Drained pool disk restart changed",
    )?;
    println!("PASS real Mhaura31-offer acquisition, learned scroll consumption,52→53 exact backup/idempotence/no grants, logical two-area transfers, paid Sleep19MP/150ticks/37tick disk restart, sleeping movement/pause, actual Drain HP/single reward, finite Ruby500MP Aspir conservation/restart/no refill. Private fixture {}",root.display());
    Ok(())
}
