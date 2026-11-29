//! Private admitted NPC-action/progress/restart fixture using actual area caches.
//! No earned leveling, balance acceptance or full-world walking claim.
#[path = "support/stars_fixture.rs"]
mod fixture;
#[path = "support/rank7_fixture.rs"]
mod rank7_fixture;
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Checkpoint, Command, Request},
    jobs::Job,
    nation_mission::{
        self,
        finale::{self, fountain, Mission},
        rank_seven as rank,
    },
    spellbook::{Scroll, Spell},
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
fn step(h: &mut Host, n: usize) -> Result<(), String> {
    for _ in 0..n {
        h.advance(1. / 60.)?;
    }
    Ok(())
}
fn world(base: &Path, stage: &Path, ordinal: u16) -> Result<Authority, String> {
    let (root, bundle, area) = match ordinal {
        208 => (stage, "quicksand.bin", "quicksand.area"),
        233 => (base, "chateau-play.bin", "chateau-appointment.area"),
        _ => return Err("Unsupported fixture world".into()),
    };
    let b = asset_cache::bundle::ExplorationBundle::read(&root.join(bundle))?;
    let a = Arc::new(asset_cache::area::read(&root.join(area))?);
    let w = world_core::collision::CollisionWorld::new(
        b.terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
    );
    Authority::new_area(w, glam::Vec2::ZERO, b.zone, a)?
        .with_character_storage()?
        .with_clouds_content(true)?
        .with_control_content(true)?
        .with_royal_content(true)?
        .with_stars_content(true)?
        .with_steal_content(true)?
        .with_special_content(true)?
        .with_item_use_content(true)?
        .with_rank_seven_content(true)?
        .with_additional_content(true)?
        .with_medicine_content(true)?
        .with_fountain_content(true)
}
fn prepared(base: &Path, stage: &Path, h: &Host) -> Result<Checkpoint, String> {
    let (mut advanced, _) = fixture::load(base, base, &base.join("horlais.bin"), Job::RedMage)?;
    fixture::prepare(&mut advanced, Job::RedMage)?;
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
    let mut r = [0; rank::RECORD_SIZE];
    r[..4].copy_from_slice(b"R8M1");
    r[4..8].copy_from_slice(&1u32.to_le_bytes());
    r[8..16].copy_from_slice(&rank::identity().to_le_bytes());
    r[16] = 3;
    cp.rank_seven = rank::Progress::decode(&r)?;
    {
        let cp = cp.data_mut();
        cp.afflictions.adopt(cp.career, true)
    }?;
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_additional(cp.career, true)
    }?;
    cp.party_battle.adopt_additional()?;
    {
        let cp = cp.data_mut();
        cp.medicine.adopt(cp.career, true)
    }?;
    require(
        cp.inventory.add(world_core::inventory::Item::EchoDrops, 2),
        "Private finite medicine fixture",
    )?;
    {
        let cp = cp.data_mut();
        cp.finale.adopt(cp.rank_seven, true)
    }?;
    require(
        {
            let cp = cp.data_mut();
            cp.finale.accept(Mission::ComingOfAge, cp.rank_seven)
        },
        "Private rank8 prerequisite",
    )?;
    {
        let cp = cp.data_mut();
        cp.finale.arrive(
            233,
            1_700_000_000,
            &mut cp.wallet,
            &mut cp.inventory,
            cp.storage,
        )
    };
    require(
        {
            let portable_data = cp.data_mut();
            portable_data.finale.visit(
                233,
                nation_mission::journey::HALVER,
                1_700_000_000,
                &mut portable_data.wallet,
                &mut portable_data.inventory,
            )
        },
        "Private completed Halver preparation",
    )?;
    require(
        cp.inventory.add(Scroll::Stone.item(), 1),
        "Private scroll capacity",
    )?;
    require(
        {
            let portable_data = cp.data_mut();
            portable_data.real_magic.learn_scroll(
                &mut portable_data.career,
                &mut portable_data.inventory,
                Scroll::Stone,
                portable_data.journey,
            )
        }?,
        "Private known Stone",
    )?;
    require(
        cp.special.begin(
            0,
            world_core::special_abilities::Ability::Chainspell,
            Job::RedMage,
            true,
        ),
        "Private paid special fixture",
    )?;
    cp.tactical.normal_impact(true, 10, 240);
    cp.health.hp = world_core::resources::caps(cp.career).hp;
    cp.magic.mana = 100;
    cp.party_battle
        .set_order(world_core::party_battle::Order::Hold);
    cp.party_battle.arrive();
    cp.position = fixture::approach(&world(base, stage, 208)?, finale::world::FOUNTAIN)?;
    Ok(cp)
}
fn restart(
    base: &Path,
    stage: &Path,
    out: &Path,
    mut h: Host,
    save: &SaveStore,
    ordinal: u16,
    camera: Camera,
) -> Result<(Host, CharacterEntry), String> {
    let expected = h.checkpoint();
    h.save(save, camera)?;
    drop(h);
    let mut entry = CharacterEntry::load(out);
    let mut next = Host::new(world(base, stage, ordinal)?, entry.gate(), save.clone());
    next.continue_character(&mut entry)?;
    require(
        next.checkpoint() == expected,
        "Fountain Continue changed actual paid/status/progress state",
    )?;
    let b = std::fs::read(next.character_save_path().ok_or("No journal")?)
        .map_err(|e| e.to_string())?;
    require(
        b[8..12] == 65u32.to_le_bytes(),
        "Fountain did not use explicit journal65",
    )?;
    Ok((next, entry))
}
fn main() -> Result<(), String> {
    let a = std::env::args().skip(1).collect::<Vec<_>>();
    if a.len() != 3 {
        return Err("verify_fountain_live RANK8_PACKAGE FOUNTAIN_STAGE NEW_PRIVATE_OUTPUT".into());
    }
    let (base, stage, out) = (Path::new(&a[0]), Path::new(&a[1]), Path::new(&a[2]));
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if out
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?
        .starts_with(&repo)
    {
        return Err("Private profiles must remain outside repository".into());
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let save = SaveStore::new(out, finale::world::QUICKSAND);
    let mut entry = CharacterEntry::load(out);
    entry.enter("FountainTraveler".into())?;
    let mut h = Host::new(world(base, stage, 208)?, entry.gate(), save.clone());
    h.begin_shared_character(&entry)?;
    let cp = prepared(base, stage, &h)?;
    h.restore(cp.clone())?;
    for id in finale::SEA_MONKS {
        require(
            !h.state().npc_visible(id),
            "Sea monk visible before mission admission",
        )?;
    }
    require(
        !send(&mut h, Command::EnterBattlefield)?,
        "Entered without Fountain conversation",
    )?;
    require(send(&mut h, Command::Interact)?, "Fountain interaction")?;
    let paid = h.checkpoint();
    let blocker = h
        .state()
        .battlefield_entry_blocker()
        .unwrap_or("Fountain entry failed");
    require(send(&mut h, Command::EnterBattlefield)?, blocker)?;
    require(
        h.state().finale.stage() == 3
            && h.state().battle_group.living(h.state().practice) == 2
            && h.state().fountain.active(),
        "Both real sea monks not admitted",
    )?;
    require(
        h.state().player.position == paid.position
            && h.state().health == paid.health
            && h.state().magic == paid.magic
            && h.state().career == paid.career
            && h.state().special == paid.special
            && h.state().afflictions == paid.afflictions
            && h.state().tactical.amount() == paid.tactical.amount()
            && world_core::party::Member::ALL
                .into_iter()
                .all(|m| h.state().party_battle.actor(m) == paid.party_battle.actor(m)),
        "Field admission relocated/refilled/spent unrelated resources",
    )?;
    for id in finale::SEA_MONKS {
        require(
            h.state().npc_visible(id),
            "Admitted sea monk remains hidden",
        )?;
    }
    let admitted = h.checkpoint();
    let mut missing = admitted.clone();
    missing.fountain = Default::default();
    require(
        h.restore(missing.clone()).is_err() && h.checkpoint() == admitted,
        "Missing paid controller accepted or partly restored",
    )?;
    let mut missing = admitted.clone();
    missing.finale = Default::default();
    require(
        h.restore(missing.clone()).is_err() && h.checkpoint() == admitted,
        "Missing mission book accepted",
    )?;
    let mut forged = admitted.clone();
    forged.finale.victory(208, finale::SEA_MONKS[0]);
    require(
        h.restore(forged.clone()).is_err() && h.checkpoint() == admitted,
        "Forged claim without actual enemy victory accepted",
    )?;
    // Isolate the real Honor cast; a private shared Sleep fixture suppresses
    // Valor rather than removing it from the actual encounter/claim set.
    let mut cp = h.checkpoint();
    require(
        cp.battle_group
            .controls
            .apply(finale::SEA_MONKS[0], Spell::SleepII, 1),
        "Private Valor sleep",
    )?;
    h.restore(cp.clone())?;
    step(&mut h, 217)?;
    require(
        h.state().fountain.casting() == Some((fountain::Spell::Silencega, 37))
            && h.state().fountain.mp() == fountain::HONOR_MP - 32,
        "Honor did not pay and begin actual Silencega",
    )?;
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    let (mut h, resumed_entry) = restart(base, stage, out, h, &save, 208, camera)?;
    step(&mut h, 203)?;
    require(
        h.state().afflictions.silenced(0),
        "Silencega did not affect actual living player",
    )?;
    require(
        h.state().real_spell_blocker(Spell::Stone) == Some("You are silenced"),
        "Actual Silencega failed to block known Stone",
    )?;
    let healer = world_core::party::Member::SanDoriaHealer;
    require(
        h.state().party_battle.actor(healer).placed && h.state().afflictions.silenced(healer as u8),
        "Silencega did not affect nearby active companion",
    )?;
    let echo_count = h
        .state()
        .inventory
        .count(world_core::inventory::Item::EchoDrops);
    let echo_mp = h.state().magic.mana;
    require(
        send(&mut h, Command::UseEchoDrops)?,
        "Actual Silencega recovery item blocked",
    )?;
    step(&mut h, 1200)?;
    require(
        h.state()
            .afflictions
            .remaining(0, world_core::friendly_afflictions::Effect::Paralyze)
            > 0
            && h.state().fountain.mp() == fountain::HONOR_MP - 44,
        "Honor failed to resolve paid alternate Paralyga",
    )?;
    require(
        !h.state().afflictions.silenced(0)
            && h.state()
                .inventory
                .count(world_core::inventory::Item::EchoDrops)
                == echo_count - 1
            && h.state().magic.mana == echo_mp,
        "Echo Drops failed actual enemy Silence recovery/payment",
    )?;
    println!("PASS actual two-NM admission, no relocation/refill; Honor paid Silencega/Paralyga affect player/companion and block known cast; exact midcast journal65 Continue; source_reads=false");
    // Private half-HP state tests the actual shared Hundred Fists activation.
    let mut cp = h.checkpoint();
    cp.practice.as_mut().unwrap().enemy_hp = 3000;
    cp.battle_group
        .controls
        .hurt(finale::SEA_MONKS[0], true, false);
    h.restore(cp.clone())?;
    step(&mut h, 1)?;
    let normal = world_core::campaign_timing::enemy_recovery(h.state().career) + 30;
    require(
        h.state().fountain.cycle(finale::SEA_MONKS[0], normal) == normal / 4,
        "Valor did not activate shared Hundred Fists",
    )?;
    require(
        h.state().battle.entries().iter().any(|e| {
            matches!(
                e.kind,
                world_core::battle::Kind::Fountain(fountain::Event::HundredFists)
            )
        }),
        "Missing named Valor action",
    )?;
    let (mut h, final_entry) = restart(base, stage, out, h, &save, 208, camera)?;
    drop(resumed_entry);
    // Private almost-defeated state: actual paid Stone impacts must attribute
    // both wins; no caller invokes victory()/finish_battle() to forge receipts.
    let mut cp = h.checkpoint();
    cp.afflictions.cure(0);
    cp.position = fixture::approach(&world(base, stage, 208)?, finale::world::VALOR)?;
    cp.practice.as_mut().unwrap().enemy_hp = 1;
    let mut other = cp
        .battle_group
        .enemy(finale::SEA_MONKS[1])
        .ok_or("Missing independent Honor round")?;
    other.enemy_hp = 1;
    cp.battle_group.update_enemy(other);
    for id in finale::SEA_MONKS {
        cp.battle_group.controls.apply(id, Spell::SleepII, 1);
    }
    h.restore(cp.clone())?;
    let xp = h.state().career;
    let gil = h.state().wallet;
    for id in finale::SEA_MONKS {
        require(
            send(&mut h, Command::SelectTarget(Some(id)))?,
            "Select actual monk",
        )?;
        let blocker = h
            .state()
            .real_spell_blocker(Spell::Stone)
            .unwrap_or("Paid Stone rejected");
        require(send(&mut h, Command::CastReal(Spell::Stone))?, blocker)?;
        step(&mut h, 600)?;
    }
    require(
        h.state().finale.stage() == 4
            && !h.state().battle_group.active()
            && !h.state().fountain.active(),
        "Actual pair receipts did not unlock examination",
    )?;
    require(
        h.state().career == xp && h.state().wallet == gil,
        "Quest NMs granted ordinary EXP/gil or reset career",
    )?;
    let mut cp = h.checkpoint();
    cp.position = fixture::approach(&world(base, stage, 208)?, finale::world::FOUNTAIN)?;
    h.restore(cp.clone())?;
    require(
        send(&mut h, Command::Interact)? && h.state().finale.stage() == 5,
        "Fountain examination did not award mission key progress",
    )?;
    while h.state().conversation.is_open() {
        send(&mut h, Command::Interact)?;
    }
    let castle_world = world(base, stage, 233)?;
    let castle_scene = castle_world.state().area.as_ref().unwrap().binding().scene;
    let castle_save = SaveStore::new(out, castle_scene);
    h.travel(castle_world, castle_save.clone(), camera)?;
    require(
        h.state().finale.stage() == 5,
        "Examined key progress lost across actual host travel projection",
    )?;
    let home = h
        .state()
        .npcs
        .iter()
        .find(|n| n.id == nation_mission::journey::HALVER)
        .ok_or("No actual Halver")?
        .position;
    let mut cp = h.checkpoint();
    cp.position = fixture::approach(&world(base, stage, 233)?, home)?;
    h.restore(cp.clone())?;
    require(
        send(&mut h, Command::Interact)?,
        "Halver report interaction",
    )?;
    require(
        h.state().finale.completed(Mission::ComingOfAge)
            && h.state().finale.ceremony_after().is_some()
            && h.state().nation_rank() == 8,
        "Halver report did not preserve earned rank8 and save ceremony wait",
    )?;
    let deadline = h.state().finale.ceremony_after().unwrap();
    require(
        (deadline + 9 * 3600).is_multiple_of(86400),
        "Calendar is not exact JST midnight",
    )?;
    while h.state().conversation.is_open() {
        send(&mut h, Command::Interact)?;
    }
    let (mut h, _castle_entry) = restart(base, stage, out, h, &castle_save, 233, camera)?;
    drop(final_entry);
    require(
        h.state().finale.ceremony_after() == Some(deadline),
        "Continue reset JST wait",
    )?;
    let progress = h.state().finale;
    require(
        send(&mut h, Command::Interact)?,
        "Repeat Halver interaction",
    )?;
    require(
        h.state().finale == progress,
        "Repeat report changed progress/reward/deadline",
    )?;
    println!("PASS Valor shared Hundred Fists and restart; actual paid impacts require both independent NPC wins; examination/key travel/report/JST deadline/Continue/repeat report; no ordinary profiles, earned leveling or complete walk tested");
    Ok(())
}
