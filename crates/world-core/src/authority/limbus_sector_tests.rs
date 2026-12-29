//! Limbus's sectors in play (`crate::limbus_sectors`): NW Apollyon from its
//! entry vortex to its loot crate, its clock and a restore inside it; SW,
//! SE, NE, Central and CS Apollyon, Temenos's Northern, Western and Eastern
//! Towers and Central Temenos's 1st to 4th Floors and Basement from their
//! entries to their loot crates; the fight rules (support calls and relays,
//! the turn timer, pets and Gunpods), struck elementals, roused crate
//! monsters, the Evil Armory's guard and the Basement's rising Aerns.
use super::*;
use crate::inventory::Item;
use crate::limbus as lb;
use crate::limbus_sectors::{self as ls, CrateKind, Event};
use crate::warp_network as wn;
use glam::{Vec2, Vec3};

const ENTRY: u32 = 0x0102_6162;

fn nw() -> usize {
    ls::sectors().iter().position(|s| s.key == "nw").unwrap()
}

/// A host in Apollyon on one flat floor under the whole west side (every
/// floor, crate and exit of NW Apollyon), the character at the west
/// entrance with a San d'Oria Warrior.
fn host() -> Authority {
    let zone = lb::APOLLYON;
    let scene = wn::scene(zone).unwrap();
    let spawn = Vec3::new(-668., 0., -666.);
    let area = std::sync::Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene,
                area_ordinal: zone,
                entity_slot: 6720 + u32::from(zone),
                entity_source: 91,
                area_source: 97,
            },
            Vec::new(),
            spawn,
        )
        .unwrap(),
    );
    let (x0, x1, z0, z1) = (-720., -100., -720., 720.);
    let mut h = Authority::new_area(
        CollisionWorld::new([
            [[x0, 0., z0], [x1, 0., z1], [x1, 0., z0]],
            [[x0, 0., z0], [x0, 0., z1], [x1, 0., z1]],
        ]),
        Vec2::new(spawn.x, spawn.z),
        scene,
        area,
    )
    .unwrap();
    h.state.career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    h.state.wallet = h.state.wallet.prepare();
    h
}

fn site() -> wn::Site {
    wn::site_for(lb::APOLLYON, ENTRY).unwrap().clone()
}

fn enter_choice() -> wn::Choice {
    wn::Choice::Limbus(ls::ENTER + nw() as u8)
}

fn logged(h: &Authority, e: Event) -> bool {
    h.state
        .battle
        .entries()
        .iter()
        .any(|l| l.kind == crate::battle::Kind::Limbus(lb::Log::Sector(e)))
}

/// With the Cosmo-Cleanse and the Red Card, enter NW Apollyon and let its
/// monsters stand.
fn entered() -> Authority {
    let mut h = host();
    h.state.quest_log.give_key(lb::COSMO_CLEANSE);
    h.state.quest_log.give_key(lb::RED_CARD);
    assert!(super::limbus_actions::choose(h.state.as_mut(), &site(), enter_choice()).unwrap());
    h.settle_limbus();
    h
}

fn walk_to(h: &mut Authority, at: Vec3) {
    h.state.as_mut().move_battlefield_player(at, at + Vec3::Z);
}

fn defeat(h: &mut Authority, id: u32) -> bool {
    super::crystal_war_actions::defeat(h.state.as_mut(), id)
}

/// The entry vortex is an object of Apollyon, and the crates are; its menu
/// asks for the Cosmo-Cleanse and the Red Card, and spends both.
#[test]
fn the_entry_asks_for_and_spends_the_cosmo_cleanse_and_the_red_card() {
    let mut h = host();
    let s = &ls::sectors()[nw()];
    let area = h.state.area.clone();
    assert_eq!(
        crate::session_actors::presentation_kind(area.as_deref(), ENTRY),
        Some(crate::session_actors::SessionKind::Object)
    );
    for c in &s.crates {
        assert_eq!(
            crate::session_actors::presentation_kind(area.as_deref(), c.id),
            Some(crate::session_actors::SessionKind::Object)
        );
        // Every crate stands in the area as a talk target.
        assert!(h.state.npcs.iter().any(|n| n.id == c.id), "{:#010x}", c.id);
    }
    assert!(h.state.npcs.iter().any(|n| n.id == ENTRY));
    let site = site();
    assert_eq!(site.role, wn::Role::LimbusEntry(0));
    assert!(super::limbus_actions::examine(h.state.as_mut(), ENTRY));
    let menu = h.state.limbus_menu(&site).unwrap();
    // NW and SW Apollyon.
    assert_eq!(menu.entries.len(), 2);
    assert_eq!(menu.entries[0].choice, enter_choice());
    assert_eq!(
        menu.entries[0].blocker.as_deref(),
        Some("Requires the Cosmo-Cleanse")
    );
    h.state.quest_log.give_key(lb::COSMO_CLEANSE);
    assert!(h
        .state
        .limbus_blocker(&site, enter_choice())
        .is_some_and(|b| b.starts_with("Requires the")));
    // The White Card opens no Apollyon sector.
    h.state.quest_log.give_key(lb::WHITE_CARD);
    assert!(h.state.limbus_blocker(&site, enter_choice()).is_some());
    h.state.quest_log.give_key(lb::RED_CARD);
    assert_eq!(h.state.limbus_blocker(&site, enter_choice()), None);
    // The warp menu's row encodes and decodes.
    assert_eq!(
        warp_choice_decode(16, ls::ENTER + nw() as u8),
        Ok(enter_choice())
    );
    assert!(warp_choice_decode(16, ls::ENTER + 40).is_err());
    // A crate is sealed without a run.
    let crate_id = s.crates[0].id;
    assert!(super::limbus_actions::talk(h.state.as_mut(), crate_id));
    assert!(super::limbus_actions::choose(h.state.as_mut(), &site, enter_choice()).unwrap());
    assert!(!h.state.quest_log.has_key(lb::COSMO_CLEANSE));
    assert!(!h.state.quest_log.has_key(lb::RED_CARD));
    assert!(h.state.quest_log.has_key(lb::WHITE_CARD));
    let run = h.state.limbus_run.unwrap();
    assert_eq!((usize::from(run.sector), run.floor), (nw(), 1));
    assert!(logged(&h, Event::Entered(nw() as u8, lb::RED_CARD)));
    // The character stands at the first floor's arrival.
    assert!(h.state.player.position.distance(s.arrival(1).unwrap()) < 9.);
    // Entering again is refused (no keys, and a run is under way).
    assert!(h.state.limbus_blocker(&site, enter_choice()).is_some());
}

/// NW Apollyon end to end: the monsters stand, the bosses' falls show their
/// item crates, the drawn members' falls open the gates, the gates carry
/// the character up the five floors, a time crate extends the clock, a
/// recovery crate restores HP, Kaiser Behemoth's fall shows the loot crate
/// and its opening wins; five seconds later the monsters leave and the
/// character stands at the win exit, with Ancient Beastcoins and the
/// sector's loot.
#[test]
fn nw_apollyon_can_be_cleared() {
    let mut h = entered();
    let s = &ls::sectors()[nw()];
    for m in &s.mobs {
        assert!(h.state.quest_spawn_present(m.id), "{:#010x}", m.id);
    }
    // A time crate on floor 1 adds five minutes.
    let time = s.crates.iter().find(|c| c.kind == CrateKind::Time).unwrap();
    let before = h.state.limbus_run.unwrap().remaining();
    assert!(super::limbus_actions::talk(h.state.as_mut(), time.id));
    assert_eq!(
        h.state.limbus_run.unwrap().remaining(),
        before + 5 * 60 * 60
    );
    assert!(logged(&h, Event::Extended(5, 35)));
    // A recovery crate restores HP.
    let caps = h.state.resource_caps();
    h.state.as_mut().health.hp = caps.hp / 2;
    let recover = s
        .crates
        .iter()
        .find(|c| c.kind == CrateKind::Recover)
        .unwrap();
    assert!(super::limbus_actions::talk(h.state.as_mut(), recover.id));
    assert_eq!(h.state.health.hp, caps.hp);
    assert!(logged(&h, Event::Recovered));
    let item_crates: Vec<u32> = s
        .crates
        .iter()
        .filter(|c| c.kind == CrateKind::Item)
        .map(|c| c.id)
        .collect();
    for floor in 1..=4u8 {
        let run = h.state.limbus_run.unwrap();
        assert_eq!(run.floor, floor);
        // The boss falls: its item crate shows and pays.
        let boss = s
            .mobs
            .iter()
            .find(|m| m.floor == floor && s.mobs.iter().filter(|o| o.group == m.group).count() == 1)
            .unwrap();
        let crate_id = item_crates[usize::from(floor) - 1];
        assert!(super::limbus_actions::talk(h.state.as_mut(), crate_id));
        assert!(!h.state.limbus_run.unwrap().crate_opened(crate_id));
        assert!(defeat(&mut h, boss.id));
        assert!(super::limbus_actions::talk(h.state.as_mut(), crate_id));
        assert!(h.state.limbus_run.unwrap().crate_opened(crate_id));
        // The gate stays shut until the drawn member falls.
        let (_, gate) = s.gate(floor).unwrap();
        let drawn = run.drawn(boss.group + 1).unwrap();
        walk_to(&mut h, gate);
        super::limbus_actions::tick(h.state.as_mut());
        assert_eq!(h.state.limbus_run.unwrap().floor, floor);
        for m in s
            .mobs
            .iter()
            .filter(|m| m.group == boss.group + 1 && m.id != drawn)
        {
            assert!(defeat(&mut h, m.id));
        }
        assert!(!h.state.limbus_run.unwrap().gate_open(floor));
        assert!(defeat(&mut h, drawn));
        assert!(h.state.limbus_run.unwrap().gate_open(floor));
        // Standing in the gate's box carries the character up.
        super::limbus_actions::tick(h.state.as_mut());
        assert_eq!(h.state.limbus_run.unwrap().floor, floor + 1);
        assert!(logged(&h, Event::Floor(floor + 1)));
        assert!(
            h.state
                .player
                .position
                .distance(s.arrival(floor + 1).unwrap())
                < 9.
        );
    }
    // The fallen are no longer up, the rest still stand.
    let kaiser = 0x0102_6079;
    assert!(super::limbus_actions::up(&h.state, kaiser));
    let loot = s.crates.iter().find(|c| c.kind == CrateKind::Loot).unwrap();
    assert!(super::limbus_actions::talk(h.state.as_mut(), loot.id));
    assert!(h.state.limbus_run.unwrap().open_run());
    assert!(defeat(&mut h, kaiser));
    assert!(!defeat(&mut h, kaiser));
    assert!(super::limbus_actions::talk(h.state.as_mut(), loot.id));
    let run = h.state.limbus_run.unwrap();
    assert_eq!(run.phase, ls::Phase::Won);
    assert!(logged(&h, Event::Won(nw() as u8)));
    // Every crate opened paid: at least the coins their first groups roll
    // (2 + 3 + 4 + 5 + 6), the loot crate's Magenta Chip (to the bag, or
    // the treasure pool when the bag is full).
    assert!(h.state.inventory.count(Item::AncientBeastcoin) >= 20);
    assert!(h.state.battle.entries().iter().any(|l| matches!(
        l.kind,
        crate::battle::Kind::FieldDrop(
            crate::field_drops::Event::Obtained(Item::MagentaChip)
                | crate::field_drops::Event::Pooled(Item::MagentaChip)
        )
    )));
    // The way out waits five seconds.
    for _ in 0..ls::EXIT_DELAY - 1 {
        super::limbus_actions::tick(h.state.as_mut());
    }
    h.settle_limbus();
    assert!(h.state.limbus_run.is_some());
    super::limbus_actions::tick(h.state.as_mut());
    h.settle_limbus();
    assert!(h.state.limbus_run.is_none());
    assert!(s.mobs.iter().all(|m| !h.state.quest_spawn_present(m.id)));
    assert!(h.state.player.position.distance(ls::engine(s.win)) < 9.);
    // Out of the run, the crates are sealed again.
    assert!(super::limbus_actions::talk(h.state.as_mut(), loot.id));
}

