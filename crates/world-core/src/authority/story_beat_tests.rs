//! The expansion missions' beats (`crate::story_beats`) carried out by the
//! authority: every line walked from its first mission to its last, saves
//! from before the table, and the ways the character is carried.
use super::*;
use crate::mission_line::{AhtUrhganProgress, Progress, PromathiaProgress};
use crate::story_beats::{self as sb, Beat, Kind, Line};

/// An area of `zone` on the fixture's flat floor holding `actors`; the
/// character at the origin.
fn place(h: &mut Authority, zone: u16, actors: &[(u32, &str, Vec3, crate::area::Role)]) {
    use crate::area::{Binding, Definition};
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == zone)
        .map(|l| l.scene)
        .unwrap_or(0xbea7_0000 + u64::from(zone));
    let binding = Binding {
        scene,
        area_ordinal: zone,
        ..h.state.area.as_ref().unwrap().binding()
    };
    let actors = actors
        .iter()
        .map(|&(id, name, home, role)| crate::area::Actor {
            id,
            source_row: id & 0xfff,
            name: name.into(),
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
    h.state.practice = None;
    h.state.player.position = Vec3::ZERO;
    h.state.conversation.close();
    h.refresh_task_pages();
}

/// The whole game's three lines on a level-75 character.
fn whole_game() -> Authority {
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    let s = h.state.as_mut();
    s.zilart_available = true;
    s.zilart_paradox = true;
    s.cop_available = true;
    for on in [
        &mut s.cop_spires,
        &mut s.cop_chapter_two,
        &mut s.cop_chapter_three,
        &mut s.cop_chapter_four,
        &mut s.cop_chapter_five,
        &mut s.cop_louverance,
        &mut s.cop_three_paths,
        &mut s.cop_chapters_six_seven,
        &mut s.cop_chapter_eight,
        &mut s.cop_dawn,
        &mut s.cop_bibiki,
        &mut s.cop_teleports,
        &mut s.cop_psoxja,
        &mut s.cop_paradox,
        &mut s.toau_missions,
        &mut s.toau_chapter_one,
        &mut s.toau_chapter_two,
        &mut s.toau_chapter_three,
        &mut s.toau_chapter_four,
        &mut s.toau_chapter_five,
        &mut s.toau_chapter_six,
        &mut s.toau_finale,
        &mut s.story.available,
    ] {
        *on = true;
    }
    h
}

fn step(h: &Authority, line: Line) -> u8 {
    match line {
        Line::Zilart => h.state.zilart.completed(),
        Line::Promathia => h.state.cop.completed(),
        Line::AhtUrhgan => h.state.aht.completed(),
    }
}

/// The wins and key items of the missions of `line` before `step`.
fn earned(h: &mut Authority, line: Line, step: u8) {
    use crate::battlefield::Outcome::Won;
    use crate::mission_line::{AhtUrhgan, Line as _, Promathia};
    let s = h.state.as_mut();
    for (i, b) in line.fields().iter().enumerate().filter(|f| f.1.step < step) {
        match line {
            Line::Zilart if !s.battlefields.won(i) => {
                // One of the last mission's two fights.
                if i != crate::battlefield::ZILART_LATE[1] {
                    assert!(s.battlefields.enter(i), "{}", b.name);
                    s.battlefields.resolve(Won);
                }
            }
            Line::Promathia if !s.cop_battlefields.won(i) => {
                // One of Dawn's two fights.
                let dawn = crate::cop_missions::DAWN_BATTLEFIELD;
                if !Promathia::LATE.contains(&i)
                    || i == dawn
                        && !s
                            .cop_battlefields
                            .won(crate::cop_missions::PARADOX_BATTLEFIELD)
                {
                    assert!(s.cop_battlefields.enter(i), "{}", b.name);
                    s.cop_battlefields.resolve(Won);
                }
            }
            Line::AhtUrhgan if !s.aht_battlefields.won(i) => {
                if !AhtUrhgan::LATE.contains(&i) {
                    assert!(s.aht_battlefields.enter(i), "{}", b.name);
                    s.aht_battlefields.resolve(Won);
                }
            }
            _ => {}
        }
    }
    if line == Line::AhtUrhgan {
        let want = crate::toau_missions::expected_keys(step).unwrap();
        for k in crate::key_items::KeyItem::ALL {
            if want.has(k) {
                s.key_items.grant(k);
            } else if s.key_items.aht_urhgan_only().has(k) {
                s.key_items.take(k);
            }
        }
    }
}

/// Put `line` at mission `step`, as a save from before the table holds it.
fn put(h: &mut Authority, line: Line, step: u8) {
    let s = h.state.as_mut();
    let record = |magic: &[u8; 8], size: usize| {
        let mut b = vec![0u8; size];
        b[..8].copy_from_slice(magic);
        b[8] = step;
        b
    };
    if step == 0 {
        return;
    }
    match line {
        Line::Zilart => {
            let size = Progress::default().encode().unwrap().len();
            s.zilart = Progress::decode(&record(b"FFXIZIL1", size)).unwrap();
        }
        Line::Promathia => {
            use crate::mission_line::{Line as _, Promathia, THREE_PATHS};
            let size = PromathiaProgress::default().encode().unwrap().len();
            let mut b = record(b"FFXICOP1", size);
            if step > THREE_PATHS {
                // Every path of Three Paths walked.
                b[9..11].copy_from_slice(&Promathia::BRANCHES.to_le_bytes());
            }
            s.cop = PromathiaProgress::decode(&b).unwrap();
        }
        Line::AhtUrhgan => {
            let size = AhtUrhganProgress::default().encode().unwrap().len();
            s.aht = AhtUrhganProgress::decode(&record(b"FFXIAHT1", size)).unwrap();
        }
    }
}

fn open(h: &Authority, line: Line) -> Vec<&'static Beat> {
    story_beat_actions::open(&h.state, line)
}

