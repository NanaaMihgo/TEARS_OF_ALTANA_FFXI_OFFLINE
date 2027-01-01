//! Scholar Arts consumers on an analytical Scholar career. Scholar stays gated.
use super::*;

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}
fn scholar(level: u8) -> Authority {
    let base = bard_actions::tests::hostile_fixture(75, true, true, true);
    let mut cp = base.checkpoint();
    let mut career = cp.career;
    assert!(career
        .change_main(
            crate::jobs::Job::Scholar,
            crate::jobs::ChangeContext {
                alive: true,
                at_job_change_location: true,
                ..Default::default()
            },
            crate::job_content::rules_for(career).unwrap(),
        )
        .unwrap());
    career
        .award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            crate::job_content::rules_for(career).unwrap(),
        )
        .unwrap();
    cp.career = career;
    cp.health.hp = crate::resources::caps(career).hp;
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.scholar_available = true;
    h.restore(cp).unwrap();
    h
}

#[test]
fn light_arts_discounts_white_magic_taxes_black_and_restores() {
    use crate::scholar::Arts;
    let mut h = scholar(20);
    let (cure, stone) = (1u16, 159u16);
    assert_eq!(scholar_actions::cost_percent(&h.state, cure, 100), 100);
    assert!(send(&mut h, Command::UseArts(Arts::Light)));
    assert_eq!(scholar_actions::cost_percent(&h.state, cure, 100), 90);
    assert_eq!(scholar_actions::cost_percent(&h.state, stone, 100), 120);
    // Conserve MP's halving composes with the stance.
    assert_eq!(scholar_actions::cost_percent(&h.state, cure, 50), 45);
    assert!(!send(&mut h, Command::UseArts(Arts::Dark)), "recast");
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.scholar_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    let mut refuse = bard_actions::tests::hostile_fixture(75, true, true, true);
    assert!(refuse.restore(cp).unwrap_err().contains("Scholar policy"));
    // KO clears the stance; recast stays.
    h.state.health.hp = 0;
    scholar_actions::tick(&mut h.state).unwrap();
    assert_eq!(h.state.scholar_state.arts(), None);
    // Below level 10, off-policy or another job: refused; non-Scholars pay
    // the base cost.
    let mut low = scholar(9);
    assert!(!send(&mut low, Command::UseArts(Arts::Light)));
    let mut off = scholar(20);
    off.state.scholar_available = false;
    assert!(!send(&mut off, Command::UseArts(Arts::Light)));
    let other = bard_actions::tests::hostile_fixture(75, true, true, true);
    assert_eq!(scholar_actions::cost_percent(&other.state, cure, 100), 100);
    let r = Request {
        sequence: 6,
        command: Command::UseArts(Arts::Dark),
    };
    assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
}

#[test]
fn penury_arms_in_light_arts_halves_white_magic_and_is_consumed_by_a_cast() {
    use crate::scholar::{Arts, Stratagem};
    let mut h = scholar(40);
    assert!(
        !send(&mut h, Command::UseStratagem(Stratagem::Penury)),
        "needs Light Arts"
    );
    assert!(send(&mut h, Command::UseArts(Arts::Light)));
    assert!(send(&mut h, Command::UseStratagem(Stratagem::Penury)));
    assert_eq!(scholar_actions::cost_percent(&h.state, 1, 100), 45);
    assert!(
        !send(&mut h, Command::UseStratagem(Stratagem::Penury)),
        "already armed"
    );
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.scholar_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    scholar_actions::consume(&mut h.state, 1);
    assert_eq!(h.state.scholar_state.armed(), None);
    assert_eq!(scholar_actions::cost_percent(&h.state, 1, 100), 90);
    let r = Request {
        sequence: 2,
        command: Command::UseStratagem(Stratagem::Parsimony),
    };
    assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
}

/// A helix on a selected enemy begins the fight, as every other spell does.
#[test]
fn a_helix_begins_the_fight() {
    const ENEMY: u32 = 0x0107c006;
    let mut h = scholar(40);
    h.state.magic.mana = crate::resources::caps(h.state.career).mp;
    assert!(!send(&mut h, Command::CastHelix(3)), "nobody selected");
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    assert_eq!(h.state.combat_target(), None);
    assert!(send(&mut h, Command::CastHelix(3)));
    assert_eq!(h.state.combat_target(), Some(ENEMY));
}

