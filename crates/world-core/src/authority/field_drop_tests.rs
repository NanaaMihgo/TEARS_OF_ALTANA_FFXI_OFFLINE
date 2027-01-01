//! re817: field drops in the authority: a Gnole's Gnole Claw (Vunkerl
//! Inlet [S], whose Sigil the engine lacks: no crystals), a Treant's
//! Petrified Log, Signet from the gate guards of the character's own
//! nation and its crystals in West Ronfaure, the drop rate setting, the
//! treasure pool behind a full bag, Signet across a zone change, and Dances
//! with Luopans' Locus rest.
use super::*;
use crate::field_drops as fd;
use crate::inventory::Item;

fn area(zone: u16, at: glam::Vec3) -> Authority {
    area_with(zone, at, vec![])
}
fn area_with(zone: u16, at: glam::Vec3, actors: Vec<crate::area::Actor>) -> Authority {
    const H: f32 = 40.;
    let (x, y, z) = (at.x, at.y, at.z);
    let collision = CollisionWorld::new([
        [[x - H, y, z - H], [x + H, y, z + H], [x + H, y, z - H]],
        [[x - H, y, z - H], [x - H, y, z + H], [x + H, y, z + H]],
    ]);
    let scene = crate::warp_network::scene(zone).unwrap();
    let definition = std::sync::Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene,
                area_ordinal: zone,
                entity_slot: if zone >= 256 {
                    86235 + u32::from(zone)
                } else {
                    6720 + u32::from(zone)
                },
                entity_source: 91,
                area_source: 97,
            },
            actors,
            at,
        )
        .unwrap(),
    );
    let mut h = Authority::new_area(collision, glam::Vec2::ZERO, scene, definition).unwrap();
    h.state.as_mut().career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    h
}

fn spawn(zone: u16, name: &str) -> &'static crate::field_spawns::Spawn {
    crate::field_spawns::zone_spawns(zone)
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("{name}"))
}

fn drops(h: &Authority) -> Vec<fd::Event> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::FieldDrop(d) => Some(d),
            _ => None,
        })
        .collect()
}

/// The drop events after battle sequence `after`, and the last sequence.
fn since(state: &State, after: u64) -> (Vec<fd::Event>, u64) {
    let last = state.battle.entries().back().map_or(after, |e| e.sequence);
    let events = state
        .battle
        .entries()
        .iter()
        .filter(|e| e.sequence > after)
        .filter_map(|e| match e.kind {
            crate::battle::Kind::FieldDrop(d) => Some(d),
            _ => None,
        })
        .collect();
    (events, last)
}

/// `n` won fights against `id` (each a fresh roll); the items obtained.
fn kill(h: &mut Authority, id: u32, n: u32) -> Vec<Item> {
    let mut got = Vec::new();
    for _ in 0..n {
        let state = h.state.as_mut();
        state.progression.win();
        let before = state.battle.entries().back().map_or(0, |e| e.sequence);
        field_drop_actions::defeat(state, 100, id);
        for e in since(state, before).0 {
            if let fd::Event::Obtained(i) = e {
                got.push(i);
            }
        }
        // Keep the bag from filling: sell everything back.
        state.inventory = Default::default();
    }
    got
}

#[test]
fn a_gnole_drops_its_claw_and_a_treant_its_petrified_log() {
    let gnole = spawn(83, "Gnole");
    let mut h = area(83, gnole.home);
    let got = kill(&mut h, gnole.id, 3000);
    let claws = got.iter().filter(|i| **i == Item::GnoleClaw).count();
    // Very rare (1 %).
    assert!((10..60).contains(&claws), "{claws}");
    // Vunkerl Inlet [S] needs Sigil for crystals: none even under Signet.
    h.state.as_mut().conquest.bestow(u64::MAX);
    let got = kill(&mut h, gnole.id, 300);
    assert!(got.iter().all(|i| !crate::inventory::CRYSTALS.contains(i)));
    // A Treant of the same area: its Petrified Log (a tenth of a 1 % log
    // roll: 0.1 %).
    let treant = spawn(83, "Treant");
    let got = kill(&mut h, treant.id, 20_000);
    let logs = got.iter().filter(|i| **i == Item::PetrifiedLog).count();
    assert!((8..40).contains(&logs), "{logs}");
    // The battle line names the owned item.
    assert_eq!(
        fd::Event::Obtained(Item::PetrifiedLog).line(),
        "Obtained: Petrified Log."
    );
    // Outside campaign play nothing drops.
    let mut plain = area(83, gnole.home);
    plain.state.as_mut().career = Default::default();
    assert!(kill(&mut plain, gnole.id, 300).is_empty());
}

