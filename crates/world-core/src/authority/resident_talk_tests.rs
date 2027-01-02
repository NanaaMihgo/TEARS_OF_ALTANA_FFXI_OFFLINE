//! re757: talking to a town resident names its owned event or line
//! (`lsb_talk`) for presentation; nothing else changes.
use super::*;
use crate::lsb_talk::Show;

const AILEVIA: u32 = 0x010e_607e;
const SHILAH: u32 = 0x010e_6019;

fn send(h: &mut Authority, command: Command) -> bool {
    let bytes = Request {
        sequence: h.next_sequence(),
        command,
    }
    .encode()
    .unwrap();
    h.receive(&bytes).unwrap()
}

/// Southern San d'Oria over a flat floor at `height` (the residents whose
/// retail height is near it stand on it), the player 1.5 m from `npc`.
fn town(height: f32, npc: u32) -> Authority {
    town_of(230, height, npc)
}
fn town_of(zone: u16, height: f32, npc: u32) -> Authority {
    let scene = crate::warp_network::scene(zone).unwrap();
    let area = std::sync::Arc::new(
        crate::area::Definition::new(
            crate::area::Binding {
                scene,
                area_ordinal: zone,
                entity_slot: 6720 + u32::from(zone),
                entity_source: 1,
                area_source: 2,
            },
            // One far population row (an area holds at least one).
            vec![crate::area::Actor {
                id: 0x0100_0fff | u32::from(zone) << 12,
                source_row: 1,
                name: "Far row".into(),
                home: Vec3::new(250., height, 250.),
                radius: 0.3,
                height: 1.8,
                role: crate::area::Role::Interactable,
            }],
        )
        .unwrap(),
    );
    let h = height;
    let floor = CollisionWorld::new([
        [[-300., h, -300.], [300., h, 300.], [300., h, -300.]],
        [[-300., h, -300.], [-300., h, 300.], [300., h, 300.]],
    ]);
    let mut host = Authority::new_area(floor, Vec2::ZERO, scene, area).unwrap();
    let at = host
        .state
        .npcs
        .iter()
        .find(|n| n.id == npc)
        .unwrap()
        .position;
    let mut checkpoint = host.checkpoint();
    checkpoint.position = at + Vec3::X * 1.5;
    host.restore(checkpoint).unwrap();
    host
}

#[test]
fn a_resident_plays_its_owned_event_and_another_says_its_owned_line() {
    let mut host = town(-2.101, AILEVIA);
    assert!(host.state.town_residents.contains(&AILEVIA));
    assert_eq!(host.state.resident_talk, None);
    let before = host.checkpoint();
    assert!(send(&mut host, Command::SelectTarget(Some(AILEVIA))));
    assert!(send(&mut host, Command::Interact));
    let cue = host.state.resident_talk.unwrap();
    assert_eq!((cue.zone, cue.actor, cue.serial), (230, AILEVIA, 1));
    assert_eq!(
        cue.show,
        Show::Event {
            event: 615,
            params: [0; 8]
        }
    );
    assert_eq!(host.state.conversation.npc_id(), Some(AILEVIA));
    // Presentation only: the saved state is unchanged.
    assert_eq!(host.checkpoint(), before);
    // Talking again is a new cue.
    assert!(send(&mut host, Command::Interact));
    if host.state.conversation.is_open() {
        assert!(send(&mut host, Command::Interact));
    }
    assert!(send(&mut host, Command::Interact));
    assert_eq!(host.state.resident_talk.unwrap().serial, 2);

    // Shilah's owned line (this install numbers it 8114; LandSandBoat 8157).
    let mut inn = town(0., SHILAH);
    assert!(send(&mut inn, Command::SelectTarget(Some(SHILAH))));
    assert!(send(&mut inn, Command::Interact));
    let cue = inn.state.resident_talk.unwrap();
    assert_eq!(cue.show, Show::Text { message: 8114 });
    assert_eq!(
        inn.state.conversation.page(&inn.state.npcs).map(|(n, _)| n),
        Some("Shilah")
    );
}