#[test]
fn pyrohelix_hits_then_ticks_damage_over_time_and_restores_mid_dot() {
    let mut h = scholar(40);
    h.state.magic.mana = crate::resources::caps(h.state.career).mp;
    assert!(send(&mut h, Command::SelectTarget(Some(0x0107c006))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    let mp = h.state.magic.mana;
    assert!(send(&mut h, Command::CastHelix(3)));
    assert_eq!(h.state.magic.mana, mp - crate::scholar::helix_mp(40));
    assert!(!send(&mut h, Command::CastHelix(0)), "busy");
    let hits = |h: &Authority, dot: bool| -> Vec<u16> {
        h.state
            .battle
            .entries()
            .iter()
            .filter_map(|e| match e.kind {
                crate::battle::Kind::HelixHit { amount, dot: d, .. } if d == dot => Some(amount),
                _ => None,
            })
            .collect()
    };
    // The shared draw may resist; recast until one lands (deterministic).
    for attempt in 0..8 {
        if attempt > 0 {
            while h.state.scholar_state.helix_recast() > 0 {
                h.advance(1. / 60.).unwrap();
            }
            h.state.magic.mana = crate::resources::caps(h.state.career).mp;
            assert!(send(&mut h, Command::CastHelix(3)));
        }
        for _ in 0..=crate::scholar::HELIX_CASTING {
            h.advance(1. / 60.).unwrap();
        }
        if h.state.scholar_state.dot().is_some() {
            break;
        }
    }
    assert!(h.state.scholar_state.dot().is_some(), "a Helix landed");
    assert!(*hits(&h, false).last().unwrap() > 0);
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.scholar_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    let enemy = h.state.practice.unwrap().enemy_hp;
    for _ in 0..crate::scholar::HELIX_DOT_PERIOD * 2 {
        h.advance(1. / 60.).unwrap();
    }
    let ticks = hits(&h, true);
    assert!(ticks.len() >= 2, "DoT ticks");
    assert!(ticks.iter().all(|a| *a > 0));
    assert!(h.state.practice.unwrap().enemy_hp < enemy);
    let r = Request {
        sequence: 3,
        command: Command::CastHelix(7),
    };
    assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
}

#[test]
fn tabula_rasa_gates_kaustra_and_embrava_on_the_shared_two_hour_special() {
    let mut h = scholar(75);
    h.state.magic.mana = crate::resources::caps(h.state.career).mp;
    assert!(send(&mut h, Command::SelectTarget(Some(0x0107c006))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    let kaustra = crate::scholar::KAUSTRA as u8;
    // Without Tabula Rasa neither spell is accepted and nothing is paid.
    let mp = h.state.magic.mana;
    assert!(!send(&mut h, Command::CastHelix(kaustra)));
    assert!(!send(&mut h, Command::CastEmbrava));
    assert_eq!(h.state.magic.mana, mp);
    assert!(send(&mut h, Command::UseTabulaRasa));
    assert_eq!(
        h.state.shared_special_recast(),
        crate::scholar::TABULA_RECAST
    );
    assert!(!send(&mut h, Command::UseTabulaRasa), "shared special");
    // Kaustra lands through the Helix runtime at double potency.
    // The shared draw may resist; recast within the window until one lands.
    for _ in 0..5 {
        while h.state.scholar_state.helix_recast() > 0 {
            h.advance(1. / 60.).unwrap();
        }
        h.state.magic.mana = crate::resources::caps(h.state.career).mp;
        assert!(send(&mut h, Command::CastHelix(kaustra)));
        for _ in 0..=crate::scholar::HELIX_CASTING {
            h.advance(1. / 60.).unwrap();
        }
        if h.state.scholar_state.dot().is_some() {
            break;
        }
    }
    let landed: Vec<u16> = h
        .state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::HelixHit {
                native: 502,
                amount,
                dot: false,
            } => Some(amount),
            _ => None,
        })
        .collect();
    // The saved deterministic stream lands one Kaustra in the fixture.
    let dot = h.state.scholar_state.dot().expect("Kaustra landed");
    assert_eq!(dot.index as usize, crate::scholar::KAUSTRA);
    let last = *landed.last().unwrap();
    assert!(last > 0 && last <= 2 * crate::scholar::helix_potency(75));
    // Doubled per-tick damage before the divisor.
    assert!(dot.per >= 1 && dot.per <= 2 * crate::scholar::helix_dot(75));
    // Embrava needs the shared support adoption, then applies three effects.
    if !h.state.real_magic.support_enabled() {
        assert!(!send(&mut h, Command::CastEmbrava));
        let career = h.state.career;
        h.state.real_magic.adopt_support(career).unwrap();
    }
    h.state.magic.mana = crate::resources::caps(h.state.career).mp;
    assert!(send(&mut h, Command::CastEmbrava));
    for spell in [
        crate::spellbook::Spell::Regen,
        crate::spellbook::Spell::Refresh,
        crate::spellbook::Spell::Haste,
    ] {
        assert_eq!(
            h.state.real_magic.effects.buff_for(0, spell).spell,
            Some(spell)
        );
    }
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.scholar_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    // The window closes; Kaustra is refused again.
    for _ in 0..crate::scholar::TABULA_WINDOW {
        h.advance(1. / 60.).unwrap();
    }
    assert!(!h.state.scholar_state.tabula_active());
    for r in [Command::UseTabulaRasa, Command::CastEmbrava] {
        let r = Request {
            sequence: 3,
            command: r,
        };
        assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
    }
}

#[test]
fn scholar_merits_shorten_the_arts_recast_and_refund() {
    use crate::scholar::Merit;
    let mut h = scholar(75);
    assert!(
        !send(&mut h, Command::SpendScholarMerit(Merit::GrimoireRecast)),
        "no points"
    );
    h.state.merits.earn(crate::merits::POINTS_PER_EXCESS * 12);
    let points = h.state.merits.points();
    for _ in 0..5 {
        assert!(send(
            &mut h,
            Command::SpendScholarMerit(Merit::GrimoireRecast)
        ));
    }
    assert!(
        !send(&mut h, Command::SpendScholarMerit(Merit::GrimoireRecast)),
        "row cap"
    );
    for _ in 0..5 {
        assert!(send(
            &mut h,
            Command::SpendScholarMerit(Merit::HelixAccuracy)
        ));
    }
    assert_eq!(h.state.scholar_state.helix_bonus(), (15, 10));
    assert_eq!(h.state.merits.points(), points - 10);
    assert!(send(&mut h, Command::UseArts(crate::scholar::Arts::Light)));
    assert_eq!(
        h.state.scholar_state.recast(),
        crate::scholar::RECAST - 10 * 60
    );
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.scholar_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    assert!(send(&mut h, Command::RespecScholarMerits));
    assert_eq!(h.state.merits.points(), points);
    let mut low = scholar(60);
    low.state.merits.earn(crate::merits::POINTS_PER_EXCESS * 2);
    assert!(!send(
        &mut low,
        Command::SpendScholarMerit(Merit::HelixAccuracy)
    ));
    let r = Request {
        sequence: 1,
        command: Command::SpendScholarMerit(Merit::HelixAccuracy),
    };
    assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
}

/// The Scholar at a piece's shared verified placement (verified landscape
/// binding for that area; analytical).
fn at_placement(piece: crate::artifact_chains::Piece, level: u8) -> Authority {
    use crate::area::{Actor, Binding, Definition};
    let row = crate::scholar_artifacts::placement(piece);
    let mut h = scholar(level);
    let area = h.state.area.as_ref().unwrap();
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|entry| entry.area == row.area)
        .unwrap()
        .scene;
    let binding = Binding {
        scene,
        area_ordinal: row.area,
        ..area.binding()
    };
    let actors = vec![Actor {
        id: row.actor,
        source_row: 1,
        name: row.source.into(),
        home: Vec3::new(0., 0., 2.),
        radius: 0.3,
        height: 1.8,
        role: crate::artifact_chains::route_for(piece).role(),
    }];
    let area =
        std::sync::Arc::new(Definition::new_with_spawn(binding, actors, Vec3::ZERO).unwrap());
    h.state.npcs = area
        .actors()
        .iter()
        .map(|actor| Npc {
            id: actor.id,
            name: actor.name.clone(),
            position: actor.home,
            pages: Vec::new(),
        })
        .collect();
    h.state.area_combat = crate::area_combat::Population::new(&area);
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
    h.state.area = Some(area);
    h.state.player.position = Vec3::ZERO;
    h
}

#[test]
fn a_level_54_scholar_earns_the_loafers_once_at_the_giddeus_coffer_for_its_key() {
    use crate::{artifact_chains::Piece, inventory::Item, loadout::Slot};
    let mut h = at_placement(Piece::Feet, 54);
    assert_eq!(
        h.state.scholar_artifact_blocker(Piece::Feet),
        Some("Bring the authored coffer's chest key")
    );
    let before = h.checkpoint();
    assert!(!send(&mut h, Command::ClaimScholarArtifact(Piece::Feet)));
    assert_eq!(h.checkpoint(), before, "refusal is atomic");
    assert!(h.state.inventory.add(Item::GiddeusChestKey, 1));
    assert_eq!(h.state.scholar_artifact_blocker(Piece::Feet), None);
    assert!(send(&mut h, Command::ClaimScholarArtifact(Piece::Feet)));
    assert_eq!(h.state.inventory.count(Item::ScholarsLoafers), 1);
    assert_eq!(h.state.inventory.count(Item::GiddeusChestKey), 0);
    assert!(h.state.scholar_state.artifact_claimed(Piece::Feet));
    assert_eq!(
        h.state.scholar_artifact_blocker(Piece::Feet),
        Some("This Scholar artifact is already earned")
    );
    assert!(!send(&mut h, Command::ClaimScholarArtifact(Piece::Feet)));
    assert_eq!(h.state.inventory.count(Item::ScholarsLoafers), 1);
    // The loafers equip for the Scholar main and reach the shared DEF.
    let base = h.state.inventory.loadout.defense();
    assert!(send(
        &mut h,
        Command::EquipSlot {
            slot: Slot::Feet,
            item: Some(Item::ScholarsLoafers),
        }
    ));
    assert_eq!(h.state.inventory.loadout.defense(), base + 10);
    let cp = h.checkpoint();
    let mut cold = at_placement(Piece::Feet, 54);
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    assert!(cold.state.scholar_state.artifact_claimed(Piece::Feet));
    let mut low = at_placement(Piece::Feet, 53);
    assert!(low.state.inventory.add(Item::GiddeusChestKey, 1));
    assert_eq!(
        low.state.scholar_artifact_blocker(Piece::Feet),
        Some("Main job level is below this Scholar artifact")
    );
    let r = Request {
        sequence: 5,
        command: Command::ClaimScholarArtifact(Piece::Head),
    };
    assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
}

#[test]
fn scholar_artifacts_have_no_weapon_need_the_policy_and_never_duplicate() {
    use crate::artifact_chains::Piece;
    // The era set has no weapon: never claimable, even at the quest placement.
    let mut quest = at_placement(Piece::Weapon, 75);
    assert_eq!(
        quest.state.scholar_artifact_blocker(Piece::Weapon),
        Some("Scholar has no era artifact weapon")
    );
    assert!(!send(
        &mut quest,
        Command::ClaimScholarArtifact(Piece::Weapon)
    ));
    let mut rt = quest.state.scholar_state;
    assert!(!rt.claim_artifact(Piece::Weapon));
    // The hostile fixture is no artifact area.
    let mut h = scholar(75);
    assert!(h.state.scholar_artifact_blocker(Piece::Feet).is_some());
    assert!(!send(&mut h, Command::ClaimScholarArtifact(Piece::Feet)));
    let mut off = scholar(75);
    off.state.scholar_available = false;
    assert_eq!(
        off.state.scholar_artifact_blocker(Piece::Feet),
        Some("This catalog lacks the Scholar policy")
    );
    // A claimed piece persists through the SCH1 record and refuses again.
    assert!(rt.claim_artifact(Piece::Legs));
    assert_eq!(
        crate::scholar::State::decode(&rt.encode().unwrap()).unwrap(),
        rt
    );
    h.state.scholar_state = rt;
    assert_eq!(
        h.state.scholar_artifact_blocker(Piece::Legs),
        Some("This Scholar artifact is already earned")
    );
    let cp = h.checkpoint();
    let mut cold = scholar(75);
    cold.restore(cp.clone()).unwrap();
    assert!(cold.state.scholar_state.artifact_claimed(Piece::Legs));
}

#[test]
fn scholar_clear_mind_trait_reaches_the_rest() {
    let low = scholar(19);
    let high = scholar(75);
    assert_eq!(low.state.clear_mind_rank(), 0);
    assert_eq!(high.state.clear_mind_rank(), 4);
}

/// A main Scholar above 75: the level limit opened through every Beyond
/// quest, then the level-99 progression (the re801 fixture's way).
fn scholar_99(level: u8) -> Authority {
    let base = bard_actions::tests::hostile_fixture(75, true, true, true);
    let mut cp = base.checkpoint();
    let mut career = cp.career;
    let rules = |c| crate::job_content::rules_for(c).unwrap();
    let context = crate::jobs::ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    };
    assert!(career
        .change_main(crate::jobs::Job::Scholar, context, rules(career))
        .unwrap());
    for q in crate::limit_break::beyond::QUESTS {
        career.unlock_beyond(q.to).unwrap();
    }
    let xp = crate::campaign::progression_99()
        .unwrap()
        .threshold(level)
        .unwrap();
    career.award(xp, rules(career)).unwrap();
    assert_eq!(crate::melee_skills::career_level(career), level);
    cp.career = career;
    cp.health.hp = crate::resources::caps(career).hp;
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.scholar_available = true;
    h.restore(cp).unwrap();
    h.state.magic.mana = h.state.resource_caps().mp;
    h
}

