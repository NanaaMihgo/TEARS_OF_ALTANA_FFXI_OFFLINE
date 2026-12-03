//! Nyzul Isle Investigation in the authority: the Sage's orders, the
//! Alzadaal seal, the disc and the floor menu, each objective cleared, the
//! Rune of Transfer up and out, the tokens and the disc's floor kept across
//! a save, and the failure.
use super::*;
use crate::collision::CollisionWorld;
use crate::nyzul as nz;
use crate::warp_network as wn;

const WHITEGATE: u16 = 50;
const ALZADAAL: u16 = 72;
const NYZUL: u16 = 77;

/// An area of `zone` on a wide flat floor at the height of `at` (engine
/// frame), a level-`level` campaign character standing beside it.
fn host(zone: u16, at: Vec3, level: u8) -> Authority {
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == zone)
        .unwrap()
        .scene;
    let spawn = at + Vec3::new(0., 0., 3.);
    let area = std::sync::Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene,
                area_ordinal: zone,
                entity_slot: 6964,
                entity_source: 91,
                area_source: 92,
            },
            Vec::new(),
            spawn,
        )
        .unwrap(),
    );
    let (x, y, z) = (at.x, at.y, at.z);
    let h = 1200.;
    let mut a = Authority::new_area(
        CollisionWorld::new([
            [[x - h, y, z - h], [x + h, y, z + h], [x + h, y, z - h]],
            [[x - h, y, z - h], [x - h, y, z + h], [x + h, y, z + h]],
        ]),
        Vec2::new(spawn.x, spawn.z),
        scene,
        area,
    )
    .unwrap();
    let mut c = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    // Past 50 the limit breaks (a host at 50 or below keeps a career a
    // save restores).
    let unlocks = if level > 50 {
        &[
            crate::jobs::Career::unlock_first_limit_break,
            crate::jobs::Career::unlock_mountains,
            crate::jobs::Career::unlock_crests,
            crate::jobs::Career::unlock_clouds,
            crate::jobs::Career::unlock_stars,
        ][..]
    } else {
        &[][..]
    };
    for unlock in unlocks {
        unlock(&mut c).unwrap();
    }
    if level > 1 {
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
    }
    a.state.as_mut().career = c;
    assert_eq!(a.state.warp_level(), level);
    a.state.as_mut().wallet = a.state.wallet.prepare();
    a
}

/// Immortal Sentries done: the PSC Wildcat Badge held (rank 1).
fn sentries(h: &mut Authority) {
    let mut aht = crate::mission_line::AhtUrhganProgress::default();
    let mut keys = h.state.key_items;
    let fields = crate::battlefield::Ledger::default();
    while aht.completed() <= crate::mission_line::IMMORTAL_SENTRIES {
        assert!(aht.complete(&mut keys, &fields).unwrap());
    }
    let s = h.state.as_mut();
    s.aht = aht;
    s.key_items = keys;
}

fn shown(h: &Authority) -> Option<(u16, [i32; 8])> {
    match h.state.resident_talk?.show {
        crate::lsb_talk::Show::Event { event, params } => Some((event, params)),
        _ => None,
    }
}

fn answer(h: &mut Authority, event: u16, option: i32) -> bool {
    let zone = h.state.area.as_ref().unwrap().binding().area_ordinal;
    event_answer_actions::answer(h.state.as_mut(), zone, event, true, option, 60)
}

fn arrival(h: &Authority) -> Option<(u8, wn::Point)> {
    h.state
        .warp_request
        .filter(|r| r.key.network == wn::Network::Assault)
        .and_then(|r| wn::destination(r.key).map(|d| (r.key.index, d.arrival)))
}

fn lines(h: &Authority) -> Vec<nz::Event> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::Nyzul(a) => Some(a),
            _ => None,
        })
        .collect()
}

/// A character in the entry room with a run opened from `seed` (the
/// orders spent, mission 51 entered).
fn inside(seed: u64) -> Authority {
    let mut h = unranked(seed);
    sentries(&mut h);
    h
}