#[test]
fn signet_from_a_gate_guard_of_ones_own_nation_brings_crystals_in_ronfaure() {
    // West Ronfaure's Forest Hare: earth, a Signet region.
    let hare = spawn(100, "Forest Hare");
    let source = fd::source(hare.id).unwrap();
    assert_eq!(source.zone, 100);
    let crystal = crate::inventory::crystal(source.element).unwrap();
    let mut h = area(100, hare.home);
    assert!(kill(&mut h, hare.id, 300).iter().all(|i| *i != crystal));
    // Southern San d'Oria's Arpevion, T.K. bestows Signet on a San d'Orian;
    // Bastok's Yevgeny, I.M. (Northern San d'Oria) does not.
    let arpevion = crate::lsb_npcs::rows()
        .iter()
        .find(|r| r.name == "Arpevion, T.K.")
        .unwrap()
        .id;
    let yevgeny = crate::lsb_npcs::rows()
        .iter()
        .find(|r| r.name == "Yevgeny, I.M.")
        .unwrap()
        .id;
    assert!(field_drop_actions::talk(h.state.as_mut(), yevgeny));
    assert!(!field_drop_actions::signet(&h.state));
    assert!(field_drop_actions::talk(h.state.as_mut(), arpevion));
    assert!(field_drop_actions::signet(&h.state));
    assert!(drops(&h).contains(&fd::Event::Signet(5)));
    assert_eq!(
        fd::Event::Signet(5).line(),
        "You've received your nation's Signet! (5 hours)"
    );
    let got = kill(&mut h, hare.id, 1000);
    let n = got.iter().filter(|i| **i == crystal).count();
    assert!((480..620).contains(&n), "{n}");
    // Too weak (no EXP): no crystal.
    let state = h.state.as_mut();
    for _ in 0..200 {
        state.progression.win();
        let before = state.battle.entries().back().map_or(0, |e| e.sequence);
        field_drop_actions::defeat(state, 0, hare.id);
        assert!(!since(state, before)
            .0
            .contains(&fd::Event::Obtained(crystal)));
        state.inventory = Default::default();
    }
    // The drop rate setting doubles them (capped at certain).
    let mut fast = area(100, hare.home);
    fast.state.as_mut().conquest.bestow(u64::MAX);
    fast.set_session_rules(crate::session_rules::Rules::new(
        100, 200, 100, 100, 100, 100, 100,
    ));
    let n = kill(&mut fast, hare.id, 400)
        .iter()
        .filter(|i| **i == crystal)
        .count();
    assert!(n > 380, "{n}");
    // Signet wears off.
    let mut off = area(100, hare.home);
    off.state.as_mut().conquest = Default::default();
    assert!(!field_drop_actions::signet(&off.state));
}

#[test]
fn a_full_bag_pools_the_drop_and_signet_rides_a_zone_change() {
    let hare = spawn(100, "Forest Hare");
    let mut h = area(100, hare.home);
    h.state.as_mut().conquest.bestow(u64::MAX);
    let state = h.state.as_mut();
    let fillers: Vec<Item> = crate::inventory::drop_items::all()
        .map(|d| d.item)
        .filter(|i| !crate::inventory::CRYSTALS.contains(i))
        .filter(|i| !crate::inventory::drop_items::drop_item(*i).unwrap().rare)
        .take(state.inventory.capacity() - state.inventory.used())
        .collect();
    for f in &fillers {
        assert!(state.inventory.add(*f, 1));
    }
    let mut pooled = 0;
    for _ in 0..50 {
        state.progression.win();
        let before = state.battle.entries().back().map_or(0, |e| e.sequence);
        field_drop_actions::defeat(state, 100, hare.id);
        pooled += since(state, before)
            .0
            .iter()
            .filter(|e| matches!(e, fd::Event::Pooled(_)))
            .count();
        if pooled > 0 {
            break;
        }
    }
    assert!(pooled > 0);
    assert!(!state.treasure.held.is_empty());
    let item = state.treasure.held[0].item;
    // Room made: the next tick claims it.
    assert!(state.inventory.remove(fillers[0], 1));
    field_drop_actions::tick(state);
    assert!(drops(&h).contains(&fd::Event::Claimed(item)));
    // Signet rides the session into another area; the pool does not.
    let next = area(101, hare.home).with_session(&h.state);
    assert_eq!(
        next.state.conquest.signet_left(),
        crate::conquest::MAX_SIGNET_TICKS
    );
    assert!(next.state.treasure.held.is_empty());
}

