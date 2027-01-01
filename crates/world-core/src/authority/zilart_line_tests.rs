//! Rise of the Zilart from mission 4 to The Last Verse through the ordinary
//! Interact command: text stages, battlefield entry, real fights against the
//! staged battlefield opponents (and the authored resolution of the
//! battlefields without opponents), key items, refusals and cold restores.
//! Analytical fixtures: the player stands beside the stage's speaker in a
//! synthetic area bound to the stage's scene, with a battlefield's authored
//! opponents as hostiles; the Zilart policy is enabled on the restored state.
use super::test_walks::walked;
use super::*;
use crate::battlefield::{self, Event};
use crate::key_items::KeyItem;
use crate::practice::{Opponent, Outcome};
use crate::zilart_missions::{self as zm, STAGES};

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}

fn ordinal(scene: u64) -> u16 {
    match scene {
        crate::norg::SCENE => crate::norg::AREA,
        zm::KAZHAM_SCENE => 250,
        zm::DELKFUTT_SCENE => crate::zilart_zones::UPPER_DELKFUTT_AREA,
        _ => crate::zilart_zones::zone_by_scene(scene).unwrap().area,
    }
}

fn name(scene: u64, id: u32) -> &'static str {
    crate::norg::RESIDENTS
        .iter()
        .find(|r| r.id == id)
        .map(|r| r.name)
        .or_else(|| crate::zilart_zones::interactable_in(scene, id).map(|i| i.name))
        .or_else(|| {
            battlefield::ZILART
                .iter()
                .flat_map(|b| b.opponents)
                .find(|o| o.id == id)
                .map(|o| o.name)
        })
        .unwrap_or(if id == zm::DELKFUTT_ELEVATOR {
            "Elevator"
        } else {
            "Dheo Nbolo"
        })
}

/// A synthetic area in `scene` holding `actors`; the player at the origin.
pub(super) fn place_actors(
    h: &mut Authority,
    scene: u64,
    actors: &[(u32, Vec3, crate::area::Role)],
) {
    use crate::area::{Binding, Definition};
    let binding = Binding {
        scene,
        area_ordinal: ordinal(scene),
        ..h.state.area.as_ref().unwrap().binding()
    };
    let actors = actors
        .iter()
        .map(|&(id, home, role)| crate::area::Actor {
            id,
            source_row: id & 0xfff,
            name: name(scene, id).into(),
            home,
            radius: 0.3,
            height: 1.8,
            role,
        })
        .collect();
    let area =
        std::sync::Arc::new(Definition::new_with_spawn(binding, actors, Vec3::ZERO).unwrap());
    h.state.npcs = area
        .actors()
        .iter()
        .map(|a| Npc {
            id: a.id,
            name: a.name.clone(),
            position: a.home,
            pages: Vec::new(),
        })
        .collect();
    h.state.area_combat = crate::area_combat::Population::new(&area);
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
    h.state.area = Some(area);
    // As a zone change would, nothing stays engaged across areas.
    h.state.practice = None;
    h.state.player.position = Vec3::ZERO;
    h.state.conversation.close();
    h.refresh_task_pages();
}

/// Interactables at (x, 0, 0).
fn place(h: &mut Authority, scene: u64, actors: &[(u32, f32)]) {
    let actors = actors
        .iter()
        .map(|&(id, x)| (id, Vec3::new(x, 0., 0.), crate::area::Role::Interactable))
        .collect::<Vec<_>>();
    place_actors(h, scene, &actors);
}

/// Opponents as hostiles 8 m apart along +Z (outside their mutual reach).
fn foes(index: usize) -> Vec<(u32, Vec3, crate::area::Role)> {
    battlefield::ZILART[index]
        .opponents
        .iter()
        .enumerate()
        .map(|(n, o)| {
            (
                o.id,
                Vec3::new(0., 0., 10. + 8. * n as f32),
                crate::area::Role::Hostile,
            )
        })
        .collect()
}

/// The stage's speaker at +2 X and, for a fought battlefield staged in the
/// entrance's own zone, its opponents (an arena battlefield's opponents are
/// in its arena, see [`arena`]).
pub(super) fn at(h: &mut Authority, step: usize) {
    let s = STAGES[step];
    let mut actors = vec![(
        s.actor,
        Vec3::new(2., 0., 0.),
        crate::area::Role::Interactable,
    )];
    if let Some(i) = battlefield::for_step(step as u8).filter(|i| !battlefield::ZILART[*i].remote())
    {
        actors.extend(foes(i));
    }
    place_actors(h, s.scene, &actors);
}

/// The host's arena passage for the current area and record.
fn transfer(h: &Authority) -> Option<crate::zilart_zones::ArenaPassage> {
    crate::zilart_zones::battlefield_transfer(
        h.state.area.as_ref().unwrap().binding().area_ordinal,
        &h.state.battlefields,
    )
}

/// Arrive in battlefield `index`'s arena as the host's typed passage would:
/// the open record travels with the character, the arena holds exactly its
/// opponents, woken on arrival.
fn arena(h: &mut Authority, index: usize) {
    let zone = crate::zilart_zones::zone(battlefield::ZILART[index].arena.unwrap()).unwrap();
    place_actors(h, zone.scene, &foes(index));
    let area = h.state.area.clone();
    let fields = h.state.battlefields;
    battlefield::wake_arena(
        area.as_deref(),
        &fields,
        &mut h.state.area_combat,
        &mut h.state.area_motion,
    )
    .unwrap();
}

