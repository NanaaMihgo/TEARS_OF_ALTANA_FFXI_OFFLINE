//! Chains of Promathia chapter 5 (27G) through the ordinary Interact and
//! combat commands, with no seeded completion: 1-1 to 4-4 as in 27F (every
//! speaker, every fight real), then 5-1 at Pso'Xja's Stone Door (Nunyunuwi's
//! fight is its authored outcome) and 5-2 Desires of Emptiness as a real
//! fight in the Spire of Vahzl (opened at Promyvion - Vahzl's Memory Flux)
//! against Procreator, then Cumulator, then Agonizer, one at a time; then the
//! stop at 5-3. Losses (knockout, time), wrong order (an Empty out of turn,
//! the door and the Memory Flux early), policy and catalog refusals and cold
//! restores (mid-fight, between defeats) are covered too. Analytical
//! fixtures on the 27F pattern: synthetic areas bound to each scene, the
//! speaker or entrance at +2 X (a second one at -2 X), an object session
//! actor at +4 Z, the opponents from +10 Z, 8 m apart.
use super::test_walks::walked;
use super::*;
use crate::battlefield::{Event, PROMATHIA};
use crate::cop_missions::{
    Reach, CHAPTER_FIVE_ABSENT_NOTE, CID, DARKNESS_NAMED_BATTLEFIELD, DEN_PRISHE,
    DESIRES_BATTLEFIELD, DESPACHIAIRE, ESHANTARL, IVY_ENTRANCE, JUSTINIUS, LIOUMERE_ENTRANCE,
    MAW_ENTRANCE, MONBERAUX, PHERIMOCIEL, PRISHE, ROAD_FORKS_BATTLEFIELDS, SAFEHOLD_SCENE,
    SAVAGE_BATTLEFIELD, SAVAGE_ENTRANCE, SPIRE_ENTRANCES, STONE_DOOR, UNAVAILABLE_NOTE,
    VAHZL_ENTRANCE, WALNUT_DOOR,
};
use crate::key_items::KeyItem;
use crate::practice::{Opponent, Outcome};
use crate::promathia_zones::{self as pz, LinnPassage, VahzlSpirePassage};

const DESIRES: usize = DESIRES_BATTLEFIELD;
const OURYU: u32 = pz::SAVAGE_FOES[0].id;
const PROCREATOR: u32 = pz::DESIRES_FOES[0].id;
const CUMULATOR: u32 = pz::DESIRES_FOES[1].id;
const AGONIZER: u32 = pz::DESIRES_FOES[2].id;

pub(super) fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Place {
    Jeuno,
    Rulude,
    Safehold,
    Promyvion(usize),
    Spire(usize),
    Phomiuna,
    Misareaux,
    Riverne,
    Linn,
    Metalworks,
    Carpenters,
    Attohwa,
    LowerJeuno,
    Tahrongi,
    Maw,
    Sacrarium,
    Den,
    Psoxja,
    Vahzl,
    VahzlSpire,
    /// Louverance's path (27H).
    Oldton,
    Newton,
    Shaft,
    /// Tenzen's and Ulmia's paths (27H2).
    Bearclaw,
    Boneyard,
    SouthernSandoria,
    NorthernSandoria,
    WindurstWalls,
    LaTheine,
    Batallia,
    LowerDelkfutt,
    AvatarGate,
    /// Chapters 6 and 7 (27I): Upper Jeuno with the Marble Bridge door (an
    /// object) and Selbina with Mathilde's Son (a speaker).
    MarbleBridge,
    Selbina,
    /// Chapter 8 (27J): the entrances from -6 X, opponents from +10 Z.
    AlTaieu,
    HuXzoi,
    RuHmet,
    /// 8-4 Dawn (27K): Ru'Hmet with the Dawn Cermet Portal (an object
    /// session actor) at +4 Z.
    RuHmetDawn,
    /// Bibiki Bay (27L): its "???" from -6 X, Dalham from +10 Z.
    Bibiki,
    /// Empyreal Paradox (27Q): Promathia at +10 Z.
    Paradox,
}