#[test]
fn resting_in_a_locus_area_with_the_luopan_wells_up_the_warmth() {
    let (zone, x, z, _) = crate::soa::LOCUS_AREAS[0];
    let at = glam::Vec3::new(x, 0., z);
    let mut h = area(zone, at);
    let state = h.state.as_mut();
    let mut log = Vec::new();
    let mut record = state.soa;
    assert!(record.sylvie(30, false, &mut log).is_some());
    assert!(record.locus(
        crate::soa::LA_THEINE_PLATEAU,
        crate::warp_network::Nation::SanDoria,
        &mut log
    ));
    assert!(record.sylvie(30, true, &mut log).unwrap().take_log);
    state.soa = record;
    state.player.position = at;
    let lines = |h: &Authority| -> Vec<&'static str> {
        h.state
            .battle
            .entries()
            .iter()
            .filter_map(|e| match e.kind {
                crate::battle::Kind::LimitBreakEvent(l) => Some(l),
                _ => None,
            })
            .collect()
    };
    soa_actions::locus_tick(h.state.as_mut());
    assert_eq!(lines(&h), [crate::soa::text::UNCANNY_SENSATION]);
    assert_eq!(h.state.locus, Some(None));
    // Resting starts the wait (half a minute to eight minutes).
    h.state.as_mut().health.resting = Some(0);
    soa_actions::locus_tick(h.state.as_mut());
    let Some(Some(until)) = h.state.locus else {
        panic!("{:?}", h.state.locus)
    };
    let now = h.state.clock.ticks();
    assert!((now + 30 * 60..=now + 480 * 60).contains(&until));
    // Standing up resets it; resting again restarts it.
    h.state.as_mut().health.resting = None;
    soa_actions::locus_tick(h.state.as_mut());
    assert_eq!(h.state.locus, Some(None));
    h.state.as_mut().health.resting = Some(0);
    h.state.as_mut().locus = Some(Some(0));
    soa_actions::locus_tick(h.state.as_mut());
    assert!(lines(&h).contains(&crate::soa::text::MYSTICAL_WARMTH));
    assert!(!h.state.soa.locus_wanted());
    // Outside every area nothing happens.
    let mut far = area(zone, at + glam::Vec3::new(30., 0., 30.));
    far.state.as_mut().soa = record;
    far.state.as_mut().player.position = at + glam::Vec3::new(30., 0., 30.);
    soa_actions::locus_tick(far.state.as_mut());
    assert_eq!(far.state.locus, None);
}

/// re922 (v135: fished-up monsters dropped nothing): a fished Stag Crab in
/// Valkurm Dunes drops its own template's Rock Salt, Land Crab Meat and
/// Crab Shell; a fished Greater Pugil (LandSandBoat lists none) nothing.
#[test]
fn a_fished_monster_drops_its_templates_items() {
    let stag = 0x0106_7001;
    assert!(crate::quest_spawns::spawn(stag)
        .is_some_and(|q| q.caller == crate::quest_spawns::Caller::Fished));
    let mut h = area(103, glam::Vec3::ZERO);
    let got = kill(&mut h, stag, 3000);
    let n = |item| got.iter().filter(|i| **i == item).count();
    // Common 15 %, rare 5 %, very rare 1 %.
    assert!((330..570).contains(&n(Item::RockSalt)), "{got:?}");
    assert!(
        (90..210).contains(&n(Item::LandCrabMeat)),
        "{}",
        n(Item::LandCrabMeat)
    );
    assert!(
        (10..60).contains(&n(Item::CrabShell)),
        "{}",
        n(Item::CrabShell)
    );
    assert_eq!(
        got.len(),
        n(Item::RockSalt) + n(Item::LandCrabMeat) + n(Item::CrabShell)
    );
    let pugil = 0x0106_9004;
    assert!(crate::quest_spawns::spawn(pugil).is_some());
    let mut h = area(105, glam::Vec3::ZERO);
    assert!(kill(&mut h, pugil, 500).is_empty());
}

/// A hare an area plan holds itself drops what the zone's hares do, crystals
/// under Signet among it; the plan's own drop for it is not paid twice.
#[test]
fn a_plans_own_monster_drops_what_its_kind_does() {
    const OWN: u32 = 0x0106_4006;
    let hare = spawn(100, "Forest Hare");
    assert!(fd::source(OWN).is_none());
    let crystal = crate::inventory::crystal(fd::source(hare.id).unwrap().element).unwrap();
    let held = |name: &str| {
        area_with(
            100,
            hare.home,
            vec![crate::area::Actor {
                id: OWN,
                source_row: 6,
                name: name.into(),
                home: hare.home + glam::Vec3::X * 8.,
                radius: 0.3,
                height: 1.2,
                role: crate::area::Role::Hostile,
            }],
        )
    };
    let mut h = held("Forest Hare");
    h.state.as_mut().conquest.bestow(u64::MAX);
    let got = kill(&mut h, OWN, 1000);
    let count = |got: &[Item], item| got.iter().filter(|i| **i == item).count();
    assert!((430..620).contains(&count(&got, crystal)));
    assert!(count(&got, Item::RabbitHide) > 100);
    let plan = crate::area_loot::Definition::new(
        h.state.area.as_ref().unwrap(),
        vec![crate::area_loot::Drop {
            actor: OWN,
            material: crate::area_loot::Material::RabbitHide,
            count: 1,
        }],
    )
    .unwrap();
    let state = h.state.as_mut();
    state.area_loot = crate::area_loot::Binding::new(&plan);
    state.area_loot_def = Some(std::sync::Arc::new(plan));
    let got = kill(&mut h, OWN, 300);
    assert_eq!(count(&got, Item::RabbitHide), 0);
    assert!(count(&got, crystal) > 100);
    // A mission's own opponent, whose name no field spawn has, drops nothing.
    let mut h = held("Fixture opponent");
    h.state.as_mut().conquest.bestow(u64::MAX);
    assert!(kill(&mut h, OWN, 200).is_empty());
}