fn active(h: &Authority, line: Line) -> Option<usize> {
    match line {
        Line::Zilart => h.state.battlefields.active_index(),
        Line::Promathia => h.state.cop_battlefields.active_index(),
        Line::AhtUrhgan => h.state.aht_battlefields.active_index(),
    }
}

/// Every opponent of the open battlefield falls.
fn win(h: &mut Authority, line: Line, field: usize) {
    let foes = line.fields()[field].opponents;
    let actors: Vec<_> = foes
        .iter()
        .enumerate()
        .map(|(n, o)| {
            (
                o.id,
                o.name,
                Vec3::new(0., 0., 10. + 8. * n as f32),
                crate::area::Role::Hostile,
            )
        })
        .collect();
    let b = &line.fields()[field];
    let zone = b
        .arena
        .unwrap_or_else(|| h.state.area.as_ref().unwrap().binding().area_ordinal);
    place(h, zone, &actors);
    for o in foes {
        let s = h.state.as_mut();
        match line {
            Line::Zilart => zilart_actions::defeat(s, o.id).unwrap(),
            Line::Promathia => cop_actions::defeat(s, o.id).unwrap(),
            Line::AhtUrhgan => toau_actions::defeat(s, o.id).unwrap(),
        }
    }
    assert_eq!(active(h, line), None, "{}", b.name);
}

