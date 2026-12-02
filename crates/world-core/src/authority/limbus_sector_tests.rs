//! Limbus's sectors in play (`crate::limbus_sectors`): NW Apollyon from its
//! entry vortex to its loot crate, its clock and a restore inside it.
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
    assert_eq!(menu.entries.len(), 1);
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
    assert!(logged(&h, Event::Entered(nw() as u8)));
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