/// [`inside`] without the mission line's progress (a save of it asks the
/// line's missions and areas, which this host does not carry).
fn unranked(seed: u64) -> Authority {
    let t = nz::tables();
    // A floor at y 2: within 3 m of every spot (the layouts stand at
    // engine y 0, 0.5 and 4).
    let at = Vec3::new(t.entry.position.x, 2., t.entry.position.z);
    let mut h = host(NYZUL, at, 50);
    let st = h.state.as_mut();
    st.assault.take(nz::MISSION);
    st.assault.enter();
    st.nyzul_run = Some(nz::Run::open(seed));
    h
}

/// The floor under way.
fn floor(h: &Authority) -> nz::Floor {
    h.state.nyzul_run.as_ref().unwrap().floor.clone().unwrap()
}

/// The disc issued, the menu shown and group `group` chosen.
fn begin(h: &mut Authority, group: i32) {
    let start = nz::tables().start.0;
    if !h.state.quest_log.has_key(nz::DISC) {
        assert!(nyzul_actions::talk(h.state.as_mut(), start));
        assert!(h.state.quest_log.has_key(nz::DISC));
    }
    assert!(nyzul_actions::talk(h.state.as_mut(), start));
    assert_eq!(shown(h).unwrap().0, nz::MENU_EVENT);
    assert!(answer(h, nz::MENU_EVENT, group));
}

/// The Sorrowful Sage answers no rank with event 284; a ranked mercenary
/// with his menu, whose answer `1 | 51 << 4` spends the tag for the orders
/// and map; the Alzadaal seal then carries a character of level 75 in.
#[test]
fn the_sage_gives_the_orders_and_the_seal_leads_in() {
    let t = nz::tables();
    let sage = crate::lsb_npcs::row(t.sage).unwrap();
    let mut w = host(WHITEGATE, sage.position, 75);
    assert!(nyzul_actions::talk(w.state.as_mut(), t.sage));
    assert_eq!(shown(&w).map(|s| s.0), Some(nz::SAGE_CLOSED));
    sentries(&mut w);
    w.state.as_mut().quest_log.give_key(crate::assault::ID_TAG);
    w.state.as_mut().nyzul.credit(700);
    assert!(nyzul_actions::talk(w.state.as_mut(), t.sage));
    assert_eq!(
        shown(&w),
        Some((nz::SAGE_EVENT, [1, 1, 700, 0, 0, 0, 0, 0]))
    );
    // Another mission's number does nothing.
    assert!(answer(&mut w, nz::SAGE_EVENT, 1 | 50 << 4));
    assert!(!w.state.quest_log.has_key(nz::ORDERS));
    assert!(nyzul_actions::talk(w.state.as_mut(), t.sage));
    assert!(answer(&mut w, nz::SAGE_EVENT, 1 | 51 << 4));
    assert!(w.state.quest_log.has_key(nz::ORDERS) && w.state.quest_log.has_key(nz::MAP));
    assert!(!w.state.quest_log.has_key(crate::assault::ID_TAG));
    assert_eq!(w.state.assault.mission(), nz::MISSION);
    assert_eq!(lines(&w).last(), Some(&nz::Event::Orders));

    // The seal: refused below level 75, then in.
    let seal_at = Vec3::new(212., 0., 14.);
    let mut low = host(ALZADAAL, seal_at, 74);
    let st = low.state.as_mut();
    st.quest_log = w.state.quest_log;
    st.assault = w.state.assault;
    assert!(nyzul_actions::talk(low.state.as_mut(), t.seal));
    assert!(low.state.warp_request.is_none() && low.state.nyzul_run.is_none());
    let mut a = host(ALZADAAL, seal_at, 75);
    let st = a.state.as_mut();
    st.quest_log = w.state.quest_log;
    st.assault = w.state.assault;
    assert!(nyzul_actions::talk(a.state.as_mut(), t.seal));
    assert_eq!(arrival(&a), Some((nz::WAY_IN, t.entry)));
    assert!(!a.state.quest_log.has_key(nz::ORDERS));
    assert!(a.state.assault.entered());
    assert!(a.state.nyzul_run.as_ref().is_some_and(|r| r.start == 0));
    assert_eq!(lines(&a).last(), Some(&nz::Event::Entered));
    // The entry waits for its passage.
    nyzul_actions::tick(a.state.as_mut());
    assert!(a.state.nyzul_run.is_some());
    // Without the orders the seal is the Treasures of Aht Urhgan stand-in's.
    let mut plain = host(ALZADAAL, seal_at, 75);
    assert!(!nyzul_actions::talk(plain.state.as_mut(), t.seal));
}