/// Enter at the entrance and follow the host's passage into the arena.
fn enter_arena(h: &mut Authority, step: usize) -> usize {
    let i = battlefield::for_step(step as u8).unwrap();
    assert!(talk(h), "{step}");
    let inward = transfer(h).expect("the entrance carries the player in");
    assert!(inward.inward() && Some(inward.arena()) == battlefield::ZILART[i].arena);
    arena(h, i);
    assert_eq!(transfer(h), None, "the open battlefield keeps the player");
    i
}

/// Back at the entrance after the arena's battlefield closed.
fn leave_arena(h: &mut Authority, step: usize) {
    let outward = transfer(h).expect("a closed arena sends the player back");
    assert!(!outward.inward());
    assert_eq!(outward.destination_scene(), STAGES[step].scene);
    at(h, step);
}

/// Defeat `id` through the ordinary combat round: select, engage and let the
/// live round's own strikes land. The authored HP pool is long, so the test
/// leaves only the final blow to the round.
pub(super) fn fight(h: &mut Authority, id: u32) {
    rested(h);
    let home = h.state.area.as_ref().unwrap().actor(id).unwrap().home;
    h.state.player.position = home - Vec3::X * 1.2;
    assert!(h.state.npc_visible(id), "{id:#010x}");
    assert!(send(h, Command::SelectTarget(Some(id))));
    assert!(send(h, Command::Engage));
    assert_eq!(h.state.practice.unwrap().opponent, Opponent::Area(id));
    h.state.practice.as_mut().unwrap().enemy_hp = 1;
    finish(h);
    assert_eq!(
        h.state.practice.unwrap().outcome,
        Outcome::Won,
        "{id:#010x}"
    );
    assert!(
        !h.state.npc_visible(id),
        "a defeated opponent leaves the field"
    );
    h.state.player.position = Vec3::ZERO;
}

/// Tick the live round to its end. The level-75 Bard fixture swings slowly
/// (and often misses) against these authored level-72+ foes, so a stand-in
/// healer keeps its HP topped up; every blow still lands through the round
/// itself. The bound allows a long run of misses.
pub(super) fn finish(h: &mut Authority) {
    for _ in 0..60 * 60 * 10 {
        if h.state.practice.is_some_and(|r| !r.active()) {
            return;
        }
        rested(h);
        last_blow(h);
        h.advance(1. / 60.).unwrap();
    }
}

/// The opponent stays on its last HP (an Ark Angel's or Bahamut's regen,
/// `crate::monster_regen`, would outpace the test character's swings).
pub(super) fn last_blow(h: &mut Authority) {
    if let Some(r) = h.state.practice.as_mut().filter(|r| r.active()) {
        r.enemy_hp = r.enemy_hp.min(1);
    }
}

/// Full HP between fights, as resting would give.
pub(super) fn rested(h: &mut Authority) {
    let hp = crate::resources::caps(h.state.career).hp;
    h.state.health.hp = hp;
    if let Some(r) = h.state.practice.as_mut().filter(|r| r.active()) {
        r.player_hp = hp;
    }
}

/// Fight every opponent of battlefield `index` in order.
fn win(h: &mut Authority, index: usize) {
    for o in battlefield::ZILART[index].opponents {
        fight(h, o.id);
    }
}

fn fixture(zilart: bool) -> Authority {
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.zilart_available = zilart;
    at(&mut h, 0);
    h
}

/// Stand beside +2 X, talk, then close the dialogue.
pub(super) fn talk(h: &mut Authority) -> bool {
    h.state.player.position = Vec3::new(1., 0., 0.);
    let opened = send(h, Command::Interact);
    send(h, Command::CloseDialogue);
    opened
}

pub(super) fn pages(h: &Authority, id: u32) -> Vec<String> {
    h.state
        .npcs
        .iter()
        .find(|n| n.id == id)
        .unwrap()
        .pages
        .clone()
}

pub(super) fn mission_logs(h: &Authority) -> Vec<u8> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::ZilartMission(step) => Some(step),
            _ => None,
        })
        .collect()
}

pub(super) fn field_logs(h: &Authority) -> Vec<(u8, Event)> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::ZilartBattlefield { index, event } => Some((index, event)),
            _ => None,
        })
        .collect()
}

type Snapshot = (
    crate::mission_line::Progress,
    crate::key_items::KeyItems,
    battlefield::Record,
);
fn snapshot(h: &Authority) -> Snapshot {
    (h.state.zilart, h.state.key_items, h.state.battlefields)
}

/// Complete `step` at its speaker: one talk for a text stage; enter, then
/// defeat every opponent (or, without opponents, settle) for a battlefield.
pub(super) fn complete(h: &mut Authority, step: usize) {
    at(h, step);
    match battlefield::for_step(step as u8) {
        Some(i) if battlefield::ZILART[i].remote() => {
            enter_arena(h, step);
            assert_eq!(h.state.battlefields.active_index(), Some(i));
            win(h, i);
            leave_arena(h, step);
        }
        Some(i) => {
            assert!(talk(h), "{step}");
            assert_eq!(h.state.battlefields.active_index(), Some(i));
            if battlefield::ZILART[i].fought() {
                win(h, i);
            } else {
                assert!(talk(h), "{step}");
            }
        }
        None => assert!(talk(h), "{step}"),
    }
    assert_eq!(usize::from(h.state.zilart.completed()), step + 1);
}