/// Do beat `b` as a player would.
fn carry_out(h: &mut Authority, b: &Beat) {
    let mut actors = Vec::new();
    if b.actor != 0 {
        actors.push((
            b.actor,
            b.name,
            Vec3::new(2., 0., 0.),
            crate::area::Role::Interactable,
        ));
    }
    if let Kind::Fight(field) = b.kind {
        if !b.line.fields()[field].remote() {
            for (n, o) in b.line.fields()[field].opponents.iter().enumerate() {
                actors.push((
                    o.id,
                    o.name,
                    Vec3::new(0., 0., 10. + 8. * n as f32),
                    crate::area::Role::Hostile,
                ));
            }
        }
    }
    place(h, b.zone, &actors);
    if b.actor != 0 {
        // Something to say, or a talk does not reach them: a point or a door
        // has no lines of its own.
        let speaker = h.state.npcs.iter().find(|n| n.id == b.actor).unwrap();
        assert!(!speaker.pages.is_empty(), "nobody answers at {b:?}");
    }
    // What the story asks the player to bring.
    for k in &b.needs {
        h.state.key_items.grant(*k);
    }
    for k in b.line.steps()[usize::from(b.step)].requires {
        h.state.key_items.grant(*k);
    }
    if let Some(item) = b.item {
        h.state.fish_give(item, 1);
    }
    h.state.wallet.credit(b.pay);
    let s = h.state.as_mut();
    match b.kind {
        Kind::Arrive => story_beat_actions::arrive(s, false).unwrap(),
        Kind::Walk(_) => {
            s.player.position = b.at;
            s.clock = crate::clock::WorldClock::default();
            story_beat_actions::tick(s).unwrap();
            s.player.position = Vec3::ZERO;
        }
        Kind::Talk => assert!(story_beat_actions::talk(s, b.actor).unwrap(), "{b:?}"),
        Kind::Fight(field) => {
            assert!(story_beat_actions::talk(s, b.actor).unwrap(), "{b:?}");
            if let Some(event) = b.event {
                // A teleporter pad asks first.
                assert_eq!(active(h, b.line), None, "{b:?}");
                event_answer_actions::answer(h.state.as_mut(), b.zone, event, true, 0, 0);
            }
            assert_eq!(active(h, b.line), Some(field), "{b:?}");
            win(h, b.line, field);
        }
    }
}

/// Walk `line` from `from` through its last mission with beats; missions
/// without them are stepped over.
fn walk(line: Line, from: u8) {
    let mut h = whole_game();
    put(&mut h, line, from);
    if line == Line::Zilart {
        // Apocalypse Nigh waits for Dawn.
        let all = Line::Promathia.steps().len() as u8;
        put(&mut h, Line::Promathia, all);
        earned(&mut h, Line::Promathia, all);
    }
    earned(&mut h, line, from);
    let mut refused: Vec<String> = Vec::new();
    for now in from..line.steps().len() as u8 {
        if !sb::covers(line, now) {
            put(&mut h, line, now + 1);
            earned(&mut h, line, now + 1);
            continue;
        }
        assert_eq!(step(&h, line), now);
        for _ in 0..40 {
            if step(&h, line) != now {
                break;
            }
            let b = open(&h, line)
                .into_iter()
                .find(|b| !b.extra)
                .unwrap_or_else(|| panic!("{line:?} {now}: nothing to do"));
            carry_out(&mut h, b);
            // Every state between two beats can be saved.
            for r in [
                h.state.zilart.validate(),
                h.state.cop.validate(),
                h.state.aht.validate(),
            ] {
                r.unwrap();
            }
            // And the whole save loads, with the key items handed over so far.
            let saved = h.checkpoint();
            if let Err(why) = h.restore(saved) {
                let after = sb::of(line, now).position(|o| o == b).unwrap_or_default();
                refused.push(format!("{now} after beat {after}: {why}"));
            }
        }
        assert_eq!(step(&h, line), now + 1, "{line:?} {now} completes");
    }
    refused.dedup();
    assert!(
        refused.is_empty(),
        "{line:?}: saves that do not load:\n{}",
        refused.join("\n")
    );
}