/// A synthetic area for `at`: the speaker, resident or entrance at +2 X (a
/// second one at -2 X), an object session actor at +4 Z, battlefield
/// opponents from +10 Z, hidden until woken. The chapter 4 shape: Monarch
/// Linn holds the Mammets and Ouryu.
pub(super) fn place(h: &mut Authority, at: Place) {
    use crate::area::{Actor, Binding, Definition, Role};
    let actor = |id: u32, row: u32, name: &str, home: Vec3, role| Actor {
        id,
        source_row: row,
        name: name.into(),
        home,
        radius: 0.3,
        height: 1.8,
        role,
    };
    let near = Vec3::new(2., 0., 0.);
    let object = Vec3::new(0., 0., 4.);
    let foe = |z: &pz::Zone| -> Vec<Actor> {
        pz::arena_opponents(z.area)
            .enumerate()
            .map(|(i, f)| {
                actor(
                    f.id,
                    f.row,
                    f.name,
                    Vec3::new(0., 0., 10. + 8. * i as f32),
                    Role::Hostile,
                )
            })
            .collect()
    };
    let resident = |z: &pz::Zone| {
        let mut v = pz::chapter_two_residents(z.area)
            .chain(pz::chapter_three_residents(z.area))
            .chain(pz::chapter_four_residents(z.area))
            .chain(pz::chapter_five_residents(z.area))
            .map(|r| actor(r.id, r.row, r.name, near, Role::Interactable))
            .collect::<Vec<_>>();
        // The chapter 6 and 7 entrances of an extended shape (27I), at -6 X,
        // -10 X and so on.
        v.extend(
            pz::late_residents(z.area)
                .chain(pz::chapter_eight_residents(z.area))
                .chain(pz::bibiki_residents(z.area))
                .enumerate()
                .map(|(i, r)| {
                    actor(
                        r.id,
                        r.row,
                        r.name,
                        Vec3::new(-6. - 4. * i as f32, 0., 0.),
                        Role::Interactable,
                    )
                }),
        );
        v.extend(foe(z));
        v
    };
    let s = |a: crate::cop_missions::SessionActor, at: Vec3| (a.id, a.name, at);
    let speaker =
        |a: crate::cop_missions::SessionActor| (a.scene, a.area, vec![], vec![s(a, near)]);
    let thing =
        |a: crate::cop_missions::SessionActor| (a.scene, a.area, vec![], vec![s(a, object)]);
    let zoned = |z: pz::Zone| (z.scene, z.area, resident(&z), vec![]);
    let (scene, ordinal, population, session) = match at {
        Place::Jeuno => (
            MONBERAUX.scene,
            MONBERAUX.area,
            vec![],
            vec![s(MONBERAUX, near)],
        ),
        Place::Rulude => (
            PHERIMOCIEL.scene,
            PHERIMOCIEL.area,
            vec![],
            vec![s(PHERIMOCIEL, near), s(ESHANTARL, -near)],
        ),
        Place::Safehold => (
            SAFEHOLD_SCENE,
            pz::TAVNAZIAN_SAFEHOLD.area,
            vec![
                actor(JUSTINIUS, 9, "Justinius", near, Role::Interactable),
                actor(DESPACHIAIRE, 8, "Despachiaire", -near, Role::Interactable),
            ],
            vec![s(WALNUT_DOOR, object)],
        ),
        Place::Promyvion(i) => (
            pz::PROMYVIONS[i].scene,
            pz::PROMYVIONS[i].area,
            vec![],
            vec![s(SPIRE_ENTRANCES[i], near)],
        ),
        Place::Spire(i) => zoned(pz::SPIRE_ZONES[i]),
        Place::Phomiuna => zoned(pz::PHOMIUNA_AQUEDUCTS),
        Place::Misareaux => {
            let (scene, area, population, _) = zoned(pz::MISAREAUX_COAST);
            (scene, area, population, vec![s(SAVAGE_ENTRANCE, object)])
        }
        Place::Riverne => zoned(pz::RIVERNE_A01),
        Place::Linn => zoned(pz::MONARCH_LINN),
        Place::Metalworks => (CID.scene, CID.area, vec![], vec![s(CID, near)]),
        Place::Carpenters => zoned(pz::CARPENTERS_LANDING),
        Place::Attohwa => zoned(pz::ATTOHWA_CHASM),
        Place::LowerJeuno => (PRISHE.scene, PRISHE.area, vec![], vec![s(PRISHE, near)]),
        Place::Tahrongi => (
            MAW_ENTRANCE.scene,
            MAW_ENTRANCE.area,
            vec![],
            vec![s(MAW_ENTRANCE, near)],
        ),
        Place::Maw => zoned(pz::SHROUDED_MAW),
        Place::Sacrarium => zoned(pz::SACRARIUM),
        Place::Den => zoned(pz::SEALIONS_DEN),
        Place::Psoxja => {
            let (scene, area, population, _) = zoned(pz::PSOXJA);
            (scene, area, population, vec![s(STONE_DOOR, object)])
        }
        Place::Vahzl => zoned(pz::PROMYVION_VAHZL),
        Place::VahzlSpire => zoned(pz::SPIRE_OF_VAHZL),
        // Oldton: Louverance at +2 X, the Rusty Lever (an object) at +4 Z.
        Place::Oldton => {
            let z = pz::OLDTON_MOVALPOLOS;
            let [louverance, lever] = [0, 1].map(|i| pz::LOUVERANCE_RESIDENTS[i].1);
            (
                z.scene,
                z.area,
                vec![
                    actor(
                        louverance.id,
                        louverance.row,
                        louverance.name,
                        near,
                        Role::Interactable,
                    ),
                    actor(lever.id, lever.row, lever.name, object, Role::Interactable),
                ],
                vec![],
            )
        }
        Place::Newton => {
            let z = pz::NEWTON_MOVALPOLOS;
            let showman = pz::LOUVERANCE_RESIDENTS[2].1;
            (
                z.scene,
                z.area,
                vec![actor(
                    showman.id,
                    showman.row,
                    showman.name,
                    near,
                    Role::Interactable,
                )],
                vec![],
            )
        }
        Place::Shaft => zoned(pz::MINE_SHAFT),
        // Bearclaw and Boneyard: the entrance (an object) at +4 Z and the
        // opponents from +10 Z.
        Place::Bearclaw | Place::Boneyard => {
            let z = if at == Place::Bearclaw {
                pz::BEARCLAW_PINNACLE
            } else {
                pz::BONEYARD_GULLY
            };
            let mut v = pz::ulmia_residents(z.area)
                .map(|r| actor(r.id, r.row, r.name, object, Role::Interactable))
                .collect::<Vec<_>>();
            v.extend(foe(&z));
            (z.scene, z.area, v, vec![])
        }
        Place::SouthernSandoria => speaker(crate::cop_missions::HINAREE),
        Place::NorthernSandoria => speaker(crate::cop_missions::CHASALVIGE),
        Place::WindurstWalls => speaker(crate::cop_missions::YORAN_ORAN),
        Place::LaTheine => thing(crate::cop_missions::CARBUNCLE_ROCK),
        Place::Batallia => thing(crate::cop_missions::ACACIA_ROCK),
        Place::LowerDelkfutt => thing(crate::cop_missions::CERMET_DOOR),
        Place::AvatarGate => {
            let (scene, area, population, _) = zoned(pz::PSOXJA);
            let gate = crate::cop_missions::AVATAR_GATE;
            (scene, area, population, vec![s(gate, object)])
        }
        Place::MarbleBridge => (
            MONBERAUX.scene,
            MONBERAUX.area,
            vec![],
            vec![
                s(MONBERAUX, near),
                s(crate::cop_missions::MARBLE_BRIDGE_DOOR, object),
            ],
        ),
        Place::Selbina => speaker(crate::cop_missions::MATHILDES_SON),
        Place::AlTaieu => zoned(pz::AL_TAIEU),
        Place::Bibiki => zoned(pz::BIBIKI_BAY),
        Place::Paradox => zoned(pz::EMPYREAL_PARADOX),
        Place::HuXzoi => zoned(pz::GRAND_PALACE_OF_HU_XZOI),
        Place::RuHmet => zoned(pz::GARDEN_OF_RU_HMET),
        Place::RuHmetDawn => {
            let (scene, area, population, _) = zoned(pz::GARDEN_OF_RU_HMET);
            let portal = crate::cop_missions::DAWN_ENTRANCE;
            (scene, area, population, vec![s(portal, object)])
        }
    };
    let binding = Binding {
        scene,
        area_ordinal: ordinal,
        ..h.state.area.as_ref().unwrap().binding()
    };
    let area =
        std::sync::Arc::new(Definition::new_with_spawn(binding, population, Vec3::ZERO).unwrap());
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
    for (id, name, position) in session {
        h.state.npcs.push(Npc {
            id,
            name: name.into(),
            position,
            pages: Vec::new(),
        });
    }
    h.state.area_combat = crate::area_combat::Population::new(&area);
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
    h.state.area = Some(area);
    h.state.practice = None;
    h.state.player.position = Vec3::ZERO;
    h.state.conversation.close();
    h.refresh_task_pages();
}

