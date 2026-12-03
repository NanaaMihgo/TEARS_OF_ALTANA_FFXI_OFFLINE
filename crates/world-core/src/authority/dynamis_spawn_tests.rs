//! Dynamis's statues, ??? and megabosses in play (`crate::dynamis_spawns`):
//! a visit's statues stand, a time extension adds its minutes, a refill
//! statue restores, a placeholder calls its notorious monster, a ??? takes
//! its pop item and calls its megaboss, whose fall wins the area; and the
//! goblins' currency exchange.
use super::dynamis_actions::{self as da, talk, up};
use super::*;
use crate::dynamis as dy;
use crate::dynamis_spawns as ds;
use crate::inventory::Item;
use crate::warp_network as wn;
use glam::{Vec2, Vec3};

/// A host in Dynamis area `zone` on a floor under every Dynamis monster and
/// ??? of the zone (engine frame), a level-70 character with the hourglass
/// beside the first ???, the hour begun and the run drawn.
fn host(zone: u16) -> Authority {
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == zone)
        .unwrap_or_else(|| panic!("zone {zone} is built"))
        .scene;
    let mut floors: Vec<Vec3> = ds::qms()
        .iter()
        .filter(|q| q.zone == zone)
        .map(ds::Qm::spot)
        .collect();
    floors.extend(
        ds::mobs()
            .iter()
            .filter(|m| m.zone == zone)
            .map(ds::Mob::spot),
    );
    let spawn = floors[0] + Vec3::new(0., 0., 1.5);
    let area = std::sync::Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene,
                area_ordinal: zone,
                entity_slot: 6720 + u32::from(zone),
                entity_source: 91,
                area_source: 92,
            },
            Vec::new(),
            spawn,
        )
        .unwrap(),
    );
    let mut triangles = Vec::new();
    for f in &floors {
        // No floor above or below the entry's.
        if f.xz().distance(spawn.xz()) < 6. && (f.y - spawn.y).abs() > 0.2 {
            continue;
        }
        let (x, y, z, d) = (f.x, f.y, f.z, 3.);
        triangles.push([[x - d, y, z - d], [x + d, y, z + d], [x + d, y, z - d]]);
        triangles.push([[x - d, y, z - d], [x - d, y, z + d], [x + d, y, z + d]]);
    }
    let mut h = Authority::new_area(
        CollisionWorld::new(triangles),
        Vec2::new(spawn.x, spawn.z),
        scene,
        area,
    )
    .unwrap();
    character(&mut h);
    let mut record = dy::Record::default();
    assert!(record.unlock() && record.take_vial() && record.take_hourglass());
    let state = h.state.as_mut();
    state.dynamis = record;
    state.dynamis_visit = Some(dy::Visit::enter(zone));
    da::tick(state);
    assert!(state.dynamis_run.is_some());
    h.settle_dynamis();
    h
}

/// A host in `zone` on a flat floor around `at` (no population).
fn area(zone: u16, at: Vec3) -> Authority {
    const H: f32 = 40.;
    let (x, y, z) = (at.x, at.y, at.z);
    let collision = CollisionWorld::new([
        [[x - H, y, z - H], [x + H, y, z + H], [x + H, y, z - H]],
        [[x - H, y, z - H], [x - H, y, z + H], [x + H, y, z + H]],
    ]);
    let scene = wn::scene(zone).unwrap();
    let definition = std::sync::Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene,
                area_ordinal: zone,
                entity_slot: 6720 + u32::from(zone),
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            at,
        )
        .unwrap(),
    );
    Authority::new_area(collision, Vec2::ZERO, scene, definition).unwrap()
}

/// A San d'Oria Warrior of level 70 in campaign play.
fn character(h: &mut Authority) {
    use crate::jobs::Career;
    let mut c = Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    for unlock in [
        Career::unlock_first_limit_break,
        Career::unlock_mountains,
        Career::unlock_crests,
        Career::unlock_clouds,
    ] {
        unlock(&mut c).unwrap();
    }
    c.award(
        crate::campaign::progression()
            .unwrap()
            .threshold(70)
            .unwrap(),
        crate::job_content::rules_for(c).unwrap(),
    )
    .unwrap();
    h.state.career = c;
}

/// Defeat monster `id` the way a won round does: its drops, then the run.
fn defeat(h: &mut Authority, id: u32) {
    let state = h.state.as_mut();
    super::field_drop_actions::defeat(state, 1, id);
    da::defeated(state, id);
    h.settle_dynamis();
}

fn logged(h: &Authority, f: impl Fn(dy::Event) -> bool) -> bool {
    h.state
        .battle
        .entries()
        .iter()
        .any(|e| matches!(e.kind, crate::battle::Kind::Dynamis(ev) if f(ev)))
}

/// Defeat field monster `id` until `item` drops (each defeat a new draw).
fn hunt(h: &mut Authority, id: u32, item: u16) {
    let wanted = Item::decode(u32::from(item)).unwrap();
    for _ in 0..4_000u32 {
        let state = h.state.as_mut();
        state.progression.wins += 1;
        state.clock.tick();
        super::field_drop_actions::defeat(state, 1, id);
        if state.inventory.count(wanted) > 0 {
            return;
        }
        state.treasure = Default::default();
    }
    panic!("{id:#010x} never dropped {item}");
}