/// The entry room's rune issues the disc, then shows the floor menu with
/// the tokens and the floors the disc reaches; a floor beyond the disc or
/// without the tokens is refused; floor 1 begins the run on its layout,
/// the character carried there and the floor's monsters joining.
#[test]
fn the_disc_and_the_menu_begin_the_run() {
    let mut h = inside(11);
    let start = nz::tables().start.0;
    assert!(h.state.npcs.iter().any(|n| n.id == start));
    assert!(nyzul_actions::talk(h.state.as_mut(), start));
    assert!(h.state.quest_log.has_key(nz::DISC));
    assert_eq!(lines(&h).last(), Some(&nz::Event::Disc));
    assert!(nyzul_actions::talk(h.state.as_mut(), start));
    assert_eq!(
        shown(&h),
        Some((
            nz::MENU_EVENT,
            [879, 0, 1, 0, 100, 200, 300, nz::menu_mask(0) as i32]
        ))
    );
    // Floor 6 is not reached yet.
    assert!(answer(&mut h, nz::MENU_EVENT, 2));
    assert_eq!(h.state.nyzul_run.as_ref().unwrap().start, 0);
    // Reached, but 500 tokens are wanting.
    let mut record = h.state.nyzul;
    record.record(1, 5);
    h.state.as_mut().nyzul = record;
    assert!(nyzul_actions::talk(h.state.as_mut(), start));
    assert!(answer(&mut h, nz::MENU_EVENT, 2));
    assert_eq!(lines(&h).last(), Some(&nz::Event::Insufficient));
    h.state.as_mut().nyzul.credit(600);
    assert!(nyzul_actions::talk(h.state.as_mut(), start));
    assert!(answer(&mut h, nz::MENU_EVENT, 2));
    assert_eq!(h.state.nyzul.tokens(), 100);
    let f = floor(&h);
    assert_eq!(f.number, 6);
    assert!(lines(&h).contains(&nz::Event::Welcome(6)));
    // The character stands by the floor's rune.
    let rune = nz::engine(f.rune());
    assert!(
        h.state.player.position.xz().distance(rune.xz()) < 10.,
        "{:?}",
        h.state.player.position
    );
    assert!(h
        .state
        .npcs
        .iter()
        .any(|n| n.id == nz::tables().runes[0] && n.position.xz().distance(rune.xz()) < 0.1));
    // Its monsters join the population at their spots.
    h.settle_nyzul();
    for m in &f.mobs {
        assert!(h.state.quest_spawn_present(m.id), "{:#010x}", m.id);
    }
}