pub(super) fn fixture(cop: bool, chapter_five: bool) -> Authority {
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.zilart_available = true;
    h.state.cop_available = cop;
    h.state.cop_spires = true;
    h.state.cop_chapter_two = true;
    h.state.cop_chapter_three = true;
    h.state.cop_chapter_four = true;
    h.state.cop_chapter_five = chapter_five;
    place(&mut h, Place::Jeuno);
    h
}

/// Stand at `x` (+1 by the first speaker, -1 by a second one), talk, close.
pub(super) fn talk_at(h: &mut Authority, x: f32) -> bool {
    h.state.player.position = Vec3::new(x, 0., 0.);
    let opened = send(h, Command::Interact);
    send(h, Command::CloseDialogue);
    opened
}

/// Talk to the object session actor at +4 Z.
pub(super) fn examine(h: &mut Authority) -> bool {
    h.state.player.position = Vec3::new(0., 0., 3.);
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

pub(super) fn area(h: &Authority) -> u16 {
    h.state.area.as_ref().unwrap().binding().area_ordinal
}

pub(super) fn rested(h: &mut Authority) {
    let hp = crate::resources::caps(h.state.career).hp;
    h.state.health.hp = hp;
    if let Some(r) = h.state.practice.as_mut().filter(|r| r.active()) {
        r.player_hp = hp;
    }
}

pub(super) fn engage(h: &mut Authority, id: u32) {
    rested(h);
    let home = h.state.area.as_ref().unwrap().actor(id).unwrap().home;
    h.state.player.position = home - Vec3::X * 1.2;
    assert!(h.state.npc_visible(id), "{id:#010x}");
    assert!(send(h, Command::SelectTarget(Some(id))));
    assert!(send(h, Command::Engage));
    assert_eq!(h.state.practice.unwrap().opponent, Opponent::Area(id));
}

/// Defeat `id`: the live round's own strike lands the last blow.
pub(super) fn fight(h: &mut Authority, id: u32) {
    engage(h, id);
    h.state.practice.as_mut().unwrap().enemy_hp = 1;
    for _ in 0..60 * 60 * 10 {
        if h.state.practice.is_some_and(|r| !r.active()) {
            break;
        }
        rested(h);
        // The opponent stays on its last HP (Nunyunuwi's regen,
        // `crate::monster_regen`, would outpace the character's swings).
        if let Some(r) = h.state.practice.as_mut().filter(|r| r.active()) {
            r.enemy_hp = r.enemy_hp.min(1);
        }
        h.advance(1. / 60.).unwrap();
    }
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

/// The arena wake the host applies on arrival.
pub(super) fn wake(h: &mut Authority) {
    let area = h.state.area.clone();
    let fields = h.state.cop_battlefields;
    assert!(crate::battlefield::wake_line_arena(
        area.as_deref(),
        &fields,
        &mut h.state.area_combat,
        &mut h.state.area_motion,
    )
    .unwrap());
}

pub(super) fn field_logs(h: &Authority) -> Vec<(u8, Event)> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::PromathiaBattlefield { index, event } => Some((index, event)),
            _ => None,
        })
        .collect()
}