fn through(step: usize) -> Authority {
    walked!("through", step, || {
        let mut h = fixture(true);
        for s in 0..step {
            complete(&mut h, s);
        }
        h
    })
}

fn cold_restore(cp: &Checkpoint, step: usize) -> Authority {
    let mut cold = fixture(true);
    at(&mut cold, step.min(STAGES.len() - 1));
    cold.restore(cp.clone()).unwrap();
    assert_eq!(&cold.checkpoint(), cp);
    cold
}

/// A cold restore of a checkpoint saved inside battlefield `index`'s arena.
fn cold_restore_in_arena(cp: &Checkpoint, index: usize) -> Authority {
    let mut cold = fixture(true);
    let zone = crate::zilart_zones::zone(battlefield::ZILART[index].arena.unwrap()).unwrap();
    place_actors(&mut cold, zone.scene, &foes(index));
    cold.restore(cp.clone()).unwrap();
    assert_eq!(&cold.checkpoint(), cp);
    cold
}

#[test]
fn zilart_line_runs_from_mission_four_to_the_last_verse() {
    let mut h = through(3);
    assert_eq!(h.state.zilart.completed(), 3);
    let mut seen = Vec::new();
    let mut fields_seen = Vec::new();
    for (step, s) in STAGES.iter().enumerate().skip(3) {
        let line = crate::mission_line::ZILART[step];
        at(&mut h, step);
        let before = snapshot(&h);
        if let Some(i) = battlefield::for_step(step as u8) {
            // First examine enters the timed instance; nothing is granted.
            assert!(
                pages(&h, s.actor)[0].contains("Examine it to enter"),
                "{step}"
            );
            let opponents = battlefield::ZILART[i].opponents;
            for o in opponents {
                if battlefield::ZILART[i].remote() {
                    // Staged only in the arena, never at the entrance.
                    assert!(h.state.area.as_ref().unwrap().actor(o.id).is_none());
                } else {
                    assert!(!h.state.npc_visible(o.id), "hidden before entry");
                }
                assert!(!send(&mut h, Command::SelectTarget(Some(o.id))));
            }
            assert!(talk(&mut h));
            assert_eq!(h.state.zilart, before.0);
            assert_eq!(h.state.key_items, before.1);
            let (open, remaining) = h.state.battlefields.active().unwrap();
            assert_eq!((open.step, remaining), (step as u8, open.limit));
            assert_eq!(field_logs(&h).last(), Some(&(i as u8, Event::Entered)));
            fields_seen.push((i as u8, Event::Entered));
            if opponents.is_empty() {
                assert!(pages(&h, s.actor)[0].contains("authored outcome"));
                // Cold and exact while inside the battlefield.
                let cp = h.checkpoint();
                let mut cold = cold_restore(&cp, step);
                assert!(talk(&mut cold));
                assert!(cold.state.battlefields.won(i));
                // Second examine: authored win and completion in one commit.
                assert!(talk(&mut h));
                assert_eq!(snapshot(&cold), snapshot(&h));
            } else {
                assert!(pages(&h, s.actor)[0].contains("Defeat"), "{step}");
                assert!(pages(&h, s.actor)[1].starts_with("Still standing"));
                // Examining the entrance again never settles a real fight.
                let inside = snapshot(&h);
                talk(&mut h);
                assert_eq!(snapshot(&h), inside);
                let remote = battlefield::ZILART[i].remote();
                if remote {
                    // The entrance's zone holds no opponent: the host carries
                    // the player into the arena through its typed passage.
                    for o in opponents {
                        assert!(h.state.area.as_ref().unwrap().actor(o.id).is_none());
                    }
                    let inward = transfer(&h).unwrap();
                    assert!(
                        inward.inward() && Some(inward.arena()) == battlefield::ZILART[i].arena
                    );
                    arena(&mut h, i);
                }
                assert_eq!(transfer(&h), None, "{step}: the fight keeps the player");
                for o in opponents {
                    assert!(h.state.npc_visible(o.id), "woken on entry");
                    assert_eq!(h.state.area_combat.remaining(o.id), Some(0));
                }
                let (last, first) = opponents.split_last().unwrap();
                for o in first {
                    fight(&mut h, o.id);
                }
                assert_eq!(h.state.zilart, before.0, "{step}: one opponent stands");
                assert_eq!(h.state.battlefields.remaining(), vec![last.name]);
                if !remote {
                    assert_eq!(
                        pages(&h, s.actor)[1],
                        format!("Still standing: {}.", last.name)
                    );
                }
                // Cold and exact mid-fight, engaged with the last opponent:
                // both copies then finish the fight identically.
                rested(&mut h);
                let home = h.state.area.as_ref().unwrap().actor(last.id).unwrap().home;
                h.state.player.position = home - Vec3::X * 1.2;
                assert!(send(&mut h, Command::SelectTarget(Some(last.id))));
                assert!(send(&mut h, Command::Engage));
                h.state.practice.as_mut().unwrap().enemy_hp = 1;
                // As the host's save: the Ark Angels' pets (called
                // monsters, `crate::monster_pets`) leave first.
                if battlefield::ZILART[i].arena
                    == Some(crate::zilart_zones::LALOFF_AMPHITHEATER.area)
                {
                    h.dismiss_quest_spawns().unwrap();
                }
                let cp = h.checkpoint();
                assert_eq!(cp.battlefields.remaining(), vec![last.name]);
                let mut cold = if remote {
                    cold_restore_in_arena(&cp, i)
                } else {
                    cold_restore(&cp, step)
                };
                assert_eq!(cold.state.practice, h.state.practice);
                // Auto-attack is a client input, not saved state: the
                // continued copy resumes swinging at the same opponent.
                assert!(send(&mut cold, Command::SetAutoAttack(true)));
                for host in [&mut h, &mut cold] {
                    finish(host);
                    assert_eq!(host.state.practice.unwrap().outcome, Outcome::Won);
                }
                assert_eq!(snapshot(&cold), snapshot(&h));
                h.state.player.position = Vec3::ZERO;
            }
            assert!(h.state.battlefields.won(i));
            assert_eq!(h.state.battlefields.active(), None);
            assert_eq!(field_logs(&h).last(), Some(&(i as u8, Event::Won)));
            fields_seen.push((i as u8, Event::Won));
            for o in opponents {
                assert!(!h.state.npc_visible(o.id), "hidden once won");
            }
            if battlefield::ZILART[i].remote() {
                // Won: the host carries the player back to the entrance.
                leave_arena(&mut h, step);
            }
        } else {
            assert!(talk(&mut h), "{step}");
        }
        assert_eq!(
            usize::from(h.state.zilart.completed()),
            step + 1,
            "{}",
            line.name
        );
        for k in line.grants {
            assert!(!before.1.has(*k) && h.state.key_items.has(*k), "{k:?}");
        }
        for k in line.consumes {
            assert!(before.1.has(*k) && !h.state.key_items.has(*k), "{k:?}");
        }
        let held = |keys: &crate::key_items::KeyItems| keys.held().count();
        assert_eq!(
            held(&h.state.key_items),
            held(&before.1) + line.grants.len() - line.consumes.len()
        );
        assert_eq!(pages(&h, s.actor), s.dialogue);
        // Repeating the talk repeats the text, never re-grants or re-enters.
        let done = snapshot(&h);
        assert!(talk(&mut h));
        assert_eq!(snapshot(&h), done);
        assert_eq!(mission_logs(&h).last(), Some(&(step as u8)));
        seen.push(step as u8);
        // re846: a title earned follows the line it is earned by.
        let entry = h
            .state
            .battle
            .entries()
            .iter()
            .rev()
            // The repeated talk may begin a quest-log quest of the speaker's
            // (Jaucribaix's Forge Your Destiny): not the mission's line. Nor is
            // the elevator's answer without its key.
            .find(|e| {
                !e.kind.is_award()
                    && !matches!(e.kind, crate::battle::Kind::TowerLocked { .. })
                    && !matches!(
                        e.kind,
                        crate::battle::Kind::QuestAccepted(c)
                            if crate::quest_log::name_by_code(c).is_some()
                    )
            })
            .unwrap()
            .kind
            .line();
        assert!(
            entry.contains(line.name) && entry.contains(s.log),
            "{entry}"
        );
    }
    assert!(h.state.zilart.finished());
    // The bounded battle log has since dropped the early lines; each step's
    // entries were checked as it completed.
    assert_eq!(seen, (3..21).collect::<Vec<u8>>());
    let expected_fields = (0..7u8)
        .flat_map(|i| [(i, Event::Entered), (i, Event::Won)])
        .collect::<Vec<_>>();
    // Six of the first seven battlefields are real fights, three in their
    // arenas; the eighth (27R) is Apocalypse Nigh's Empyreal Paradox fight,
    // which this catalog (no zilart-paradox.rules) never opens.
    assert_eq!(battlefield::ZILART.iter().filter(|b| b.fought()).count(), 7);
    assert_eq!(battlefield::ZILART.iter().filter(|b| b.remote()).count(), 4);
    assert_eq!(fields_seen, expected_fields);
    assert!((0..7).all(|i| h.state.battlefields.won(i)));
    assert!(!h.state.battlefields.won(crate::zilart_paradox::FOUGHT));
    // Policy off, the finished record is the 26S bytes exactly: seven wins.
    assert_eq!(
        h.state.battlefields.encode().unwrap()[14..16],
        0x7fu16.to_le_bytes()
    );
    assert_eq!(
        h.state.key_items.held().collect::<Vec<_>>(),
        vec![
            KeyItem::MapOfNorg,
            KeyItem::PrismaticFragment,
            KeyItem::CeruleanCrystal,
            KeyItem::ShardOfApathy,
            KeyItem::ShardOfArrogance,
            KeyItem::ShardOfCowardice,
            KeyItem::ShardOfEnvy,
            KeyItem::ShardOfRage,
            KeyItem::WhisperOfTheWyrmking,
        ]
    );
    // Finished: every speaker has only its closing words; nothing advances.
    let cp = h.checkpoint();
    let mut cold = cold_restore(&cp, 20);
    assert!(talk(&mut cold));
    assert_eq!(cold.checkpoint(), cp);
    at(&mut cold, 3);
    assert_eq!(
        pages(&cold, zm::DROP_GATE),
        vec!["The Drop Gate stands open."]
    );
    assert!(talk(&mut cold));
    assert_eq!(cold.state.battlefields.active(), None);
    assert_eq!(snapshot(&cold), snapshot(&h));
}