/// The clock: LandSandBoat's warnings, then the time-out puts the character
/// out at the loss exit and the monsters leave.
#[test]
fn the_clock_puts_the_character_out() {
    let mut h = entered();
    let s = &ls::sectors()[nw()];
    for _ in 0..s.limit() {
        super::limbus_actions::tick(h.state.as_mut());
    }
    for w in ls::WARNINGS {
        assert!(logged(&h, Event::TimeLeft(w)), "{w}");
    }
    assert!(logged(&h, Event::TimedOut(nw() as u8)));
    // Nothing counts any more.
    assert!(!defeat(&mut h, s.mobs[0].id));
    h.settle_limbus();
    assert!(h.state.limbus_run.is_none());
    assert!(s.mobs.iter().all(|m| !h.state.quest_spawn_present(m.id)));
    assert!(h.state.player.position.distance(ls::engine(s.lose)) < 9.);
}

/// A restore ends the run (session state); a character standing in the
/// sector without a run is put out at its loss exit, and one at the
/// entrance is left alone.
#[test]
fn a_restore_inside_puts_the_character_out() {
    let mut h = entered();
    let s = &ls::sectors()[nw()];
    let inside = h.state.player.position;
    h.dismiss_quest_spawns().unwrap();
    let caps = h.state.resource_caps();
    let mut checkpoint = h.checkpoint();
    checkpoint.health.hp = caps.hp;
    checkpoint.magic.mana = caps.mp;
    h.restore(checkpoint).unwrap();
    assert!(h.state.limbus_run.is_none());
    walk_to(&mut h, inside);
    super::limbus_actions::tick(h.state.as_mut());
    assert!(h.state.player.position.distance(ls::engine(s.lose)) < 9.);
    let out = h.state.player.position;
    super::limbus_actions::tick(h.state.as_mut());
    assert_eq!(h.state.player.position, out);
    // The monsters do not stand without a run.
    assert!(!super::limbus_actions::up(&h.state, s.mobs[0].id));
    h.settle_limbus();
    assert!(s.mobs.iter().all(|m| !h.state.quest_spawn_present(m.id)));
}

/// The character's fall loses the run.
#[test]
fn a_fall_loses_the_run() {
    let mut h = entered();
    h.state.as_mut().health.hp = 0;
    super::limbus_actions::tick(h.state.as_mut());
    assert!(logged(&h, Event::Fell(nw() as u8)));
    assert!(!h.state.limbus_run.unwrap().open_run());
    h.settle_limbus();
    assert!(h.state.limbus_run.is_none());
}

// ---- The other sectors, end to end ---------------------------------------

fn index(key: &str) -> usize {
    ls::sectors().iter().position(|s| s.key == key).unwrap()
}

/// A host in the sector's zone, the character at its loss exit, on flat
/// floors under every place of the sector (its arrivals, gates, monsters,
/// crates, spots, posts, exits and entry): the places are banded by height
/// (each band within 2 m: a crate is set down by at most 2.5 m), and each
/// band is one floor at its lowest place's height under the box round its
/// places (12 m out).
fn sector_host(key: &str) -> Authority {
    sector_host_with(key, false)
}

/// `sector_host`, or with `ambient` the ordinary ambient roster available
/// (a monster set on the character beside its focus fights it too), a
/// level-75 character of the rules that roster needs.
fn sector_host_with(key: &str, ambient: bool) -> Authority {
    let s = &ls::sectors()[index(key)];
    let zone = s.zone;
    let scene = wn::scene(zone).unwrap();
    let mut spawn = ls::engine(s.lose);
    let entry = ls::entries().iter().find(|e| e.id == s.entry).unwrap();
    let mut places: Vec<Vec3> = s
        .floors
        .iter()
        .map(|f| f.arrive)
        .chain(s.floors.iter().filter_map(|f| f.gate.map(|g| g.1)))
        .chain(s.mobs.iter().map(|m| m.at))
        .chain(s.crates.iter().map(|c| c.at))
        .chain(s.spots.iter().copied())
        .chain(s.posts.iter().copied())
        .chain([s.win, s.lose, entry.at])
        .map(ls::engine)
        .collect();
    places.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut triangles = Vec::new();
    let mut rest = places.as_slice();
    while let Some(first) = rest.first() {
        let n = rest.iter().take_while(|p| p.y - first.y <= 2.).count();
        let (band, more) = rest.split_at(n);
        rest = more;
        let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for p in band {
            lo = lo.min(p.xz());
            hi = hi.max(p.xz());
        }
        let (lo, hi, y) = (lo - 12., hi + 12., first.y);
        triangles.push([[lo.x, y, lo.y], [hi.x, y, hi.y], [hi.x, y, lo.y]]);
        triangles.push([[lo.x, y, lo.y], [lo.x, y, hi.y], [hi.x, y, hi.y]]);
    }
    let collision = CollisionWorld::new(triangles);
    // The character stands on the floor under the loss exit (a band's
    // floor may lie below it).
    spawn.y = collision
        .ground(spawn.xz(), spawn.y + 0.5)
        .map_or(spawn.y, |g| g.height);
    let area = std::sync::Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene,
                area_ordinal: zone,
                entity_slot: 6720 + u32::from(zone),
                entity_source: 91,
                area_source: 97,
            },
            Vec::new(),
            spawn,
        )
        .unwrap(),
    );
    let mut h = Authority::new_area(collision, Vec2::new(spawn.x, spawn.z), scene, area).unwrap();
    if ambient {
        let source = super::bard_actions::tests::enfeebling_fixture(50, true, false, false);
        h = h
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
            .with_bard_tempo_content(true)
            .unwrap()
            .with_ambient_content(true)
            .unwrap();
        let fresh = h.checkpoint();
        let mut cp = source.checkpoint();
        cp.area_identity = fresh.area_identity;
        cp.area_combat = fresh.area_combat;
        cp.area_motion = fresh.area_motion;
        cp.practice = None;
        cp.position = spawn;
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
        return h;
    }
    h.state.career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    h.state.wallet = h.state.wallet.prepare();
    h
}

/// Enter sector `key` at its entry with the Cosmo-Cleanse, `card` and its
/// chips, and let its monsters stand.
fn enter_sector(key: &str, card: u16) -> Authority {
    enter_sector_with(key, card, false)
}

/// `enter_sector`, the ambient roster available with `ambient`
/// (`sector_host_with`).
fn enter_sector_with(key: &str, card: u16, ambient: bool) -> Authority {
    let i = index(key);
    let s = &ls::sectors()[i];
    let mut h = sector_host_with(key, ambient);
    let site = wn::site_for(s.zone, s.entry).unwrap().clone();
    let choice = wn::Choice::Limbus(ls::ENTER + i as u8);
    h.state.quest_log.give_key(lb::COSMO_CLEANSE);
    h.state.quest_log.give_key(card);
    for chip in &s.chips {
        let item = Item::decode(u32::from(*chip)).unwrap();
        assert!(h.state.inventory.add(item, 1));
    }
    assert_eq!(h.state.limbus_blocker(&site, choice), None);
    assert!(super::limbus_actions::choose(h.state.as_mut(), &site, choice).unwrap());
    assert!(logged(&h, Event::Entered(i as u8, card)));
    assert!(!h.state.quest_log.has_key(lb::COSMO_CLEANSE));
    assert!(!h.state.quest_log.has_key(card));
    for chip in &s.chips {
        assert_eq!(
            h.state
                .inventory
                .count(Item::decode(u32::from(*chip)).unwrap()),
            0
        );
    }
    assert!(h.state.player.position.distance(s.arrival(1).unwrap()) < 9.);
    h.settle_limbus();
    h
}

