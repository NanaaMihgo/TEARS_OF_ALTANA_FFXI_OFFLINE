//! Masters that call their pets, in play (`crate::monster_pets`,
//! `authority::monster_pet_actions`): a Detector of Ve'Lugannon Palace and
//! its Caretaker, and Ark Angel GK and his Wyvern in La'Loff Amphitheater's
//! battlefield.
use super::*;
use crate::area::{Actor, Binding, Definition, Role};
use glam::Vec3Swizzles;

const VELUGANNON: u16 = 177;

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}

/// A host of `zone` on one flat floor round `home` holding `actors`, a
/// level-24 San d'Oria Warrior beside `home`.
fn host(zone: u16, scene: u64, home: Vec3, actors: Vec<Actor>) -> Authority {
    let area = std::sync::Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: zone,
                entity_slot: 6720 + u32::from(zone),
                entity_source: 91,
                area_source: 97,
            },
            actors,
            home + Vec3::new(2., 0., 0.),
        )
        .unwrap(),
    );
    const H: f32 = 60.;
    let (x, y, z) = (home.x, home.y, home.z);
    let floor = CollisionWorld::new([
        [[x - H, y, z - H], [x + H, y, z + H], [x + H, y, z - H]],
        [[x - H, y, z - H], [x - H, y, z + H], [x + H, y, z + H]],
    ]);
    // The ordinary rules every fighting body needs, a master and its pet
    // fighting the character at once (as a Limbus sector's tests).
    let source = super::bard_actions::tests::enfeebling_fixture(50, true, false, false);
    let mut h = Authority::new_area(floor, home.xz(), scene, area)
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_attribute_content(true)
        .unwrap()
        .with_physical_content(true)
        .unwrap()
        .with_party_ability_content(true)
        .unwrap()
        .with_progression_gear_content(true)
        .unwrap()
        .with_combat_family_content(true)
        .unwrap()
        .with_bard_content(true)
        .unwrap()
        .with_ambient_content(true)
        .unwrap()
        .with_bard_tempo_content(true)
        .unwrap();
    let fresh = h.checkpoint();
    let mut cp = source.checkpoint();
    cp.area_identity = fresh.area_identity;
    cp.area_combat = fresh.area_combat;
    cp.area_motion = fresh.area_motion;
    cp.practice = None;
    cp.position = home + Vec3::new(2., 0., 0.);
    cp.motion = Default::default();
    cp.poison = Default::default();
    {
        let cp = cp.data_mut();
        cp.party_abilities
            .adopt(
                cp.career,
                cp.party_battle.physical,
                cp.tactical.abilities,
                true,
            )
            .unwrap();
    }
    cp.party_battle.set_order(crate::party_battle::Order::Hold);
    h.restore(cp).unwrap();
    h.state.wallet = h.state.wallet.prepare();
    h
}

/// Advance one tick with the character kept whole.
fn tick(h: &mut Authority) {
    let caps = crate::resources::caps(h.state.career);
    h.state.as_mut().health.hp = caps.hp;
    h.advance(1. / 60.).unwrap();
}

fn fighting(h: &Authority, id: u32) -> bool {
    h.state.round_for_actor(id).is_some_and(|r| r.active())
}

/// Win the fight against `id` under way: its last blow lands, settled as
/// the authority settles a won fight.
fn win(h: &mut Authority, id: u32) {
    let state = h.state.as_mut();
    let mut round = state.round_for_actor(id).unwrap();
    assert!(round.active());
    round.enemy_hp = 0;
    round.finish(crate::practice::Outcome::Won);
    let focus = state.practice.is_some_and(|r| r.opponent == round.opponent);
    if focus {
        state.practice = Some(round);
    }
    state.area_combat.resolve(Some(round));
    state
        .area_motion
        .resolve(state.area.as_deref(), &state.area_combat, Some(round));
    if focus {
        award_victory(state).unwrap();
    } else {
        // A body beside the focus: its win is settled as a secondary one.
        award_control_secondary(state, round).unwrap();
    }
}

fn logged(h: &Authority, line: &'static str) -> usize {
    h.state
        .battle
        .entries()
        .iter()
        .filter(|e| e.kind == crate::battle::Kind::LimitBreakEvent(line))
        .count()
}

fn detector() -> &'static crate::field_spawns::Spawn {
    crate::field_spawns::zone_spawns(VELUGANNON)
        .find(|s| s.name == "Detector")
        .unwrap()
}