#[test]
fn zilart_wrong_speaker_or_zone_is_refused() {
    let mut h = through(3);
    let before = snapshot(&h);
    // A later step's speaker in its own zone only speaks its early words.
    for step in [4, 5, 6, 8, 12, 13, 19] {
        at(&mut h, step);
        talk(&mut h);
        assert_eq!(snapshot(&h), before, "{step}");
    }
    at(&mut h, 6);
    assert!(pages(&h, zm::PEDESTAL_OF_LIGHT)[0].contains("Each waits"));
    // The Drop Gate's identity in a foreign scene is not the Drop Gate.
    place(
        &mut h,
        crate::zilart_zones::RO_MAEVE.scene,
        &[(zm::DROP_GATE, 2.)],
    );
    h.state.npcs[0].pages = vec!["Hello".into()];
    assert!(talk(&mut h));
    assert_eq!(snapshot(&h), before);
    // Another zone's object placed in the gate's zone does nothing, even
    // with the gate itself nearby.
    place(
        &mut h,
        crate::zilart_zones::RANCOR.scene,
        &[(zm::DROP_GATE, -2.), (zm::MOONGATE, 2.)],
    );
    h.state.npcs[1].pages = vec!["Hello".into()];
    assert!(talk(&mut h));
    assert_eq!(snapshot(&h), before);
    assert!(h
        .state
        .battle
        .entries()
        .iter()
        .all(|e| !matches!(e.kind, crate::battle::Kind::ZilartBattlefield { .. })));
}