pub(super) fn mission_logs(h: &Authority) -> Vec<u8> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::PromathiaMission(step) => Some(step),
            _ => None,
        })
        .collect()
}

/// A cold restore of `cp` standing in `at`, with the full catalog.
fn cold(cp: &Checkpoint, at: Place) -> Authority {
    let mut h = fixture(true, true);
    place(&mut h, at);
    h.restore(cp.clone())
        .unwrap_or_else(|e| panic!("cold restore in {at:?}: {e}"));
    h
}

/// 1-1 to 3-5 unseeded, every fight real (the 27E walk).
fn through_three_five(chapter_five: bool) -> Authority {
    walked!("through_three_five", chapter_five, || {
        let mut h = fixture(true, chapter_five);
        assert!(talk_at(&mut h, 1.));
        place(&mut h, Place::Rulude);
        assert!(talk_at(&mut h, 1.));
        for i in [1, 0, 2] {
            place(&mut h, Place::Promyvion(i));
            assert!(talk_at(&mut h, 1.));
            place(&mut h, Place::Spire(i));
            wake(&mut h);
            fight(&mut h, PROMATHIA[i].opponents[0].id);
        }
        place(&mut h, Place::Safehold);
        assert!(talk_at(&mut h, 1.));
        assert!(talk_at(&mut h, -1.));
        place(&mut h, Place::Phomiuna);
        assert!(talk_at(&mut h, 1.));
        place(&mut h, Place::Misareaux);
        assert!(talk_at(&mut h, 1.));
        place(&mut h, Place::Riverne);
        assert!(talk_at(&mut h, 1.));
        place(&mut h, Place::Linn);
        wake(&mut h);
        assert!(
            !h.state.npc_visible(OURYU),
            "Ouryu sleeps through Ancient Vows"
        );
        for m in pz::LINN_FOES {
            fight(&mut h, m.id);
        }
        assert_eq!(h.state.cop.completed(), 8);
        // After Ancient Vows the host leads out to Riverne A01, not Misareaux.
        assert_eq!(
            pz::savage_transfer(area(&h), &h.state.cop_battlefields, 8),
            None
        );
        assert_eq!(
            pz::linn_transfer(area(&h), &h.state.cop_battlefields),
            Some(LinnPassage::LinnToRiverne)
        );
        place(&mut h, Place::Metalworks);
        assert!(talk_at(&mut h, 1.));
        place(&mut h, Place::Rulude);
        assert!(talk_at(&mut h, -1.));
        for (at, entrance, index) in [
            (
                Place::Carpenters,
                IVY_ENTRANCE.id,
                ROAD_FORKS_BATTLEFIELDS[0],
            ),
            (
                Place::Attohwa,
                LIOUMERE_ENTRANCE.id,
                ROAD_FORKS_BATTLEFIELDS[1],
            ),
        ] {
            place(&mut h, at);
            assert!(pages(&h, entrance)[0].contains("Examine it to enter"));
            assert!(talk_at(&mut h, 1.));
            fight(&mut h, PROMATHIA[index].opponents[0].id);
        }
        place(&mut h, Place::LowerJeuno);
        assert!(talk_at(&mut h, 1.));
        place(&mut h, Place::Tahrongi);
        assert!(talk_at(&mut h, 1.));
        place(&mut h, Place::Maw);
        wake(&mut h);
        fight(
            &mut h,
            PROMATHIA[DARKNESS_NAMED_BATTLEFIELD].opponents[0].id,
        );
        assert_eq!(h.state.cop.completed(), pz::SHELTERING_DOUBT);
        h
    })
}