/// Clear the open run's sector floor by floor: on each floor every mimic's
/// disguise is examined, every monster standing falls (settling after
/// each, so a called group or an added monster stands), every shown item,
/// time or recovery crate opens, and the gate's box carries the character
/// up; on the last, the loot crate opens. Returns the crates shown by a
/// fall, in order, with where they stood as they showed, and how many
/// crates other than the loot crate opened.
fn clear(h: &mut Authority) -> (Vec<(u32, Vec3)>, usize) {
    let run = h.state.limbus_run.unwrap();
    let s = run.definition();
    let mut shown = Vec::new();
    let mut opened = 0;
    for floor in 1..=s.floors.len() as u8 {
        assert_eq!(h.state.limbus_run.unwrap().floor, floor);
        for m in s.mobs.iter().filter(|m| m.floor == floor && m.mimic) {
            assert!(h.state.limbus_run.unwrap().disguised(m.id));
            assert!(super::limbus_actions::talk(h.state.as_mut(), m.id));
            assert!(!h.state.limbus_run.unwrap().disguised(m.id));
            assert!(h.state.npcs.iter().all(|n| n.id != m.id));
        }
        h.settle_limbus();
        loop {
            let run = h.state.limbus_run.unwrap();
            let Some(m) = s.mobs.iter().find(|m| m.floor == floor && run.up(m.id)) else {
                break;
            };
            assert!(h.state.quest_spawn_present(m.id), "{:#010x}", m.id);
            let before: Vec<u32> = s
                .crates
                .iter()
                .filter(|c| run.crate_shown(c.id))
                .map(|c| c.id)
                .collect();
            assert!(defeat(h, m.id), "{:#010x}", m.id);
            let run = h.state.limbus_run.unwrap();
            for c in s
                .crates
                .iter()
                .filter(|c| run.crate_shown(c.id) && !before.contains(&c.id))
            {
                let at = h.state.npcs.iter().find(|n| n.id == c.id);
                shown.push((c.id, at.map_or(Vec3::NAN, |n| n.position)));
            }
            h.settle_limbus();
        }
        // Every shown crate of the run not yet opened opens now (the loot
        // crate last).
        for c in s.crates.iter().filter(|c| c.kind != CrateKind::Loot) {
            let run = h.state.limbus_run.unwrap();
            if run.crate_shown(c.id) && !run.crate_opened(c.id) {
                assert!(super::limbus_actions::talk(h.state.as_mut(), c.id));
                assert!(h.state.limbus_run.unwrap().crate_opened(c.id));
                opened += 1;
            }
        }
        let Some((_, gate)) = s.gate(floor) else {
            break;
        };
        assert!(
            h.state.limbus_run.unwrap().gate_open(floor),
            "floor {floor}"
        );
        walk_to(h, gate);
        super::limbus_actions::tick(h.state.as_mut());
        assert_eq!(h.state.limbus_run.unwrap().floor, floor + 1);
        assert!(
            h.state
                .player
                .position
                .distance(s.arrival(floor + 1).unwrap())
                < 9.
        );
    }
    let loot = s.crates.iter().find(|c| c.kind == CrateKind::Loot).unwrap();
    assert!(h.state.limbus_run.unwrap().crate_shown(loot.id));
    assert!(super::limbus_actions::talk(h.state.as_mut(), loot.id));
    let run = h.state.limbus_run.unwrap();
    assert_eq!(run.phase, ls::Phase::Won);
    assert!(logged(h, Event::Won(run.sector)));
    for _ in 0..ls::EXIT_DELAY {
        super::limbus_actions::tick(h.state.as_mut());
    }
    h.settle_limbus();
    assert!(h.state.limbus_run.is_none());
    assert!(s.mobs.iter().all(|m| !h.state.quest_spawn_present(m.id)));
    assert!(h.state.player.position.distance(ls::engine(s.win)) < 9.);
    (shown, opened)
}

fn got(h: &Authority, item: Item) -> bool {
    h.state.inventory.count(item) > 0
        || h.state.battle.entries().iter().any(|l| {
            matches!(
                l.kind,
                crate::battle::Kind::FieldDrop(
                    crate::field_drops::Event::Obtained(i) | crate::field_drops::Event::Pooled(i)
                ) if i == item
            )
        })
}

/// SW Apollyon end to end: the west vortex offers it with the Red Card.
/// The Hume character's Fir Bholg pair opens floor 1's gate and shows its
/// three linked crates; the Jidra stand at their drawn posts, each adds its
/// Arboricole where it falls, the adds' last fall shows floor 2's linked
/// crates and the boss opens the gate; of the ten disguised Armoury Crates
/// three leave for the time, item and recovery crates where they stood and
/// the rest wake, the vortex mimic's fall opening the third gate; the
/// elementals of the day's element (taken on arriving at floor 4) show the
/// loot crate, which pays the Charcoal Chip.
#[test]
fn sw_apollyon_can_be_cleared() {
    let mut h = enter_sector("sw", lb::RED_CARD);
    let s = &ls::sectors()[index("sw")];
    let area = h.state.area.clone();
    let run = h.state.limbus_run.unwrap();
    assert_eq!(run.race(), crate::attributes::Race::Hume);
    // The Jidra stand at their drawn posts.
    for m in s.mobs.iter().filter(|m| m.post) {
        let at = ls::engine(run.place_of(m.id).unwrap());
        assert!(s.posts.contains(&run.place_of(m.id).unwrap()));
        let stood = h.state.area_actor_position(m.id);
        assert!(
            stood.xz().distance(at.xz()) < 9.,
            "{:#010x} {stood} {at}",
            m.id
        );
    }
    // The mimics stand disguised: Armoury Crate objects, not monsters.
    for m in s.mobs.iter().filter(|m| m.mimic) {
        assert!(!h.state.quest_spawn_present(m.id));
        assert_eq!(
            crate::session_actors::presentation_kind(area.as_deref(), m.id),
            Some(crate::session_actors::SessionKind::Object)
        );
        let npc = h.state.npcs.iter().find(|n| n.id == m.id).unwrap();
        assert_eq!(npc.name, "Armoury Crate");
    }
    // The vortex mimic (the fourth drawn) wakes when examined.
    let (shown, opened) = clear(&mut h);
    assert!(logged(&h, Event::Mimic));
    // Floors 1 and 2 show three linked crates each (one opens), floor 3's
    // three crates come from the mimics, floor 4's loot crate from the
    // elementals.
    assert_eq!(shown.len(), 7);
    assert_eq!(opened, 5);
    assert!(got(&h, Item::CharcoalChip));
    assert!(h.state.inventory.count(Item::AncientBeastcoin) >= 15);
    // A second entry finds the mimics disguised again.
    let i = index("sw");
    let site = wn::site_for(s.zone, s.entry).unwrap().clone();
    h.state.quest_log.give_key(lb::COSMO_CLEANSE);
    h.state.quest_log.give_key(lb::RED_CARD);
    let choice = wn::Choice::Limbus(ls::ENTER + i as u8);
    assert!(super::limbus_actions::choose(h.state.as_mut(), &site, choice).unwrap());
    for m in s.mobs.iter().filter(|m| m.mimic) {
        assert!(h.state.npcs.iter().any(|n| n.id == m.id));
        assert!(h.state.limbus_run.unwrap().disguised(m.id));
    }
}

/// SE Apollyon end to end: the east vortex offers it with the Black Card;
/// the second, fourth and eighth Metalloid Amoeba falls show floor 1's
/// time, recovery and item crates where each fell; Ghost Clot's fall opens
/// the first gate, Tieholtsodi's the second, Grave Digger's the third;
/// floor 3's crates stand at three distinct spots of the script's six;
/// Evil Armory's fall shows the loot crate, which pays the Smalt Chip.
#[test]
fn se_apollyon_can_be_cleared() {
    let mut h = enter_sector("se", lb::BLACK_CARD);
    let s = &ls::sectors()[index("se")];
    let (shown, opened) = clear(&mut h);
    assert_eq!(opened, 9);
    let kind = |id: u32| s.crates[s.crate_index(id).unwrap()].kind;
    // Floor 1's three crates stood where an amoeba fell; floor 3's at
    // distinct spots.
    let amoebas: Vec<Vec3> = s
        .mobs
        .iter()
        .filter(|m| m.group == 2)
        .map(|m| ls::engine(m.at))
        .collect();
    let floor1 = [0x0102_607d, 0x0102_607e, 0x0102_607f];
    for (id, at) in shown.iter().filter(|(id, _)| floor1.contains(id)) {
        assert!(
            amoebas.iter().any(|a| a.xz().distance(at.xz()) < 5.),
            "{id:#010x} {at}"
        );
    }
    let floor3: Vec<Vec3> = shown
        .iter()
        .filter(|(id, _)| s.crates[s.crate_index(*id).unwrap()].start == ls::Start::Spot)
        .map(|(_, at)| *at)
        .collect();
    assert_eq!(floor3.len(), 3);
    for at in &floor3 {
        assert!(s
            .spots
            .iter()
            .any(|p| ls::engine(*p).xz().distance(at.xz()) < 5.));
    }
    assert!(floor3[0].distance(floor3[1]) > 1. && floor3[1].distance(floor3[2]) > 1.);
    // Nine crates and the loot crate showed: three per floor.
    assert_eq!(shown.len(), 10);
    assert_eq!(
        shown
            .iter()
            .filter(|(id, _)| kind(*id) == CrateKind::Time)
            .count(),
        3
    );
    assert!(logged(&h, Event::Extended(10, 40)));
    assert!(got(&h, Item::SmaltChip));
    assert!(h.state.inventory.count(Item::AncientBeastcoin) >= 15);
}

/// NE Apollyon end to end: floor 1's two drawn bosses open the gate and
/// show the item crate where the second fell; floor 2's drawn Bialozar or
/// Thiazi opens the gate and calls floor 3's sweeper and cleaners, which
/// stand only from then; their drawn members open the third gate and show
/// the item crate; Hyperion, Okeanos or Cronos the fourth; the Troglodyte
/// Dhalmels' last fall shows the loot crate, which pays the Smoky Chip.
#[test]
fn ne_apollyon_can_be_cleared() {
    let mut h = enter_sector("ne", lb::BLACK_CARD);
    let i = index("ne");
    let s = &ls::sectors()[i];
    // Floor 3's monsters do not stand yet; the time and recovery crates do.
    let late: Vec<u32> = s
        .mobs
        .iter()
        .filter(|m| m.floor == 3)
        .map(|m| m.id)
        .collect();
    assert_eq!(late.len(), 5);
    assert!(late.iter().all(|id| !h.state.quest_spawn_present(*id)));
    let run = h.state.limbus_run.unwrap();
    assert_eq!(
        s.crates.iter().filter(|c| run.crate_shown(c.id)).count(),
        16
    );
    let item1 = run.drawn_at(1, 1).unwrap();
    let item1_at = ls::engine(s.mobs[s.mob_index(item1).unwrap()].at);
    let (shown, opened) = clear(&mut h);
    assert_eq!(opened, 20);
    // The item crate of floor 1 stood where the second drawn boss fell.
    let (_, at) = shown.iter().find(|(id, _)| *id == 0x0102_60b1).unwrap();
    assert!(at.xz().distance(item1_at.xz()) < 5., "{at} {item1_at}");
    // Four item crates and the loot crate showed.
    assert_eq!(shown.len(), 5);
    assert!(got(&h, Item::SmokyChip));
}