#[test]
fn zilart_battlefields_need_their_key_items_and_cannot_be_skipped() {
    // The Sacrificial Chamber stays shut without its key.
    let mut h = through(3);
    assert!(h.state.key_items.take(KeyItem::SacrificialChamberKey));
    at(&mut h, 3);
    assert!(pages(&h, zm::DROP_GATE)[0].contains("key item is missing"));
    let before = snapshot(&h);
    assert!(talk(&mut h));
    assert_eq!(snapshot(&h), before);
    assert!(field_logs(&h).is_empty());
    // Text steps behind a key item stay blocked atomically too.
    let mut h = through(12);
    assert!(h.state.key_items.take(KeyItem::CeruleanCrystal));
    at(&mut h, 12);
    let before = snapshot(&h);
    talk(&mut h);
    assert_eq!(snapshot(&h), before);
    // A battlefield step's next speaker cannot be reached by skipping the
    // fight: the Pedestal waits while the Circle's battlefield is open.
    let mut h = through(5);
    at(&mut h, 5);
    assert!(talk(&mut h));
    at(&mut h, 6);
    talk(&mut h);
    assert_eq!(h.state.zilart.completed(), 5);
    assert_eq!(h.state.battlefields.active_index(), Some(1));
}

#[test]
fn zilart_battlefields_are_lost_on_timeout_or_knockout_and_reenterable() {
    let eald = battlefield::ZILART[4].opponents[0].id;
    let mut h = through(15);
    at(&mut h, 15);
    assert!(talk(&mut h));
    // Engaged with Eald'narche when the time runs out: two ticks left on the
    // authored limit (a canonical BCF1 record).
    h.state.player.position =
        h.state.area.as_ref().unwrap().actor(eald).unwrap().home - Vec3::X * 1.2;
    assert!(send(&mut h, Command::SelectTarget(Some(eald))));
    assert!(send(&mut h, Command::Engage));
    let mut bytes = h.state.battlefields.encode().unwrap();
    bytes[9..13].copy_from_slice(&2u32.to_le_bytes());
    h.state.battlefields = battlefield::Record::decode(&bytes).unwrap();
    let keys = h.state.key_items;
    h.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(h.state.battlefields.active().unwrap().1, 1);
    h.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(h.state.battlefields.active(), None);
    assert!(!h.state.battlefields.won(4));
    assert_eq!(h.state.zilart.completed(), 15);
    assert_eq!(h.state.key_items, keys, "no grants on a loss");
    assert_eq!(field_logs(&h).last(), Some(&(4, Event::TimedOut)));
    // The fight stopped with the battlefield; the opponent left the field.
    let round = h.state.practice.unwrap();
    assert_eq!(round.opponent, Opponent::Area(eald));
    assert_eq!(round.outcome, Outcome::Stopped);
    assert!(!h.state.npc_visible(eald));
    assert!(!send(&mut h, Command::SelectTarget(Some(eald))));
    h.state.player.position = Vec3::ZERO;
    for _ in 0..30 {
        h.advance(1. / 60.).unwrap();
    }
    assert!(pages(&h, zm::CELESTIAL_GATE)[0].contains("Examine it to enter"));
    // Re-enter: Eald'narche stands again, fresh; a knockout inside loses it.
    assert!(talk(&mut h));
    assert_eq!(h.state.battlefields.active_index(), Some(4));
    assert!(h.state.npc_visible(eald));
    assert_eq!(h.state.area_combat.remaining(eald), Some(0));
    h.state.health.hp = 0;
    h.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(h.state.battlefields.active(), None);
    assert_eq!(field_logs(&h).last(), Some(&(4, Event::Fell)));
    assert_eq!(h.state.zilart.completed(), 15);
    assert!(!h.state.npc_visible(eald));
    let line = h
        .state
        .battle
        .entries()
        .iter()
        .rev()
        .find(|e| !e.kind.is_award())
        .unwrap()
        .kind
        .line();
    assert!(line.contains("The Celestial Nexus") && line.contains("knocked out"));
}