/// Rise of the Zilart begins on arriving in Norg at rank 6 of the character's
/// own nation, whichever that is.
#[test]
fn story_rise_of_the_zilart_begins_at_rank_six_of_any_nation() {
    use crate::campaign::Campaign;
    use crate::other_nations::{Nation, State as Nations};
    for (campaign, nation) in [
        (Campaign::Bastok, Nation::Bastok),
        (Campaign::Windurst, Nation::Windurst),
    ] {
        // The record holds the ranks completed: five are rank 6.
        for (done, begins) in [(4u8, 0u8), (5, 1)] {
            let mut h = whole_game();
            let s = h.state.as_mut();
            s.career =
                crate::jobs::Career::start_campaign_encounters(crate::jobs::Job::Warrior, campaign)
                    .unwrap();
            let mut nations = Nations::default();
            nations.adopt(nation).unwrap();
            let mut bytes = nations.encode();
            bytes[20 + nation.index() * 4] = done;
            s.other_nations = Nations::decode(&bytes).unwrap();
            assert_eq!(h.state.own_rank(), done + 1, "{nation:?}");
            place(&mut h, 252, &[]);
            story_beat_actions::arrive(h.state.as_mut(), false).unwrap();
            assert_eq!(h.state.zilart.completed(), begins, "{nation:?} {done}");
        }
    }
}

#[test]
fn story_rise_of_the_zilart_is_walked_by_its_beats() {
    walk(Line::Zilart, 1);
}
#[test]
fn story_chains_of_promathia_is_walked_by_its_beats() {
    walk(Line::Promathia, 0);
}
#[test]
fn story_treasures_of_aht_urhgan_is_walked_by_its_beats() {
    walk(Line::AhtUrhgan, 0);
}

/// A save whose record still names the mission's fight as open, or as won,
/// before the table was there.
#[test]
fn story_fight_won_before_the_table_still_counts() {
    for line in Line::ALL {
        for now in 0..line.steps().len() as u8 {
            let Some((b, field)) = sb::of(line, now).find_map(|b| match b.kind {
                Kind::Fight(i) => Some((b, i)),
                _ => None,
            }) else {
                continue;
            };
            let mut h = whole_game();
            if line == Line::Zilart {
                put(&mut h, Line::Promathia, Line::Promathia.steps().len() as u8);
            }
            put(&mut h, line, now);
            if now == 0 {
                continue;
            }
            // No fight of this mission: nothing is taken from the character,
            // and there is something to do.
            let first = open(&h, line);
            assert!(!first.is_empty(), "{line:?} {now}");
            // The old record with the fight won: only what follows is asked.
            let s = h.state.as_mut();
            let fought = match line {
                Line::Zilart => s.battlefields.enter(field),
                Line::Promathia => s.cop_battlefields.enter(field),
                Line::AhtUrhgan => s.aht_battlefields.enter(field),
            };
            assert!(fought, "{line:?} {now}");
            place(&mut h, b.zone, &[]);
            win(&mut h, line, field);
            for o in open(&h, line) {
                assert!(
                    step(&h, line) > now || o.extra || o.track != b.track || o.order >= b.order,
                    "{o:?} is behind the won fight"
                );
            }
        }
    }
}

/// A wide flat floor at height 0 under the character.
fn flat(h: &mut Authority) {
    let (a, b) = (-2000., 2000.);
    h.state.as_mut().collision = std::sync::Arc::new(CollisionWorld::new([
        [[a, 0., a], [b, 0., b], [b, 0., a]],
        [[a, 0., a], [a, 0., b], [b, 0., b]],
    ]));
}

fn ticks(h: &mut Authority, n: u32) {
    for _ in 0..n {
        let s = h.state.as_mut();
        s.clock = crate::clock::WorldClock::default();
        story_beat_actions::tick(s).unwrap();
    }
}

fn stands_at(h: &Authority, x: f32, z: f32) -> bool {
    let p = h.state.player.position;
    Vec2::new(p.x, p.z).distance(Vec2::new(x, z)) < 2.
}

/// The event whose answer is waited for.
fn asks(h: &Authority) -> Option<(u16, u16)> {
    h.state.event_answer.as_ref().map(|p| (p.zone, p.event))
}