/// A Detector's Caretaker joins the palace unseen beside it; 15 seconds
/// into the Detector's fight the Detector calls it, beside itself and set
/// on the character; it is called again 15 seconds after it falls, and it
/// falls with its Detector, paying nothing.
#[test]
fn a_detector_calls_its_caretaker_and_it_goes_with_it() {
    let d = detector();
    let caretaker = d.id + 1;
    let scene = crate::warp_network::scene(VELUGANNON).unwrap();
    let mut h = host(
        VELUGANNON,
        scene,
        d.home,
        vec![Actor {
            id: d.id,
            source_row: d.source_row,
            name: d.name.clone(),
            role: Role::Hostile,
            home: d.home,
            radius: d.radius,
            height: d.height,
        }],
    );
    // Nothing fights: the Caretaker joins unseen.
    tick(&mut h);
    assert!(h.state.quest_spawn_present(caretaker));
    assert!(!h.state.npc_visible(caretaker));
    assert!(!h.state.monster_pets.up(caretaker));
    // The Detector engages: nothing is called for 15 seconds.
    assert!(send(&mut h, Command::SelectTarget(Some(d.id))));
    assert!(send(&mut h, Command::Engage));
    tick(&mut h);
    assert!(fighting(&h, d.id));
    for _ in 0..15 * 60 - 3 {
        tick(&mut h);
        assert!(!h.state.monster_pets.up(caretaker));
    }
    for _ in 0..4 {
        tick(&mut h);
    }
    assert!(h.state.monster_pets.up(caretaker));
    assert!(h.state.npc_visible(caretaker));
    assert!(fighting(&h, caretaker));
    let (at, by) = (
        h.state.area_actor_position(caretaker),
        h.state.area_actor_position(d.id),
    );
    assert!(at.xz().distance(by.xz()) <= 5., "{at} {by}");
    assert_eq!(logged(&h, "A foe calls its pet!"), 1);
    // Carried off in the middle of the fight (a defeat, a Warp): the
    // Caretaker stays behind, where an ordinary departure refuses.
    let mut away = h.clone();
    assert!(away.dismiss_quest_spawns().is_err());
    away.abandon_quest_spawns().unwrap();
    assert!(!away.state.quest_spawn_present(caretaker));
    assert!(away.state.quest_base.is_none());
    assert!(!fighting(&away, caretaker));
    // It falls: called again once 15 seconds pass and its body is back.
    win(&mut h, caretaker);
    tick(&mut h);
    assert!(!h.state.monster_pets.up(caretaker));
    let mut again = false;
    for _ in 0..crate::area_combat::respawn_ticks(caretaker) + 16 * 60 {
        tick(&mut h);
        if h.state.monster_pets.up(caretaker) {
            again = true;
            break;
        }
    }
    assert!(again, "called again");
    assert!(fighting(&h, caretaker));
    // The Detector falls: its Caretaker's fight ends fallen with it, paying
    // nothing.
    let wins = h.state.progression.wins;
    win(&mut h, d.id);
    assert!(fighting(&h, caretaker));
    tick(&mut h);
    assert!(!fighting(&h, caretaker));
    assert!(!h.state.monster_pets.up(caretaker));
    assert_eq!(logged(&h, "A pet falls with its master!"), 1);
    assert_eq!(h.state.progression.wins, wins + 1);
    assert!(!h.state.npc_visible(caretaker));
    // A save sends it away; it joins again once nothing fights (the
    // finished fights settled).
    h.dismiss_quest_spawns().unwrap();
    assert!(!h.state.quest_spawn_present(caretaker));
    let mut back = false;
    for _ in 0..10 * 60 {
        tick(&mut h);
        if h.state.quest_spawn_present(caretaker) {
            back = true;
            break;
        }
    }
    assert!(back, "joins again");
    assert!(!h.state.npc_visible(caretaker));
}