#[test]
fn zilart_fought_battlefields_are_won_only_by_defeating_their_opponents() {
    // The Sacrificial Chamber: one opponent down is not a win, the entrance
    // never settles it, and an opponent outside the open battlefield (or a
    // battlefield that is not open) cannot be credited.
    let [pontifex, decapitator] = [0, 1].map(|i| battlefield::ZILART[0].opponents[i].id);
    let mut h = through(3);
    at(&mut h, 3);
    let before = snapshot(&h);
    // A win reported before entry changes nothing.
    let mut early = crate::practice::Round::for_career(
        Opponent::Area(pontifex),
        h.state.health.hp,
        h.state.career,
    )
    .unwrap();
    early.finish(Outcome::Won);
    h.state.practice = Some(early);
    super::award_victory(&mut h.state).unwrap();
    assert_eq!(snapshot(&h), before);
    h.state.practice = None;
    assert!(talk(&mut h));
    fight(&mut h, decapitator);
    assert_eq!(h.state.zilart.completed(), 3);
    assert_eq!(h.state.battlefields.remaining(), vec!["Tonberry Pontifex"]);
    for _ in 0..3 {
        talk(&mut h);
    }
    assert_eq!(h.state.zilart.completed(), 3);
    assert!(!h.state.battlefields.won(0));
    // A stopped fight (walking away) is no defeat.
    h.state.player.position = Vec3::new(-1.2, 0., 10.);
    assert!(send(&mut h, Command::SelectTarget(Some(pontifex))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::Disengage));
    for _ in 0..60 {
        h.advance(1. / 60.).unwrap();
    }
    assert!(h.state.battlefields.standing(pontifex));
    assert_eq!(h.state.zilart.completed(), 3);
    // Leaving the Pontifex to recover, then defeating it, wins and completes
    // the step with its key items in one commit.
    for _ in 0..=crate::area_combat::RECOVERY {
        h.advance(1. / 60.).unwrap();
    }
    assert!(h.state.key_items.has(KeyItem::SacrificialChamberKey));
    fight(&mut h, pontifex);
    assert_eq!(h.state.zilart.completed(), 4);
    assert!(h.state.battlefields.won(0));
    assert!(!h.state.key_items.has(KeyItem::SacrificialChamberKey));
    assert!(h.state.key_items.has(KeyItem::DarkFragment));
    assert_eq!(field_logs(&h), vec![(0, Event::Entered), (0, Event::Won)]);
    assert_eq!(mission_logs(&h).last(), Some(&3));
    assert!(h.state.battle.entries().iter().any(|e| e
        .kind
        .line()
        .contains("Every opponent was defeated in combat")));
    // A fought battlefield cannot be entered where its opponents are not
    // staged: the Chamber of Oracles circle alone opens nothing.
    let mut h = through(5);
    place(
        &mut h,
        crate::zilart_zones::ORACLES.scene,
        &[(zm::ORACLES_CIRCLE, 2.)],
    );
    let before = snapshot(&h);
    talk(&mut h);
    assert_eq!(snapshot(&h), before);
    // The authored-outcome battlefield (Apocalypse Nigh) still settles on the
    // second examine.
    let mut h = through(19);
    at(&mut h, 19);
    assert!(talk(&mut h));
    assert!(talk(&mut h));
    assert!(h.state.battlefields.won(6));
    let line = h
        .state
        .battle
        .entries()
        .iter()
        .rev()
        .find(|e| matches!(e.kind, crate::battle::Kind::ZilartBattlefield { .. }))
        .unwrap()
        .kind
        .line();
    assert!(line.contains("Authored outcome"), "{line}");
}

#[test]
fn zilart_later_steps_require_the_policy() {
    let mut h = through(8);
    h.state.zilart_available = false;
    at(&mut h, 8);
    assert!(pages(&h, zm::MOONGATE).is_empty());
    h.state.npcs[0].pages = vec!["Hello".into()];
    let before = snapshot(&h);
    assert!(talk(&mut h));
    assert_eq!(snapshot(&h), before);
    // Battlefield entry is gated the same way.
    let mut h = through(13);
    h.state.zilart_available = false;
    at(&mut h, 13);
    h.state.npcs[0].pages = vec!["Hello".into()];
    assert!(talk(&mut h));
    assert_eq!(h.state.battlefields.active(), None);
}

#[test]
fn zilart_line_restores_cold_and_exact_and_refuses_inconsistent_records() {
    let mut h = through(17);
    at(&mut h, 17);
    assert!(talk(&mut h));
    let cp = h.checkpoint();
    assert_eq!(cp.battlefields.active_index(), Some(5));
    assert!(!cp.key_items.has(KeyItem::DarkFragment));
    cold_restore(&cp, 17);
    // Without the policy the save is refused unchanged.
    let mut refuse = fixture(false);
    at(&mut refuse, 17);
    let untouched = refuse.checkpoint();
    assert!(refuse
        .restore(cp.clone())
        .unwrap_err()
        .contains("requires the Zilart policy"));
    assert_eq!(refuse.checkpoint(), untouched);
    // A win the line has not recorded, or an open battlefield that is not
    // the current step's, is refused unchanged.
    for completed in [16u8, 18] {
        let mut bad = cp.clone();
        let mut bytes = bad.zilart.encode().unwrap();
        bytes[8] = completed;
        bad.zilart = crate::mission_line::Progress::decode(&bytes).unwrap();
        let mut cold = fixture(true);
        at(&mut cold, 17);
        let untouched = cold.checkpoint();
        assert!(cold.restore(bad).unwrap_err().contains("attlefield"));
        assert_eq!(cold.checkpoint(), untouched);
    }
}

