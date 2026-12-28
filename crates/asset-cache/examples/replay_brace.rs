//! Read-only replay of a captured native Guard save against its cached terrain.
//! No source DATs, fixture healing, altered saves or renderer are used.
use asset_cache::bundle::ExplorationBundle;
use glam::{Vec3, Vec3Swizzles};
use std::path::Path;
use world_core::{
    authority::{Authority, Checkpoint},
    collision::CollisionWorld,
};
use world_host::{identity::CharacterEntry, journal::Store};
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("replay_brace <scene.bin> <captured.journeys>".into());
    }
    let bundle = ExplorationBundle::read(Path::new(&args[0]))?;
    let path = Path::new(&args[1]);
    let root = path.parent().ok_or("Journal has no profile directory")?;
    let entry = CharacterEntry::load(root);
    let profile = entry.view().profile.clone().ok_or("No selected profile")?;
    let store = Store::new(root, &profile)?;
    if store.path() != path {
        return Err("Journal does not belong to selected profile".into());
    }
    let saved = store.load()?.ok_or("Missing captured journal")?.active();
    if saved.zone != bundle.zone
        || saved.brace.active == 0
        || saved.practice.is_none_or(|r| !r.active())
    {
        return Err("Replay needs a matching active-brace save.".into());
    }
    let bounds = bundle.terrain.bounds().ok_or("Empty terrain")?;
    let center = (Vec3::from(bounds.min) + Vec3::from(bounds.max)) * 0.5;
    let world = CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    let mut authority = Authority::new(world, center.xz())?;
    let checkpoint = Checkpoint::new(world_core::authority::CheckpointData {
        thf: saved.thf,
        support_abilities: saved.support_abilities,
        mnk_toolkit: saved.mnk_toolkit,
        skillchains: saved.skillchains,
        merit_weapon_skills: saved.merit_weapon_skills,
        merit_weapon_skill_book: saved.merit_weapon_skill_book,
        merits: saved.merits,
        general_merits: saved.general_merits,
        group1_merits: saved.group1_merits,
        artifacts: saved.artifacts,
        weapon_skill_unlocks: saved.weapon_skill_unlocks,
        area_identity: saved.area_identity,
        area_combat: saved.area_combat,
        area_motion: saved.area_motion,
        area_loot: saved.area_loot,
        area_shop: saved.area_shop,
        storage: saved.storage,
        wallet: saved.wallet,
        area_objective: saved.area_objective,
        nation_mission: saved.nation_mission,
        other_nations: saved.other_nations,
        windurst_experiment: saved.windurst_experiment,
        windurst_charge: saved.windurst_charge,
        warp_book: saved.warp_book,
        wotg: saved.wotg,
        abyssea: saved.abyssea,
        soa: saved.soa,
        titles: saved.titles,
        claimed: saved.claimed,
        crafts: saved.crafts,
        fishing: saved.fishing,
        angling: saved.angling,
        meal: saved.meal,
        conquest: saved.conquest,
        roe: saved.roe,
        mog_room: saved.mog_room.clone(),
        side: saved.side.clone(),
        job_kit: saved.job_kit.clone(),
        item_uses: saved.item_uses.clone(),
        acp: saved.acp,
        post75_abilities: saved.post75_abilities,
        dynamis: saved.dynamis,
        amk: saved.amk,
        asa: saved.asa,
        rov: saved.rov,
        assault: saved.assault,
        nyzul: saved.nyzul,
        weapon_points: saved.weapon_points,
        magic_skills: saved.magic_skills,
        quest_log: saved.quest_log,
        trust: saved.trust,
        mog_house: saved.mog_house,
        fire_witness: saved.fire_witness.clone(),
        paladin: saved.paladin,
        paladin_rewards: saved.paladin_rewards,
        dark_knight: saved.dark_knight,
        dark_magic: saved.dark_magic,
        dark_knight_rewards: saved.dark_knight_rewards,
        ranger: saved.ranger,
        ranger_rewards: saved.ranger_rewards,
        samurai: saved.samurai,
        samurai_rewards: saved.samurai_rewards,
        pets: saved.pets,
        beastmaster: saved.beastmaster,
        beastmaster_rewards: saved.beastmaster_rewards,
        dragoon: saved.dragoon,
        dragoon_rewards: saved.dragoon_rewards,
        summoner: saved.summoner,
        summoner_rewards: saved.summoner_rewards,
        bard_rewards: saved.bard_rewards,
        ninja_shadows: saved.ninja_shadows,
        ninja_runtime: saved.ninja_runtime,
        blue_book: saved.blue_book,
        corsair_roll: saved.corsair_roll,
        dancer_state: saved.dancer_state,
        key_items: saved.key_items,
        zilart: saved.zilart,
        battlefields: saved.battlefields,
        cop: saved.cop,
        cop_battlefields: saved.cop_battlefields,
        aht: saved.aht,
        aht_battlefields: saved.aht_battlefields,
        scholar_state: saved.scholar_state,
        summoner_wards: saved.summoner_wards,
        puppetmaster: saved.puppetmaster,
        puppetmaster_rewards: saved.puppetmaster_rewards,
        puppetmaster_effects: saved.puppetmaster_effects,
        puppetmaster_triggers: saved.puppetmaster_triggers,
        puppetmaster_feedback: saved.puppetmaster_feedback,
        puppetmaster_circuits: saved.puppetmaster_circuits,
        puppetmaster_damage: saved.puppetmaster_damage,
        puppetmaster_toolkit: saved.puppetmaster_toolkit,
        puppetmaster_trial: saved.puppetmaster_trial,
        puppetmaster_witness: saved.puppetmaster_witness,
        puppetmaster_instance: saved.puppetmaster_instance,
        puppetmaster_trial_effects: saved.puppetmaster_trial_effects,
        puppetmaster_trial_runtime: saved.puppetmaster_trial_runtime,
        puppetmaster_stringing: saved.puppetmaster_stringing,
        puppetmaster_auxiliary: saved.puppetmaster_auxiliary,
        puppetmaster_gear_effects: saved.puppetmaster_gear_effects,
        bard_knowledge: saved.bard_knowledge,
        bard_runtime: saved.bard_runtime,
        bard_effects: saved.bard_effects,
        bard_tempo: saved.bard_tempo,
        pet_effects: saved.pet_effects,
        royal_mission: saved.royal_mission,
        stars: saved.stars,
        steal: saved.steal,
        steal_claims: saved.steal_claims,
        special: saved.special,
        maat: saved.maat,
        item_use: saved.item_use,
        medicine: saved.medicine,
        weapon_skills: saved.weapon_skills,
        weapon_skill_effects: saved.weapon_skill_effects,
        party_abilities: saved.party_abilities,
        enmity: saved.enmity,
        projectile: saved.projectile,
        ranged_weapon_skill: saved.ranged_weapon_skill,
        kazham: saved.kazham,
        rank_seven: saved.rank_seven,
        marauder: saved.marauder,
        secret_weapon: saved.secret_weapon,
        afflictions: saved.afflictions,
        field_magic: saved.field_magic,
        finale: saved.finale,
        fountain: saved.fountain,
        lightbringer: saved.lightbringer,
        quests: saved.quests,
        limit_break: saved.limit_break,
        battle_group: saved.battle_group,
        ambient: saved.ambient,
        mixed: saved.mixed.clone(),
        battle_magic: saved.battle_magic,
        party_battle: saved.party_battle,
        qubia_challenge: saved.qubia_challenge,
        horlais_challenge: saved.horlais_challenge,
        castle_zvahl_challenge: saved.castle_zvahl_challenge,
        position: saved.position.into(),
        motion: saved.motion,
        heading: saved.heading,
        walked: saved.walked,
        journey: saved.journey,
        clock: saved.clock,
        inventory: saved.inventory,
        progression: saved.progression,
        career: saved.career,
        magic: saved.magic,
        real_magic: saved.real_magic,
        tactical: saved.tactical,
        sword_study: saved.sword_study,
        staff_study: saved.staff_study,
        dagger_study: saved.dagger_study,
        hand_study: saved.hand_study,
        poison: saved.poison,
        loot: saved.loot,
        role: saved.role,
        health: saved.health,
        brace: saved.brace,
        rival: saved.rival,
        practice: saved.practice,
    });
    authority.restore(checkpoint.clone())?;
    assert_eq!(authority.checkpoint(), checkpoint);
    println!(
        "before tick={} HP{} brace={:?} round={:?}",
        saved.clock.ticks(),
        saved.health.hp,
        saved.brace,
        saved.practice
    );
    for _ in 0..120 {
        authority.advance(1. / 60.)?;
    }
    let state = authority.state();
    println!(
        "after tick={} HP{} brace={:?} round={:?}",
        state.clock.ticks(),
        state.health.hp,
        state.brace,
        state.practice
    );
    for entry in state.battle.entries() {
        println!("event={entry:?}");
    }
    if !state.battle.entries().iter().any(|e| {
        matches!(
            e.kind,
            world_core::battle::Kind::Hit {
                opponent: world_core::practice::Opponent::Rival,
                outgoing: false,
                amount: 7,
                braced: true,
                ..
            }
        )
    }) {
        return Err("No guarded seven-HP Rival hit in captured replay.".into());
    }
    if state.brace.active != 0 {
        return Err("Two-second replay did not expire the short brace.".into());
    }
    println!("PASS captured save replay: genuine guarded seven-HP hit, then normal timer expiry before a delayed renderer observation; inputs unchanged");
    Ok(())
}
