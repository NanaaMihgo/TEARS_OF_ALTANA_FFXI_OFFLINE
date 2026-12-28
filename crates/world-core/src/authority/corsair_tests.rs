//! Phantom Roll consumers on an analytical Corsair career. Corsair stays gated.
use super::*;

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}
fn corsair(level: u8) -> Authority {
    let base = bard_actions::tests::hostile_fixture(75, true, true, true);
    let mut cp = base.checkpoint();
    let mut career = cp.career;
    assert!(career
        .change_main(
            crate::jobs::Job::Corsair,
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
    h.state.corsair_available = true;
    h.restore(cp).unwrap();
    h
}
const CHAOS: u8 = 2;

#[test]
fn chaos_roll_raises_the_shared_fighter_attack_by_its_strength_and_restores() {
    let mut h = corsair(20);
    let base = crate::physical::player(&h.state);
    assert!(send(&mut h, Command::PhantomRoll(CHAOS)));
    let (row, total) = h.state.corsair_roll.active().unwrap();
    assert_eq!(row.name, "Chaos Roll");
    let strength = crate::corsair_rolls::strength(row, total);
    let rolled = crate::physical::player(&h.state);
    assert_eq!(
        rolled.attack,
        crate::job_traits::scale_up(base.attack, u16::from(strength))
    );
    assert!(!send(&mut h, Command::PhantomRoll(CHAOS)), "recast");
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.corsair_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    let mut refuse = bard_actions::tests::hostile_fixture(75, true, true, true);
    assert!(refuse.restore(cp).unwrap_err().contains("Corsair policy"));
    // Double-Up either raises the total or busts the roll.
    if send(&mut h, Command::DoubleUp) {
        match h.state.corsair_roll.active() {
            Some((_, t)) => assert!(t > total && t <= 11),
            None => assert_eq!(crate::physical::player(&h.state).attack, base.attack),
        }
    }
    // A KO ends the roll; its recast stays.
    h.state.health.hp = 0;
    corsair_actions::tick(&mut h.state);
    assert!(h.state.corsair_roll.active().is_none());
}

#[test]
fn phantom_roll_needs_the_policy_job_and_level() {
    let mut low = corsair(5);
    assert!(
        !send(&mut low, Command::PhantomRoll(CHAOS)),
        "Chaos is level 14"
    );
    assert!(
        !send(&mut low, Command::PhantomRoll(0)),
        "re788: Ninja Roll is level 8"
    );
    assert!(
        send(&mut low, Command::PhantomRoll(17)),
        "re788: Corsair's Roll is level 5"
    );
    let mut off = corsair(20);
    off.state.corsair_available = false;
    assert!(!send(&mut off, Command::PhantomRoll(0)));
    let mut bard = bard_actions::tests::hostile_fixture(75, true, true, true);
    bard.state.corsair_available = true;
    assert!(!send(&mut bard, Command::PhantomRoll(0)));
    for command in [Command::PhantomRoll(3), Command::DoubleUp] {
        let r = Request {
            sequence: 9,
            command,
        };
        assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
    }
    let mut bad = Request {
        sequence: 9,
        command: Command::PhantomRoll(0),
    }
    .encode()
    .unwrap();
    // re788: twenty rows; levels 76-99 add five, Naturalist's and Runeist's
    // two, so index 27 is the first unknown one.
    bad[20] = 27;
    assert!(Request::decode(&bad).is_err());
}

#[test]
fn wizards_roll_scales_spell_magic_attack_potency() {
    let mut h = corsair(60);
    let spell = crate::spellbook::Spell::Fire;
    let base = h.state.spell_magic_atk_potency(spell, 100);
    assert!(send(&mut h, Command::PhantomRoll(16)));
    let (row, total) = h.state.corsair_roll.active().unwrap();
    assert_eq!(row.name, "Wizard's Roll");
    let strength = crate::corsair_rolls::strength(row, total);
    assert!(h.state.spell_magic_atk_potency(spell, 100) >= base + u16::from(strength));
}

#[test]
fn monks_roll_adds_its_strength_to_the_players_subtle_blow() {
    // re788: Monk's Roll is level 31.
    let mut h = corsair(31);
    let base = player_subtle_blow(&h.state);
    assert!(send(&mut h, Command::PhantomRoll(7)));
    let (row, total) = h.state.corsair_roll.active().unwrap();
    assert_eq!(row.name, "Monk's Roll");
    assert_eq!(
        player_subtle_blow(&h.state),
        base + u16::from(crate::corsair_rolls::strength(row, total))
    );
}

#[test]
fn magus_roll_reduces_incoming_magic_damage_through_the_shared_helper() {
    let mut h = corsair(30);
    let base = h.state.magic_def_damage(200);
    assert!(send(&mut h, Command::PhantomRoll(3)));
    let (row, total) = h.state.corsair_roll.active().unwrap();
    assert_eq!(row.name, "Magus's Roll");
    let strength = u32::from(crate::corsair_rolls::strength(row, total));
    assert!(strength > 0);
    assert!(h.state.magic_def_damage(200) < base);
}

#[test]
fn corsairs_roll_scales_victory_exp_by_its_strength() {
    let mut h = corsair(75);
    assert_eq!(h.state.victory_exp(1000), 1000);
    assert!(send(&mut h, Command::PhantomRoll(17)));
    let (row, total) = h.state.corsair_roll.active().unwrap();
    assert_eq!(row.name, "Corsair's Roll");
    let strength = u32::from(crate::corsair_rolls::strength(row, total));
    assert_eq!(h.state.victory_exp(1000), 1000 * (100 + strength) / 100);
}

#[test]
fn warlocks_roll_raises_the_player_nuke_threshold_bonus() {
    let mut h = corsair(50);
    assert_eq!(player_magic_accuracy(&h.state), 0);
    assert!(send(&mut h, Command::PhantomRoll(13)));
    let (row, total) = h.state.corsair_roll.active().unwrap();
    assert_eq!(row.name, "Warlock's Roll");
    assert_eq!(
        player_magic_accuracy(&h.state),
        i16::from(crate::corsair_rolls::strength(row, total))
    );
}

#[test]
fn choral_roll_gives_a_bounded_interruption_resist_chance() {
    let mut h = corsair(30);
    assert_eq!(interruption_resist_percent(&h.state), 0);
    assert!(send(&mut h, Command::PhantomRoll(6)));
    let (row, total) = h.state.corsair_roll.active().unwrap();
    assert_eq!(row.name, "Choral Roll");
    let s = u16::from(crate::corsair_rolls::strength(row, total));
    assert_eq!(
        u16::from(interruption_resist_percent(&h.state)),
        (5 * s).min(95)
    );
}

#[test]
fn samurai_roll_adds_store_tp_to_the_shared_normal_tp_gain() {
    let h = corsair(40);
    assert!(h.state.tactical.enabled());
    let gain = |roll: u8| {
        let mut t = h.state.tactical;
        t.clear();
        samurai_normal_tp(
            (i32::from(roll), &mut t),
            h.state.samurai,
            h.state.career,
            true,
            50,
            240,
            0,
        );
        t.amount()
    };
    let (plain, rolled) = (gain(0), gain(10));
    assert!(plain > 0);
    assert_eq!(rolled, plain + plain * 10 / 100);
}

#[test]
fn healers_roll_adds_its_strength_to_each_mp_rest_pulse() {
    let mut h = corsair(30);
    assert_eq!(rest_mp_bonus(&h.state), 0);
    assert!(send(&mut h, Command::PhantomRoll(4)));
    let (row, total) = h.state.corsair_roll.active().unwrap();
    assert_eq!(row.name, "Healer's Roll");
    assert_eq!(
        rest_mp_bonus(&h.state),
        u16::from(crate::corsair_rolls::strength(row, total))
    );
}

#[test]
fn corsair_abilities_reset_fix_fold_and_share_the_two_hour_special() {
    let mut h = corsair(75);
    // Random Deal needs a running Phantom Roll recast.
    assert!(!send(&mut h, Command::RandomDeal));
    assert!(send(&mut h, Command::PhantomRoll(0)));
    assert!(h.state.corsair_roll.recast() > 0);
    assert!(send(&mut h, Command::RandomDeal));
    assert_eq!(h.state.corsair_roll.recast(), 0);
    assert!(!send(&mut h, Command::RandomDeal), "its own recast runs");
    // Snake Eye fixes the next Double-Up at +1 without a stream draw.
    let (_, before) = h.state.corsair_roll.active().unwrap();
    if before < 11 {
        assert!(send(&mut h, Command::SnakeEye));
        let stream = h.state.tactical.skills;
        assert!(send(&mut h, Command::DoubleUp));
        assert_eq!(h.state.corsair_roll.active().unwrap().1, before + 1);
        assert_eq!(h.state.tactical.skills, stream, "no die drawn");
        assert!(!send(&mut h, Command::SnakeEye), "its own recast runs");
    }
    // Fold ends the active roll.
    assert!(send(&mut h, Command::Fold));
    assert!(h.state.corsair_roll.active().is_none());
    assert!(!send(&mut h, Command::Fold));
    // Wild Card resets every Corsair recast and takes the shared special.
    assert!(send(&mut h, Command::WildCard));
    let rt = h.state.corsair_roll;
    assert_eq!(
        (
            rt.recast(),
            rt.deal_recast(),
            rt.snake_recast(),
            rt.fold_recast()
        ),
        (0, 0, 0, 0)
    );
    assert_eq!(
        h.state.shared_special_recast(),
        crate::corsair_rolls::WILD_CARD_RECAST
    );
    assert!(!send(&mut h, Command::WildCard));
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.corsair_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    // Below level 50 Random Deal is refused.
    let mut low = corsair(40);
    assert!(send(&mut low, Command::PhantomRoll(0)));
    assert!(!send(&mut low, Command::RandomDeal));
}

#[test]
fn valeriano_sells_card_sets_and_quick_draw_spends_one_on_the_engaged_target() {
    use crate::inventory::Item;
    // The authored supplier sells cards under the Corsair policy.
    let mut shop = super::ninja_tests::at_supplier(40);
    assert!(
        !send(&mut shop, Command::BuyCorsairCard(Item::FireCard)),
        "no policy"
    );
    shop.state.corsair_available = true;
    let gil = shop.state.wallet.gil();
    assert!(send(&mut shop, Command::BuyCorsairCard(Item::FireCard)));
    assert_eq!(
        shop.state.inventory.count(Item::FireCard),
        crate::corsair_cards::CARD_SET
    );
    assert_eq!(
        shop.state.wallet.gil(),
        gil - crate::corsair_cards::CARD_SET_PRICE
    );
    assert!(!send(&mut shop, Command::BuyCorsairCard(Item::Shihei)));

    let mut h = corsair(75);
    // No card: refused unpaid.
    assert!(send(&mut h, Command::SelectTarget(Some(0x0107c006))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    assert!(!send(&mut h, Command::QuickDraw(0)));
    assert!(h.state.inventory.add(Item::FireCard, 8));
    let draws = |h: &Authority| -> Vec<u16> {
        h.state
            .battle
            .entries()
            .iter()
            .filter_map(|e| match e.kind {
                crate::battle::Kind::QuickDraw { card: 0, amount } => Some(amount),
                _ => None,
            })
            .collect()
    };
    // The shared draw may resist; each attempt spends a card and the recast.
    let mut landed = 0;
    for attempt in 0..6 {
        while h.state.corsair_roll.draw_recast() > 0 {
            h.advance(1. / 60.).unwrap();
        }
        let cards = h.state.inventory.count(Item::FireCard);
        let enemy = h.state.practice.unwrap().enemy_hp;
        assert!(send(&mut h, Command::QuickDraw(0)), "attempt {attempt}");
        assert_eq!(h.state.inventory.count(Item::FireCard), cards - 1);
        assert!(!send(&mut h, Command::QuickDraw(0)), "recast");
        let dealt = *draws(&h).last().unwrap();
        assert_eq!(h.state.practice.unwrap().enemy_hp, enemy - dealt);
        assert!(dealt <= crate::corsair_cards::potency(75));
        if dealt > 0 {
            landed = dealt;
            break;
        }
    }
    assert!(landed > 0, "a Quick Draw landed");
    // Wild Card also clears the Quick Draw recast.
    assert!(send(&mut h, Command::WildCard));
    assert_eq!(h.state.corsair_roll.draw_recast(), 0);
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.corsair_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    for command in [
        Command::QuickDraw(7),
        Command::BuyCorsairCard(Item::DarkCard),
    ] {
        let r = Request {
            sequence: 2,
            command,
        };
        assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
    }
    // Below level 40 Quick Draw is refused.
    let mut low = corsair(30);
    assert!(low.state.inventory.add(Item::FireCard, 1));
    assert!(send(&mut low, Command::SelectTarget(Some(0x0107c006))));
    assert!(send(&mut low, Command::Engage));
    assert!(!send(&mut low, Command::QuickDraw(0)));
}

#[test]
fn corsair_merits_shorten_recasts_lengthen_rolls_and_refund() {
    use crate::corsair_rolls::Merit;
    let mut h = corsair(75);
    assert!(
        !send(&mut h, Command::SpendCorsairMerit(Merit::PhantomRollRecast)),
        "no points"
    );
    h.state.merits.earn(crate::merits::POINTS_PER_EXCESS * 12);
    let points = h.state.merits.points();
    for _ in 0..5 {
        assert!(send(
            &mut h,
            Command::SpendCorsairMerit(Merit::PhantomRollRecast)
        ));
    }
    assert!(
        !send(&mut h, Command::SpendCorsairMerit(Merit::PhantomRollRecast)),
        "row cap"
    );
    for _ in 0..5 {
        assert!(send(
            &mut h,
            Command::SpendCorsairMerit(Merit::WinningStreak)
        ));
    }
    assert!(send(
        &mut h,
        Command::SpendCorsairMerit(Merit::QuickDrawAccuracy)
    ));
    assert_eq!(h.state.corsair_roll.draw_accuracy(), 2);
    assert_eq!(h.state.merits.points(), points - 11);
    // A real roll: recast 60 s − 10 s, duration 300 s + 100 s.
    assert!(send(&mut h, Command::PhantomRoll(0)));
    assert_eq!(
        h.state.corsair_roll.recast(),
        crate::corsair_rolls::RECAST - 10 * 60
    );
    assert_eq!(
        h.state.corsair_roll.duration(),
        crate::corsair_rolls::MAX_DURATION
    );
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.corsair_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    assert!(
        !send(&mut h, Command::RespecCorsairMerits),
        "refused mid-roll"
    );
    assert!(send(&mut h, Command::Fold));
    assert!(send(&mut h, Command::RespecCorsairMerits));
    assert_eq!(h.state.merits.points(), points);
    let mut low = corsair(60);
    low.state.merits.earn(crate::merits::POINTS_PER_EXCESS * 2);
    assert!(!send(
        &mut low,
        Command::SpendCorsairMerit(Merit::QuickDrawRecast)
    ));
    let r = Request {
        sequence: 1,
        command: Command::SpendCorsairMerit(Merit::WinningStreak),
    };
    assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
}

/// The Corsair at the authored Endracion quest placement (synthetic
/// Southern San d'Oria binding; analytical), as the Blue Mage fixture.
fn at_endracion(level: u8) -> Authority {
    use crate::area::{Actor, Binding, Definition, Role};
    let mut h = corsair(level);
    // The artifact gun is saved ranged content (catalog and RSK1 rules).
    h.state.ranged_available = true;
    h.state.defenses_available = true;
    h.state.combat_families_available = true;
    let career = h.state.career;
    let skills = &mut h.state.tactical.skills;
    skills.adopt_extension(career, true).unwrap();
    skills.adopt_defense(career, true).unwrap();
    skills.adopt_ranged(career, true).unwrap();
    let area = h.state.area.as_ref().unwrap();
    let binding = Binding {
        scene: crate::campaign::SOUTHERN_SAN_DORIA,
        area_ordinal: 230,
        ..area.binding()
    };
    let actors = vec![Actor {
        id: 0x010e6061,
        source_row: 1,
        name: "Endracion".into(),
        home: Vec3::new(0., 0., 2.),
        radius: 0.3,
        height: 1.8,
        role: Role::Interactable,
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
fn a_level_40_corsair_earns_the_trump_gun_once_at_the_quest_placement() {
    use crate::{artifact_chains::Piece, inventory::Item, loadout::Slot};
    let mut h = at_endracion(40);
    assert_eq!(h.state.corsair_artifact_blocker(Piece::Weapon), None);
    assert!(send(&mut h, Command::ClaimCorsairArtifact(Piece::Weapon)));
    assert_eq!(h.state.inventory.count(Item::TrumpGun), 1);
    assert!(h.state.corsair_roll.artifact_claimed(Piece::Weapon));
    assert!(!send(&mut h, Command::ClaimCorsairArtifact(Piece::Weapon)));
    assert_eq!(h.state.inventory.count(Item::TrumpGun), 1);
    // The gun occupies Range, never Main, and fires as a Marksmanship gun.
    assert!(!crate::loadout::supports_slot(Slot::Main, Item::TrumpGun));
    assert!(send(
        &mut h,
        Command::EquipSlot {
            slot: Slot::Range,
            item: Some(Item::TrumpGun),
        }
    ));
    assert_eq!(
        h.state.inventory.equipped(Slot::Range),
        Some(Item::TrumpGun)
    );
    let shot =
        crate::ranged_gear::shot(Some(Item::TrumpGun), Some(Item::Bullet), h.state.career).unwrap();
    assert_eq!(shot.skill, crate::melee_skills::Skill::Marksmanship);
    assert_eq!(shot.launcher_delay, 480);
    let cp = h.checkpoint();
    let mut cold = at_endracion(40);
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    assert_eq!(
        at_endracion(39)
            .state
            .corsair_artifact_blocker(Piece::Weapon),
        Some("Main job level is below this Corsair artifact")
    );
    let r = Request {
        sequence: 5,
        command: Command::ClaimCorsairArtifact(Piece::Head),
    };
    assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
}

#[test]
fn corsair_artifacts_need_the_policy_route_and_level_and_never_duplicate() {
    use crate::artifact_chains::Piece;
    // Level 40 is below every armor piece; the hostile fixture is no
    // artifact area.
    let mut h = corsair(40);
    assert!(h.state.corsair_artifact_blocker(Piece::Weapon).is_some());
    assert!(!send(&mut h, Command::ClaimCorsairArtifact(Piece::Feet)));
    assert_eq!(
        at_endracion(55).state.corsair_artifact_blocker(Piece::Feet),
        Some("Main job level is below this Corsair artifact")
    );
    let mut no_ranged = at_endracion(40);
    no_ranged.state.ranged_available = false;
    assert_eq!(
        no_ranged.state.corsair_artifact_blocker(Piece::Weapon),
        Some("Adopt complete ranged rules first")
    );
    let mut off = corsair(40);
    off.state.corsair_available = false;
    assert_eq!(
        off.state.corsair_artifact_blocker(Piece::Feet),
        Some("This catalog lacks the Corsair policy")
    );
    // A claimed piece persists through the COR1 record and refuses again.
    let mut rt = h.state.corsair_roll;
    assert!(rt.claim_artifact(Piece::Feet));
    assert_eq!(
        crate::corsair_rolls::Runtime::decode(&rt.encode().unwrap()).unwrap(),
        rt
    );
    h.state.corsair_roll = rt;
    assert_eq!(
        h.state.corsair_artifact_blocker(Piece::Feet),
        Some("This Corsair artifact is already earned")
    );
    let cp = h.checkpoint();
    let mut cold = corsair(40);
    cold.restore(cp.clone()).unwrap();
    assert!(cold.state.corsair_roll.artifact_claimed(Piece::Feet));
}

#[test]
fn corsair_rapid_shot_trait_tiers_by_main_level() {
    assert_eq!(
        crate::corsair_rolls::rapid_shot(corsair(14).state.career),
        0
    );
    assert_eq!(
        crate::corsair_rolls::rapid_shot(corsair(45).state.career),
        20
    );
    assert_eq!(
        crate::corsair_rolls::rapid_shot(corsair(75).state.career),
        30
    );
}