#[test]
fn residents_without_a_talk_row_stay_silent() {
    let host = town(-2.101, AILEVIA);
    for npc in &host.state.npcs {
        if host.state.town_residents.contains(&npc.id) {
            assert_eq!(
                npc.pages.is_empty(),
                crate::lsb_talk::talk(npc.id).is_none()
                    && !super::quest_log_actions::person(230, &npc.name),
                "{}",
                npc.name
            );
        }
    }
}

fn talk(h: &mut Authority, npc: u32) -> Show {
    assert!(send(h, Command::SelectTarget(Some(npc))));
    assert!(send(h, Command::Interact));
    // Close the page so the next talk is a new one.
    while h.state.conversation.is_open() {
        assert!(send(h, Command::Interact));
    }
    h.state.resident_talk.unwrap().show
}

#[test]
fn a_resident_answers_by_the_characters_nation() {
    // re769: Mokop-Sankop's script reads the nation: a San d'Orian hears
    // "What a huge city-witty!" (LandSandBoat 8179, owned 8136), anyone
    // else "I'm not fond of San d'Orians" (8178, owned 8135).
    const MOKOP: u32 = 0x010e_6082;
    let mut host = town(-1.999, MOKOP);
    let before = host.checkpoint();
    assert_eq!(talk(&mut host, MOKOP), Show::Text { message: 8136 });
    assert_eq!(host.checkpoint(), before);
    host.state
        .other_nations
        .adopt(crate::other_nations::Nation::Bastok)
        .unwrap();
    assert_eq!(talk(&mut host, MOKOP), Show::Text { message: 8135 });
}

#[test]
fn an_alternating_resident_falls_back_to_its_default_action() {
    // re769: Exoroche has a default action (event 76) and a script whose
    // paths all need quest progress; the script's turn shows nothing to a
    // new character, so both turns play the default. The turn is transient.
    const EXOROCHE: u32 = 0x010e_603c;
    let mut host = town(0., EXOROCHE);
    assert!(crate::lsb_talk::talk(EXOROCHE).unwrap().alternates());
    let before = host.checkpoint();
    for turn in 0..3 {
        assert_eq!(
            talk(&mut host, EXOROCHE),
            Show::Event {
                event: 76,
                params: [0; 8]
            },
            "talk {turn}"
        );
        assert_eq!(host.state.resident_turns.contains(&EXOROCHE), turn % 2 == 0);
    }
    assert_eq!(host.checkpoint(), before);
}

#[test]
fn service_residents_run_landsandboats_shared_functions() {
    // re783: Camereine, a chocobo renter, runs
    // `xi.rentalChocobo.renterOnTrigger`: without a chocobo license her
    // refusal, owned event 602. Nothing is saved.
    const CAMEREINE: u32 = 0x010e_602f;
    let mut host = town(-1.548, CAMEREINE);
    let before = host.checkpoint();
    assert_eq!(
        talk(&mut host, CAMEREINE),
        Show::Event {
            event: 602,
            params: [0; 8]
        }
    );
    assert_eq!(host.checkpoint(), before);
    // Moozo-Koozo, a title changer (`xi.titleChanger.onTrigger`): six title
    // masks (a new character holds none of each group's 28 titles: bits
    // 1-28 set), then 1 and the gil.
    const MOOZO: u32 = 0x010e_60ca;
    let mut host = town(0.011, MOOZO);
    let mask = (1 << 29) - 2;
    assert_eq!(
        talk(&mut host, MOOZO),
        Show::Event {
            event: 675,
            params: [mask, mask, mask, mask, mask, mask, 1, 0]
        }
    );
    // Violitte, a map vendor (`xi.maps.onTrigger`): the maps held, as bits
    // of the first three parameters; a map key item sets one.
    const VIOLITTE: u32 = 0x010e_600b;
    let mut host = town(-1.999, VIOLITTE);
    assert_eq!(
        talk(&mut host, VIOLITTE),
        Show::Event {
            event: 595,
            params: [0; 8]
        }
    );
    assert!(host
        .state
        .key_items
        .grant(crate::key_items::KeyItem::MapOfNorg));
    let Show::Event { event, params } = talk(&mut host, VIOLITTE) else {
        panic!("Violitte plays an event");
    };
    assert_eq!(event, 595);
    assert_eq!(params[3..], [0; 5]);
    assert_eq!(params[..3].iter().map(|p| p.count_ones()).sum::<u32>(), 1);
}