#[test]
fn helix_ii_needs_scholar_99_and_lands_with_its_own_numbers() {
    use crate::scholar::{self as sch, HELIX_II};
    let pyro_ii = HELIX_II + 3;
    assert_eq!(sch::HELIX[pyro_ii].0, 888);
    // At 98 Helix II is refused and nothing is paid; tier I still casts.
    let mut h = scholar_99(98);
    assert!(send(&mut h, Command::SelectTarget(Some(0x0107c006))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    let mp = h.state.magic.mana;
    assert!(!send(&mut h, Command::CastHelix(pyro_ii as u8)));
    assert_eq!(h.state.magic.mana, mp);
    assert!(send(&mut h, Command::CastHelix(3)));
    assert_eq!(h.state.magic.mana, mp - sch::helix_mp(98));
    // At 99 it casts, paying its own MP, and its DoT carries Helix II's
    // per-tick damage (divided by the resist state's 1, 2, 4 or 8).
    let mut h = scholar_99(99);
    assert!(send(&mut h, Command::SelectTarget(Some(0x0107c006))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    let mp = h.state.magic.mana;
    assert!(mp >= sch::helix_mp_of(pyro_ii, 99));
    assert!(send(&mut h, Command::CastHelix(pyro_ii as u8)));
    assert_eq!(h.state.magic.mana, mp - sch::helix_mp_of(pyro_ii, 99));
    assert!(sch::helix_mp_of(pyro_ii, 99) > sch::helix_mp(99));
    for attempt in 0..8 {
        if attempt > 0 {
            while h.state.scholar_state.helix_recast() > 0 {
                h.advance(1. / 60.).unwrap();
            }
            h.state.magic.mana = h.state.resource_caps().mp;
            assert!(send(&mut h, Command::CastHelix(pyro_ii as u8)));
        }
        for _ in 0..=sch::HELIX_CASTING {
            h.advance(1. / 60.).unwrap();
        }
        if h.state.scholar_state.dot().is_some() {
            break;
        }
    }
    let dot = h.state.scholar_state.dot().expect("a Helix II landed");
    assert_eq!(usize::from(dot.index), pyro_ii);
    // The day and the weather count for a helix every time.
    let per: Vec<u16> = [1, 2, 4, 8]
        .into_iter()
        .flat_map(|d| {
            [65, 75, 80, 90, 100, 110, 120, 125, 135]
                .map(|p| (sch::helix_dot_of(pyro_ii, 99) * p / 100 / d).max(1))
        })
        .collect();
    assert!(per.contains(&dot.per), "{}", dot.per);
    let hit = h
        .state
        .battle
        .entries()
        .iter()
        .rev()
        .find_map(|e| match e.kind {
            crate::battle::Kind::HelixHit {
                native: 888,
                amount,
                dot: false,
            } => Some(amount),
            _ => None,
        })
        .expect("the Helix II hit");
    assert!(hit > 0 && u32::from(hit) <= u32::from(sch::helix_potency_of(pyro_ii, 99)) * 140 / 100);
    // The Helix II DoT survives a checkpoint round trip.
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.scholar_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    let r = Request {
        sequence: 4,
        command: Command::CastHelix(pyro_ii as u8),
    };
    assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
}