/// Re-arrive in the arena with the saved visit's arena state (as the journal
/// would restore it), waking the standing opponents on arrival.
fn revisit(
    h: &mut Authority,
    area: std::sync::Arc<crate::area::Definition>,
    combat: crate::area_combat::Population,
    motion: crate::area_motion::Motion,
) {
    h.state.npcs = area
        .actors()
        .iter()
        .map(|a| Npc {
            id: a.id,
            name: a.name.clone(),
            position: a.home,
            pages: Vec::new(),
        })
        .collect();
    h.state.area = Some(area);
    h.state.area_combat = combat;
    h.state.area_motion = motion;
    h.state.practice = None;
    h.state.player.position = Vec3::ZERO;
    let area = h.state.area.clone();
    let fields = h.state.battlefields;
    assert!(battlefield::wake_arena(
        area.as_deref(),
        &fields,
        &mut h.state.area_combat,
        &mut h.state.area_motion,
    )
    .unwrap());
    h.refresh_task_pages();
}

#[test]
fn zilart_arena_battlefields_are_won_only_in_their_arenas_and_return_the_player() {
    // The Stellar Fulcrum: Kam'lanaut is nowhere at the Elevator; a victory
    // reported before entry, or the entrance examined again, never wins.
    let kam = battlefield::ZILART[2].opponents[0].id;
    let mut h = through(7);
    at(&mut h, 7);
    assert_eq!(transfer(&h), None, "nothing open, nothing to take");
    let before = snapshot(&h);
    let mut early =
        crate::practice::Round::for_career(Opponent::Area(kam), h.state.health.hp, h.state.career)
            .unwrap();
    early.finish(Outcome::Won);
    h.state.practice = Some(early);
    super::award_victory(&mut h.state).unwrap();
    assert_eq!(snapshot(&h), before);
    h.state.practice = None;
    assert!(talk(&mut h));
    assert_eq!(h.state.battlefields.active_index(), Some(2));
    assert!(h.state.area.as_ref().unwrap().actor(kam).is_none());
    assert!(!send(&mut h, Command::SelectTarget(Some(kam))));
    for _ in 0..3 {
        talk(&mut h);
    }
    assert_eq!(h.state.zilart.completed(), 7);
    assert_eq!(
        transfer(&h),
        Some(crate::zilart_zones::ArenaPassage::DelkfuttToFulcrum)
    );
    arena(&mut h, 2);
    assert!(h.state.npc_visible(kam));
    fight(&mut h, kam);
    assert_eq!(h.state.zilart.completed(), 8);
    assert!(h.state.battlefields.won(2));
    assert_eq!(
        transfer(&h),
        Some(crate::zilart_zones::ArenaPassage::FulcrumToDelkfutt)
    );
    leave_arena(&mut h, 7);
    assert_eq!(pages(&h, zm::DELKFUTT_ELEVATOR), STAGES[7].dialogue);
    assert!(field_logs(&h).ends_with(&[(2, Event::Entered), (2, Event::Won)]));

    // The Ark Angels: two down, then a knockout loses with no grants; the
    // arena sends the player back once standing again.
    let angels = battlefield::ZILART[3].opponents;
    assert_eq!(angels.len(), 5);
    let mut h = through(13);
    at(&mut h, 13);
    let keys = h.state.key_items;
    enter_arena(&mut h, 13);
    for o in angels {
        assert!(h.state.npc_visible(o.id), "woken on arrival");
    }
    fight(&mut h, angels[0].id);
    fight(&mut h, angels[3].id);
    assert_eq!(h.state.battlefields.remaining().len(), 3);
    // Engaged with a third Angel when knocked out.
    rested(&mut h);
    h.state.player.position = h
        .state
        .area
        .as_ref()
        .unwrap()
        .actor(angels[1].id)
        .unwrap()
        .home
        - Vec3::X * 1.2;
    assert!(send(&mut h, Command::SelectTarget(Some(angels[1].id))));
    assert!(send(&mut h, Command::Engage));
    let (area, combat, motion) = (
        h.state.area.clone().unwrap(),
        h.state.area_combat,
        h.state.area_motion,
    );
    h.state.health.hp = 0;
    h.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(h.state.battlefields.active(), None);
    assert_eq!(field_logs(&h).last(), Some(&(3, Event::Fell)));
    assert_eq!(h.state.zilart.completed(), 13);
    assert_eq!(h.state.key_items, keys, "no grants on a loss");
    assert!(!h.state.battlefields.won(3));
    assert_eq!(h.state.practice.unwrap().outcome, Outcome::Lost);
    for o in angels {
        assert!(!h.state.npc_visible(o.id));
    }
    assert_eq!(
        transfer(&h),
        Some(crate::zilart_zones::ArenaPassage::LaLoffToHall)
    );
    rested(&mut h);
    leave_arena(&mut h, 13);
    // Re-entry: the saved visit had two Angels down and one recovering; the
    // arrival wakes all five, fresh at their homes.
    assert!(talk(&mut h));
    assert_eq!(
        transfer(&h),
        Some(crate::zilart_zones::ArenaPassage::HallToLaLoff)
    );
    assert!(angels.iter().any(|o| combat.remaining(o.id) != Some(0)));
    revisit(&mut h, area.clone(), combat, motion);
    for o in angels {
        assert!(h.state.npc_visible(o.id), "{}", o.name);
        assert_eq!(h.state.area_combat.remaining(o.id), Some(0), "{}", o.name);
    }
    assert_eq!(h.state.battlefields.remaining().len(), 5);
    // The timer running out loses it too, and sends the player back.
    fight(&mut h, angels[2].id);
    let mut bytes = h.state.battlefields.encode().unwrap();
    bytes[9..13].copy_from_slice(&1u32.to_le_bytes());
    h.state.battlefields = battlefield::Record::decode(&bytes).unwrap();
    h.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(field_logs(&h).last(), Some(&(3, Event::TimedOut)));
    assert_eq!(h.state.key_items, keys);
    assert_eq!(
        transfer(&h),
        Some(crate::zilart_zones::ArenaPassage::LaLoffToHall)
    );
    leave_arena(&mut h, 13);
    // A real win at last: all five, one at a time.
    enter_arena(&mut h, 13);
    win(&mut h, 3);
    assert!(h.state.battlefields.won(3));
    assert_eq!(h.state.zilart.completed(), 14);
    for k in crate::mission_line::ZILART[13].grants {
        assert!(h.state.key_items.has(*k));
    }
    leave_arena(&mut h, 13);

    // Storms of Fate: leaving the arena by other means (home point, warp)
    // does not forfeit it; the entrance carries the player back in.
    let bahamut = battlefield::ZILART[5].opponents[0].id;
    let mut h = through(17);
    at(&mut h, 17);
    enter_arena(&mut h, 17);
    assert!(h.state.npc_visible(bahamut));
    place(&mut h, crate::norg::SCENE, &[(zm::GILGAMESH, 2.)]);
    assert_eq!(transfer(&h), None);
    assert_eq!(h.state.battlefields.active_index(), Some(5));
    at(&mut h, 17);
    assert_eq!(
        transfer(&h),
        Some(crate::zilart_zones::ArenaPassage::HallToRiverne)
    );
    arena(&mut h, 5);
    fight(&mut h, bahamut);
    assert!(h.state.battlefields.won(5));
    assert!(h.state.key_items.has(KeyItem::WhisperOfTheWyrmking));
    leave_arena(&mut h, 17);
    assert_eq!(h.state.zilart.completed(), 18);
}

