//! Actual owned Southern scene: private funded buy/learn/cast/restart, no tour.
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    jobs::{Career, Job},
    spellbook::{Scroll, Spell},
};
use world_host::{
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
fn world(base: &Path, stage: &Path) -> Result<Authority, String> {
    let b = asset_cache::bundle::ExplorationBundle::read(&base.join("sandoria.bin"))?;
    let a = Arc::new(asset_cache::area::read(
        &base.join("southern-sandoria-clouds.area"),
    )?);
    let shop = Arc::new(asset_cache::area_shop::read(
        &stage.join("southern-recovery.shop"),
        &a,
    )?);
    let w = world_core::collision::CollisionWorld::new(
        b.terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
    );
    Authority::new_area(w, glam::Vec2::ZERO, b.zone, a)?
        .with_control_content(true)?
        .with_additional_content(true)?
        .with_medicine_content(stage.join("medicine.rules").exists())?
        .with_area_shop(shop)
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 3 {
        return Err("verify_recovery_magic RANK8_PACKAGE RECOVERY_STAGE NEW_PRIVATE_OUTPUT".into());
    }
    let base = Path::new(&args[0]);
    let stage = Path::new(&args[1]);
    let out = Path::new(&args[2]);
    let parent = out
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    require(
        parent.starts_with("/tmp") || parent.starts_with(repo.join("target")),
        "Private output must be under /tmp or external target",
    )?;
    require(!out.exists(), "Private output must be new")?;
    let mut h = Host::diagnostic(world(base, stage)?);
    let mut cp = h.checkpoint();
    let medicine = stage.join("medicine.rules").exists();
    cp.career = Career::start_campaign_encounters(
        Job::WhiteMage,
        world_core::campaign::Campaign::SanDoria,
    )?;
    {
        let cp = cp.data_mut();
        cp.career.award(
            world_core::campaign::progression()?
                .threshold(50)
                .ok_or("XP threshold")?,
            world_core::job_content::rules_for(cp.career)?,
        )
    }?;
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
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_control(cp.career, true)
    }?;
    cp.party_battle.adopt_tiered_magic()?;
    cp.party_battle.adopt_additional()?;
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
        cp.afflictions.adopt(cp.career, true)
    }?;
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_additional(cp.career, true)
    }?;
    if medicine {
        {
            let cp = cp.data_mut();
            cp.medicine.adopt(cp.career, true)
        }?;
    }
    cp.health.hp = world_core::resources::caps(cp.career).hp;
    cp.magic.mana = world_core::resources::caps(cp.career).mp;
    let mut gil = cp.wallet.prepare().encode();
    gil[16..20].copy_from_slice(&5000u32.to_le_bytes());
    cp.wallet = world_core::currency::Wallet::decode(&gil)?;
    let npc = h
        .state()
        .npcs
        .iter()
        .find(|n| n.id == world_core::additional_magic::SUPPLIER)
        .ok_or("Actual supplier missing")?
        .position;
    let mut placed = false;
    for delta in [glam::Vec3::X, -glam::Vec3::X, glam::Vec3::Z, -glam::Vec3::Z] {
        cp.position = npc + delta * 1.6;
        if h.restore(cp.clone()).is_ok() {
            placed = true;
            break;
        }
    }
    require(placed, "No clear private approach to actual merchant")?;
    require(
        send(&mut h, Command::Interact)?,
        "Actual merchant interaction",
    )?;
    require(
        send(
            &mut h,
            Command::OpenShop(world_core::additional_magic::SUPPLIER),
        )?,
        "Actual supply menu",
    )?;
    for scroll in [Scroll::Paralyna, Scroll::Silena] {
        require(
            send(
                &mut h,
                Command::BuyShop {
                    actor: world_core::additional_magic::SUPPLIER,
                    item: scroll.item(),
                    count: 1,
                },
            )?,
            "Normal paid scroll purchase",
        )?;
    }
    require(h.state().wallet.gil() == 1400, "Incorrect scroll payment")?;
    if medicine {
        require(
            send(
                &mut h,
                Command::BuyShop {
                    actor: world_core::additional_magic::SUPPLIER,
                    item: world_core::inventory::Item::EchoDrops,
                    count: 1,
                },
            )?,
            "Ordinary Echo Drops purchase",
        )?;
        require(
            h.state().wallet.gil() == 600,
            "Echo Drops exact800gil payment",
        )?;
    }
    require(send(&mut h, Command::CloseShop)?, "Close supplies")?;
    for scroll in [Scroll::Paralyna, Scroll::Silena] {
        require(
            send(&mut h, Command::LearnRealScroll(scroll))?,
            "Normal owned-scroll learning",
        )?;
        require(
            h.state().inventory.count(scroll.item()) == 0,
            "Learning failed to consume scroll",
        )?;
    }
    require(
        h.state().real_magic.knows(h.state().career, Spell::Silena),
        "Silena knowledge",
    )?;
    let mp = h.state().magic.mana;
    let mut afflicted = h.checkpoint();
    afflicted
        .afflictions
        .apply(0, world_core::friendly_afflictions::Effect::Paralyze, 1800);
    h.restore(afflicted.clone())?;
    let mut accepted = false;
    for _ in 0..8 {
        if send(
            &mut h,
            Command::CastFriendly {
                spell: Spell::Paralyna,
                member: None,
            },
        )? {
            accepted = true;
            break;
        }
        for _ in 0..120 {
            h.advance(1. / 60.)?;
        }
    }
    require(
        accepted,
        "Paralyna never accepted after shared paralysis retries",
    )?;
    require(
        h.state().magic.mana == mp - 12,
        "Paralysis retried spell spent wrong MP",
    )?;
    for _ in 0..31 {
        h.advance(1. / 60.)?;
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let store = SaveStore::new(out, h.state().area.as_ref().unwrap().binding().scene);
    let camera = Camera {
        yaw: 0.,
        pitch: 0.3,
        distance: 6.,
    };
    h.save(&store, camera)?;
    let expected = h.checkpoint();
    let mut next = Host::diagnostic(world(base, stage)?);
    next.load(&store)?;
    require(
        next.checkpoint() == expected,
        "Actual-scene save78 Continue changed paid channel",
    )?;
    for _ in 31..60 {
        h.advance(1. / 60.)?;
        next.advance(1. / 60.)?;
    }
    require(
        h.checkpoint() == next.checkpoint(),
        "Post-restart spell result diverged",
    )?;
    require(
        h.state()
            .afflictions
            .remaining(0, world_core::friendly_afflictions::Effect::Paralyze)
            == 0,
        "Paralyna did not remove status",
    )?;
    require(
        h.state().real_magic.remaining(Spell::Paralyna) == 240,
        "Owned five-second recast",
    )?;
    require(h.state().magic.mana == mp - 12, "Resolution changed MP")?;
    if medicine {
        let mut cp = h.checkpoint();
        cp.afflictions
            .apply(0, world_core::friendly_afflictions::Effect::Silence, 600);
        h.restore(cp.clone())?;
        require(
            send(&mut h, Command::UseEchoDrops)?,
            "Use purchased Echo Drops",
        )?;
        for _ in 0..19 {
            h.advance(1. / 60.)?;
        }
        h.save(&store, camera)?;
        let saved = h.checkpoint();
        let mut resumed = Host::diagnostic(world(base, stage)?);
        resumed.load(&store)?;
        require(
            resumed.checkpoint() == saved,
            "save79 changed reserved item",
        )?;
        for _ in 19..60 {
            h.advance(1. / 60.)?;
            resumed.advance(1. / 60.)?;
        }
        require(
            h.checkpoint() == resumed.checkpoint(),
            "Echo completion diverged after Continue",
        )?;
        require(
            !h.state().afflictions.silenced(0)
                && h.state()
                    .inventory
                    .count(world_core::inventory::Item::EchoDrops)
                    == 0,
            "Purchased Echo Drops failed to recover/pay",
        )?;
        println!("PASS ordinary800gil Echo Drops purchase, reserved activation, save79 Continue, single item consumption and Silence removal");
    }
    println!("PASS actual Southern merchant paid3600gil, two owned-scroll learns, normal Paralyna cast60ticks/recast300ticks/12MP, shared paralysis retries, save78 midcast Continue; private WHM50/funds/status fixture, no earned-leveling or balance claim");
    Ok(())
}