/// 4-1 to 4-4 as in 27F, every fight real: the line then waits at 5-1.
pub(super) fn through_four_four(chapter_five: bool) -> Authority {
    walked!("through_four_four", chapter_five, || {
        let mut h = through_three_five(chapter_five);
        place(&mut h, Place::Safehold);
        assert!(examine(&mut h));
        place(&mut h, Place::Misareaux);
        assert!(examine(&mut h));
        assert_eq!(
            h.state.cop_battlefields.active_index(),
            Some(SAVAGE_BATTLEFIELD)
        );
        place(&mut h, Place::Linn);
        wake(&mut h);
        fight(&mut h, OURYU);
        place(&mut h, Place::Sacrarium);
        assert!(talk_at(&mut h, 1.));
        for f in pz::MARISELLE_FOES {
            fight(&mut h, f.id);
        }
        place(&mut h, Place::Den);
        assert!(talk_at(&mut h, 1.));
        assert_eq!(h.state.cop.completed(), pz::ENDURING_TUMULT);
        h
    })
}

/// 5-1 at the Stone Door.
pub(super) fn through_five_one() -> Authority {
    walked!("through_five_one", || {
        let mut h = through_four_four(true);
        place(&mut h, Place::Psoxja);
        assert!(examine(&mut h));
        assert_eq!(h.state.cop.completed(), pz::DESIRES_OF_EMPTINESS);
        h
    })
}

/// The Memory Flux opens Desires of Emptiness; the host carries the player
/// into the Spire of Vahzl, where the three Empty are woken on arrival and
/// only Procreator shows.
pub(super) fn into_spire(h: &mut Authority) {
    place(h, Place::Vahzl);
    assert!(pages(h, VAHZL_ENTRANCE.id)[0].contains("Examine it to enter"));
    assert!(talk_at(h, 1.));
    assert_eq!(h.state.cop_battlefields.active_index(), Some(DESIRES));
    assert_eq!(
        pz::vahzl_transfer(area(h), &h.state.cop_battlefields),
        Some(VahzlSpirePassage::VahzlToSpire)
    );
    place(h, Place::VahzlSpire);
    wake(h);
    assert!(h.state.npc_visible(PROCREATOR));
    assert!(!h.state.npc_visible(CUMULATOR) && !h.state.npc_visible(AGONIZER));
    assert_eq!(pz::vahzl_transfer(area(h), &h.state.cop_battlefields), None);
}