/// Temenos's Northern Tower end to end: its Matter Diffusion Module offers
/// it with the White Card; on each of floors 1 to 6 the first fall of the
/// floor's vortex group opens the gate, and its crate group's last fall
/// shows three linked crates of which one opens (the others are emptied);
/// the goblins' last fall on floor 7 shows the loot crate, which pays the
/// Ivory Chip.
#[test]
fn temenos_northern_tower_can_be_cleared() {
    let mut h = sector_host("tn");
    let i = index("tn");
    let s = &ls::sectors()[i];
    // The module is an object of Temenos with its own page.
    let area = h.state.area.clone();
    assert_eq!(
        crate::session_actors::presentation_kind(area.as_deref(), s.entry),
        Some(crate::session_actors::SessionKind::Object)
    );
    assert!(super::limbus_actions::examine(h.state.as_mut(), s.entry));
    let npc = h.state.npcs.iter().find(|n| n.id == s.entry).unwrap();
    assert_eq!(npc.pages, [lb::text::MODULE]);
    // The Red Card does not open it.
    let site = wn::site_for(s.zone, s.entry).unwrap().clone();
    let choice = wn::Choice::Limbus(ls::ENTER + i as u8);
    h.state.quest_log.give_key(lb::COSMO_CLEANSE);
    h.state.quest_log.give_key(lb::RED_CARD);
    assert_eq!(
        h.state.limbus_blocker(&site, choice).as_deref(),
        Some("Requires the White Card")
    );
    let mut h = enter_sector("tn", lb::WHITE_CARD);
    let (shown, opened) = clear(&mut h);
    // Six floors' three crates and the loot crate showed; one of each three
    // opened, the other two emptied by it.
    assert_eq!(shown.len(), 19);
    assert_eq!(opened, 6);
    assert!(got(&h, Item::IvoryChip));
}

/// Temenos's Western Tower end to end: its Matter Diffusion Module offers
/// it beside the Northern Tower with the White Card; on each of floors 1
/// to 6 the first fall opens the gate and a fall shows the floor's next
/// crate one time in four (three at most) where it fell, the three dealt
/// the item, time and recovery roles at entry; the vultures' last fall on
/// floor 7 shows the loot crate, which pays the Emerald Chip.
#[test]
fn temenos_western_tower_can_be_cleared() {
    let mut h = enter_sector("tw", lb::WHITE_CARD);
    let s = &ls::sectors()[index("tw")];
    let site = wn::site_for(s.zone, s.entry).unwrap().clone();
    let menu = h.state.limbus_menu(&site).unwrap();
    assert_eq!(menu.entries.len(), 8);
    let run = h.state.limbus_run.unwrap();
    let (shown, opened) = clear(&mut h);
    // Each crate a fall showed stood where a monster of its floor fell,
    // and its floor's crates showed in their row's order.
    for (id, at) in &shown {
        if run.kind_of(*id) == Some(CrateKind::Loot) {
            continue;
        }
        // Deal n is floor n's.
        let floor = 1 + s.deals.iter().position(|d| d.contains(id)).unwrap() as u8;
        assert!(
            s.mobs
                .iter()
                .filter(|m| m.floor == floor)
                .any(|m| ls::engine(run.place_of(m.id).unwrap())
                    .xz()
                    .distance(at.xz())
                    < 9.),
            "{id:#010x} {at}"
        );
    }
    for deal in &s.deals {
        let ids: Vec<u32> = shown
            .iter()
            .map(|(id, _)| *id)
            .filter(|id| deal.contains(id))
            .collect();
        assert_eq!(ids, deal[..ids.len()]);
    }
    assert_eq!(opened, shown.len() - 1);
    assert!(got(&h, Item::EmeraldChip));
}

/// Central Apollyon: the east vortex offers it with the Red or Black Card
/// and the Smalt, Smoky, Charcoal and Magenta Chips, all spent; Proto-Omega's
/// fall shows the loot crate.
#[test]
fn central_apollyon_takes_its_chips_and_can_be_cleared() {
    let i = index("ca");
    let s = &ls::sectors()[i];
    let mut h = sector_host("ca");
    let site = wn::site_for(s.zone, s.entry).unwrap().clone();
    let choice = wn::Choice::Limbus(ls::ENTER + i as u8);
    h.state.quest_log.give_key(lb::COSMO_CLEANSE);
    h.state.quest_log.give_key(lb::RED_CARD);
    assert_eq!(
        h.state.limbus_blocker(&site, choice).as_deref(),
        Some("Requires a Smalt Chip")
    );
    let menu = h.state.limbus_menu(&site).unwrap();
    let labels: Vec<&str> = menu.entries.iter().map(|e| e.label.as_str()).collect();
    assert_eq!(labels.len(), 4);
    assert!(labels[2].starts_with(
        "Central Apollyon | Red Card or Black Card, Smalt Chip, Smoky Chip, Charcoal Chip, Magenta Chip"
    ));
    let mut h = enter_sector("ca", lb::RED_CARD);
    let (shown, opened) = clear(&mut h);
    assert_eq!((shown.len(), opened), (1, 0));
    assert!(h.state.inventory.count(Item::AncientBeastcoin) >= 5);
}

fn page(h: &Authority, id: u32) -> String {
    h.state
        .npcs
        .iter()
        .find(|n| n.id == id)
        .map_or(String::new(), |n| n.pages.concat())
}

/// Temenos's Eastern Tower end to end: its Matter Diffusion Module offers
/// it beside the other towers with the White Card. On each floor the
/// elementals' falls show the floor's four crates where each fell (two, at
/// their places, on floor 7 after the Dark Elementals' last fall), dealt
/// their roles at entry; the mystic crate, opened first, locks the others
/// and calls the floor's Mystic Avatar where it stood; the avatar's fall
/// unlocks them, and the first opened then empties the rest and opens the
/// gate (on floor 7, the loot crate wins and pays the Scarlet Chip).
#[test]
fn temenos_eastern_tower_can_be_cleared() {
    let mut h = enter_sector("te", lb::WHITE_CARD);
    let i = index("te");
    let s = &ls::sectors()[i];
    let site = wn::site_for(s.zone, s.entry).unwrap().clone();
    assert_eq!(h.state.limbus_menu(&site).unwrap().entries.len(), 8);
    for floor in 1..=7u8 {
        let deal = &s.deals[usize::from(floor) - 1];
        let avatar = s
            .mobs
            .iter()
            .find(|m| m.floor == floor && m.name == "Mystic Avatar")
            .unwrap()
            .id;
        assert_eq!(h.state.limbus_run.unwrap().floor, floor);
        assert!(!h.state.quest_spawn_present(avatar));
        // The elementals fall; each fall shows the next crate.
        let elementals: Vec<u32> = s
            .mobs
            .iter()
            .filter(|m| m.floor == floor && m.id != avatar)
            .map(|m| m.id)
            .collect();
        for id in &elementals {
            assert!(h.state.quest_spawn_present(*id), "{id:#010x}");
            assert!(defeat(&mut h, *id), "{id:#010x}");
        }
        let run = h.state.limbus_run.unwrap();
        assert!(deal.iter().all(|c| run.crate_shown(*c)), "floor {floor}");
        // The mystic crate first: the avatar rises where it stands.
        let mystic = *deal
            .iter()
            .find(|c| run.kind_of(**c) == Some(CrateKind::Mystic))
            .unwrap();
        let at = h
            .state
            .npcs
            .iter()
            .find(|n| n.id == mystic)
            .unwrap()
            .position;
        assert!(super::limbus_actions::talk(h.state.as_mut(), mystic));
        assert!(logged(&h, Event::Summoned));
        let others: Vec<u32> = deal.iter().copied().filter(|c| *c != mystic).collect();
        for c in &others {
            assert!(super::limbus_actions::talk(h.state.as_mut(), *c));
            assert_eq!(page(&h, *c), lb::text::LOCKED);
            assert!(!h.state.limbus_run.unwrap().crate_opened(*c));
        }
        h.settle_limbus();
        assert!(h.state.quest_spawn_present(avatar));
        let stood = h.state.area_actor_position(avatar);
        assert!(stood.xz().distance(at.xz()) < 9., "{stood} {at}");
        assert!(defeat(&mut h, avatar));
        assert!(logged(&h, Event::Unlocked));
        // The first other crate opens; the rest are emptied by it.
        assert!(super::limbus_actions::talk(h.state.as_mut(), others[0]));
        let run = h.state.limbus_run.unwrap();
        assert!(run.crate_opened(others[0]));
        for c in &others[1..] {
            assert!(super::limbus_actions::talk(h.state.as_mut(), *c));
            assert_eq!(page(&h, *c), lb::text::EMPTY);
        }
        let Some((_, gate)) = s.gate(floor) else {
            assert_eq!(run.phase, ls::Phase::Won);
            break;
        };
        assert!(run.gate_open(floor), "floor {floor}");
        walk_to(&mut h, gate);
        super::limbus_actions::tick(h.state.as_mut());
        assert_eq!(h.state.limbus_run.unwrap().floor, floor + 1);
        h.settle_limbus();
    }
    assert!(logged(&h, Event::Won(i as u8)));
    for _ in 0..ls::EXIT_DELAY {
        super::limbus_actions::tick(h.state.as_mut());
    }
    h.settle_limbus();
    assert!(h.state.limbus_run.is_none());
    assert!(s.mobs.iter().all(|m| !h.state.quest_spawn_present(m.id)));
    assert!(h.state.player.position.distance(ls::engine(s.win)) < 9.);
    assert!(got(&h, Item::ScarletChip));
    assert!(h.state.inventory.count(Item::AncientBeastcoin) >= 5);
}

