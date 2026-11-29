// Explicit private advanced-state fixture. Never used by normal creation or
// runtime catalogs; does not simulate earning levels or establish manual walks.
use glam::{Vec2, Vec3};
use std::{path::Path, sync::Arc};
use world_core::{
    authority::Authority,
    jobs::{Career, Job},
    limit_break::{
        self,
        stars::{self, world},
    },
};
pub fn load(
    base: &Path,
    stage: &Path,
    horlais: &Path,
    job: Job,
) -> Result<(Authority, Vec<u8>), String> {
    let a = world::for_job(job);
    let stem = match a.ordinal {
        139 => "horlais",
        144 => "waughroon",
        146 => "balga",
        _ => unreachable!(),
    };
    let bundle_path = if a.ordinal == 139 {
        horlais.to_path_buf()
    } else {
        base.join(format!("{stem}-play.bin"))
    };
    let bundle = asset_cache::bundle::ExplorationBundle::read(&bundle_path)?;
    let area = Arc::new(asset_cache::area::read(
        &stage.join(format!("{stem}-stars.area")),
    )?);
    world::validate_area(&area)?;
    let collision = world_core::collision::CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    let h = Authority::new_area(collision, Vec2::ZERO, bundle.zone, area)?
        .with_character_storage()?
        .with_clouds_content(true)?
        .with_control_content(true)?
        .with_royal_content(true)?
        .with_stars_content(true)?
        .with_steal_content(true)?
        .with_special_content(true)?;
    Ok((h, bundle.font))
}
pub fn approach(h: &Authority, home: Vec3) -> Result<Vec3, String> {
    [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z]
        .into_iter()
        .find_map(|v| {
            let mut p = home + v * 1.5;
            p.y = h
                .state()
                .collision
                .ground(Vec2::new(p.x, p.z), home.y + 1.)?
                .height;
            (h.state().collision.can_stand(p, 0.3)
                && h.state()
                    .collision
                    .segment_hit(p + Vec3::Y, home + Vec3::Y)
                    .is_none())
            .then_some(p)
        })
        .ok_or("No clear native service approach".into())
}
pub fn prepare(h: &mut Authority, job: Job) -> Result<(), String> {
    let mut cp = h.checkpoint();
    let original =
        Career::start_campaign_encounters(job, world_core::campaign::Campaign::SanDoria)?;
    let mut encoded = original.encode(world_core::job_content::rules_for(original)?)?;
    let rules = world_core::campaign::level_seventy_rules()?;
    encoded[8..16].copy_from_slice(&rules.identity().to_le_bytes());
    let xp_at = 16 + (job as usize - 1) * 4;
    encoded[xp_at..xp_at + 4].copy_from_slice(
        &world_core::campaign::progression()?
            .threshold(70)
            .ok_or("Level70 fixture")?
            .to_le_bytes(),
    );
    cp.career = Career::decode(&encoded, rules)?;
    cp.career
        .recruit_companion(world_core::party::Member::SanDoriaHealer)?;
    cp.career
        .invite_companion(world_core::party::Member::SanDoriaHealer)?;
    let mut proof = [0; limit_break::RECORD_SIZE];
    proof[..8].copy_from_slice(b"FFXILIMT");
    proof[8..12].copy_from_slice(&4u32.to_le_bytes());
    proof[12..16]
        .copy_from_slice(&(limit_break::QUEST_ID | (2u32 << 8) | (15 << 10)).to_le_bytes());
    let id = limit_break::identity()
        ^ limit_break::mountains::identity()
        ^ limit_break::crests::identity()
        ^ limit_break::clouds::identity();
    proof[16..24].copy_from_slice(&id.to_le_bytes());
    proof[24] = 2;
    proof[25] = 2 | (7 << 2);
    proof[26] = 2 | (7 << 2) | (5 << 5);
    proof[27] = 15;
    cp.limit_break = limit_break::Progress::decode(&proof, cp.career)?;
    cp.inventory = world_core::inventory::Bag::default();
    {
        let cp = cp.data_mut();
        cp.inventory.enable_loadout(cp.career, cp.journey)
    }?;
    if !cp.inventory.add(stars::trial(job).testimony, 1) {
        return Err("Private testimony fixture cannot fit".into());
    }
    cp.wallet = cp.wallet.prepare();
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
    cp.party_battle
        .hurt(world_core::party::Member::SanDoriaHealer, 17);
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
        cp.stars.accept(cp.career, true)
    }?;
    if !{
        let cp = cp.data_mut();
        cp.stars.invite(cp.career, cp.inventory)
    } {
        return Err(format!(
            "Fixture invitation failed: {:?}; level{}",
            cp.stars.invite_blocker(cp.career, cp.inventory),
            world_core::melee_skills::career_level(cp.career)
        ));
    }
    {
        let cp = cp.data_mut();
        cp.steal.adopt(cp.career, true)
    }?;
    cp.steal_claims = world_core::steal::Claims::new(h.state().area.as_ref().unwrap());
    {
        let cp = cp.data_mut();
        cp.special.adopt(cp.career, true)
    }?;
    cp.health.hp = 17;
    cp.magic.mana = 11.min(world_core::resources::caps(cp.career).mp);
    cp.position = approach(h, world::for_job(job).circle_home)?;
    h.restore(cp.clone())
}