#[test]
fn promathia_walkthrough_one_one_to_five_two_unseeded() {
    let mut h = through_four_four(true);
    assert_eq!(
        crate::cop_missions::status(h.state.cop, Reach::ALL),
        "Chains of Promathia: The Enduring Tumult of War."
    );
    // 5-1: the way into Promyvion - Vahzl is sealed until the Stone Door.
    let walk = pz::VahzlPassage::PsoxjaToVahzl;
    let blocked = |h: &Authority| {
        pz::vahzl_passage_blocker(
            walk.source_scene(),
            walk.destination_scene(),
            &h.state.cop_battlefields,
            h.state.cop.completed(),
        )
    };
    assert!(blocked(&h).is_some());
    place(&mut h, Place::Psoxja);
    assert!(pages(&h, STONE_DOOR.id)[0].contains("gouges"));
    assert!(examine(&mut h) && examine(&mut h));
    assert_eq!(h.state.cop.completed(), pz::DESIRES_OF_EMPTINESS);
    assert!(pages(&h, STONE_DOOR.id)
        .iter()
        .any(|l| l.contains("Nunyunuwi")));
    assert_eq!(mission_logs(&h).last(), Some(&pz::ENDURING_TUMULT));
    assert_eq!(blocked(&h), None);
    // 5-2: the Empty are hidden until Desires of Emptiness opens.
    place(&mut h, Place::VahzlSpire);
    assert!(!h.state.npc_visible(PROCREATOR));
    assert!(!send(&mut h, Command::SelectTarget(Some(PROCREATOR))));
    into_spire(&mut h);
    // Out of turn, Cumulator and Agonizer cannot be targeted.
    for id in [CUMULATOR, AGONIZER] {
        assert!(!send(&mut h, Command::SelectTarget(Some(id))), "{id:#010x}");
    }
    fight(&mut h, PROCREATOR);
    assert_eq!(h.state.cop.completed(), pz::DESIRES_OF_EMPTINESS);
    assert!(h.state.npc_visible(CUMULATOR) && !h.state.npc_visible(AGONIZER));
    assert!(!send(&mut h, Command::SelectTarget(Some(AGONIZER))));
    // Between defeats a cold Continue is exact and keeps the order.
    let partial = h.checkpoint();
    let mut c = cold(&partial, Place::VahzlSpire);
    assert_eq!(c.checkpoint(), partial);
    assert!(!c.state.npc_visible(PROCREATOR));
    assert!(c.state.npc_visible(CUMULATOR) && !c.state.npc_visible(AGONIZER));
    fight(&mut c, CUMULATOR);
    fight(&mut c, AGONIZER);
    assert_eq!(c.state.cop.completed(), 19);
    fight(&mut h, CUMULATOR);
    assert!(h.state.npc_visible(AGONIZER));
    assert!(!h.state.key_items.has(KeyItem::LightOfVahzl));
    fight(&mut h, AGONIZER);
    assert_eq!(h.state.cop, c.state.cop);
    assert_eq!(h.state.cop_battlefields, c.state.cop_battlefields);
    assert!(h.state.cop_battlefields.won(DESIRES));
    assert!(h.state.key_items.has(KeyItem::LightOfVahzl));
    assert_eq!(field_logs(&h).last(), Some(&(DESIRES as u8, Event::Won)));
    assert_eq!(mission_logs(&h).last(), Some(&pz::DESIRES_OF_EMPTINESS));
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
    assert!(line.contains("Desires of Emptiness complete"), "{line}");
    // Out of the Spire, the host leads back to the Memory Flux.
    assert_eq!(
        pz::vahzl_transfer(area(&h), &h.state.cop_battlefields),
        Some(VahzlSpirePassage::SpireToVahzl)
    );
    // The line stops at 5-3 and says so; nothing opens twice.
    assert_eq!(h.state.cop.current().unwrap().name, "Three Paths");
    let status = crate::cop_missions::status(
        h.state.cop,
        Reach {
            louverance: false,
            ..Reach::ALL
        },
    );
    assert!(status.contains(UNAVAILABLE_NOTE), "{status}");
    place(&mut h, Place::Vahzl);
    assert_eq!(
        pages(&h, VAHZL_ENTRANCE.id).last().unwrap(),
        UNAVAILABLE_NOTE
    );
    assert!(talk_at(&mut h, 1.));
    assert_eq!(h.state.cop_battlefields.active(), None);
    place(&mut h, Place::Psoxja);
    assert!(pages(&h, STONE_DOOR.id)[0].contains("stands open"));
    examine(&mut h);
    assert_eq!(h.state.cop.completed(), 19);
    assert_eq!(mission_logs(&h).last(), Some(&pz::DESIRES_OF_EMPTINESS));
    // Two cold Continues of the end state are identical and exact.
    let done = h.checkpoint();
    let first = cold(&done, Place::Psoxja);
    assert_eq!(first.checkpoint(), done);
    assert_eq!(cold(&first.checkpoint(), Place::Psoxja).checkpoint(), done);
}