/// re789: each step names its owned event once, in its own zone; an
/// arena's pre-battle event is named on entry; Gilgamesh and Kazham's
/// resident answer a mission in progress with retail's line. The record,
/// key items and battlefields are those of the authored line.
#[test]
fn zilart_steps_play_their_owned_events_once() {
    use crate::zilart_events as ze;
    let seen = |h: &Authority| h.state.sandoria_event.map(|c| (c.zone, c.event, c.serial));
    let mut h = fixture(true);
    let mut played = Vec::new();
    for step in 0..STAGES.len() {
        // Gilgamesh, when the step is not his, reminds of it (his own step
        // and the steps retail has no line for name nothing).
        if step != 1 {
            let before = (snapshot(&h), seen(&h));
            place(&mut h, crate::norg::SCENE, &[(zm::GILGAMESH, 2.)]);
            assert!(talk(&mut h), "{step}: Gilgamesh is talkable");
            let reminder = ze::reminder(step as u8, crate::norg::SCENE, zm::GILGAMESH);
            assert_eq!(snapshot(&h), before.0, "{step}: a reminder changes nothing");
            match reminder {
                Some(c) => {
                    let (zone, event, serial) = seen(&h).unwrap();
                    assert_eq!((zone, event), (ze::NORG, c.event), "{step}");
                    assert_eq!(serial, before.1.map_or(1, |s| s.2 + 1), "{step}");
                }
                None => assert_eq!(seen(&h), before.1, "{step}"),
            }
        }
        let serial = seen(&h).map_or(0, |s| s.2);
        if let Some(i) =
            battlefield::for_step(step as u8).filter(|i| battlefield::ZILART[*i].remote())
        {
            at(&mut h, step);
            enter_arena(&mut h, step);
            let entered = ze::entered(step as u8).map(|c| (c.zone, c.event));
            assert_eq!(
                seen(&h).map(|s| (s.0, s.1)).filter(|_| entered.is_some()),
                entered,
                "{step}"
            );
            win(&mut h, i);
            leave_arena(&mut h, step);
            assert_eq!(usize::from(h.state.zilart.completed()), step + 1);
        } else {
            complete(&mut h, step);
        }
        let after = seen(&h);
        match ze::completed(step as u8) {
            Some(c) => {
                let (zone, event, _) = after.unwrap();
                assert_eq!((zone, event), (c.zone, c.event), "{step}");
                played.push(event);
            }
            None if ze::entered(step as u8).is_none() => {
                assert_eq!(after.map_or(0, |s| s.2), serial, "{step}: no event");
            }
            None => {}
        }
    }
    assert!(h.state.zilart.finished());
    assert_eq!(played, [1, 2, 114, 1, 17, 1, 51]);
    // Talking again to a finished step's speaker names nothing more.
    let last = seen(&h);
    at(&mut h, 0);
    talk(&mut h);
    assert_eq!(seen(&h), last);
    // Kazham's resident during ZM4: Jakoh Wahcondalo's 250/115.
    let mut k = through(3);
    place(&mut k, zm::KAZHAM_SCENE, &[(zm::KAZHAM_RESIDENT, 2.)]);
    let before = snapshot(&k);
    talk(&mut k);
    assert_eq!(snapshot(&k), before);
    assert_eq!(seen(&k).map(|s| (s.0, s.1)), Some((ze::KAZHAM, 115)));
}