/// A Detector that stands out of its fight ends its call: its Caretaker
/// leaves at once (LandSandBoat despawns it as the Detector disengages).
#[test]
fn a_detector_out_of_its_fight_sends_its_caretaker_away() {
    let d = detector();
    let caretaker = d.id + 1;
    let scene = crate::warp_network::scene(VELUGANNON).unwrap();
    let mut h = host(
        VELUGANNON,
        scene,
        d.home,
        vec![Actor {
            id: d.id,
            source_row: d.source_row,
            name: d.name.clone(),
            role: Role::Hostile,
            home: d.home,
            radius: d.radius,
            height: d.height,
        }],
    );
    tick(&mut h);
    assert!(send(&mut h, Command::SelectTarget(Some(d.id))));
    assert!(send(&mut h, Command::Engage));
    for _ in 0..16 * 60 {
        tick(&mut h);
    }
    assert!(h.state.monster_pets.up(caretaker));
    // The Detector's fight is stopped (it stands, out of its fight).
    let state = h.state.as_mut();
    let mut round = state.round_for_actor(d.id).unwrap();
    round.finish(crate::practice::Outcome::Stopped);
    if state.practice.is_some_and(|r| r.opponent == round.opponent) {
        state.practice = Some(round);
    } else {
        store_control_round(state, round).unwrap();
    }
    state.area_combat.resolve(Some(round));
    state
        .area_motion
        .resolve(state.area.as_deref(), &state.area_combat, Some(round));
    // Answered before aggression could set the Detector on the character
    // again.
    super::monster_pet_actions::tick(state).unwrap();
    assert!(!h.state.monster_pets.up(caretaker));
    assert!(!fighting(&h, caretaker));
    assert!(!h.state.npc_visible(caretaker));
    assert_eq!(logged(&h, "A pet leaves with its master."), 1);
}

/// Ark Angel GK calls his Wyvern as he engages in the open battlefield,
/// and again a minute after it falls; it fights on after his fall, and
/// once the battlefield closes it leaves at once.
#[test]
fn ark_angel_gk_calls_his_wyvern_while_the_battlefield_is_open() {
    let zone = crate::zilart_zones::LALOFF_AMPHITHEATER.area;
    let foes = crate::zilart_zones::battlefield_foes(zone);
    let gk = foes.iter().find(|f| f.name == "Ark Angel GK").unwrap();
    let wyvern = gk.id + 3;
    let scene = crate::zilart_zones::LALOFF_AMPHITHEATER.scene;
    let home = foes[0].home;
    let actors = foes
        .iter()
        .map(|f| Actor {
            id: f.id,
            source_row: f.row,
            name: f.name.into(),
            role: Role::Hostile,
            home: Vec3::new(f.home.x, home.y, f.home.z),
            radius: 0.4,
            height: 1.9,
        })
        .collect();
    let mut h = host(zone, scene, home, actors);
    let index = crate::battlefield::ZILART
        .iter()
        .position(|b| b.arena == Some(zone))
        .unwrap();
    let state = h.state.as_mut();
    state.zilart_available = true;
    assert!(state.battlefields.enter(index));
    tick(&mut h);
    assert!(h.state.quest_spawn_present(wyvern));
    // MR's Tiger joined too.
    assert!(h.state.quest_spawn_present(0x010b_4007));
    assert!(!h.state.npc_visible(wyvern));
    // GK engages: his Wyvern comes at once.
    let state = h.state.as_mut();
    state.move_battlefield_player(gk.home + Vec3::new(2., 0., 0.), gk.home);
    assert!(super::aggro_actions::admit(state, gk.id, 0));
    tick(&mut h);
    tick(&mut h);
    assert!(h.state.monster_pets.up(wyvern));
    assert!(fighting(&h, wyvern));
    assert!(h.state.npc_visible(wyvern));
    // Not MR's Tiger: she has not engaged.
    assert!(!h.state.monster_pets.up(0x010b_4007));
    // The Wyvern falls: GK calls it again a minute after his last call.
    win(&mut h, wyvern);
    tick(&mut h);
    assert!(!h.state.monster_pets.up(wyvern));
    let mut waited = 0;
    while !h.state.monster_pets.up(wyvern) {
        tick(&mut h);
        waited += 1;
        assert!(waited < 70 * 60 + crate::area_combat::respawn_ticks(wyvern));
    }
    assert!(waited >= 58 * 60, "{waited}");
    // GK falls: his Wyvern stays, fighting on, left behind.
    assert!(fighting(&h, wyvern));
    win(&mut h, gk.id);
    tick(&mut h);
    assert!(fighting(&h, wyvern));
    assert!(h.state.monster_pets.up(wyvern));
    assert_eq!(h.state.monster_pets.orphans(), [wyvern]);
    // The battlefield closes: the Wyvern's fight ends at once, before the
    // host carries the character out (which sends the pets away).
    let state = h.state.as_mut();
    state
        .battlefields
        .resolve(crate::battlefield::Outcome::Lost);
    super::monster_pet_actions::settle_closed(state).unwrap();
    assert!(!h.state.monster_pets.up(wyvern));
    assert!(!fighting(&h, wyvern));
    assert!(h.state.monster_pets.orphans().is_empty());
    h.dismiss_quest_spawns().unwrap();
}