fn standing(h: &Authority) -> Vec<u32> {
    h.state
        .dynamis_run
        .as_ref()
        .unwrap()
        .standing(h.state.clock.ticks())
        .collect()
}

/// Dynamis - San d'Oria end to end: its statues stand as the hour begins; a
/// time extension's fall gives its granule and minutes; Reapertongue
/// Gadgquok drops the Barbaric Bijou, the ??? takes it and calls Overlord's
/// Tombstone, and his fall wins the area (the Hydra Corps Command Scepter).
#[test]
fn san_doria_is_won_from_the_bijou_to_overlords_tombstone() {
    let mut h = host(185);
    let stood = standing(&h);
    // Five time extensions, six refill statues and Voidstreaker Butchnotch.
    assert_eq!(stood.len(), 12, "{stood:?}");
    for id in &stood {
        assert!(h.state.quest_spawn_present(*id), "{id}");
    }
    // A time extension: Warchief Tombstone of the first group, ten minutes.
    let te = stood
        .iter()
        .copied()
        .find(|id| ds::mob(*id).unwrap().role == ds::Role::Time(0))
        .unwrap();
    let before = h.state.dynamis_visit.unwrap().ticks;
    defeat(&mut h, te);
    assert!(!h.state.quest_spawn_present(te));
    assert!(logged(&h, |e| e == dy::Event::Granule(0)));
    assert!(logged(&h, |e| e == dy::Event::Extended { minutes: 10 }));
    assert_eq!(
        h.state.dynamis_visit.unwrap().ticks,
        before + 10 * 60 * dy::TICKS_PER_SECOND
    );
    assert_eq!(
        dy::Event::Extended { minutes: 10 }.text(),
        "Your stay in Dynamis has been extended by 10 minutes."
    );
    // The Barbaric Bijou from Reapertongue Gadgquok (a field notorious
    // monster of the area).
    let reapertongue = crate::field_spawns::zone_spawns(185)
        .find(|s| s.name == "Reapertongue Gadgquok")
        .unwrap()
        .id;
    hunt(&mut h, reapertongue, 3353);
    let q = ds::qm(185, 17_535_223).next().unwrap();
    assert!(h.state.npcs.iter().any(|n| n.id == q.id), "the ??? stands");
    assert!(talk(h.state.as_mut(), q.id));
    assert!(logged(&h, |e| e == dy::Event::Handed(3353)));
    assert!(logged(&h, |e| e == dy::Event::Called(17_534_977)));
    assert_eq!(h.state.craft_held(3353), 0);
    h.settle_dynamis();
    assert!(up(&h.state, 17_534_977));
    assert!(h.state.quest_spawn_present(17_534_977));
    let at = h
        .state
        .npcs
        .iter()
        .find(|n| n.id == 17_534_977)
        .unwrap()
        .position;
    assert!(at.xz().distance(q.spot().xz()) < 6.5);
    // While he stands the ??? answers nothing.
    assert!(talk(h.state.as_mut(), q.id));
    assert!(!h.state.dynamis.beaten(1));
    defeat(&mut h, 17_534_977);
    assert!(h.state.dynamis.beaten(1));
    assert!(logged(&h, |e| e == dy::Event::Won(1)));
    assert_eq!(
        dy::Event::Won(1).text(),
        "Obtained key item: Hydra Corps Command Scepter."
    );
    assert!(!h.state.quest_spawn_present(17_534_977));
}

/// A refill statue with a green eye restores HP, a blue one MP; another
/// member of its group stands five minutes later.
#[test]
fn a_refill_statue_restores_and_another_stands_later() {
    let mut h = host(185);
    for _ in 0..200 {
        let Some(rf) = standing(&h)
            .into_iter()
            .find(|id| matches!(ds::mob(*id).unwrap().role, ds::Role::Refill(..)))
        else {
            // Every group is waiting: five minutes on.
            for _ in 0..(ds::REFILL_RESPAWN * 60) {
                h.state.as_mut().clock.tick();
            }
            h.settle_dynamis();
            continue;
        };
        let ds::Role::Refill(_, eye) = ds::mob(rf).unwrap().role else {
            unreachable!()
        };
        // Beside the statue (its restore reaches 30 m).
        let at = h.state.npcs.iter().find(|n| n.id == rf).unwrap().position;
        h.state.as_mut().player.position = at + Vec3::new(1., 0., 0.);
        h.state.as_mut().health.hp = 1;
        defeat(&mut h, rf);
        assert!(!standing(&h).contains(&rf));
        if eye == ds::Eye::Green {
            assert_eq!(h.state.health.hp, h.state.resource_caps().hp);
            assert!(logged(&h, |e| matches!(
                e,
                dy::Event::Refilled { hp: true, .. }
            )));
            return;
        }
        assert_eq!(h.state.health.hp, 1);
    }
    panic!("no green-eyed statue stood");
}