/// Central Temenos's 1st Floor: the Matter Diffusion Module offers it with
/// the White Card and the Emerald Chip (the Western Tower's), both spent;
/// the last of its six monsters' falls shows the loot crate where it fell,
/// which pays the Orchid Chip.
#[test]
fn central_temenos_1st_floor_takes_its_chip_and_can_be_cleared() {
    let i = index("c1");
    let s = &ls::sectors()[i];
    let mut h = sector_host("c1");
    let site = wn::site_for(s.zone, s.entry).unwrap().clone();
    let choice = wn::Choice::Limbus(ls::ENTER + i as u8);
    h.state.quest_log.give_key(lb::COSMO_CLEANSE);
    h.state.quest_log.give_key(lb::WHITE_CARD);
    assert_eq!(
        h.state.limbus_blocker(&site, choice).as_deref(),
        Some("Requires a Emerald Chip")
    );
    let mut h = enter_sector("c1", lb::WHITE_CARD);
    let (shown, opened) = clear(&mut h);
    assert_eq!((shown.len(), opened), (1, 0));
    // The loot crate stood where the last monster fell.
    let last = s.mobs.last().unwrap();
    assert!(shown[0].1.xz().distance(ls::engine(last.at).xz()) < 9.);
    assert!(got(&h, Item::OrchidChip));
    assert!(h.state.inventory.count(Item::AncientBeastcoin) >= 6);
}

/// Central Temenos's 3rd Floor: the module offers it with the White Card
/// and the Ivory Chip (the Northern Tower's); its 21 monsters stand from the
/// entry, and the last fall of its three bosses (Abyssdweller Jhabdebb,
/// Orichalcum Quadav, Pee Qoho the Python) shows the loot crate, which pays
/// the Silver Chip.
#[test]
fn central_temenos_3rd_floor_takes_its_chip_and_can_be_cleared() {
    let mut h = enter_sector("c3", lb::WHITE_CARD);
    let s = &ls::sectors()[index("c3")];
    assert_eq!(s.chips, [Item::IvoryChip as u16]);
    let (shown, opened) = clear(&mut h);
    assert_eq!((shown.len(), opened), (1, 0));
    assert!(got(&h, Item::SilverChip));
    assert!(h.state.inventory.count(Item::AncientBeastcoin) >= 4);
}

// ---- Fight rules: calls, relays, turns, strikes, roused monsters ----------

/// Whether monster `id` fights the character (its round active).
fn fighting(h: &Authority, id: u32) -> bool {
    h.state.round_for_actor(id).is_some_and(|r| r.active())
}

/// Set monster `id` on the character, as a fight rule does.
/// The character stands 3 m from it first (the engine's targeting reaches
/// 50 m).
fn engage(h: &mut Authority, id: u32) {
    let at = h.state.area_actor_position(id);
    h.state
        .as_mut()
        .move_battlefield_player(at + Vec3::new(3., 0., 0.), at);
    assert!(
        super::aggro_actions::admit(h.state.as_mut(), id, 0),
        "{id:#010x}"
    );
    assert!(fighting(h, id), "{id:#010x}");
}

/// The character's fights stop (the focus stops, the other bodies retire),
/// so the run's way out may dismiss the monsters.
fn stop_fights(h: &mut Authority) {
    let state = h.state.as_mut();
    if let Some(r) = state.practice.as_mut() {
        if r.active() {
            r.finish(crate::practice::Outcome::Stopped);
        }
    }
    let ids: Vec<u32> = state
        .area
        .as_ref()
        .map(|a| a.actors().iter().map(|a| a.id).collect())
        .unwrap_or_default();
    for id in ids {
        state.ambient.retire(id);
    }
}

/// One authority tick of the sector (`limbus_actions::tick`), `n` times.
fn ticks(h: &mut Authority, n: u32) {
    for _ in 0..n {
        super::limbus_actions::tick(h.state.as_mut());
    }
}

/// Monster `id`'s HP in its fight set to `pct` percent of its most.
fn wound(h: &mut Authority, id: u32, pct: u32) {
    let state = h.state.as_mut();
    let r = state
        .practice
        .as_mut()
        .filter(|r| r.opponent.npc_id() == id)
        .expect("the character's focus");
    r.enemy_hp = (u32::from(r.max_hp()) * pct / 100).max(1) as u16;
}

fn group_ids(s: &ls::Sector, group: u8) -> Vec<u32> {
    s.mobs
        .iter()
        .filter(|m| m.group == group)
        .map(|m| m.id)
        .collect()
}

/// CS Apollyon end to end: the east vortex offers it with the Red or Black
/// Card and the Metal Chip. The bosses' support sets join unseen; while a
/// boss fights the character its first set stands and is set on the
/// character, and whenever the set it called last is gone the other stands
/// (again, after it fell); seven minutes after the first engagement the next
/// boss in turn is set on the character; Dee Wapa at half HP calls its
/// avatar. The bosses' first and second falls show the time crates where
/// they fell, the third the loot crate (the Metal Chip sometimes).
#[test]
fn cs_apollyon_can_be_cleared() {
    let i = index("cs");
    let s = &ls::sectors()[i];
    let site = wn::site_for(s.zone, s.entry).unwrap().clone();
    let mut h = enter_sector("cs", lb::BLACK_CARD);
    assert_eq!(h.state.limbus_menu(&site).unwrap().entries.len(), 4);
    assert_eq!(s.chips, [Item::MetalChip as u16]);
    let (jack, naqba, dee) = (0x0102_6109, 0x0102_6111, 0x0102_6118);
    // Every monster joined; only the bosses stand and are seen.
    for m in &s.mobs {
        assert!(h.state.quest_spawn_present(m.id), "{:#010x}", m.id);
        let boss = [jack, naqba, dee].contains(&m.id);
        assert_eq!(super::limbus_actions::up(&h.state, m.id), boss);
        assert_eq!(h.state.npc_visible(m.id), boss, "{:#010x}", m.id);
    }
    // Nothing is called while no boss fights.
    ticks(&mut h, 120);
    assert!(!logged(&h, Event::Called));
    // Jackbodokk fights: its first set stands beside it and is set on the
    // character.
    engage(&mut h, jack);
    ticks(&mut h, 1);
    assert!(logged(&h, Event::Called));
    let (first, second) = (group_ids(s, 2), group_ids(s, 3));
    for id in &first {
        assert!(super::limbus_actions::up(&h.state, *id));
        assert!(h.state.npc_visible(*id));
    }
    assert!(second
        .iter()
        .all(|id| !super::limbus_actions::up(&h.state, *id)));
    // Its first set falls: the second stands; it falls: the first again.
    for id in &first {
        assert!(defeat(&mut h, *id));
    }
    ticks(&mut h, 1);
    assert!(second
        .iter()
        .all(|id| super::limbus_actions::up(&h.state, *id)));
    assert!(first
        .iter()
        .all(|id| !super::limbus_actions::up(&h.state, *id)));
    // Its Grognard Impaler, fighting, calls his Orc's Wyvern (its own
    // reserve group, at his place).
    let (impaler, wyvern) = (0x0102_610f, 0x0102_6110);
    assert!(second.contains(&impaler));
    assert!(!super::limbus_actions::up(&h.state, wyvern));
    stop_fights(&mut h);
    engage(&mut h, impaler);
    ticks(&mut h, 1);
    assert!(super::limbus_actions::up(&h.state, wyvern));
    assert!(h.state.npc_visible(wyvern));
    stop_fights(&mut h);
    engage(&mut h, jack);
    for id in &second {
        assert!(defeat(&mut h, *id));
    }
    ticks(&mut h, 1);
    assert!(first
        .iter()
        .all(|id| super::limbus_actions::up(&h.state, *id)));
    // Seven minutes after the first engagement the next boss in turn (Dee
    // Wapa after Jackbodokk) is set on the character.
    assert!(!logged(&h, Event::Turned));
    ticks(&mut h, 7 * 60 * 60);
    assert!(logged(&h, Event::Turned));
    // Dee Wapa at half HP calls its avatar.
    stop_fights(&mut h);
    let (avatar, elemental) = (0x0102_611a, 0x0102_6119);
    assert!(!super::limbus_actions::up(&h.state, avatar));
    assert!(!super::limbus_actions::up(&h.state, elemental));
    engage(&mut h, dee);
    ticks(&mut h, 1);
    assert!(!super::limbus_actions::up(&h.state, avatar));
    // Dee Wapa fighting calls his Yagudo's Elemental (and again once it
    // falls, as Pee Qoho's).
    assert!(super::limbus_actions::up(&h.state, elemental));
    assert!(defeat(&mut h, elemental));
    ticks(&mut h, 1);
    assert!(super::limbus_actions::up(&h.state, elemental));
    wound(&mut h, dee, 40);
    ticks(&mut h, 1);
    assert!(super::limbus_actions::up(&h.state, avatar));
    stop_fights(&mut h);
    // The bosses fall: two time crates where they fell, then the loot.
    let before = h.state.limbus_run.unwrap().remaining();
    for (n, boss) in [jack, naqba, dee].into_iter().enumerate() {
        assert!(defeat(&mut h, boss));
        let run = h.state.limbus_run.unwrap();
        assert!(run.crate_shown(0x0102_6107));
        assert_eq!(run.crate_shown(0x0102_6108), n >= 1);
        assert_eq!(run.crate_shown(0x0102_6106), n >= 2);
    }
    assert!(super::limbus_actions::talk(h.state.as_mut(), 0x0102_6107));
    assert!(h.state.limbus_run.unwrap().remaining() > before);
    // The supports' calls end with their bosses.
    let standing: Vec<u32> = s
        .mobs
        .iter()
        .filter(|m| super::limbus_actions::up(&h.state, m.id))
        .map(|m| m.id)
        .collect();
    for id in standing {
        assert!(defeat(&mut h, id));
    }
    ticks(&mut h, 60);
    assert!(s
        .mobs
        .iter()
        .all(|m| !super::limbus_actions::up(&h.state, m.id)));
    assert!(super::limbus_actions::talk(h.state.as_mut(), 0x0102_6106));
    assert!(logged(&h, Event::Won(i as u8)));
    ticks(&mut h, ls::EXIT_DELAY);
    h.settle_limbus();
    assert!(h.state.limbus_run.is_none());
    assert!(s.mobs.iter().all(|m| !h.state.quest_spawn_present(m.id)));
    assert!(h.state.player.position.distance(ls::engine(s.win)) < 9.);
    assert!(h.state.inventory.count(Item::AncientBeastcoin) >= 5);
}