/// A field master of `zone` named `name` (always up: no hour window, no
/// condition) that calls a pet, and a host of its area holding it alone.
fn field_master(zone: u16, name: &str) -> (&'static crate::field_spawns::Spawn, u32, Authority) {
    let m = crate::field_spawns::zone_spawns(zone)
        .find(|s| {
            s.name == name
                && s.window.is_none()
                && s.condition == crate::field_spawns::Condition::Always
                && crate::monster_pets::call_of(s.id).is_some()
        })
        .unwrap();
    let (pet, _) = crate::monster_pets::pets_of(m.id).next().unwrap();
    let scene = crate::warp_network::scene(zone).unwrap();
    let h = host(
        zone,
        scene,
        m.home,
        vec![Actor {
            id: m.id,
            source_row: m.source_row,
            name: m.name.clone(),
            role: Role::Hostile,
            home: m.home,
            radius: m.radius,
            height: m.height,
        }],
    );
    (m, pet, h)
}

/// A field beastmaster (a Goblin Shepherd of Cape Teriggan) calls its
/// Goblin's Rabbit as it engages, beside itself and set on the character,
/// and again 70 seconds after its last call once the rabbit falls; the
/// rabbit fights on after its master's fall, left behind.
#[test]
fn a_field_beastmaster_calls_its_pet() {
    let (m, pet, mut h) = field_master(113, "Goblin Shepherd");
    let s = crate::quest_spawns::spawn(pet).unwrap();
    assert_eq!((s.name.as_str(), s.troop), ("Goblin's Rabbit", true));
    tick(&mut h);
    assert!(h.state.quest_spawn_present(pet));
    assert!(!h.state.npc_visible(pet));
    assert!(send(&mut h, Command::SelectTarget(Some(m.id))));
    assert!(send(&mut h, Command::Engage));
    tick(&mut h);
    tick(&mut h);
    assert!(fighting(&h, m.id));
    assert!(h.state.monster_pets.up(pet));
    assert!(fighting(&h, pet));
    assert!(h.state.npc_visible(pet));
    let (at, by) = (
        h.state.area_actor_position(pet),
        h.state.area_actor_position(m.id),
    );
    assert!(at.xz().distance(by.xz()) <= 5., "{at} {by}");
    assert_eq!(logged(&h, "A foe calls its pet!"), 1);
    // It falls: called again 70 seconds after the last call.
    win(&mut h, pet);
    tick(&mut h);
    assert!(!h.state.monster_pets.up(pet));
    let mut waited = 0;
    while !h.state.monster_pets.up(pet) {
        tick(&mut h);
        waited += 1;
        assert!(waited < 72 * 60 + crate::area_combat::respawn_ticks(pet));
    }
    assert!(waited >= 68 * 60, "{waited}");
    assert!(fighting(&h, pet));
    // The master falls: its rabbit fights on, left behind.
    win(&mut h, m.id);
    tick(&mut h);
    assert!(fighting(&h, pet));
    assert_eq!(h.state.monster_pets.orphans(), [pet]);
    win(&mut h, pet);
    tick(&mut h);
    h.dismiss_quest_spawns().unwrap();
}

/// A field summoner (a Yagudo Mendicant of Giddeus) calls its elemental as
/// it engages; at the summoner's fall the elemental falls with it, paying
/// nothing.
#[test]
fn a_field_summoners_pet_falls_with_it() {
    let (m, pet, mut h) = field_master(145, "Yagudo Mendicant");
    assert_eq!(
        crate::quest_spawns::spawn(pet).unwrap().name,
        "Yagudo's Elemental"
    );
    assert_eq!(
        crate::monster_pets::fate_of(pet),
        Some(crate::monster_pets::Fate::Falls)
    );
    tick(&mut h);
    assert!(send(&mut h, Command::SelectTarget(Some(m.id))));
    assert!(send(&mut h, Command::Engage));
    tick(&mut h);
    tick(&mut h);
    assert!(h.state.monster_pets.up(pet));
    assert!(fighting(&h, pet));
    let wins = h.state.progression.wins;
    win(&mut h, m.id);
    assert!(fighting(&h, pet));
    tick(&mut h);
    assert!(!fighting(&h, pet));
    assert!(!h.state.monster_pets.up(pet));
    assert!(!h.state.npc_visible(pet));
    assert_eq!(logged(&h, "A pet falls with its master!"), 1);
    assert_eq!(h.state.progression.wins, wins + 1);
    h.dismiss_quest_spawns().unwrap();
}