/// Each objective is cleared by its own rule: the falls (the leader, the
/// specified enemy, the specified enemies, all enemies but the gears), the
/// lamps, the free floor's wait; each opens the Rune of Transfer, whose
/// answer 2 goes up a floor and whose answer 1 leaves with the tokens and
/// the disc's floor recorded, Rytaal settling the mission.
#[test]
fn every_objective_is_cleared_and_the_rune_pays() {
    let mut cleared = std::collections::HashSet::new();
    let mut paid = 0;
    for seed in 0..40u64 {
        let mut h = inside(seed);
        begin(&mut h, 1);
        let mut climbed = 0;
        loop {
            h.settle_nyzul();
            let f = floor(&h);
            cleared.insert(f.objective);
            let rune = nz::tables().runes[0];
            // The rune is sealed before the objective.
            assert!(nyzul_actions::talk(h.state.as_mut(), rune));
            assert!(h.state.event_answer.is_none() || shown(&h).unwrap().0 != nz::RUNE_EVENT);
            match f.objective {
                nz::Objective::Lamps => {
                    let mut idx: Vec<usize> = (0..f.lamps.len()).collect();
                    idx.sort_by_key(|i| f.lamps[*i].order);
                    for i in idx {
                        let id = nz::tables().lamps[i];
                        assert!(h.state.npcs.iter().any(|n| n.id == id));
                        assert!(nyzul_actions::talk(h.state.as_mut(), id));
                    }
                }
                nz::Objective::Free => {
                    for _ in 0..nz::tables().rules.free.2 * nz::TICKS_PER_SECOND {
                        nyzul_actions::tick(h.state.as_mut());
                    }
                }
                _ => {
                    for m in f.mobs.iter().filter(|m| m.part != nz::Part::Gear) {
                        assert!(nyzul_actions::up(&h.state, m.id));
                        assert!(nyzul_actions::defeated(h.state.as_mut(), m.id));
                        assert!(!nyzul_actions::up(&h.state, m.id));
                    }
                }
            }
            assert!(h.state.nyzul_run.as_ref().unwrap().done, "{f:?}");
            assert!(lines(&h).contains(&nz::Event::Complete(f.number)));
            assert!(nyzul_actions::talk(h.state.as_mut(), rune));
            assert_eq!(shown(&h).unwrap().0, nz::RUNE_EVENT);
            climbed += 1;
            if climbed == 6 {
                assert!(answer(&mut h, nz::RUNE_EVENT, 1));
                break;
            }
            assert!(answer(&mut h, nz::RUNE_EVENT, 2));
            assert_eq!(floor(&h).number, f.number + 1);
        }
        // Out: 5 x 200 + 210, the leader's 110 %; the disc records 6.
        let tokens = (5 * 200 + 210) * 110 / 100;
        assert_eq!(arrival(&h), Some((nz::WAY_OUT, nz::tables().exit)));
        assert_eq!(h.state.nyzul.tokens(), tokens);
        assert_eq!(h.state.nyzul.progress(), 6);
        assert!(h.state.nyzul_run.is_none());
        assert!(h.state.assault.complete());
        assert!(lines(&h).contains(&nz::Event::Tokens(tokens)));
        assert!(lines(&h).contains(&nz::Event::Recorded(6)));
        paid += 1;
    }
    assert_eq!(paid, 40);
    assert_eq!(cleared.len(), 6, "{cleared:?}");
}

/// The tokens and the disc's floor are kept in a save and come back; the
/// run (session state) does not, and a character restored in the rooms is
/// sent out.
#[test]
fn the_progress_is_saved_and_restored() {
    let mut h = unranked(5);
    h.state.as_mut().quest_log.give_key(nz::DISC);
    let mut r = h.state.nyzul;
    r.credit(3210);
    r.record(1, 25);
    h.state.as_mut().nyzul = r;
    // Group 6: floor 26 for 700 tokens.
    begin(&mut h, 6);
    assert_eq!(floor(&h).number, 26);
    assert_eq!(h.state.nyzul.tokens(), 3210 - 700);
    h.dismiss_quest_spawns().unwrap();
    let caps = h.state.resource_caps();
    let mut cp = h.checkpoint();
    assert_eq!(cp.nyzul.tokens(), 2510);
    assert_eq!(cp.nyzul.progress(), 25);
    cp.health.hp = caps.hp;
    cp.magic.mana = caps.mp;
    let kept = h.state.nyzul;
    // Spent and lost since: the restore brings the saved values back.
    h.state.as_mut().nyzul = nz::Record::default();
    h.restore(cp).unwrap();
    assert_eq!(h.state.nyzul, kept);
    assert!(h.state.nyzul_run.is_none());
    nyzul_actions::tick(h.state.as_mut());
    assert_eq!(arrival(&h).map(|a| a.0), Some(nz::WAY_OUT));
}

/// The time limit ends the run with nothing paid, the mission failed.
#[test]
fn the_time_limit_fails_the_run() {
    let mut h = inside(3);
    begin(&mut h, 1);
    let f = floor(&h);
    for m in f.mobs.iter().filter(|m| m.part != nz::Part::Gear) {
        nyzul_actions::defeated(h.state.as_mut(), m.id);
    }
    for _ in 0..nz::tables().rules.minutes * 60 * nz::TICKS_PER_SECOND {
        nyzul_actions::tick(h.state.as_mut());
        if h.state.warp_request.is_some() {
            break;
        }
    }
    assert_eq!(arrival(&h).map(|a| a.0), Some(nz::WAY_OUT));
    assert!(h.state.nyzul_run.is_none());
    assert_eq!(h.state.nyzul.tokens(), 0);
    assert!(h.state.assault.failed());
    assert!(lines(&h).contains(&nz::Event::Failed));
}