#[test]
fn a_quest_container_gives_a_new_character_its_line() {
    // re783: Ufanne (Port San d'Oria) has no default action and no script
    // line for a new character; two quest containers (The Rivalry, The
    // Competition, both not started) give her event 310.
    let ufanne = crate::lsb_talk::scripts()
        .iter()
        .find(|s| s.zone == 232 && s.script == "Ufanne")
        .unwrap();
    assert!(ufanne.default.is_none());
    assert_eq!(ufanne.quest.len(), 2);
    let facts = crate::lsb_talk::Facts {
        ranks: [1; 3],
        sandoria_mission: u16::MAX,
        job: 1,
        level: 1,
        ..Default::default()
    };
    let c = crate::lsb_talk::choose(ufanne, &facts, false).unwrap();
    assert_eq!(
        c.talk,
        crate::lsb_talk::Talk::Event {
            event: 310,
            params: vec![]
        }
    );
}

#[test]
fn a_title_changer_makes_a_held_title_current_for_its_price() {
    // re847: Moozo-Koozo's 675 shows the titles held (their mask bits
    // clear) and its answer (group * 256 + index) makes the row's title
    // current for the group's price (LandSandBoat's `xi.titleChanger`).
    const MOOZO: u32 = 0x010e_60ca;
    let mut host = town(0.011, MOOZO);
    host.state.wallet = host.state.wallet.prepare();
    assert!(host.state.wallet.credit(1000));
    // NEW_ADVENTURER (the 200-gil group's row 1) and BEAN_CUISINE_SALTER
    // (row 2), the later earned one current.
    host.state.titles.earn(206);
    host.state.titles.earn(45);
    let mask: i32 = (1 << 29) - 2;
    let answer = |host: &mut Authority, option: i32| {
        let Show::Event { event, params } = talk(host, MOOZO) else {
            panic!("no menu");
        };
        assert_eq!(event, 675);
        assert_eq!(params[0], mask & !(1 << 1) & !(1 << 2));
        assert_eq!(params[1..6], [mask; 5]);
        assert_eq!(params[6], 1);
        assert_eq!(params[7] as u32, host.state.wallet.gil());
        assert!(host.state.event_answer.is_some());
        send(
            host,
            Command::EventAnswer {
                zone: 230,
                event: 675,
                played: true,
                option,
                frames: 0,
            },
        );
        assert!(host.state.event_answer.is_none());
        (host.state.titles.current(), host.state.wallet.gil())
    };
    // "Nothing." and a row whose title is not held change nothing.
    assert_eq!(answer(&mut host, 0x4000_0000), (Some(45), 1000));
    assert_eq!(answer(&mut host, 3), (Some(45), 1000));
    // Row 1: NEW_ADVENTURER for 200 gil, with its line.
    assert_eq!(answer(&mut host, 1), (Some(206), 800));
    assert!(matches!(
        host.state.battle.entries().back().map(|e| e.kind),
        Some(crate::battle::Kind::TitleChanged(206))
    ));
    // The current title again: nothing paid.
    assert_eq!(answer(&mut host, 1), (Some(206), 800));
    // Not affordable: nothing.
    host.state.wallet = Default::default();
    host.state.wallet = host.state.wallet.prepare();
    assert!(host.state.wallet.credit(150));
    assert_eq!(answer(&mut host, 2), (Some(206), 150));
    // The choice rides the checkpoint (kept beside the save with the titles).
    assert_eq!(host.checkpoint().titles.current(), Some(206));
}