#[test]
fn desires_of_emptiness_is_lost_by_knockout_or_time_and_won_on_retry() {
    let mut h = through_five_one();
    into_spire(&mut h);
    // On foot, the way out is refused while the fight is open.
    let out = VahzlSpirePassage::SpireToVahzl;
    assert!(pz::vahzl_passage_blocker(
        out.source_scene(),
        out.destination_scene(),
        &h.state.cop_battlefields,
        h.state.cop.completed()
    )
    .is_some());
    // Procreator falls, then a knockout by Cumulator loses it: the round
    // stops, every Empty hides and the host carries the player back.
    fight(&mut h, PROCREATOR);
    engage(&mut h, CUMULATOR);
    h.state.health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert!(!h.state.cop_battlefields.won(DESIRES));
    assert!(h.state.practice.is_none_or(|r| !r.active()));
    for id in [PROCREATOR, CUMULATOR, AGONIZER] {
        assert!(!h.state.npc_visible(id));
    }
    assert_eq!(field_logs(&h).last(), Some(&(DESIRES as u8, Event::Fell)));
    assert_eq!(h.state.cop.completed(), pz::DESIRES_OF_EMPTINESS);
    assert!(!h.state.key_items.has(KeyItem::LightOfVahzl));
    assert_eq!(
        pz::vahzl_transfer(area(&h), &h.state.cop_battlefields),
        Some(out)
    );
    // Re-entered and timed out: lost again, with the Memory Flux named.
    rested(&mut h);
    place(&mut h, Place::Vahzl);
    assert!(talk_at(&mut h, 1.));
    let mut cp = h.checkpoint();
    let mut bytes = cp.cop_battlefields.encode().unwrap();
    bytes[9..13].copy_from_slice(&1u32.to_le_bytes());
    cp.cop_battlefields = crate::battlefield::Ledger::decode(&bytes).unwrap();
    h.restore(cp).unwrap();
    h.advance(1. / 60. + 1e-4).unwrap();
    assert_eq!(h.state.cop_battlefields.active(), None);
    assert_eq!(
        field_logs(&h).last(),
        Some(&(DESIRES as u8, Event::TimedOut))
    );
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
    assert!(line.contains("examine the Memory Flux"), "{line}");
    // ...and opened once more, all three rise again from Procreator, and all
    // three must fall, in order, to win it.
    into_spire(&mut h);
    for id in [PROCREATOR, CUMULATOR] {
        fight(&mut h, id);
        assert_eq!(h.state.cop.completed(), pz::DESIRES_OF_EMPTINESS);
    }
    fight(&mut h, AGONIZER);
    assert!(h.state.cop_battlefields.won(DESIRES));
    assert_eq!(h.state.cop.completed(), 19);
}

#[test]
fn chapter_five_steps_open_only_in_order() {
    // Early in the line: the Stone Door and the Memory Flux open nothing.
    let mut early = fixture(true, true);
    assert!(talk_at(&mut early, 1.));
    place(&mut early, Place::Psoxja);
    assert!(pages(&early, STONE_DOOR.id)[0].contains("does not move"));
    examine(&mut early);
    place(&mut early, Place::Vahzl);
    assert!(pages(&early, VAHZL_ENTRANCE.id)[0].contains("still and silent"));
    talk_at(&mut early, 1.);
    assert_eq!(early.state.cop.completed(), 1);
    assert_eq!(early.state.cop_battlefields, Default::default());
    // At 5-1: the Memory Flux is still silent; the Spire stays asleep.
    let mut h = through_four_four(true);
    place(&mut h, Place::Vahzl);
    talk_at(&mut h, 1.);
    assert_eq!(h.state.cop_battlefields.active(), None);
    place(&mut h, Place::VahzlSpire);
    assert!(!h.state.npc_visible(PROCREATOR));
    assert_eq!(h.state.cop.completed(), pz::ENDURING_TUMULT);
    // At 5-2 the Stone Door grants nothing twice.
    let mut h = through_five_one();
    place(&mut h, Place::Psoxja);
    examine(&mut h);
    assert_eq!(h.state.cop.completed(), pz::DESIRES_OF_EMPTINESS);
    // Wrong order inside: defeating Cumulator before Procreator is refused
    // even through the shared victory path.
    into_spire(&mut h);
    let before = h.state.cop_battlefields;
    defeat_out_of_turn(&mut h, CUMULATOR);
    defeat_out_of_turn(&mut h, AGONIZER);
    assert_eq!(h.state.cop_battlefields, before, "nothing recorded");
    assert!(h.state.npc_visible(PROCREATOR));
    // The Memory Flux, examined again mid-fight, opens nothing new.
    place(&mut h, Place::Vahzl);
    assert!(pages(&h, VAHZL_ENTRANCE.id)[0].contains("into the Spire of Vahzl"));
    talk_at(&mut h, 1.);
    assert_eq!(h.state.cop_battlefields, before);
    assert_eq!(h.state.cop.completed(), pz::DESIRES_OF_EMPTINESS);
}

/// The shared victory path told of an out-of-turn Empty's defeat ignores it.
fn defeat_out_of_turn(h: &mut Authority, id: u32) {
    assert!(!h.state.npc_visible(id));
    super::cop_actions::defeat(&mut h.state, id).unwrap();
}