/// Central Apollyon's Gunpod: Proto-Omega ejects it 124 seconds into its
/// fight, and at a quarter of its HP every five minutes while none stands.
#[test]
fn proto_omega_ejects_its_gunpods() {
    let mut h = enter_sector("ca", lb::RED_CARD);
    let (omega, pod) = (0x0102_6104, 0x0102_6105);
    assert!(h.state.quest_spawn_present(pod));
    assert!(!h.state.npc_visible(pod));
    engage(&mut h, omega);
    // (The engaging tick counts the fight's first.)
    ticks(&mut h, 124 * 60);
    assert!(!super::limbus_actions::up(&h.state, pod));
    ticks(&mut h, 1);
    assert!(super::limbus_actions::up(&h.state, pod));
    assert!(h.state.npc_visible(pod));
    assert!(defeat(&mut h, pod));
    // At a quarter of its HP: again (once its body is back).
    wound(&mut h, omega, 20);
    ticks(&mut h, 1);
    assert!(super::limbus_actions::up(&h.state, pod));
    assert!(defeat(&mut h, pod));
    // Five minutes later, again.
    ticks(&mut h, 299 * 60);
    assert!(!super::limbus_actions::up(&h.state, pod));
    ticks(&mut h, 60);
    assert!(super::limbus_actions::up(&h.state, pod));
    stop_fights(&mut h);
}

/// SE Apollyon's Evil Armory cannot be targeted until the first Flying
/// Spear falls.
#[test]
fn evil_armory_is_untargetable_until_a_spear_falls() {
    let mut h = enter_sector("se", lb::BLACK_CARD);
    let armory = 0x0102_60a8;
    assert_eq!(
        h.state.encounter_target_blocker(armory),
        Some("It cannot be targeted yet")
    );
    assert!(defeat(&mut h, 0x0102_60a9));
    assert_ne!(
        h.state.encounter_target_blocker(armory),
        Some("It cannot be targeted yet")
    );
}

/// Central Temenos's 2nd Floor end to end: the module offers it with the
/// White Card and the Scarlet Chip (the Eastern Tower's). An elemental's
/// fall strikes down the elemental weak to it, whose Mystic Avatar stands
/// where it stood; that avatar's fall strikes down the next. Mystic Avatar
/// Carbuncle's fall shows the loot crate, which pays the Cerulean Chip.
#[test]
fn central_temenos_2nd_floor_can_be_cleared() {
    let i = index("c2");
    let s = &ls::sectors()[i];
    let mut h = enter_sector("c2", lb::WHITE_CARD);
    assert_eq!(s.chips, [Item::ScarletChip as u16]);
    let (fire, ice, air, shiva, garuda) = (
        0x0102_5109,
        0x0102_510a,
        0x0102_510b,
        0x0102_5110,
        0x0102_5111,
    );
    assert!(!h.state.quest_spawn_present(shiva));
    // The Fire Elemental falls: the Ice Elemental is struck down and Shiva
    // stands where it stood.
    assert!(defeat(&mut h, fire));
    assert!(logged(&h, Event::Struck));
    assert!(!super::limbus_actions::up(&h.state, ice));
    assert!(super::limbus_actions::up(&h.state, shiva));
    h.settle_limbus();
    assert!(h.state.quest_spawn_present(shiva));
    let stood = h.state.area_actor_position(shiva);
    assert!(
        stood
            .xz()
            .distance(ls::engine(s.mobs[s.mob_index(ice).unwrap()].at).xz())
            < 9.
    );
    // Shiva falls: the Air Elemental is struck down, Garuda stands.
    assert!(defeat(&mut h, shiva));
    assert!(!super::limbus_actions::up(&h.state, air));
    assert!(super::limbus_actions::up(&h.state, garuda));
    h.settle_limbus();
    let (shown, opened) = clear(&mut h);
    assert_eq!((shown.len(), opened), (1, 0));
    assert!(got(&h, Item::CeruleanChip));
    assert!(h.state.inventory.count(Item::AncientBeastcoin) >= 6);
}

/// Central Temenos's 4th Floor end to end: the module offers it with the
/// White Card and the Silver, Cerulean and Orchid Chips. Its three crate
/// groups stand from the entry, each dealt one item crate; opening any
/// crate of a group empties the rest, and one not the item crate rouses a
/// monster drawn from the group's set where it stood, set on the character.
/// Proto-Ultima's engagement empties every crate left; its fall shows the
/// loot crate (Ultima's parts).
#[test]
fn central_temenos_4th_floor_can_be_cleared() {
    let i = index("c4");
    let s = &ls::sectors()[i];
    let mut h = enter_sector("c4", lb::WHITE_CARD);
    assert_eq!(s.chips, [1907, 1908, 1986]);
    let run = h.state.limbus_run.unwrap();
    for deal in &s.deals {
        assert!(deal.iter().all(|c| run.crate_shown(*c)));
        let items = deal
            .iter()
            .filter(|c| run.kind_of(**c) == Some(CrateKind::Item))
            .count();
        assert_eq!(items, 1);
    }
    // The first group: a crate other than the item crate rouses one of
    // Kingslayer Doggvdegg, Ji'Gho Ageless and Koo Buzu where it stands.
    let deal = &s.deals[0];
    let other = *deal
        .iter()
        .find(|c| run.kind_of(**c) == Some(CrateKind::Mystic))
        .unwrap();
    let at = h
        .state
        .npcs
        .iter()
        .find(|n| n.id == other)
        .unwrap()
        .position;
    walk_to(&mut h, at + Vec3::new(2., 0., 0.));
    assert!(super::limbus_actions::talk(h.state.as_mut(), other));
    assert!(logged(&h, Event::Summoned));
    for c in deal.iter().filter(|c| **c != other) {
        assert!(super::limbus_actions::talk(h.state.as_mut(), *c));
        assert_eq!(page(&h, *c), lb::text::EMPTY);
    }
    h.settle_limbus();
    let roused: Vec<u32> = group_ids(s, 2)
        .into_iter()
        .filter(|id| super::limbus_actions::up(&h.state, *id))
        .collect();
    assert_eq!(roused.len(), 1);
    assert!(h.state.quest_spawn_present(roused[0]));
    assert!(
        h.state
            .area_actor_position(roused[0])
            .xz()
            .distance(at.xz())
            < 9.
    );
    assert!(fighting(&h, roused[0]));
    stop_fights(&mut h);
    assert!(defeat(&mut h, roused[0]));
    // The second group: its item crate pays the floor's loot and empties
    // the rest.
    let run = h.state.limbus_run.unwrap();
    let item = *s.deals[1]
        .iter()
        .find(|c| run.kind_of(**c) == Some(CrateKind::Item))
        .unwrap();
    let coins = h.state.inventory.count(Item::AncientBeastcoin);
    assert!(super::limbus_actions::talk(h.state.as_mut(), item));
    assert!(h.state.inventory.count(Item::AncientBeastcoin) >= coins + 5);
    assert!(s.deals[1]
        .iter()
        .all(|c| h.state.limbus_run.unwrap().crate_opened(*c)));
    // Proto-Ultima engages: the third group's crates vanish.
    let ultima = 0x0102_50c6;
    engage(&mut h, ultima);
    ticks(&mut h, 1);
    assert!(logged(&h, Event::Vanished));
    assert!(s.deals[2]
        .iter()
        .all(|c| h.state.limbus_run.unwrap().crate_opened(*c)));
    stop_fights(&mut h);
    assert!(defeat(&mut h, ultima));
    let loot = s.crates.iter().find(|c| c.kind == CrateKind::Loot).unwrap();
    assert!(super::limbus_actions::talk(h.state.as_mut(), loot.id));
    assert!(logged(&h, Event::Won(i as u8)));
    assert!(
        got(&h, Item::UltimasCerebrum)
            || got(&h, Item::UltimasClaw)
            || got(&h, Item::UltimasLeg)
            || got(&h, Item::UltimasTail)
    );
    ticks(&mut h, ls::EXIT_DELAY);
    h.settle_limbus();
    assert!(h.state.limbus_run.is_none());
    assert!(s.mobs.iter().all(|m| !h.state.quest_spawn_present(m.id)));
}

/// Central Temenos's 3rd Floor's pets: Pee Qoho calls its elemental as it
/// fights (again once it falls), and its avatar at half HP; Grognard Impaler
/// calls its wyvern at half HP.
#[test]
fn central_temenos_3rd_floors_masters_call_their_pets() {
    let mut h = enter_sector("c3", lb::WHITE_CARD);
    let (pee, impaler) = (0x0102_50ef, 0x0102_50f7);
    let (elemental, avatar, wyvern) = (0x0102_50f0, 0x0102_50f1, 0x0102_50f8);
    for id in [elemental, avatar, wyvern] {
        assert!(h.state.quest_spawn_present(id));
        assert!(!super::limbus_actions::up(&h.state, id));
    }
    engage(&mut h, pee);
    ticks(&mut h, 1);
    assert!(super::limbus_actions::up(&h.state, elemental));
    assert!(!super::limbus_actions::up(&h.state, avatar));
    assert!(defeat(&mut h, elemental));
    ticks(&mut h, 1);
    assert!(super::limbus_actions::up(&h.state, elemental));
    wound(&mut h, pee, 45);
    ticks(&mut h, 1);
    assert!(super::limbus_actions::up(&h.state, avatar));
    stop_fights(&mut h);
    engage(&mut h, impaler);
    ticks(&mut h, 1);
    assert!(!super::limbus_actions::up(&h.state, wyvern));
    wound(&mut h, impaler, 50);
    ticks(&mut h, 1);
    assert!(super::limbus_actions::up(&h.state, wyvern));
    stop_fights(&mut h);
}