/// A field dragoon (a Kindred Dragoon of Dynamis - Xarcabard) calls its
/// wyvern once a fight, only once its HP is at half or below.
#[test]
fn a_field_dragoon_calls_its_wyvern_at_half_its_hp() {
    let (m, pet, mut h) = field_master(135, "Kindred Dragoon");
    tick(&mut h);
    assert!(send(&mut h, Command::SelectTarget(Some(m.id))));
    assert!(send(&mut h, Command::Engage));
    for _ in 0..5 * 60 {
        tick(&mut h);
    }
    assert!(fighting(&h, m.id));
    assert!(!h.state.monster_pets.up(pet));
    // Its HP down to half: the wyvern comes.
    let state = h.state.as_mut();
    let mut round = state.round_for_actor(m.id).unwrap();
    round.enemy_hp = round.max_hp() / 2;
    if state.practice.is_some_and(|r| r.opponent == round.opponent) {
        state.practice = Some(round);
    } else {
        store_control_round(state, round).unwrap();
    }
    tick(&mut h);
    assert!(h.state.monster_pets.up(pet));
    assert!(fighting(&h, pet));
    // Once a fight: not again after it falls.
    win(&mut h, pet);
    tick(&mut h);
    for _ in 0..crate::area_combat::respawn_ticks(pet) + 120 * 60 {
        tick(&mut h);
        if !fighting(&h, m.id) {
            break;
        }
        assert!(!h.state.monster_pets.up(pet));
    }
}

/// Head Wind's Shikaree X calls her Rabbit (an opponent of the battlefield,
/// hidden until then) as she engages; once it falls she calls it again 15
/// seconds after her last call, woken afresh; its falls record nothing, and
/// the battlefield lost sends it away.
#[test]
fn shikaree_x_calls_her_rabbit_again_in_head_wind() {
    let foes = crate::promathia_zones::HEAD_WIND_FOES;
    let (x, rabbit) = (foes[2], foes[4]);
    let zone = crate::promathia_zones::BONEYARD_GULLY;
    let home = x.home;
    let actors = foes
        .iter()
        .map(|f| Actor {
            id: f.id,
            source_row: f.row,
            name: f.name.into(),
            role: Role::Hostile,
            home: Vec3::new(f.home.x, home.y, f.home.z),
            radius: 0.4,
            height: 1.5,
        })
        .collect();
    let mut h = host(zone.area, zone.scene, home, actors);
    let state = h.state.as_mut();
    state.cop_available = true;
    assert!(state
        .cop_battlefields
        .enter(crate::cop_missions::HEAD_WIND_BATTLEFIELD));
    tick(&mut h);
    assert!(h.state.npc_visible(x.id));
    assert!(!h.state.npc_visible(rabbit.id));
    // The character stands within both X's and her Rabbit's home ranges
    // (the battlefield stages the Rabbit 25 m from her).
    let between = (x.home + rabbit.home) / 2.;
    let state = h.state.as_mut();
    state.player.position = Vec3::new(between.x, home.y, between.z);
    assert!(super::aggro_actions::admit(state, x.id, 0));
    tick(&mut h);
    tick(&mut h);
    assert!(h.state.monster_pets.up(rabbit.id));
    assert!(h.state.npc_visible(rabbit.id));
    assert!(fighting(&h, rabbit.id));
    let record = h.state.cop_battlefields.encode().unwrap()[13];
    win(&mut h, rabbit.id);
    tick(&mut h);
    assert!(!h.state.monster_pets.up(rabbit.id));
    assert!(!h.state.npc_visible(rabbit.id));
    assert_eq!(h.state.cop_battlefields.encode().unwrap()[13], record);
    let mut waited = 0;
    while !h.state.monster_pets.up(rabbit.id) {
        tick(&mut h);
        waited += 1;
        assert!(waited < 16 * 60, "called again");
    }
    assert!(waited >= 14 * 60, "{waited}");
    assert!(fighting(&h, rabbit.id) && h.state.npc_visible(rabbit.id));
    assert_eq!(logged(&h, "A foe calls its pet!"), 2);
    // The battlefield is lost: the Rabbit leaves at once.
    let state = h.state.as_mut();
    state
        .cop_battlefields
        .resolve(crate::battlefield::Outcome::Lost);
    super::monster_pet_actions::settle_closed(state).unwrap();
    assert!(!h.state.monster_pets.up(rabbit.id));
    assert!(!fighting(&h, rabbit.id));
    assert!(!h.state.npc_visible(rabbit.id));
}

