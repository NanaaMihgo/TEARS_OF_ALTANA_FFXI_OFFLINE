use super::*;
use crate::{
    battle_group::{self, room},
    jobs::{Career, Job},
    poison::Poison,
};

fn navigators(
    world: std::sync::Arc<CollisionWorld>,
    area: &Definition,
) -> BTreeMap<u32, Navigator> {
    area.actors()
        .iter()
        .map(|a| (a.id, Navigator::new(world.clone(), a.home, vec![])))
        .collect()
}

fn start() -> (Definition, Population, Motion, Round, battle_group::Group) {
    let area = room::fixture_area();
    let population = Population::new(&area);
    let career =
        Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
            .unwrap();
    let formation = battle_group::builtin().unwrap().current(17).unwrap();
    let primary = Round::for_career(
        Opponent::Area(formation.members[0]),
        crate::resources::caps(career).hp,
        career,
    )
    .unwrap();
    let group = battle_group::Group::begin(formation, primary, career).unwrap();
    let mut motion = Motion::from_population(&area, &population, None);
    motion.admit_room(formation, &area).unwrap();
    motion.resolve_participants(Some(&area), &population, &group.rounds(Some(primary)));
    (area, population, motion, primary, group)
}

#[test]
fn saintly_room_promotion_keeps_legal_position_and_legacy_revision_exact() {
    let (area, mut population, mut motion, mut primary, mut group) = start();
    let mut poison = Poison::default();
    for _ in 0..2 {
        primary.enemy_hp = 0;
        primary.finish(Outcome::Won);
        population.resolve(Some(primary));
        motion.resolve_participants(Some(&area), &population, &group.rounds(Some(primary)));
        assert!(group.advance_target(&mut primary, &mut poison));
    }
    assert_eq!(primary.opponent.npc_id(), 0x01092009);
    let player = Vec3::new(-141., -56., -204.);
    assert!(group.contains_position(&area, primary.opponent.npc_id(), player));
    assert!(group.contains_segment(
        &area,
        primary.opponent.npc_id(),
        player,
        player + Vec3::X * 0.05
    ));
    let legacy_row = "formation 17 1 windurst.saintly.invitation 146 294e4a17fa8580c9 0x01092241 54000 room pack=nations 0x01092007 0x01092008 0x01092009 0x0109200a";
    let legacy_catalog =
        battle_group::Catalog::parse(&format!("FFXI_FORMATIONS 12\n{legacy_row}\n")).unwrap();
    let legacy = legacy_catalog.current(17).unwrap();
    assert_eq!(legacy.room_policy, 0);
    assert_eq!(
        battle_group::builtin()
            .unwrap()
            .resolve(legacy.reference)
            .unwrap()
            .reference,
        legacy.reference
    );
    let legacy_group = battle_group::Group::begin(
        legacy,
        primary,
        crate::jobs::Career::start_campaign_encounters(
            Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap(),
    )
    .unwrap();
    // The fight reaches through the whole arena, not its home's 16 yalms.
    assert!(legacy_group.contains_position(&area, primary.opponent.npc_id(), player));
    assert_eq!(
        legacy_group.movement_radius(primary.opponent.npc_id(), area.binding().scene),
        16.
    );
    motion
        .validate_scene_group(
            &area,
            &population,
            &group.rounds(Some(primary)),
            &room::fixture_world(),
            player,
            group,
        )
        .unwrap();
    let bytes = motion.encode();
    assert_eq!(&bytes[..4], b"AMO2");
    assert_eq!(Motion::decode(&bytes).unwrap(), motion);
}

#[test]
fn saintly_terminal_room_survives_group_retirement_and_rebuilt_return_navigation() {
    for outcome in [Outcome::Stopped, Outcome::Won] {
        let (area, mut population, mut motion, mut primary, mut group) = start();
        let id = 0x01092009;
        let index = motion.poses[..motion.count]
            .iter()
            .position(|p| p.id == id)
            .unwrap();
        motion.poses[index].position = Vec3::new(-141., -56., -204.);
        assert!(
            motion.poses[index]
                .position
                .xz()
                .distance(area.actor(id).unwrap().home.xz())
                > 16.
        );
        let mut ended = group.rounds(Some(primary));
        for round in ended.iter_mut().flatten() {
            if outcome == Outcome::Won {
                round.enemy_hp = 0;
            }
            round.finish(outcome);
            population.resolve(Some(*round));
        }
        primary = ended[0].unwrap();
        for round in ended[1..].iter().flatten() {
            group.update_enemy(*round);
        }
        motion.resolve_participants(Some(&area), &population, &ended);
        assert!(!group.advance_target(&mut primary, &mut Poison::default()));
        assert!(!group.active());
        assert_eq!(motion.pose(id).unwrap().room_policy, room::SAINTLY);
        let world = std::sync::Arc::new(room::fixture_world());
        let player = area.spawn().unwrap();
        let mut round = Some(primary);
        let mut resumed = Motion::decode(&motion.encode()).unwrap();
        let mut resumed_population = Population::decode(&population.encode()).unwrap();
        let mut resumed_round = round;
        motion
            .validate_scene_group(&area, &population, &[round], &world, player, group)
            .unwrap();
        let mut nav = navigators(world.clone(), &area);
        let mut fresh_nav = navigators(world.clone(), &area);
        for tick in 0..700 {
            population.tick_with_motion(&mut round, Some(&area), player, Some(&motion));
            resumed_population.tick_with_motion(
                &mut resumed_round,
                Some(&area),
                player,
                Some(&resumed),
            );
            motion.tick(&area, &population, round, &world, player, &mut nav);
            resumed.tick(
                &area,
                &resumed_population,
                resumed_round,
                &world,
                player,
                &mut fresh_nav,
            );
            assert_eq!(resumed, motion, "return parity tick {tick}");
            assert_eq!(resumed_population, population);
            motion
                .validate_scene_group(&area, &population, &[round], &world, player, group)
                .unwrap();
        }
        assert!(population.available(id));
        assert!(motion.at_home(area.actor(id).unwrap()));
        assert_eq!(motion.pose(id).unwrap().room_policy, 0);
        assert_eq!(&motion.encode()[..4], b"AMO1");
    }
}

#[test]
fn saintly_codec_rejects_forged_domains_and_preserves_ordinary_bytes() {
    let (area, population, motion, primary, group) = start();
    let legacy = Motion::from_population(&area, &population, None);
    let bytes = legacy.encode();
    assert_eq!(&bytes[..4], b"AMO1");
    assert_eq!(
        u64::from_le_bytes(bytes[8..16].try_into().unwrap()),
        identity()
    );
    assert_eq!(Motion::decode(&bytes).unwrap().encode(), bytes);
    let mut bad = motion.encode();
    let i = motion.poses[..motion.count]
        .iter()
        .position(|p| p.room_policy != 0)
        .unwrap();
    bad[16 + i * 32 + 28..16 + i * 32 + 32].copy_from_slice(&2u32.to_le_bytes());
    assert!(Motion::decode(&bad).is_err());
    let mut wrong = motion;
    wrong.poses[i].phase = Phase::Ready;
    assert!(Motion::decode(&wrong.encode()).is_err());
    let mut missing = motion;
    missing.poses[i].room_policy = 0;
    assert!(missing
        .validate_scene_group(
            &area,
            &population,
            &group.rounds(Some(primary)),
            &room::fixture_world(),
            area.spawn().unwrap(),
            group
        )
        .is_err());
    let mut escaped = motion;
    escaped.poses[i].position = area.spawn().unwrap();
    assert!(escaped
        .validate_scene_group(
            &area,
            &population,
            &group.rounds(Some(primary)),
            &room::fixture_world(),
            area.spawn().unwrap() + Vec3::X * 3.,
            group
        )
        .is_err());
}

#[test]
fn saintly_pursuit_routes_around_the_room_union_gap_instead_of_stalling() {
    let (area, mut population, mut motion, mut primary, mut group) = start();
    assert!(group.switch(&mut primary, &mut Poison::default(), 0x01092009));
    let mut rounds = group.rounds(Some(primary));
    for round in rounds[1..].iter_mut().flatten() {
        round.enemy_hp = 0;
        round.finish(Outcome::Won);
        population.resolve(Some(*round));
        group.update_enemy(*round);
    }
    motion.resolve_participants(Some(&area), &population, &rounds);
    let index = motion.poses[..motion.count]
        .iter()
        .position(|p| p.id == 0x01092009)
        .unwrap();
    motion.poses[index].position = Vec3::new(-166., -56., -214.);
    let player = Vec3::new(-161., -56., -235.);
    let bounds = room::Room::load(room::SAINTLY, &area).unwrap();
    assert!(!bounds.contains_segment(motion.poses[index].position, player));
    let world = std::sync::Arc::new(room::fixture_world());
    let mut nav = navigators(world.clone(), &area);
    for tick in 0..2200 {
        let before = motion.poses[index].position;
        motion.tick_participants(&area, &population, &rounds, &world, player, &mut nav);
        let after = motion.poses[index].position;
        assert!(
            bounds.contains_segment(before, after),
            "escaped room at tick {tick}"
        );
        if after.xz().distance(player.xz()) <= STOP + 0.01 {
            return;
        }
    }
    panic!("room pursuit stalled at {:?}", motion.poses[index].position);
}