/// Central Temenos's 4th Floor's Koo Buzu the Theomanic, roused by a crate
/// and set on the character at once, has his Yagudo's Elemental join the
/// area with him (a monster's pet, `crate::monster_pets`, not a reserve
/// group: it stands by the crate that roused him) and calls it as he
/// fights, beside him; it falls with him, paying nothing.
#[test]
fn koo_buzu_calls_his_elemental_where_a_crate_rouses_him() {
    let i = index("c4");
    let s = &ls::sectors()[i];
    let (koo, elemental) = (0x0102_50dc, 0x0102_50dd);
    let mut found = None;
    for seed in 0..60u64 {
        let mut h = enter_sector_with("c4", lb::WHITE_CARD, true);
        assert!(!h.state.quest_spawn_present(elemental));
        // A run whose first group's crate rouses Koo Buzu.
        h.state.as_mut().limbus_run = ls::Run::open(i, seed);
        let run = h.state.limbus_run.unwrap();
        let other = *s.deals[0]
            .iter()
            .find(|c| run.kind_of(**c) == Some(CrateKind::Mystic))
            .unwrap();
        let at = h
            .state
            .npcs
            .iter()
            .find(|n| n.id == other)
            .unwrap()
            .position;
        walk_to(&mut h, at + Vec3::new(2., 0., 0.));
        assert!(super::limbus_actions::talk(h.state.as_mut(), other));
        if super::limbus_actions::up(&h.state, koo) {
            found = Some((h, at));
            break;
        }
    }
    let (mut h, at) = found.expect("a crate rouses Koo Buzu");
    h.settle_limbus();
    assert!(h.state.quest_spawn_present(koo));
    assert!(fighting(&h, koo));
    let by = h.state.area_actor_position(koo);
    assert!(by.xz().distance(at.xz()) < 9.);
    // His elemental joined with him, unseen, beside the crate.
    assert!(h.state.quest_spawn_present(elemental));
    assert!(!h.state.npc_visible(elemental));
    assert!(h.state.area_actor_position(elemental).distance(by) < 8.);
    // As he fights he calls it, beside him and set on the character.
    step(&mut h);
    assert!(h.state.monster_pets.up(elemental));
    assert!(h.state.npc_visible(elemental));
    assert!(fighting(&h, elemental));
    assert!(
        h.state
            .area_actor_position(elemental)
            .xz()
            .distance(by.xz())
            <= 5.
    );
    assert!(line_logged(&h, "A foe calls its pet!"));
    // He falls: it falls with him, paying nothing.
    let wins = h.state.progression.wins;
    win(&mut h, koo);
    step(&mut h);
    assert!(!h.state.monster_pets.up(elemental));
    assert!(!fighting(&h, elemental));
    assert!(line_logged(&h, "A pet falls with its master!"));
    assert_eq!(h.state.progression.wins, wins + 1);
}

// ---- Central Temenos's Basement: risers --------------------------------

/// Central Temenos's Basement end to end: the module offers it with the
/// White Card and the Metal Chip; its 27 Temenos Aerns stand from the
/// entry, their masters' pets join unseen. An Aern's fall may raise it: it
/// leaves the field and 12 seconds later rises where it fell, until its
/// last fall (at most five rises); each fall pays an Ancient Beastcoin and
/// one more for each rise before it, up to three. Six marked Aerns' last
/// falls add 5 minutes each; the last Aern's last fall stands the Temenos
/// Ghrah where it fell, whose fall shows the loot crate. (The character
/// stands far off, so no risen Aern is set on it.)
#[test]
fn central_temenos_basement_can_be_cleared() {
    let i = index("cb");
    let s = &ls::sectors()[i];
    let site = wn::site_for(s.zone, s.entry).unwrap().clone();
    let choice = wn::Choice::Limbus(ls::ENTER + i as u8);
    let mut h = sector_host("cb");
    h.state.quest_log.give_key(lb::COSMO_CLEANSE);
    h.state.quest_log.give_key(lb::WHITE_CARD);
    assert_eq!(
        h.state.limbus_blocker(&site, choice).as_deref(),
        Some("Requires a Metal Chip")
    );
    let mut h = enter_sector("cb", lb::WHITE_CARD);
    assert_eq!(s.chips, [Item::MetalChip as u16]);
    let ghrah = 0x0102_5140;
    let aerns = group_ids(s, 1);
    assert_eq!(aerns.len(), 27);
    for m in &s.mobs {
        assert_eq!(h.state.quest_spawn_present(m.id), m.id != ghrah);
        assert_eq!(super::limbus_actions::up(&h.state, m.id), m.group == 1);
        assert_eq!(h.state.npc_visible(m.id), m.group == 1, "{:#010x}", m.id);
    }
    walk_to(&mut h, ls::engine(s.win));
    // Every Aern falls until its last fall.
    let coins = h.state.inventory.count(Item::AncientBeastcoin);
    let before = h.state.limbus_run.unwrap().remaining();
    let (mut falls, mut paid, mut extended) = (0u32, 0u32, 0u32);
    let mut last = Vec3::ZERO;
    // (The first row's last: the test host's banded floors roof the
    // places of the upper rows.)
    for id in aerns.iter().rev() {
        loop {
            let run = h.state.limbus_run.unwrap();
            let risen = run.rises(*id);
            last = h.state.area_actor_position(*id);
            assert!(defeat(&mut h, *id), "{id:#010x}");
            falls += 1;
            paid += 1 + u32::from(risen.min(3));
            let run = h.state.limbus_run.unwrap();
            if !run.is_down(*id) {
                assert!(run.is_defeated(*id));
                if run.is_marked(*id) {
                    extended += 1;
                    assert!(logged(&h, Event::Extended(5, run.minutes_left())));
                }
                break;
            }
            // Down: unseen, neither standing nor defeated, until it rises.
            assert!(!super::limbus_actions::up(&h.state, *id));
            assert!(!h.state.npc_visible(*id));
            assert!(!run.is_defeated(*id));
            ticks(&mut h, 12 * 60 - 1);
            assert!(!super::limbus_actions::up(&h.state, *id));
            ticks(&mut h, 1);
            assert!(super::limbus_actions::up(&h.state, *id));
            assert!(h.state.npc_visible(*id));
            assert!(logged(&h, Event::Rose));
            assert!(!fighting(&h, *id));
        }
        assert!(h.state.limbus_run.unwrap().rises(*id) <= 5);
    }
    let run = h.state.limbus_run.unwrap();
    let rose = falls - aerns.len() as u32;
    let rises: u32 = aerns.iter().map(|id| u32::from(run.rises(*id))).sum();
    assert_eq!(rises, rose);
    assert!(rose > 0);
    // Six marked Aerns added 5 minutes each (the clock ran 12 seconds a
    // rise).
    assert_eq!(extended, 6);
    assert_eq!(run.remaining(), before + 6 * 5 * 60 * 60 - rose * 12 * 60);
    assert_eq!(
        u32::from(h.state.inventory.count(Item::AncientBeastcoin) - coins),
        paid
    );
    // The Temenos Ghrah stands where the last Aern fell.
    assert!(run.up(ghrah));
    h.settle_limbus();
    assert!(h.state.quest_spawn_present(ghrah));
    assert!(h.state.area_actor_position(ghrah).xz().distance(last.xz()) < 9.);
    let loot = s.crates.iter().find(|c| c.kind == CrateKind::Loot).unwrap();
    assert!(!h.state.limbus_run.unwrap().crate_shown(loot.id));
    assert!(defeat(&mut h, ghrah));
    assert!(h.state.limbus_run.unwrap().crate_shown(loot.id));
    assert!(super::limbus_actions::talk(h.state.as_mut(), loot.id));
    assert!(logged(&h, Event::Won(i as u8)));
    assert!(h.state.inventory.count(Item::AncientBeastcoin) >= coins + paid as u16 + 7);
    ticks(&mut h, ls::EXIT_DELAY);
    h.settle_limbus();
    assert!(h.state.limbus_run.is_none());
    assert!(s.mobs.iter().all(|m| !h.state.quest_spawn_present(m.id)));
    assert!(h.state.player.position.distance(ls::engine(s.win)) < 9.);
}

/// A risen Aern stands where it fell, seen again, and is set on the
/// character near it.
#[test]
fn a_risen_aern_stands_and_fights() {
    let mut h = enter_sector("cb", lb::WHITE_CARD);
    let s = &ls::sectors()[index("cb")];
    // The first Aern whose fall raises it (the run's seed draws).
    let mut risen = None;
    for id in group_ids(s, 1) {
        let at = h.state.area_actor_position(id);
        assert!(defeat(&mut h, id));
        if h.state.limbus_run.unwrap().is_down(id) {
            risen = Some((id, at));
            break;
        }
    }
    let (id, at) = risen.expect("an Aern that rises");
    walk_to(&mut h, at + Vec3::new(3., 0., 0.));
    ticks(&mut h, 12 * 60);
    assert!(super::limbus_actions::up(&h.state, id));
    assert!(h.state.npc_visible(id));
    assert!(fighting(&h, id));
    let r = h.state.round_for_actor(id).unwrap();
    assert_eq!(r.enemy_hp, r.max_hp());
    assert!(h.state.area_actor_position(id).xz().distance(at.xz()) < 1.);
    assert_eq!(h.state.limbus_run.unwrap().rises(id), 1);
    stop_fights(&mut h);
}