#[test]
fn story_ways_of_the_palace_carry_the_character() {
    let mut h = whole_game();
    put(&mut h, Line::Promathia, 29);
    place(&mut h, 34, &[]);
    flat(&mut h);
    // Arriving on a way does not take it; stepping onto it does.
    h.state.as_mut().story.arrived();
    h.state.player.position = Vec3::new(10., 0., -320.);
    ticks(&mut h, 3);
    assert!(stands_at(&h, 10., -320.));
    h.state.player.position = Vec3::new(0., 0., -320.);
    ticks(&mut h, 1);
    h.state.player.position = Vec3::new(10., 0., -320.);
    ticks(&mut h, 1);
    assert!(stands_at(&h, -368.8, 260.), "{:?}", h.state.player.position);

    // A way whose event asks: "No." stays, "Yes." goes.
    for (answer, x) in [(1, -504.), (0, 336.)] {
        h.state.player.position = Vec3::ZERO;
        ticks(&mut h, 1);
        h.state.player.position = Vec3::new(-504., 0., 699.5);
        ticks(&mut h, 1);
        assert_eq!(h.state.maw_event.map(|m| (m.0, m.1)), Some((34, 150)));
        assert_eq!(asks(&h), Some((34, 150)));
        assert!(event_answer_actions::answer(
            h.state.as_mut(),
            34,
            150,
            true,
            answer,
            0
        ));
        assert!(stands_at(&h, x, 700.), "{answer}");
    }
    // Before the mission the way is not there.
    put(&mut h, Line::Promathia, 20);
    h.state.player.position = Vec3::ZERO;
    ticks(&mut h, 1);
    h.state.player.position = Vec3::new(10., 0., -320.);
    ticks(&mut h, 1);
    assert!(stands_at(&h, 10., -320.));
}

/// The Stellar Fulcrum is entered from the teleporter pad on the twelfth
/// floor of Upper Delkfutt's Tower: stepping onto it asks, "No." stays, and
/// the pad asks again only after the character left it. The Elevator has
/// nothing to do with it.
#[test]
fn story_pad_of_the_tower_asks_before_its_fight() {
    use crate::zilart_missions::DELKFUTT_PAD;
    let pad = open(
        &{
            let mut h = whole_game();
            put(&mut h, Line::Zilart, 7);
            h
        },
        Line::Zilart,
    )
    .into_iter()
    .find(|b| matches!(b.kind, Kind::Fight(2)))
    .unwrap();
    assert_eq!((pad.zone, pad.actor), (158, DELKFUTT_PAD));
    assert!(pad.text.contains("twelfth floor"));
    let off = pad.at + Vec3::new(5., 0., 0.);

    let mut h = whole_game();
    put(&mut h, Line::Zilart, 7);
    for key in Line::Zilart.steps()[7].requires {
        h.state.key_items.grant(*key);
    }
    let elevator = crate::nation_mission::appointment::ELEVATOR;
    let role = crate::area::Role::Interactable;
    place(
        &mut h,
        158,
        &[(elevator, "Elevator", Vec3::new(2., 0., 0.), role)],
    );
    assert!(!story_beat_actions::talk(h.state.as_mut(), elevator).unwrap());
    for answer in [1, 0] {
        h.state.player.position = off;
        ticks(&mut h, 1);
        assert_eq!(asks(&h), None);
        h.state.player.position = pad.at;
        ticks(&mut h, 1);
        assert_eq!(asks(&h), Some((158, 1)));
        assert_eq!(active(&h, Line::Zilart), None);
        event_answer_actions::answer(h.state.as_mut(), 158, 1, true, answer, 0);
        ticks(&mut h, 3);
        assert_eq!(asks(&h), None, "still on the pad");
        assert_eq!(active(&h, Line::Zilart), (answer == 0).then_some(2));
    }
    // Before the mission, and after it, the pad is silent.
    for step in [6, 8] {
        let mut h = whole_game();
        put(&mut h, Line::Zilart, step);
        place(&mut h, 158, &[]);
        h.state.player.position = off;
        ticks(&mut h, 1);
        h.state.player.position = pad.at;
        ticks(&mut h, 1);
        assert_eq!(asks(&h), None);
    }
}

