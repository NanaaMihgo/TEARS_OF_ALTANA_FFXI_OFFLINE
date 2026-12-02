//! Limbus's sectors in play (`crate::limbus_sectors`): NW Apollyon from its
//! entry vortex to its loot crate, its clock and a restore inside it; SW,
//! SE, NE and Central Apollyon and Temenos's Northern, Western and Eastern
//! Towers from their entries to their loot crates.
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
    let i = index(key);
    let s = &ls::sectors()[i];
    let mut h = sector_host(key);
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
    assert_eq!(menu.entries.len(), 5);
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
    assert_eq!(labels.len(), 3);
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
    assert_eq!(h.state.limbus_menu(&site).unwrap().entries.len(), 5);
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