/// Floor 100's boss gives the Runic Key to a disc holder whose run began
/// within the disc's reach.
#[test]
fn floor_one_hundred_gives_the_runic_key() {
    let mut h = inside(1);
    h.state.as_mut().quest_log.give_key(nz::DISC);
    let mut r = h.state.nyzul;
    r.record(1, 99);
    r.credit(1900);
    h.state.as_mut().nyzul = r;
    begin(&mut h, 20);
    for n in 96..100 {
        assert_eq!(floor(&h).number, n);
        let mut run = h.state.nyzul_run.clone().unwrap();
        crate::nyzul::tests::clear(&mut run);
        h.state.as_mut().nyzul_run = Some(run);
        assert!(nyzul_actions::talk(h.state.as_mut(), nz::tables().runes[0]));
        assert!(answer(&mut h, nz::RUNE_EVENT, 2));
    }
    let f = floor(&h);
    assert_eq!(f.number, 100);
    let boss = f
        .mobs
        .iter()
        .find(|m| m.part == nz::Part::Decisive)
        .unwrap();
    assert!(nyzul_actions::defeated(h.state.as_mut(), boss.id));
    assert!(h.state.quest_log.has_key(nz::KEY));
    assert!(lines(&h).contains(&nz::Event::Key));
    // And two Vigil weapons: the Warrior's own (the Sturdy Axe, kept gear
    // with its weapon numbers) and one more.
    let vigil: Vec<u16> = lines(&h)
        .into_iter()
        .filter_map(|e| match e {
            nz::Event::Vigil(item) => Some(item),
            _ => None,
        })
        .collect();
    assert_eq!(vigil.len(), 2);
    assert_eq!(vigil[0], 18492);
    assert!((1..=20).any(|job| nz::weapon(job) == Some(vigil[1])));
    let axe = crate::inventory::Item::SturdyAxe;
    assert_eq!(h.state.inventory.count(axe), 1);
    assert!(axe.kept_beside());
    assert_eq!(
        crate::kept_gear::family(axe),
        Some(crate::melee_skills::Skill::GreatAxe)
    );
}

/// Every job's Vigil weapon is an item the engine carries, so the floor
/// 100 boss and a notorious monster (20 in 100) drop it.
#[test]
fn every_vigil_weapon_is_carried() {
    for job in 1..=20 {
        let item = nz::weapon(job).unwrap();
        assert!(crate::treasure::carried(item), "{item}");
    }
}

/// The entry room's rune, the floors' runes and lamps resolve as session
/// objects in Nyzul Isle.
#[test]
fn the_markers_resolve_their_presentation() {
    use crate::session_actors::{presentation_kind, SessionKind};
    let h = inside(1);
    let area = h.state.area.as_deref();
    let t = nz::tables();
    for id in [t.start.0, t.runes[0], t.lamps[4]] {
        assert_eq!(presentation_kind(area, id), Some(SessionKind::Object));
    }
}

/// The investigation's rooms leave the Treasures of Aht Urhgan stand-in's
/// places alone: Path of Darkness's and Nashmeira's Plea's starts and the
/// area's spawn are not sent out without a run.
#[test]
fn the_rooms_leave_the_mission_line_alone() {
    let t = nz::tables();
    assert!(in_rooms(t.entry.position));
    assert!(in_rooms(nz::engine(t.points[0][0])));
    for at in [
        Vec3::new(500., 0., -572.),
        Vec3::new(-444., 4., 420.),
        Vec3::new(-392., 0., 410.),
    ] {
        assert!(!in_rooms(at), "{at:?}");
    }
}