/// One menu of two ways (the Garden's middle lift).
#[test]
fn story_lift_goes_where_its_menu_says() {
    for (answer, x) in [(0, 420.), (1, -420.)] {
        let mut h = whole_game();
        put(&mut h, Line::Promathia, 31);
        place(&mut h, 35, &[]);
        flat(&mut h);
        ticks(&mut h, 1);
        h.state.player.position = Vec3::new(-420., 0., -420.);
        ticks(&mut h, 1);
        assert_eq!(asks(&h), Some((35, 156)));
        event_answer_actions::answer(h.state.as_mut(), 35, 156, true, answer, 0);
        assert!(stands_at(&h, x, 380.), "{answer}");
    }
}

/// The Chamber of Oracles: into the closed middle with the fight, and out of
/// it after the win, also for a save that was made inside.
#[test]
fn story_closed_arena_lets_the_character_in_and_out() {
    let (line, now, field) = (Line::Zilart, 5, 1);
    let mut h = whole_game();
    put(&mut h, line, now);
    let b = sb::of(line, now)
        .find(|b| b.kind == Kind::Fight(field))
        .unwrap();
    let mut actors = vec![(
        b.actor,
        b.name,
        Vec3::new(100., 0., 0.),
        crate::area::Role::Interactable,
    )];
    for (n, o) in line.fields()[field].opponents.iter().enumerate() {
        let home = Vec3::new(5. * n as f32, 0., 20.);
        actors.push((o.id, o.name, home, crate::area::Role::Hostile));
    }
    place(&mut h, b.zone, &actors);
    flat(&mut h);
    for k in line.steps()[usize::from(now)].requires {
        h.state.key_items.grant(*k);
    }
    h.state.player.position = Vec3::new(98., 0., 0.);
    assert!(story_beat_actions::talk(h.state.as_mut(), b.actor).unwrap());
    assert_eq!(active(&h, line), Some(field));
    ticks(&mut h, 60);
    assert!(
        h.state.player.position.distance(Vec3::new(10., 0., 20.)) < 45.,
        "{:?}",
        h.state.player.position
    );
    let inside = h.state.player.position;
    for o in line.fields()[field].opponents {
        zilart_actions::defeat(h.state.as_mut(), o.id).unwrap();
    }
    assert!(step(&h, line) > now);
    ticks(&mut h, 300);
    let after = b.after.unwrap();
    assert!(
        stands_at(&h, after.x, after.z),
        "{:?}",
        h.state.player.position
    );
    // Loaded inside, with no fight open.
    h.state.as_mut().story.arrived();
    h.state.player.position = inside;
    ticks(&mut h, 300);
    assert!(stands_at(&h, after.x, after.z));
}

/// What is done in a mission is saved, and a record without it begins the
/// mission's list.
#[test]
fn story_beats_survive_a_save() {
    for line in Line::ALL {
        for now in 1..line.steps().len() as u8 {
            if !sb::covers(line, now) {
                continue;
            }
            let mut h = whole_game();
            put(&mut h, line, now);
            let s = h.state.as_mut();
            let bits: Vec<u8> = sb::of(line, now).map(|b| b.bit).collect();
            let bytes = match line {
                Line::Zilart => {
                    bits.iter().for_each(|b| s.zilart.mark_beat(*b));
                    let bytes = s.zilart.encode().unwrap();
                    assert_eq!(Progress::decode(&bytes).unwrap(), s.zilart);
                    bytes.to_vec()
                }
                Line::Promathia => {
                    bits.iter().for_each(|b| s.cop.mark_beat(*b));
                    let bytes = s.cop.encode().unwrap();
                    assert_eq!(PromathiaProgress::decode(&bytes).unwrap(), s.cop);
                    bytes.to_vec()
                }
                Line::AhtUrhgan => {
                    bits.iter().for_each(|b| s.aht.mark_beat(*b));
                    let bytes = s.aht.encode().unwrap();
                    assert_eq!(AhtUrhganProgress::decode(&bytes).unwrap(), s.aht);
                    bytes.to_vec()
                }
            };
            assert!(!bytes.is_empty());
        }
    }
}