#[test]
fn chapter_five_needs_the_policy_and_its_catalog() {
    // Policy off: no pages, nothing completes or opens, the Empty never show.
    let mut off = through_five_one();
    off.state.cop_available = false;
    place(&mut off, Place::Vahzl);
    assert!(pages(&off, VAHZL_ENTRANCE.id).is_empty());
    talk_at(&mut off, 1.);
    assert_eq!(off.state.cop_battlefields.active(), None);
    place(&mut off, Place::VahzlSpire);
    assert!(!off.state.npc_visible(PROCREATOR));
    place(&mut off, Place::Psoxja);
    assert!(pages(&off, STONE_DOOR.id).is_empty());
    // Catalog without the chapter 5 zones (the r6 shape): the 27F stop at
    // 5-1, named by Prishe; forcing the door or the Memory Flux opens
    // nothing.
    let mut r6 = through_four_four(false);
    let reach = Reach {
        chapter_five: false,
        ..Reach::ALL
    };
    assert!(crate::cop_missions::status(r6.state.cop, reach).contains(CHAPTER_FIVE_ABSENT_NOTE));
    place(&mut r6, Place::Den);
    assert_eq!(
        pages(&r6, DEN_PRISHE.id).last().unwrap(),
        CHAPTER_FIVE_ABSENT_NOTE
    );
    place(&mut r6, Place::Psoxja);
    assert!(pages(&r6, STONE_DOOR.id).is_empty());
    examine(&mut r6);
    place(&mut r6, Place::Vahzl);
    assert!(pages(&r6, VAHZL_ENTRANCE.id).is_empty());
    talk_at(&mut r6, 1.);
    assert_eq!(r6.state.cop.completed(), pz::ENDURING_TUMULT);
    assert_eq!(r6.state.cop_battlefields.active(), None);
    // Saves past 5-1, mid-Desires or after it need the chapter 5 catalog
    // (and the policy); refusals leave the authority unchanged.
    let at_desires = through_five_one();
    let mut mid = through_five_one();
    into_spire(&mut mid);
    fight(&mut mid, PROCREATOR);
    let mut won = through_five_one();
    into_spire(&mut won);
    for id in [PROCREATOR, CUMULATOR, AGONIZER] {
        fight(&mut won, id);
    }
    for (cp, at) in [
        (at_desires.checkpoint(), Place::Psoxja),
        (mid.checkpoint(), Place::VahzlSpire),
        (won.checkpoint(), Place::VahzlSpire),
    ] {
        for (cop, chapter_five) in [(true, false), (false, false)] {
            let mut refuse = fixture(cop, chapter_five);
            let untouched = refuse.checkpoint();
            assert!(refuse.restore(cp.clone()).is_err());
            assert_eq!(refuse.checkpoint(), untouched);
        }
        assert_eq!(cold(&cp, at).checkpoint(), cp);
    }
    // A save at 5-1 (no chapter 5 progress) still restores in the r6 shape.
    let r6_save = through_four_four(false).checkpoint();
    let mut again = fixture(true, false);
    place(&mut again, Place::Den);
    again.restore(r6_save.clone()).unwrap();
    assert_eq!(again.checkpoint(), r6_save);
    // The builder needs the policy, the Spires and chapters 2 to 4, before
    // creation only.
    let fresh = || {
        let world = crate::collision::CollisionWorld::new([
            [[-10., 0., -10.], [10., 0., 10.], [10., 0., -10.]],
            [[-10., 0., -10.], [-10., 0., 10.], [10., 0., 10.]],
        ]);
        let z = pz::SPIRE_OF_VAHZL;
        let area = std::sync::Arc::new(
            crate::area::Definition::new_with_spawn(
                crate::area::Binding {
                    scene: z.scene,
                    area_ordinal: z.area,
                    entity_slot: z.entity_slot(),
                    entity_source: z.entity_source,
                    area_source: 92,
                },
                vec![],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        Authority::new_area(world, Vec2::ZERO, z.scene, area)
            .unwrap()
            .with_character_storage()
            .unwrap()
            .with_zilart_content(true)
            .unwrap()
            .with_cop_content(true)
            .unwrap()
            .with_cop_spires(true)
            .unwrap()
            .with_cop_chapter_two(true)
            .unwrap()
            .with_cop_chapter_three(true)
            .unwrap()
    };
    assert!(fresh().with_cop_chapter_five(true).is_err());
    let on = fresh()
        .with_cop_chapter_four(true)
        .unwrap()
        .with_cop_chapter_five(true)
        .unwrap();
    assert!(on.state.cop_chapter_five);
    assert!(fixture(true, true).with_cop_chapter_five(true).is_err());
}
