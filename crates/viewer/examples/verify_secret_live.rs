//! Private live NPC action, admission, claims and restart checks.
//! These isolate correctness; they do not establish earned difficulty or human acceptance.
#[path = "support/stars_fixture.rs"]
mod fixture;
#[path = "support/rank7_fixture.rs"]
mod rank7_fixture;
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Checkpoint, Command, Request},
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
fn send(h: &mut Host, c: Command) -> Result<bool, String> {
    h.receive(
        &Request {
            sequence: h.next_sequence(),
            command: c,
        }
        .encode()?,
    )
}
fn world(base: &Path, stage: &Path, town: bool) -> Result<Authority, String> {
    let root = if town { base } else { stage };
    let bundle = asset_cache::bundle::ExplorationBundle::read(&root.join(if town {
        "sandoria.bin"
    } else {
        "horlais.bin"
    }))?;
    let area = Arc::new(asset_cache::area::read(&root.join(if town {
        "southern-sandoria-clouds.area"
    } else {
        "horlais-rank8.area"
    }))?);
    let collision = world_core::collision::CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    Authority::new_area(collision, glam::Vec2::ZERO, bundle.zone, area)?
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
fn begin(
    base: &Path,
    stage: &Path,
    out: &Path,
) -> Result<(Host, SaveStore, CharacterEntry), String> {
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let save = SaveStore::new(out, rank::HORLAIS);
    let mut entry = CharacterEntry::load(out);
    entry.enter("SecretTraveler".into())?;
    let mut h = Host::new(world(base, stage, false)?, entry.gate(), save.clone());
    h.begin_shared_character(&entry)?;
    Ok((h, save, entry))
}
fn prepared(base: &Path, stage: &Path, h: &Host, job: Job) -> Result<Checkpoint, String> {
    let (mut advanced, _) = fixture::load(base, base, &base.join("horlais.bin"), job)?;
    fixture::prepare(&mut advanced, job)?;
    let mut cp = advanced.checkpoint();
    let local = h.checkpoint();
    cp.area_identity = local.area_identity;
    cp.area_combat = local.area_combat;
    cp.area_motion = local.area_motion;
    cp.area_objective = local.area_objective;
    cp.area_loot = local.area_loot;
    cp.area_shop = local.area_shop;
    cp.loot = local.loot;
    cp.steal_claims = world_core::steal::Claims::new(h.state().area.as_ref().unwrap());
    let (previous, royal) = rank7_fixture::history()?;
    cp.nation_mission = previous;
    cp.royal_mission = royal;
    {
        let cp = cp.data_mut();
        cp.item_use.adopt(cp.career, true)
    }?;
    // Explicit private earned Prestige + garden/guard-orders fixture.
    let mut r = [0; rank::RECORD_SIZE];
    r[..4].copy_from_slice(b"R8M1");
    r[4..8].copy_from_slice(&1u32.to_le_bytes());
    r[8..16].copy_from_slice(&rank::identity().to_le_bytes());
    r[16] = 1;
    r[17] = 2;
    r[18] = 2;
    cp.rank_seven = rank::Progress::decode(&r)?;
    let weapon = if job == Job::BlackMage {
        world_core::inventory::Item::OnionStaff
    } else {
        world_core::inventory::Item::MythrilDegen
    };
    require(cp.inventory.add(weapon, 1), "Fixture weapon capacity")?;
    require(
        {
            let cp = cp.data_mut();
            cp.inventory.equip(Some(weapon), cp.career)
        },
        "Fixture weapon restriction",
    )?;
    let mut skills = cp.tactical.skills.encode();
    skills[24..26].copy_from_slice(&2u16.to_le_bytes());
    skills[32..].fill(0);
    for (i, s) in [
        if job == Job::BlackMage {
            world_core::melee_skills::Skill::Staff
        } else {
            world_core::melee_skills::Skill::Sword
        },
        world_core::melee_skills::Skill::Evasion,
    ]
    .into_iter()
    .enumerate()
    {
        let at = 32 + i * 4;
        skills[at..at + 2].copy_from_slice(&(s as u16).to_le_bytes());
        skills[at + 2..at + 4].copy_from_slice(
            &(2000u16.min(world_core::melee_skills::active_cap(cp.career, s) * 10)).to_le_bytes(),
        );
    }
    cp.tactical.skills = world_core::melee_skills::State::decode(&skills, cp.career)?;
    world_core::melee_skills::project_studies(&mut cp);
    for scroll in [
        world_core::spellbook::Scroll::Stone,
        world_core::spellbook::Scroll::SleepII,
        world_core::spellbook::Scroll::Silence,
        world_core::spellbook::Scroll::Aspir,
    ]
    .into_iter()
    .filter(|s| s.spell().definition().required_level(job).is_some())
    {
        require(cp.inventory.add(scroll.item(), 1), "Private spell capacity")?;
        require(
            {
                let portable_data = cp.data_mut();
                portable_data.real_magic.learn_scroll(
                    &mut portable_data.career,
                    &mut portable_data.inventory,
                    scroll,
                    portable_data.journey,
                )
            }?,
            "Private spell acquisition",
        )?;
    }
    cp.magic.mana = 100;
    cp.health.hp = world_core::resources::caps(cp.career).hp;
    if job == Job::RedMage {
        require(
            cp.special.begin(
                0,
                world_core::special_abilities::Ability::Chainspell,
                Job::RedMage,
                true,
            ),
            "Private paid special fixture",
        )?;
    }
    cp.party_battle
        .set_order(world_core::party_battle::Order::Hold);
    cp.party_battle.arrive();
    let circle = h
        .state()
        .npcs
        .iter()
        .find(|n| n.id == rank::CIRCLE)
        .ok_or("Missing owned circle")?
        .position;
    cp.position = fixture::approach(&world(base, stage, false)?, circle)?;
    Ok(cp)
}
fn step(h: &mut Host, n: usize) -> Result<(), String> {
    for _ in 0..n {
        h.advance(1. / 60.)?;
    }
    Ok(())
}
fn sleep_fixture(cp: &mut Checkpoint, awake: u32) -> Result<(), String> {
    for id in rank::ORCS
        .into_iter()
        .chain([rank::WYVERN])
        .filter(|id| *id != awake)
    {
        require(
            cp.battle_group
                .controls
                .apply(id, world_core::spellbook::Spell::SleepII, 1),
            "Private shared Sleep status fixture",
        )?;
    }
    Ok(())
}
fn restart(
    base: &Path,
    stage: &Path,
    out: &Path,
    mut h: Host,
    save: &SaveStore,
    camera: Camera,
) -> Result<(Host, CharacterEntry), String> {
    let expected = h.checkpoint();
    h.save(save, camera)?;
    drop(h);
    let mut entry = CharacterEntry::load(out);
    let mut next = Host::new(world(base, stage, false)?, entry.gate(), save.clone());
    next.continue_character(&mut entry)?;
    require(
        next.checkpoint() == expected,
        "Actual NPC paid-state Continue differs",
    )?;
    let path = next.character_save_path().ok_or("Missing journal")?;
    let b = std::fs::read(path).map_err(|e| e.to_string())?;
    require(
        b[8..12] == 61u32.to_le_bytes(),
        "NPC encounter did not use journal61",
    )?;
    Ok((next, entry))
}
fn mechanics(
    base: &Path,
    stage: &Path,
    out: &Path,
    admitted: Checkpoint,
    camera: Camera,
) -> Result<(), String> {
    use world_core::{
        battle::{Kind, Source},
        nation_mission::rank_seven::secret::Event,
        spellbook::Spell,
    };
    // Companion physical impacts traverse the same live mitigation as the
    // player's strikes, rather than testing the controller's scale in isolation.
    {
        let dir = out.join("party-immunity");
        let (mut h, save, _entry) = begin(base, stage, &dir)?;
        let mut cp = admitted.clone();
        sleep_fixture(&mut cp, rank::ORCS[0])?;
        let guardian = world_core::party::Member::SanDoriaGuardian;
        cp.career.recruit_companion(guardian)?;
        cp.career.invite_companion(guardian)?;
        cp.party_battle = world_core::party_battle::State::adopt(cp.career)?;
        cp.party_battle.adopt_tiered_magic()?;
        cp.party_battle
            .set_order(world_core::party_battle::Order::Assist);
        cp.practice.as_mut().unwrap().enemy_hp = 2400;
        h.restore(cp.clone())?;
        step(&mut h, 960)?;
        let hits = h
            .state()
            .battle
            .entries()
            .iter()
            .filter_map(|e| match e.kind {
                Kind::CompanionAction(world_core::party_battle::Event::Hit(m, n))
                    if m == guardian =>
                {
                    Some(n)
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        require(
            h.state().secret_weapon.invincible() > 0
                && hits.len() >= 2
                && hits.iter().all(|n| *n == 0),
            "Actual Guardian impacts bypassed Invincible or never occurred",
        )?;
        h.save(&save, camera)?;
        let before = h.checkpoint();
        h.load(&save)?;
        require(
            h.checkpoint() == before,
            "Party/Invincible/cost state changed on restart",
        )?;
    }
    let dir = out.join("spells");
    let (mut h, save, _entry) = begin(base, stage, &dir)?;
    let mut cp = admitted.clone();
    sleep_fixture(&mut cp, rank::ORCS[0])?;
    h.restore(cp.clone())?;
    step(&mut h, 300)?;
    require(
        h.state().secret_weapon.cast() == Some(Spell::ProtectIV)
            && h.state().secret_weapon.mp() == 500 - Spell::ProtectIV.definition().mp,
        "Native Protect IV did not use shared MP/cast timing",
    )?;
    send(&mut h, Command::TogglePause)?;
    let frozen = h.checkpoint();
    step(&mut h, 60)?;
    require(
        h.checkpoint() == frozen,
        "NPC paid cast advanced while paused",
    )?;
    send(&mut h, Command::TogglePause)?;
    let (mut h, _resumed_entry) = restart(base, stage, &dir, h, &save, camera)?;
    let remaining = h.state().secret_weapon.casting();
    step(&mut h, remaining.into())?;
    require(
        h.state().secret_weapon.protect() > 0 && h.state().secret_weapon.cast().is_none(),
        "Native Protect IV did not resolve",
    )?;
    let mut cp = h.checkpoint();
    let mut r = cp.practice.unwrap();
    r.enemy_hp = 2400;
    r.cooldown = 0;
    cp.practice = Some(r);
    let pos = h
        .state()
        .npcs
        .iter()
        .find(|n| n.id == rank::ORCS[0])
        .unwrap()
        .position;
    cp.position = fixture::approach(&world(base, stage, false)?, pos)?;
    h.restore(cp.clone())?;
    send(&mut h, Command::SelectTarget(Some(rank::ORCS[0])))?;
    require(
        send(&mut h, Command::Attack)?,
        "Native physical test strike rejected",
    )?;
    step(&mut h, 16)?;
    require(
        h.state().secret_weapon.invincible() > 0 && h.state().practice.unwrap().enemy_hp == 2400,
        "Actual Invincible did not block normal physical strike",
    )?;
    require(
        h.state().battle.entries().iter().any(|e| {
            matches!(
                e.kind,
                Kind::Hit {
                    outgoing: true,
                    amount: 0,
                    source: Source::Strike,
                    ..
                }
            )
        }),
        "No blocked physical impact was actually resolved",
    )?;
    for _ in 0..600 {
        if h.state().secret_weapon.cast() == Some(Spell::CureIV) {
            break;
        }
        step(&mut h, 1)?;
    }
    require(
        h.state().secret_weapon.cast() == Some(Spell::CureIV),
        "Native injured PLD did not start paid Cure IV",
    )?;
    let before = h.state().practice.unwrap().enemy_hp;
    let paid = h.state().secret_weapon.mp();
    let (mut h, _cure_entry) = restart(base, stage, &dir, h, &save, camera)?;
    let remaining = h.state().secret_weapon.casting();
    step(&mut h, remaining.into())?;
    require(
        h.state().practice.unwrap().enemy_hp
            == before
                .saturating_add(world_core::companion_magic::potency(Spell::CureIV))
                .min(h.state().practice.unwrap().max_hp())
            && h.state().secret_weapon.mp() == paid,
        "Actual Cure IV did not heal with shared potency without duplicate MP charge",
    )?;
    for _ in 0..600 {
        if h.state().secret_weapon.cast() == Some(Spell::CureIV) {
            break;
        }
        step(&mut h, 1)?;
    }
    require(
        h.state().secret_weapon.cast() == Some(Spell::CureIV),
        "Second paid Cure IV fixture unavailable",
    )?;
    let paid = h.state().secret_weapon.mp();
    send(&mut h, Command::SelectTarget(Some(rank::ORCS[0])))?;
    let mut cp = h.checkpoint();
    let mut skills = cp.tactical.skills.encode();
    skills[16..24].copy_from_slice(&1u64.to_le_bytes());
    cp.tactical.skills = world_core::melee_skills::State::decode(&skills, cp.career)?;
    h.restore(cp.clone())?;
    send(&mut h, Command::SelectTarget(Some(rank::ORCS[0])))?;
    require(
        send(&mut h, Command::CastReal(Spell::SleepII))?,
        "Ordinary caster Sleep II unavailable",
    )?;
    for _ in 0..60 {
        step(&mut h, 1)?;
        if h.state().battle_group.controls.asleep(rank::ORCS[0]) {
            break;
        }
    }
    // Player magic resolves after NPC intent in this host tick. The next
    // unpaused tick observes Sleep before any NPC spell can advance again.
    step(&mut h, 1)?;
    if !h.state().battle_group.controls.asleep(rank::ORCS[0])
        || h.state().secret_weapon.cast().is_some()
        || h.state().secret_weapon.mp() != paid
    {
        eprintln!(
            "Sleep interruption: asleep={} cast={:?} NPC MP={}/{} playerHP={} realMagic={:?}",
            h.state().battle_group.controls.asleep(rank::ORCS[0]),
            h.state().secret_weapon.cast(),
            h.state().secret_weapon.mp(),
            paid,
            h.state().health.hp,
            h.state().real_magic.event()
        );
        for e in h.state().battle.entries() {
            eprintln!("{}", e.kind.line());
        }
    }
    require(
        h.state().battle_group.controls.asleep(rank::ORCS[0])
            && h.state().secret_weapon.cast().is_none()
            && h.state().secret_weapon.mp() == paid,
        "Actual Sleep did not interrupt the paid NPC cast without refund",
    )?;
    h.save(&save, camera)?;
    let slept = h.checkpoint();
    h.load(&save)?;
    require(
        h.checkpoint() == slept,
        "Interrupted NPC/Sleep/cost state changed on restart",
    )?;
    // An ordinary Silence cast blocks NPC spells, while the job ability
    // remains available. This exercises the host's actual status bridge.
    {
        let dir = out.join("silence");
        let (mut h, save, _entry) = begin(base, stage, &dir)?;
        let mut cp = admitted.clone();
        sleep_fixture(&mut cp, rank::ORCS[0])?;
        let mut skills = cp.tactical.skills.encode();
        skills[16..24].copy_from_slice(&1u64.to_le_bytes());
        cp.tactical.skills = world_core::melee_skills::State::decode(&skills, cp.career)?;
        h.restore(cp.clone())?;
        send(&mut h, Command::SelectTarget(Some(rank::ORCS[0])))?;
        require(
            send(&mut h, Command::CastReal(Spell::Silence))?,
            "Ordinary Silence rejected",
        )?;
        step(&mut h, 302)?;
        require(
            h.state().battle_group.controls.silenced(rank::ORCS[0])
                && h.state().secret_weapon.mp() == 500
                && h.state().secret_weapon.cast().is_none(),
            "Actual Silence did not block NPC spells",
        )?;
        let mut cp = h.checkpoint();
        cp.practice.as_mut().unwrap().enemy_hp = 2750;
        h.restore(cp.clone())?;
        step(&mut h, 1)?;
        require(
            h.state().secret_weapon.invincible() > 0 && h.state().secret_weapon.mp() == 500,
            "Silence incorrectly suppressed the NPC job ability or charged MP",
        )?;
        h.save(&save, camera)?;
        let before = h.checkpoint();
        h.load(&save)?;
        require(
            h.checkpoint() == before,
            "Silence/Invincible state changed on restart",
        )?;
    }
    // Representative BLM action transfers MP from the same paid NPC pool.
    {
        let dir = out.join("aspir");
        let (mut h, save, _entry) = begin(base, stage, &dir)?;
        let cp = prepared(base, stage, &h, Job::BlackMage)?;
        h.restore(cp.clone())?;
        send(&mut h, Command::Interact)?;
        require(
            send(&mut h, Command::EnterBattlefield)?,
            "BLM mission admission failed",
        )?;
        let mut cp = h.checkpoint();
        for id in rank::ORCS.into_iter().chain([rank::WYVERN]) {
            require(
                cp.battle_group.controls.apply(id, Spell::SleepII, 1),
                "Private sleeping MP target fixture",
            )?;
        }
        let mut skills = cp.tactical.skills.encode();
        skills[16..24].copy_from_slice(&1u64.to_le_bytes());
        cp.tactical.skills = world_core::melee_skills::State::decode(&skills, cp.career)?;
        h.restore(cp.clone())?;
        let total = h.state().magic.mana + h.state().secret_weapon.mp();
        let npc = h.state().secret_weapon.mp();
        send(&mut h, Command::SelectTarget(Some(rank::ORCS[0])))?;
        require(
            send(&mut h, Command::CastReal(Spell::Aspir))?,
            "Ordinary BLM Aspir rejected",
        )?;
        step(
            &mut h,
            usize::from(Spell::Aspir.definition().casting_ticks) + 1,
        )?;
        require(
            h.state().secret_weapon.mp() < npc
                && h.state().magic.mana + h.state().secret_weapon.mp()
                    == total - Spell::Aspir.definition().mp,
            "Actual Aspir failed to conserve NPC/player MP after its paid cost",
        )?;
        h.save(&save, camera)?;
        let before = h.checkpoint();
        h.load(&save)?;
        require(
            h.checkpoint() == before,
            "Aspir NPC/player costs changed on restart",
        )?;
    }
    // Actual ranged impact, isolated by shared saved control statuses.
    let dir = out.join("eagle");
    let (mut h, save, _entry) = begin(base, stage, &dir)?;
    let mut cp = admitted.clone();
    sleep_fixture(&mut cp, rank::ORCS[1])?;
    let mut r = cp
        .battle_group
        .enemy(rank::ORCS[1])
        .ok_or("Missing actual RNG round")?;
    r.enemy_hp = 2250;
    cp.battle_group.update_enemy(r);
    let mut skills = cp.tactical.skills.encode();
    skills[16..24].copy_from_slice(&1u64.to_le_bytes());
    cp.tactical.skills = world_core::melee_skills::State::decode(&skills, cp.career)?;
    h.restore(cp.clone())?;
    step(&mut h, 1)?;
    require(
        h.state()
            .battle
            .entries()
            .iter()
            .any(|e| e.kind == Kind::SecretWeapon(Event::EagleEyeReady)),
        "Actual RNG did not prepare Eagle Eye Shot",
    )?;
    step(&mut h, 14)?;
    let (mut h, _resumed_entry) = restart(base, stage, &dir, h, &save, camera)?;
    let hp = h.state().health.hp;
    step(&mut h, 16)?;
    require(
        h.state().health.hp < hp
            && h.state()
                .battle
                .entries()
                .iter()
                .any(|e| e.kind == Kind::SecretWeapon(Event::EagleEyeShot)),
        "Saved Eagle Eye Shot did not resolve a real ranged hit",
    )?;
    // Private NPC TP setup isolates a paid cone and actual front/back geometry.
    for front in [true, false] {
        let dir = out.join(if front { "cone-front" } else { "cone-behind" });
        let (mut h, save, _entry) = begin(base, stage, &dir)?;
        let mut cp = admitted.clone();
        let id = rank::ORCS[3];
        sleep_fixture(&mut cp, id)?;
        while cp.secret_weapon.tp(0) < 1000 {
            cp.secret_weapon.normal_hit(id, 100, 240);
        }
        let home = h.state().npcs.iter().find(|n| n.id == id).unwrap().position;
        let probe = world(base, stage, false)?;
        let mut pos = home + glam::Vec3::Z * 4.;
        pos.y = probe
            .state()
            .collision
            .ground(glam::Vec2::new(pos.x, pos.z), home.y + 1.)
            .ok_or("Cone front support")?
            .height;
        cp.position = pos;
        h.restore(cp.clone())?;
        let tp = h.state().secret_weapon.tp(0);
        step(&mut h, 1)?;
        require(
            h.state().secret_weapon.tp(0) == tp - 1000 && h.state().secret_weapon.busy(id),
            "Actual cone did not pay TP/start windup",
        )?;
        let pose = h.state().area_motion.pose(id).unwrap();
        if !front {
            let mut cp = h.checkpoint();
            let mut pos = pose.position - glam::Vec3::Z * 4.;
            pos.y = probe
                .state()
                .collision
                .ground(glam::Vec2::new(pos.x, pos.z), pose.position.y + 1.)
                .ok_or("Cone behind support")?
                .height;
            cp.position = pos;
            h.restore(cp.clone())?;
        }
        step(&mut h, 59)?;
        let (mut h, _resumed_entry) = restart(base, stage, &dir, h, &save, camera)?;
        let hp = h.state().health.hp;
        step(&mut h, 61)?;
        require(
            h.state()
                .battle
                .entries()
                .iter()
                .any(|e| e.kind == Kind::SecretWeapon(Event::Cone(id))),
            "Saved machine cone did not resolve",
        )?;
        require(
            if front {
                h.state().health.hp < hp
            } else {
                h.state().health.hp == hp
            },
            "Cone front/back target filtering failed",
        )?;
        let after = h.state().area_motion.pose(id).unwrap();
        require(
            after.position == pose.position && after.heading == pose.heading,
            "Paid cone did not lock its saved position/facing",
        )?;
    }
    println!("PASS actual Protect/Cure MP/cast/potency, player/Guardian Invincible physical block, paid NPC cast pause/Continue/Sleep interruption, real Silence-versus-job-ability behavior, conserved BLM Aspir transfer, ranged Eagle Eye impact and saved TP cone front/back/facing checks");
    Ok(())
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 3 {
        return Err("verify_secret_live SERVICES_PACKAGE SECRET_STAGE NEW_PRIVATE_OUTPUT".into());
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
        return Err("Keep private fixture profiles outside repository".into());
    }
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    let (mut h, save, _entry) = begin(base, stage, out)?;
    let cp = prepared(base, stage, &h, Job::RedMage)?;
    h.restore(cp.clone())?;
    for id in rank::ORCS.into_iter().chain([rank::WYVERN]) {
        require(
            !h.state().npc_visible(id),
            "Mission opponent visible before admission",
        )?;
    }
    require(
        !send(&mut h, Command::EnterBattlefield)?,
        "Entered without nearby circle dialogue",
    )?;
    require(
        send(&mut h, Command::Interact)?,
        "Actual circle dialogue failed",
    )?;
    let paid = h.checkpoint();
    let blocker = h
        .state()
        .battlefield_entry_blocker()
        .unwrap_or("Admission rejected");
    require(send(&mut h, Command::EnterBattlefield)?, blocker)?;
    require(
        h.state().rank_seven.stage() == 3 && h.state().battle_group.living(h.state().practice) == 6,
        "Native battlefield did not stage six participants",
    )?;
    require(
        h.state().health == paid.health
            && h.state().magic == paid.magic
            && h.state().special == paid.special,
        "Admission refilled paid resources",
    )?;
    require(
        h.state().battle_group.remaining_ticks() == Some(108000),
        "Authored thirty-minute deadline missing",
    )?;
    let admitted = h.checkpoint();
    require(send(&mut h, Command::TogglePause)?, "Pause failed")?;
    let paused = h.checkpoint();
    step(&mut h, 60)?;
    require(h.checkpoint() == paused, "Paused battlefield changed")?;
    send(&mut h, Command::TogglePause)?;
    h.save(&save, camera)?;
    let before = h.checkpoint();
    drop(h);
    let mut entry = CharacterEntry::load(out);
    let mut h = Host::new(world(base, stage, false)?, entry.gate(), save.clone());
    h.continue_character(&mut entry)?;
    require(
        h.checkpoint() == before,
        "Six-participant save75/journal61 Continue changed encounter",
    )?;
    let mut observed = Vec::new();
    for _ in 0..6 {
        let mut cp = h.checkpoint();
        let mut r = cp.practice.ok_or("Missing current opponent")?;
        let id = r.opponent.npc_id();
        require(
            r.active() && !observed.contains(&id),
            "Native target advance lost or repeated participant",
        )?;
        // Private imminent finishing-hit fixture, not simulated earned combat.
        r.enemy_hp = 1;
        r.cooldown = 0;
        cp.practice = Some(r);
        let home = h
            .state()
            .npcs
            .iter()
            .find(|n| n.id == id)
            .ok_or("Missing actual opponent pose")?
            .position;
        cp.position = fixture::approach(&world(base, stage, false)?, home)?;
        let mut skills = cp.tactical.skills.encode();
        skills[16..24].copy_from_slice(&1u64.to_le_bytes());
        cp.tactical.skills = world_core::melee_skills::State::decode(&skills, cp.career)?;
        h.restore(cp.clone())?;
        require(
            send(&mut h, Command::SelectTarget(Some(id)))?,
            "Target selection failed",
        )?;
        let blocker = h
            .state()
            .auto_attack_blocker()
            .unwrap_or("Auto-attack rejected");
        if id == rank::ORCS[0] {
            require(
                send(
                    &mut h,
                    Command::CastReal(world_core::spellbook::Spell::Stone),
                )?,
                "Ordinary Stone unavailable for Invincible counter",
            )?;
        } else {
            require(send(&mut h, Command::SetAutoAttack(true))?, blocker)?;
        }
        for _ in 0..120 {
            h.advance(1. / 60.)?;
            if h.state()
                .practice
                .is_none_or(|r| !r.active() || r.opponent.npc_id() != id)
            {
                break;
            }
        }
        require(
            h.state().area_combat.remaining(id).is_some_and(|t| t > 0),
            "Normal strike did not resolve actual participant",
        )?;
        observed.push(id);
        if observed.len() == 5 {
            require(
                h.state().rank_seven.stage() == 3 && h.state().rank_seven.defeated() == 31,
                "Five claims bypassed the unresolved pet",
            )?;
        }
        h.save(&save, camera)?;
        let checkpoint = h.checkpoint();
        h.load(&save)?;
        require(
            h.checkpoint() == checkpoint,
            "Partial participant claims changed on restart",
        )?;
    }
    require(
        h.state().rank_seven.stage() == 4 && !h.state().battle_group.active(),
        "Complete live group did not grant battlefield findings",
    )?;
    require(
        h.state().wallet == paid.wallet && h.state().career == paid.career,
        "Mission combat granted ordinary gil or levels",
    )?;
    require(
        h.state().player.position.distance(h.state().spawn) < 2.1,
        "Finished battlefield did not return to checked lobby",
    )?;
    let town = world(base, stage, true)?;
    let town_save = SaveStore::new(out, world_host::home_point::SOUTHERN_SAN_DORIA);
    h.travel(town, town_save.clone(), camera)?;
    let guard = h
        .state()
        .npcs
        .iter()
        .find(|n| n.id == nation_mission::ENDRACION)
        .ok_or("Missing mission guard")?
        .position;
    let mut cp = h.checkpoint();
    cp.position = fixture::approach(&world(base, stage, true)?, guard)?;
    h.restore(cp.clone())?;
    require(
        send(&mut h, Command::Interact)?
            && h.state()
                .rank_seven
                .completed(rank::Mission::TheSecretWeapon),
        "Actual guard report failed",
    )?;
    require(
        h.state().rank_seven.rank(7) == 8
            && h.state().wallet.gil() == paid.wallet.gil() + rank::RANK8_GIL,
        "Earned report did not pay exactly60000gil/rank8",
    )?;
    let earned = h.checkpoint();
    send(&mut h, Command::Interact)?;
    require(
        h.state().rank_seven == earned.rank_seven && h.state().wallet == earned.wallet,
        "Guard repeated reward",
    )?;
    send(&mut h, Command::CloseDialogue)?;
    h.save(&town_save, camera)?;
    h.load(&town_save)?;
    require(
        h.state()
            .rank_seven
            .completed(rank::Mission::TheSecretWeapon)
            && h.state().wallet == earned.wallet,
        "Earned rank reward lost on restart",
    )?;
    // Separate downed fixture proves loss/retry state, without rewinding the
    // earned completion in the first private character's journal.
    let (mut failed, failure_save, _failure_entry) = begin(base, stage, &out.join("failure"))?;
    let mut cp = admitted.clone();
    cp.health.hp = 1;
    cp.practice.as_mut().unwrap().player_hp = 1;
    for mut round in cp.battle_group.rounds(cp.practice).into_iter().flatten() {
        round.player_hp = 1;
        cp.battle_group.update_enemy(round);
    }
    failed.restore(cp.clone())?;
    for _ in 0..600 {
        failed.advance(1. / 60.)?;
        if failed.state().health.hp == 0 {
            break;
        }
    }
    require(
        failed.state().health.hp == 0
            && failed.state().rank_seven.stage() == 2
            && failed.state().rank_seven.defeated() == 0
            && !failed.state().battle_group.active(),
        "Actual defeat did not reset partial trial/retry state",
    )?;
    failed.save(&failure_save, camera)?;
    let lost = failed.checkpoint();
    failed.load(&failure_save)?;
    require(
        failed.checkpoint() == lost,
        "Failed battle changed after restart",
    )?;
    mechanics(base, stage, out, admitted, camera)?;
    println!("PASS private native Secret Weapon six-participant admission/hidden actors, no-refill entry, pause, wide30minute clock, save75/journal61 Continue, normal-strike participant claims, pet-resolution gate, checked lobby return, earned60000gil/rank8 report/repeat guard/restart, actual defeat/retry state. Special effects have separate targeted checks; human playability is not claimed; private output {}",out.display());
    Ok(())
}