/// Kirin calls a god three minutes into his fight (Genbu first, table
/// order); at his fall every god he called falls with him, paying nothing.
/// (The rule's later calls are timed in `monster_pets`'s own tests.)
#[test]
fn kirin_calls_a_god_three_minutes_into_his_fight() {
    const SHRINE: u16 = 178;
    let k = crate::quest_spawns::spawn(0x010b_216e).unwrap();
    assert_eq!(k.name, "Kirin");
    let scene = crate::warp_network::scene(SHRINE).unwrap();
    let mut h = host(
        SHRINE,
        scene,
        k.at,
        vec![Actor {
            id: k.id,
            source_row: k.id & 0xfff,
            name: k.name.clone(),
            role: Role::Hostile,
            home: k.at,
            radius: 0.5,
            height: 2.,
        }],
    );
    tick(&mut h);
    for god in k.id + 1..=k.id + 4 {
        assert!(h.state.quest_spawn_present(god));
        assert!(!h.state.npc_visible(god));
    }
    // His ??? calls him with the four seals (`crate::sky`); he engages the
    // character, his fight counted as begun almost three minutes ago (a
    // level-24 Warrior would not hold out that long).
    let altar = crate::sky::ALTARS[7].id;
    let state = h.state.as_mut();
    assert_eq!(
        state.sky.examine(SHRINE, altar, |_| 1, 0, 0),
        crate::sky::Examined::Calls(&crate::sky::ALTARS[7])
    );
    assert!(super::aggro_actions::admit(state, k.id, 0));
    let now = state.clock.ticks();
    assert!(state.monster_pets.fights(k.id, now - (180 * 60 - 3)));
    tick(&mut h);
    assert!(fighting(&h, k.id));
    assert!(!h.state.monster_pets.up(k.id + 1));
    for _ in 0..3 {
        tick(&mut h);
    }
    assert!(h.state.monster_pets.up(k.id + 1), "Genbu");
    assert!(h.state.npc_visible(k.id + 1) && fighting(&h, k.id + 1));
    assert!(!h.state.monster_pets.up(k.id + 2));
    win(&mut h, k.id);
    tick(&mut h);
    for god in k.id + 1..=k.id + 4 {
        assert!(!h.state.monster_pets.up(god));
        assert!(!fighting(&h, god));
    }
    assert_eq!(logged(&h, "A pet falls with its master!"), 1);
    h.dismiss_quest_spawns().unwrap();
}

/// A host of the zone of staged hostile `h` (an opponent the engine stages
/// itself) holding it alone, on a flat floor round its home.
fn staged_master(scene: u64, h: &crate::zilart_zones::Hostile) -> Authority {
    let zone = ((h.id >> 12) & 0xfff) as u16;
    host(
        zone,
        scene,
        h.home,
        vec![Actor {
            id: h.id,
            source_row: h.row,
            name: h.name.into(),
            role: Role::Hostile,
            home: h.home,
            radius: 0.4,
            height: 1.5,
        }],
    )
}

/// Den of Rancor's staged Tonberry Beleaguerer (a summoner) calls its
/// Tonberry's Elemental as it engages, beside itself; the elemental falls
/// with it, paying nothing.
#[test]
fn a_staged_summoner_calls_its_elemental_and_it_falls_with_it() {
    let m = crate::zilart_zones::RANCOR_HOSTILES[3];
    assert_eq!(m.name, "Tonberry Beleaguerer");
    let pet = m.id + 1;
    let mut h = staged_master(crate::zilart_zones::RANCOR.scene, &m);
    tick(&mut h);
    assert!(h.state.quest_spawn_present(pet));
    assert!(!h.state.npc_visible(pet));
    assert!(send(&mut h, Command::SelectTarget(Some(m.id))));
    assert!(send(&mut h, Command::Engage));
    tick(&mut h);
    tick(&mut h);
    assert!(fighting(&h, m.id));
    assert!(h.state.monster_pets.up(pet));
    assert!(fighting(&h, pet));
    assert!(h.state.npc_visible(pet));
    let (at, by) = (
        h.state.area_actor_position(pet),
        h.state.area_actor_position(m.id),
    );
    assert!(at.xz().distance(by.xz()) <= 5., "{at} {by}");
    win(&mut h, m.id);
    tick(&mut h);
    assert!(!fighting(&h, pet));
    assert!(!h.state.monster_pets.up(pet));
    assert_eq!(logged(&h, "A pet falls with its master!"), 1);
    h.dismiss_quest_spawns().unwrap();
}