/// The investigator's first temporary item comes on arrival; the Vending
/// Box (owned event 202: the tokens, the held mask, the grades' costs)
/// sells for tokens, one answer per purchase while the menu stays open;
/// an item held or out of reach buys nothing; "all" buys every item not
/// held while the tokens last; leaving at a rune empties the bag.
#[test]
fn the_vending_box_sells_temporary_items_for_tokens() {
    use crate::temporary_items as tmp;
    let mut h = inside(41);
    nyzul_actions::arrived(h.state.as_mut());
    assert_eq!(h.state.temporary.held(), [5348]);
    let (vending, _) = tmp::tables().vending;
    assert!(h
        .state
        .npcs
        .iter()
        .any(|n| n.id == vending && n.name == "Vending Box"));
    h.state.as_mut().nyzul.credit(650);
    assert!(nyzul_actions::talk(h.state.as_mut(), vending));
    assert_eq!(shown(&h), Some((202, [0, 650, 1, 0, 100, 200, 300, 0])));
    // The Dusty Elixir (300), then the Dusty Potion (200).
    assert!(answer(&mut h, 202, 4378));
    assert!(h.state.event_answer.is_some(), "the menu stays open");
    assert!(answer(&mut h, 202, 4371));
    assert_eq!(h.state.nyzul.tokens(), 150);
    assert_eq!(h.state.temporary.held(), [5348, 5433, 5431]);
    // Held already, then out of reach: nothing.
    assert!(answer(&mut h, 202, 4378));
    assert!(answer(&mut h, 202, 4372));
    assert_eq!(h.state.nyzul.tokens(), 150);
    // "All": the first low-grade drink (100), the rest out of reach.
    assert!(answer(&mut h, 202, 20737));
    assert_eq!(h.state.nyzul.tokens(), 50);
    assert!(h.state.temporary.has(5385));
    // The closing answer buys nothing and closes the menu.
    assert!(answer(&mut h, 202, 0));
    assert!(h.state.event_answer.is_none());
    // The menu shows what is held.
    assert!(nyzul_actions::talk(h.state.as_mut(), vending));
    let mask = shown(&h).unwrap().1[2] as u32;
    assert_eq!(mask, 1 | 2 | 8192 | 32768);
    // Out at a rune: the bag empties.
    begin(&mut h, 1);
    let f = floor(&h);
    for m in &f.mobs {
        nyzul_actions::defeated(h.state.as_mut(), m.id);
    }
    if !h.state.nyzul_run.as_ref().unwrap().done {
        for _ in 0..nz::tables().rules.free.2 * nz::TICKS_PER_SECOND + 1 {
            nyzul_actions::tick(h.state.as_mut());
        }
    }
    if h.state.nyzul_run.as_ref().unwrap().done {
        let rune = nz::tables().runes[0];
        assert!(nyzul_actions::talk(h.state.as_mut(), rune));
        assert!(answer(&mut h, nz::RUNE_EVENT, 1));
        assert!(h.state.temporary.is_empty());
    }
}

/// An Armoury Crate left on the floor: examined, it shows its items
/// (owned event 2, `id + count * 65536`); answer 1 takes one of the first
/// into the bag, again refused while one is held; the crates go with the
/// floor.
#[test]
fn an_armoury_crate_hands_over_temporary_items() {
    use crate::temporary_items as tmp;
    let mut h = inside(43);
    begin(&mut h, 1);
    let at = h.state.player.position;
    let id = h.state.as_mut().nyzul_crates.leave(at, 7).unwrap();
    assert_eq!(id, tmp::tables().crates[0]);
    h.state.as_mut().npcs.push(Npc {
        id,
        name: "Armoury Crate".into(),
        position: at,
        pages: vec![String::new()],
    });
    assert!(nyzul_actions::talk(h.state.as_mut(), id));
    let contents = tmp::draw_crate(7);
    assert_eq!(shown(&h), Some((2, tmp::crate_params(&contents))));
    assert!(answer(&mut h, 2, 1));
    assert!(h.state.temporary.has(contents[0].0));
    // Held: refused, the crate keeps it.
    assert!(nyzul_actions::talk(h.state.as_mut(), id));
    assert!(answer(&mut h, 2, 1));
    assert_eq!(
        h.state
            .temporary
            .held()
            .iter()
            .filter(|i| **i == contents[0].0)
            .count(),
        1
    );
    // The floor ends: the crate goes.
    let mut run = h.state.nyzul_run.clone().unwrap();
    run.done = true;
    h.state.as_mut().nyzul_run = Some(run);
    let rune = nz::tables().runes[0];
    assert!(nyzul_actions::talk(h.state.as_mut(), rune));
    assert!(answer(&mut h, nz::RUNE_EVENT, 2));
    assert!(h.state.nyzul_crates.placed().is_empty());
    assert!(!h.state.npcs.iter().any(|n| n.id == id));
}