/// Tarnotik of Oldton Movalpolos takes a Snow Lily from 5-3 Three Paths on and
/// brings its giver to Mine Shaft #2716, where the Shaft Entrance stands; the
/// host does not send anyone there back to the Rusty Lever.
#[test]
fn tarnotik_takes_a_snow_lily_for_the_way_to_the_mine_shaft() {
    use crate::inventory::Item;
    const TARNOTIK: u32 = 0x0100_b0d8;
    for (missions, lily, leaves) in [(19, 1, true), (40, 2, true), (18, 1, false), (19, 0, false)] {
        let mut host = town_of(11, -12., TARNOTIK);
        host.state.cop = crate::mission_line::PromathiaProgress::at(missions);
        assert!(lily == 0 || host.state.craft_give(Item::SnowLily as u16, lily));
        let Show::Event { event, .. } = talk(&mut host, TARNOTIK) else {
            panic!("no event");
        };
        assert_eq!(event == 32, leaves, "{missions} {lily}: {event}");
        assert!([30, 31, 32].contains(&event));
        if !leaves {
            assert!(host.state.event_answer.is_none());
            continue;
        }
        let answer = Command::EventAnswer {
            zone: 11,
            event: 32,
            played: true,
            option: 0,
            frames: 100,
        };
        assert!(send(&mut host, answer));
        assert_eq!(host.state.fish_held(Item::SnowLily as u16), lily - 1);
        let key = host.state.warp_request.unwrap().key;
        let arrival = crate::warp_network::destination(key).unwrap().arrival;
        assert_eq!(arrival.zone, 13);
        assert!(!crate::promathia_zones::shaft_arena(arrival.position));
    }
}

/// Faurie of the Chateau d'Oraguille leads out into Northern San d'Oria on
/// "yes" (506's answer 0, `crate::event_exits`); "no" and an event that
/// cannot play leave the character inside.
#[test]
fn faurie_leads_out_of_the_chateau_on_yes() {
    const FAURIE: u32 = 0x010e_9011;
    for (played, option, leaves) in [(true, 0, true), (true, 1, false), (false, 0, false)] {
        let scene = crate::warp_network::scene(233).unwrap();
        let area = std::sync::Arc::new(
            crate::area::Definition::new(
                crate::area::Binding {
                    scene,
                    area_ordinal: 233,
                    entity_slot: 6953,
                    entity_source: 1,
                    area_source: 2,
                },
                vec![crate::area::Actor {
                    id: 0x010e_9fff,
                    source_row: 1,
                    name: "Far row".into(),
                    home: Vec3::new(250., 0., 250.),
                    radius: 0.3,
                    height: 1.8,
                    role: crate::area::Role::Interactable,
                }],
            )
            .unwrap(),
        );
        let floor = CollisionWorld::new([
            [[-300., 0., -300.], [300., 0., 300.], [300., 0., -300.]],
            [[-300., 0., -300.], [-300., 0., 300.], [300., 0., 300.]],
        ]);
        let mut host = Authority::new_area(floor, Vec2::ZERO, scene, area).unwrap();
        let at = host.state.npcs.iter().find(|n| n.id == FAURIE).unwrap();
        let mut checkpoint = host.checkpoint();
        checkpoint.position = at.position + Vec3::X * 1.5;
        host.restore(checkpoint).unwrap();
        assert!(send(&mut host, Command::SelectTarget(Some(FAURIE))));
        assert!(send(&mut host, Command::Interact));
        assert_eq!(
            host.state.resident_talk.unwrap().show,
            Show::Event {
                event: 506,
                params: [0; 8]
            }
        );
        assert!(host.state.warp_request.is_none(), "not before the answer");
        assert!(send(
            &mut host,
            Command::EventAnswer {
                zone: 233,
                event: 506,
                played,
                option,
                frames: 100,
            }
        ));
        let to = host
            .state
            .warp_request
            .and_then(|r| crate::warp_network::destination(r.key))
            .map(|d| d.arrival.zone);
        assert_eq!(to, leaves.then_some(231), "{played} {option}");
        if leaves {
            assert!(!host.state.conversation.is_open());
        }
    }
}