/// Newton Movalpolos's staged Goblin Foreman (a beastmaster) calls its
/// Goblin's Bat as it engages; the bat fights on after its master falls.
#[test]
fn a_staged_beastmasters_pet_fights_on() {
    let m = crate::promathia_zones::NEWTON_HOSTILES[1];
    assert_eq!(m.name, "Goblin Foreman");
    let pet = m.id + 1;
    let mut h = staged_master(crate::promathia_zones::NEWTON_MOVALPOLOS.scene, &m);
    tick(&mut h);
    assert!(h.state.quest_spawn_present(pet));
    assert!(send(&mut h, Command::SelectTarget(Some(m.id))));
    assert!(send(&mut h, Command::Engage));
    tick(&mut h);
    tick(&mut h);
    assert!(h.state.monster_pets.up(pet));
    assert!(fighting(&h, pet));
    win(&mut h, m.id);
    tick(&mut h);
    assert!(fighting(&h, pet));
    assert_eq!(h.state.monster_pets.orphans(), [pet]);
    win(&mut h, pet);
    tick(&mut h);
    h.dismiss_quest_spawns().unwrap();
}

/// Calm Before the Storm's summoner Cryptonberry Assassin calls its
/// elemental in the open battlefield; once the battlefield is lost, the
/// elemental's fight ends at once, paying nothing.
#[test]
fn a_cryptonberry_assassins_elemental_leaves_with_its_battlefield() {
    let foes = crate::promathia_zones::CRYPTONBERRY_FOES;
    let m = foes[3];
    let pet = m.id + 1;
    let zone = crate::promathia_zones::CARPENTERS_LANDING.area;
    let home = m.home;
    let actors = foes
        .iter()
        .map(|f| Actor {
            id: f.id,
            source_row: f.row,
            name: f.name.into(),
            role: Role::Hostile,
            home: Vec3::new(f.home.x, home.y, f.home.z),
            radius: 0.4,
            height: 1.5,
        })
        .collect();
    let mut h = host(
        zone,
        crate::promathia_zones::CARPENTERS_LANDING.scene,
        home,
        actors,
    );
    let state = h.state.as_mut();
    state.cop_available = true;
    assert!(state
        .cop_battlefields
        .enter(crate::cop_missions::CRYPTONBERRY_BATTLEFIELD));
    tick(&mut h);
    assert!(h.state.quest_spawn_present(pet));
    assert!(h.state.npc_visible(m.id));
    let state = h.state.as_mut();
    assert!(super::aggro_actions::admit(state, m.id, 0));
    tick(&mut h);
    tick(&mut h);
    assert!(h.state.monster_pets.up(pet));
    assert!(fighting(&h, pet));
    // The battlefield is lost: the elemental leaves at once.
    let state = h.state.as_mut();
    state
        .cop_battlefields
        .resolve(crate::battlefield::Outcome::Lost);
    super::monster_pet_actions::settle_closed(state).unwrap();
    assert!(!h.state.monster_pets.up(pet));
    assert!(!fighting(&h, pet));
    h.dismiss_quest_spawns().unwrap();
}