/// A Vanguard of Dynamis - Jeuno that is a lottery placeholder calls its
/// goblin notorious monster one time in ten as it falls; the goblin stands
/// at its spot, and its fall drops the Roving Bijou in time.
#[test]
fn a_placeholder_calls_its_lottery_goblin() {
    let mut h = host(188);
    let (nm, ph) = ds::mobs()
        .iter()
        .find_map(|m| match &m.role {
            ds::Role::Lottery(phs) if m.zone == 188 => Some((m.id, phs[0])),
            _ => None,
        })
        .unwrap();
    for _ in 0..400 {
        h.state.as_mut().clock.tick();
        h.state.as_mut().progression.wins += 1;
        defeat(&mut h, ph);
        if up(&h.state, nm) {
            break;
        }
    }
    assert!(up(&h.state, nm));
    assert!(h.state.quest_spawn_present(nm));
    assert!(logged(&h, |e| e == dy::Event::Called(nm)));
    defeat(&mut h, nm);
    assert!(!up(&h.state, nm));
}

/// Every area has a megaboss its ??? calls with one pop item, which a
/// Dynamis drop list yields (so Beaucedine, Xarcabard and Tavnazia can be
/// opened).
#[test]
fn every_area_has_a_megaboss_its_qm_calls() {
    for e in dy::entries() {
        let lords: Vec<&ds::Mob> = ds::mobs()
            .iter()
            .filter(|m| m.zone == e.dynamis && m.role == ds::Role::Lord)
            .collect();
        assert!(!lords.is_empty(), "{}", e.dynamis);
        let q = ds::qms()
            .iter()
            .find(|q| q.monsters.contains(&lords[0].id))
            .unwrap();
        assert_eq!(q.items.len(), 1, "{}: a single pop item", e.dynamis);
        // Its pop item is a bag item some Dynamis drop list or a called
        // monster yields.
        assert!(
            Item::decode(u32::from(q.items[0])).is_ok(),
            "{}",
            q.items[0]
        );
        assert!(
            crate::field_drops::yields(q.items[0]),
            "{}: {}",
            e.dynamis,
            q.items[0]
        );
    }
}

/// Lootblox changes Ordelle bronzepieces (99 for a Montiont silverpiece,
/// the engine's one stack) and sells a Twincoon for five silverpieces.
#[test]
fn lootblox_exchanges_bronzepieces_and_sells_his_shop() {
    let lootblox = &dy::vendors()[0];
    let mut h = area(lootblox.zone, lootblox.position);
    character(&mut h);
    let mut record = dy::Record::default();
    assert!(record.unlock() && record.take_vial());
    h.state.as_mut().dynamis = record;
    let site = wn::site_for(lootblox.zone, lootblox.id).unwrap().clone();
    let menu = h.state.dynamis_menu(&site).unwrap();
    // The hourglass, three exchanges and seven shop rows.
    assert_eq!(menu.entries.len(), 1 + 3 + 7);
    let up = wn::Choice::Dynamis(dy::EXCHANGE_SINGLES);
    assert_eq!(
        h.state.dynamis_blocker(&site, up).as_deref(),
        Some("Requires 99 O. Bronzepiece")
    );
    assert!(h.state.as_mut().inventory.add(Item::OrdelleBronzepiece, 99));
    assert_eq!(h.state.dynamis_blocker(&site, up), None);
    assert!(super::dynamis_actions::choose(h.state.as_mut(), &site, up).unwrap());
    assert_eq!(h.state.inventory.count(Item::OrdelleBronzepiece), 0);
    assert_eq!(h.state.inventory.count(Item::MontiontSilverpiece), 1);
    // A ten-thousand piece breaks into 99 hundreds.
    assert!(h
        .state
        .as_mut()
        .inventory
        .remove(Item::MontiontSilverpiece, 1));
    assert!(h.state.as_mut().inventory.add(Item::RanperreGoldpiece, 1));
    let down = wn::Choice::Dynamis(dy::BREAK_TEN_THOUSAND);
    assert!(super::dynamis_actions::choose(h.state.as_mut(), &site, down).unwrap());
    assert_eq!(h.state.inventory.count(Item::MontiontSilverpiece), 99);
    // The shop: a Twincoon (1295) for five hundreds.
    let twincoon = wn::Choice::Dynamis(dy::SHOP);
    assert_eq!(dy::shop(lootblox.zone).next().unwrap().item, 1295);
    assert_eq!(h.state.dynamis_blocker(&site, twincoon), None);
    assert!(super::dynamis_actions::choose(h.state.as_mut(), &site, twincoon).unwrap());
    assert_eq!(h.state.inventory.count(Item::MontiontSilverpiece), 94);
    assert_eq!(h.state.craft_held(1295), 1);
    // The wire carries the rows.
    for action in dy::ACTIONS {
        let choice = wn::Choice::Dynamis(action);
        let (kind, index) = super::warp_choice_bytes(choice);
        assert_eq!(super::warp_choice_decode(kind, index), Ok(choice));
    }
}