/// Central Temenos's Basement's masters call their pets: a dragoon its
/// Wynav at half HP (Call Wyvern), a beastmaster its Euvhi as it fights
/// (Call Beast), a summoner its elemental as it fights and its avatar at
/// half HP (Astral Flow).
#[test]
fn central_temenos_basements_masters_call_their_pets() {
    let mut h = enter_sector("cb", lb::WHITE_CARD);
    let (drg, wynav) = (0x0102_511f, 0x0102_5120);
    let (bst, euvhi) = (0x0102_5122, 0x0102_5123);
    let (smn, elemental, avatar) = (0x0102_512a, 0x0102_512b, 0x0102_512c);
    for id in [wynav, euvhi, elemental, avatar] {
        assert!(h.state.quest_spawn_present(id));
        assert!(!super::limbus_actions::up(&h.state, id));
        assert!(!h.state.npc_visible(id));
    }
    engage(&mut h, drg);
    ticks(&mut h, 1);
    assert!(!super::limbus_actions::up(&h.state, wynav));
    wound(&mut h, drg, 50);
    ticks(&mut h, 1);
    assert!(super::limbus_actions::up(&h.state, wynav));
    stop_fights(&mut h);
    engage(&mut h, bst);
    ticks(&mut h, 1);
    assert!(super::limbus_actions::up(&h.state, euvhi));
    assert!(defeat(&mut h, euvhi));
    ticks(&mut h, 1);
    assert!(super::limbus_actions::up(&h.state, euvhi));
    stop_fights(&mut h);
    engage(&mut h, smn);
    ticks(&mut h, 1);
    assert!(super::limbus_actions::up(&h.state, elemental));
    assert!(!super::limbus_actions::up(&h.state, avatar));
    wound(&mut h, smn, 45);
    ticks(&mut h, 1);
    assert!(super::limbus_actions::up(&h.state, avatar));
    stop_fights(&mut h);
}

/// A risen monster's share of HP: a rule under 100 percent starts its fight
/// there (`reraise_actions::rise`); at 100 it stands whole.
#[test]
fn a_risen_monster_fights_at_its_share_of_hp() {
    let mut h = enter_sector("cb", lb::WHITE_CARD);
    let id = 0x0102_511d;
    let at = h.state.area_actor_position(id);
    walk_to(&mut h, at + Vec3::new(3., 0., 0.));
    assert!(super::reraise_actions::ready(&h.state, id));
    assert!(super::reraise_actions::rise(
        h.state.as_mut(),
        id,
        Some(at),
        40
    ));
    let r = h.state.round_for_actor(id).unwrap();
    assert!(r.active());
    assert_eq!(r.enemy_hp, (u32::from(r.max_hp()) * 40 / 100) as u16);
    assert!(!super::reraise_actions::ready(&h.state, id));
    // Already fighting: not set on again.
    assert!(!super::reraise_actions::rise(
        h.state.as_mut(),
        id,
        None,
        40
    ));
    stop_fights(&mut h);
    let other = 0x0102_511e;
    let at = h.state.area_actor_position(other);
    walk_to(&mut h, at + Vec3::new(3., 0., 0.));
    assert!(super::reraise_actions::rise(
        h.state.as_mut(),
        other,
        None,
        100
    ));
    let r = h.state.round_for_actor(other).unwrap();
    assert_eq!(r.enemy_hp, r.max_hp());
    stop_fights(&mut h);
}

// ---- Pets and their masters (`crate::monster_pets`) -----------------------

/// One whole authority tick (`Authority::advance`), the character kept
/// whole.
fn step(h: &mut Authority) {
    let caps = crate::resources::caps(h.state.career);
    h.state.as_mut().health.hp = caps.hp;
    h.advance(1. / 60.).unwrap();
}

/// Win the character's fight with its focus `id` as the authority settles
/// a won fight (its last blow landed).
fn win(h: &mut Authority, id: u32) {
    let state = h.state.as_mut();
    let mut round = state.practice.unwrap();
    assert_eq!(round.opponent, crate::practice::Opponent::Area(id));
    assert!(round.active());
    round.enemy_hp = 0;
    round.finish(crate::practice::Outcome::Won);
    state.practice = Some(round);
    state.area_combat.resolve(Some(round));
    state
        .area_motion
        .resolve(state.area.as_deref(), &state.area_combat, Some(round));
    award_victory(state).unwrap();
}

fn wins_logged(h: &Authority) -> usize {
    h.state
        .battle
        .entries()
        .iter()
        .filter(|e| matches!(e.kind, crate::battle::Kind::Won { .. }))
        .count()
}

fn line_logged(h: &Authority, line: &'static str) -> bool {
    h.state
        .battle
        .entries()
        .iter()
        .any(|e| e.kind == crate::battle::Kind::LimitBreakEvent(line))
}

/// A summoner's pet falls with its master: Pee Qoho the Python's elemental,
/// fighting the character, ends its fight fallen as Pee Qoho falls, paying
/// nothing (no EXP, no win counted), and is gone from the run.
#[test]
fn a_summoners_elemental_falls_with_its_master() {
    let mut h = enter_sector_with("c3", lb::WHITE_CARD, true);
    let (pee, elemental) = (0x0102_50ef, 0x0102_50f0);
    engage(&mut h, pee);
    ticks(&mut h, 1);
    assert!(super::limbus_actions::up(&h.state, elemental));
    assert!(
        fighting(&h, elemental),
        "the elemental is set on the character"
    );
    let (logged_wins, wins) = (wins_logged(&h), h.state.progression.wins);
    win(&mut h, pee);
    assert!(h.state.limbus_run.unwrap().is_defeated(pee));
    assert_eq!(wins_logged(&h), logged_wins + 1);
    // Its fall is answered at the next tick.
    step(&mut h);
    assert!(!fighting(&h, elemental));
    let r = h.state.round_for_actor(elemental);
    assert!(r.is_none_or(|r| r.outcome == crate::practice::Outcome::Won && r.enemy_hp == 0));
    assert!(h.state.area_combat.remaining(elemental).unwrap() > 0);
    assert!(h.state.limbus_run.unwrap().is_defeated(elemental));
    assert!(!super::limbus_actions::up(&h.state, elemental));
    assert!(!h.state.npc_visible(elemental));
    assert!(line_logged(&h, "A pet falls with its master!"));
    // Nothing paid for the pet: Pee Qoho's own win only.
    assert_eq!(wins_logged(&h), logged_wins + 1);
    assert_eq!(h.state.progression.wins, wins + 1);
    assert_eq!(h.state.monster_pets, Default::default());
    // Pee Qoho fallen, the elemental is not called again.
    for _ in 0..30 {
        step(&mut h);
    }
    assert!(!super::limbus_actions::up(&h.state, elemental));
}

/// A summoner's pet standing out of any fight leaves at once as its master
/// falls (the Northern Tower's Kindred Summoner and its elemental, standing
/// from the entry).
#[test]
fn an_idle_summoners_elemental_leaves_with_its_master() {
    let mut h = enter_sector("tn", lb::WHITE_CARD);
    let (summoner, elemental) = (0x0102_501f, 0x0102_5020);
    assert!(super::limbus_actions::up(&h.state, elemental));
    engage(&mut h, summoner);
    assert!(!fighting(&h, elemental));
    win(&mut h, summoner);
    step(&mut h);
    assert!(h.state.limbus_run.unwrap().is_defeated(elemental));
    assert!(!h.state.npc_visible(elemental));
    assert!(!line_logged(&h, "A pet falls with its master!"));
}

/// A dragoon's pet stays: Grognard Impaler's wyvern fights on after its
/// master falls, and leaves without a fall once its fight is over.
#[test]
fn a_dragoons_wyvern_fights_on_then_leaves() {
    let mut h = enter_sector_with("c3", lb::WHITE_CARD, true);
    let (impaler, wyvern) = (0x0102_50f7, 0x0102_50f8);
    engage(&mut h, impaler);
    wound(&mut h, impaler, 50);
    ticks(&mut h, 1);
    assert!(fighting(&h, wyvern));
    win(&mut h, impaler);
    for _ in 0..10 {
        step(&mut h);
    }
    // It fights on, standing.
    assert!(fighting(&h, wyvern));
    assert!(super::limbus_actions::up(&h.state, wyvern));
    assert_eq!(h.state.monster_pets.orphans(), [wyvern]);
    // Its fight ends without a fall: it leaves.
    let state = h.state.as_mut();
    let mut r = state.round_for_actor(wyvern).unwrap();
    r.finish(crate::practice::Outcome::Stopped);
    super::store_control_round(state, r).unwrap();
    let wins = h.state.progression.wins;
    step(&mut h);
    assert!(!super::limbus_actions::up(&h.state, wyvern));
    assert!(h.state.limbus_run.unwrap().is_defeated(wyvern));
    assert!(line_logged(&h, "A pet leaves its fallen master's side."));
    assert_eq!(h.state.progression.wins, wins);
    assert!(h.state.monster_pets.orphans().is_empty());
}

/// A Basement summoner Aern's elemental falls at each of its master's
/// falls, a rising one too; a risen summoner calls it again as it fights.
#[test]
fn a_rising_summoner_aerns_elemental_falls_each_fall() {
    let mut h = enter_sector_with("cb", lb::WHITE_CARD, true);
    let (smn, elemental) = (0x0102_512a, 0x0102_512b);
    let mut falls = 0;
    loop {
        if !fighting(&h, smn) {
            engage(&mut h, smn);
        }
        ticks(&mut h, 1);
        assert!(fighting(&h, elemental));
        let at = h.state.area_actor_position(smn);
        win(&mut h, smn);
        falls += 1;
        step(&mut h);
        assert!(!fighting(&h, elemental));
        assert!(!super::limbus_actions::up(&h.state, elemental));
        let run = h.state.limbus_run.unwrap();
        if !run.is_down(smn) {
            assert!(run.is_defeated(smn));
            break;
        }
        assert!(falls <= 5);
        // It rises where it fell, set on the character, and calls its
        // elemental again once the elemental's body is back.
        h.state
            .as_mut()
            .move_battlefield_player(at + Vec3::new(3., 0., 0.), at);
        let mut back = false;
        for _ in 0..20 * 60 {
            step(&mut h);
            if fighting(&h, smn) && fighting(&h, elemental) {
                back = true;
                break;
            }
        }
        assert!(back, "the risen summoner fights with its elemental");
        // The summoner is the character's focus again.
        stop_fights(&mut h);
        h.state.as_mut().practice = None;
        engage(&mut h, smn);
    }
    stop_fights(&mut h);
}