/// Jailer of Love's 27 minions join Al'Taieu unseen beside him; 150
/// seconds into his fight a wave of three Qn'xzomit stands beside him, set
/// on the character, and 150 seconds later three Qn'hpemde, whether or not
/// the first stand. Once his eight waves are made, his Ru'phuabo follow 300
/// seconds after the last: three while none stand, three more while three
/// stand, none while six do. At his fall every minion standing falls with
/// him, paying nothing.
#[test]
fn jailer_of_love_calls_his_minions_in_waves() {
    let jol = crate::sea::JAILER_OF_LOVE;
    let j = crate::quest_spawns::spawn(jol).unwrap();
    assert_eq!(j.name, "Jailer of Love");
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == crate::sea::AL_TAIEU)
        .unwrap()
        .scene;
    let mut h = host(
        crate::sea::AL_TAIEU,
        scene,
        j.at,
        vec![Actor {
            id: jol,
            source_row: jol & 0xfff,
            name: j.name.clone(),
            role: Role::Hostile,
            home: j.at,
            radius: 0.5,
            height: 2.,
        }],
    );
    tick(&mut h);
    let minions = jol + 1..=jol + 27;
    for p in minions.clone() {
        assert!(h.state.quest_spawn_present(p), "{p:#010x}");
        assert!(!h.state.npc_visible(p));
        assert!(!h.state.monster_pets.up(p));
    }
    // His ??? calls him with the three Virtues (`crate::sea`); he engages
    // the character, his fight counted as begun almost 150 seconds ago.
    let state = h.state.as_mut();
    assert!(matches!(
        state
            .sea
            .examine(crate::sea::AL_TAIEU, crate::sea::ALTARS[6].id, |_| 1, 0),
        crate::sea::Examined::Calls { .. }
    ));
    assert!(super::aggro_actions::admit(state, jol, 0));
    let now = state.clock.ticks();
    assert!(state.monster_pets.fights(jol, now));
    state.monster_pets.rewind(jol, 150 * 60 - 3);
    tick(&mut h);
    assert!(fighting(&h, jol));
    assert!(minions.clone().all(|p| !h.state.monster_pets.up(p)));
    for _ in 0..3 {
        tick(&mut h);
    }
    // The first wave: Qn'xzomit +10 to +12, beside him and set on the
    // character, each at its own spot.
    let first = [jol + 10, jol + 11, jol + 12];
    let by = h.state.area_actor_position(jol);
    let mut spots: Vec<Vec3> = Vec::new();
    for p in first {
        assert!(h.state.monster_pets.up(p), "{p:#010x}");
        assert!(h.state.npc_visible(p) && fighting(&h, p));
        let at = h.state.area_actor_position(p);
        assert!(at.xz().distance(by.xz()) <= 5., "{at} {by}");
        assert!(spots.iter().all(|s| s.distance(at) > 0.5), "{at}");
        spots.push(at);
    }
    let up = |h: &Authority| {
        (jol + 1..=jol + 27)
            .filter(|p| h.state.monster_pets.up(*p))
            .count()
    };
    assert_eq!(up(&h), 3);
    assert_eq!(logged(&h, "A foe calls its pets!"), 1);
    // One falls; the next wave comes 150 seconds after the first all the
    // same: Qn'hpemde +19 to +21.
    win(&mut h, first[0]);
    tick(&mut h);
    assert!(!h.state.monster_pets.up(first[0]));
    h.state.as_mut().monster_pets.rewind(jol, 150 * 60);
    tick(&mut h);
    for p in [jol + 19, jol + 20, jol + 21] {
        assert!(h.state.monster_pets.up(p), "{p:#010x}");
    }
    assert_eq!(up(&h), 5);
    // His six other waves made (counted here without standing them), the
    // Ru'phuabo follow 300 seconds after the last: three while none stand.
    let state = h.state.as_mut();
    let now = state.clock.ticks();
    for _ in 0..6 {
        assert!(state.monster_pets.count(jol, now));
    }
    assert!(!state.monster_pets.due(jol, now + 3600 * 60));
    tick(&mut h);
    let phuabo = |h: &Authority| {
        (jol + 1..=jol + 9)
            .filter(|p| h.state.monster_pets.up(*p))
            .collect::<Vec<_>>()
    };
    assert!(phuabo(&h).is_empty());
    h.state.as_mut().monster_pets.rewind(jol, 300 * 60);
    tick(&mut h);
    assert_eq!(phuabo(&h), [jol + 1, jol + 2, jol + 3]);
    // Three stand: three more 150 seconds later; six stand: none.
    h.state.as_mut().monster_pets.rewind(jol, 150 * 60);
    tick(&mut h);
    assert_eq!(phuabo(&h), (jol + 1..=jol + 6).collect::<Vec<_>>());
    h.state.as_mut().monster_pets.rewind(jol, 150 * 60);
    tick(&mut h);
    assert_eq!(phuabo(&h).len(), 6);
    assert_eq!(up(&h), 11);
    // His fall: every minion standing falls with him, paying nothing.
    let wins = h.state.progression.wins;
    win(&mut h, jol);
    tick(&mut h);
    for p in minions {
        assert!(!h.state.monster_pets.up(p), "{p:#010x}");
        assert!(!fighting(&h, p));
    }
    assert_eq!(h.state.progression.wins, wins + 1);
    h.dismiss_quest_spawns().unwrap();
}
