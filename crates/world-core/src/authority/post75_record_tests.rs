//! The level 76-99 abilities kept in the shared record
//! (`crate::post75_abilities`): each opens at LandSandBoat's level for its
//! job only, works through its family's path at LandSandBoat's numbers, and
//! its recast and effect come back from a checkpoint; a checkpoint from
//! before the record restores with nothing on recast.
use super::post75_ability_tests::at;
use super::re796_tests::{engage, wait};
use super::re801_tests::{cast_real, learn, with_additional};
use super::*;
use crate::jobs::Job;
use crate::post75_abilities::Ability;
use crate::spellbook::{Scroll, Spell};

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}

fn use_it(h: &mut Authority, a: Ability) -> bool {
    send(h, Command::Post75Ability(a))
}

/// Raise a job fixture's main job to `level` (past 75 through the limit
/// break unlocks), keeping everything else it holds.
fn raise(h: &mut Authority, level: u8) {
    let mut career = h.state.career;
    let rules = |c| crate::job_content::rules_for(c).unwrap();
    for q in crate::limit_break::beyond::QUESTS {
        // Already open when the fixture unlocked it.
        let _ = career.unlock_beyond(q.to);
    }
    let job = career.main().unwrap();
    let goal = crate::campaign::progression_99()
        .unwrap()
        .threshold(level)
        .unwrap();
    career
        .award(goal.saturating_sub(career.xp_of(job)), rules(career))
        .unwrap();
    assert_eq!(crate::melee_skills::career_level(career), level);
    h.state.career = career;
    // The fixture's encounter takes the new level, as a fresh one would.
    if let Some(round) = h.state.practice {
        h.state.practice = Some(
            crate::practice::Round::for_career(round.opponent, h.state.health.hp, career).unwrap(),
        );
        if let Some(area) = h.state.area.as_ref() {
            h.state.area_motion = crate::area_motion::Motion::from_population(
                area,
                &h.state.area_combat,
                h.state.practice,
            );
        }
    }
}

/// The hostile fixture as `job` at exactly `level` (76 or more).
fn exact(job: Job, level: u8) -> Authority {
    let mut h = at(job, 1);
    raise(&mut h, level);
    h
}

#[test]
fn each_ability_is_its_jobs_from_landsandboats_level_only() {
    for a in Ability::ALL {
        let d = a.definition();
        let low = exact(d.job, d.level - 1);
        assert_eq!(
            low.state.post75_ability_blocker(a),
            Some("Not learned at this job and level"),
            "{a:?}"
        );
        let mut low = low;
        assert!(!use_it(&mut low, a), "{a:?}");
        assert!(low.state.post75_abilities.is_default());
        let other = if d.job == Job::Warrior {
            Job::Monk
        } else {
            Job::Warrior
        };
        assert_eq!(
            at(other, 99).state.post75_ability_blocker(a),
            Some("Not learned at this job and level"),
            "{a:?}"
        );
        assert_ne!(
            exact(d.job, d.level).state.post75_ability_blocker(a),
            Some("Not learned at this job and level"),
            "{a:?}"
        );
        // The intent round-trips on the extension page.
        let r = Request {
            sequence: 9,
            command: Command::Post75Ability(a),
        };
        assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
    }
    let mut bytes = Request {
        sequence: 9,
        command: Command::Post75Ability(Ability::BloodRage),
    }
    .encode()
    .unwrap();
    bytes[20] = Ability::ALL.len() as u8;
    assert!(Request::decode(&bytes).is_err());
}

#[test]
fn self_effects_pay_landsandboats_recast_and_duration_and_survive_a_checkpoint() {
    for a in [
        Ability::Manawell,
        Ability::Spontaneity,
        Ability::NetherVoid,
        Ability::BloodRage,
        Ability::BrazenRush,
    ] {
        let d = a.definition();
        let mut h = exact(d.job, d.level);
        assert_eq!(h.state.post75_ability_blocker(a), None, "{a:?}");
        assert!(use_it(&mut h, a), "{a:?}");
        assert_eq!(h.state.post75_abilities.recast(a), u32::from(d.recast) * 60);
        assert_eq!(
            h.state.post75_abilities.effect(a),
            u32::from(d.duration) * 60
        );
        assert_eq!(
            h.state.post75_ability_blocker(a),
            Some("Ability recovering")
        );
        assert!(!use_it(&mut h, a));
        wait(&mut h, 60);
        let kept = h.state.post75_abilities;
        assert_eq!(kept.recast(a), u32::from(d.recast) * 60 - 60);
        // A checkpoint carries the record into a fresh session.
        let cp = h.checkpoint();
        assert_eq!(cp.post75_abilities, kept);
        let mut b = exact(d.job, d.level);
        b.restore(cp.clone()).unwrap();
        assert_eq!(b.state.post75_abilities, kept);
        // A checkpoint from before the record: nothing on recast.
        let mut old = cp;
        old.post75_abilities = Default::default();
        b.restore(old).unwrap();
        assert!(b.state.post75_abilities.is_default());
        assert_eq!(b.state.post75_ability_blocker(a), None);
        // The effect wears off at its duration and says so.
        wait(&mut h, u64::from(d.duration) * 60);
        assert!(!h.state.post75_abilities.active(a));
        assert!(h
            .state
            .battle
            .entries()
            .iter()
            .any(|e| e.kind == crate::battle::Kind::Post75AbilityOff(a)));
    }
}

#[test]
fn blood_rage_and_brazen_rush_raise_the_critical_and_double_attack_rates() {
    let mut h = at(Job::Warrior, 96);
    let before = crate::physical::player(&h.state).critical_bonus;
    assert!(use_it(&mut h, Ability::BloodRage));
    assert_eq!(
        crate::physical::player(&h.state).critical_bonus,
        (before + 20).min(100)
    );
    assert!(use_it(&mut h, Ability::BrazenRush));
    assert_eq!(h.state.post75_abilities.brazen_rush_percent(), 100);
    wait(&mut h, 3 * 60);
    assert_eq!(h.state.post75_abilities.brazen_rush_percent(), 90);
    // A knock-out ends both effects; the recasts run on.
    h.state.health.hp = 0;
    wait(&mut h, 1);
    assert_eq!(h.state.post75_abilities.brazen_rush_percent(), 0);
    assert_eq!(h.state.post75_abilities.blood_rage_percent(), 0);
    assert!(h.state.post75_abilities.recast(Ability::BrazenRush) > 0);
}

#[test]
fn manawell_makes_the_next_spell_free_and_is_spent() {
    let mut h = at(Job::BlackMage, 95);
    with_additional(&mut h);
    learn(&mut h, Scroll::FireV);
    engage(&mut h);
    assert!(use_it(&mut h, Ability::Manawell));
    let mp = h.state.magic.mana;
    assert!(send(&mut h, Command::CastReal(Spell::FireV)));
    assert_eq!(h.state.magic.mana, mp);
    assert!(!h.state.post75_abilities.active(Ability::Manawell));
    wait(
        &mut h,
        u64::from(Spell::FireV.definition().casting_ticks) + 2,
    );
    // Without it the next spell pays.
    let mut b = at(Job::BlackMage, 95);
    with_additional(&mut b);
    learn(&mut b, Scroll::FireV);
    engage(&mut b);
    let mp = b.state.magic.mana;
    assert!(send(&mut b, Command::CastReal(Spell::FireV)));
    assert!(b.state.magic.mana < mp);
}

#[test]
fn spontaneity_makes_the_next_cast_instant_and_is_spent() {
    let mut h = at(Job::RedMage, 95);
    with_additional(&mut h);
    learn(&mut h, Scroll::ProtectV);
    assert!(use_it(&mut h, Ability::Spontaneity));
    assert!(send(&mut h, Command::CastReal(Spell::ProtectV)));
    let cast = h.state.real_magic.cast().unwrap();
    assert_eq!(
        u32::from(cast.elapsed),
        u32::from(h.state.real_magic.definition(Spell::ProtectV).casting_ticks) - 1
    );
    assert!(!h.state.post75_abilities.active(Ability::Spontaneity));
    wait(&mut h, 3);
    assert!(h.state.real_magic.cast().is_none());
    assert!(h.state.real_magic.remaining(Spell::ProtectV) > 0);
}

#[test]
fn nether_void_raises_the_next_drain_or_aspir_by_half() {
    let mut h = at(Job::DarkKnight, 78);
    assert!(use_it(&mut h, Ability::NetherVoid));
    assert_eq!(post75_actions::nether_void(&mut h.state, 100), 150);
    assert_eq!(post75_actions::nether_void(&mut h.state, 100), 100);
}

#[test]
fn enmity_douse_drops_the_targets_enmity_to_the_floor() {
    let mut h = at(Job::BlackMage, 87);
    with_additional(&mut h);
    learn(&mut h, Scroll::FireV);
    engage(&mut h);
    let target = 0x0107c006;
    // A cast may be resisted outright: cast until one lands.
    for _ in 0..8 {
        h.state.magic.mana = h.state.resource_caps().mp;
        h.state.health.hp = h.state.resource_caps().hp;
        cast_real(&mut h, Spell::FireV);
        if h.state.round_for_actor(target).is_none_or(|r| !r.active()) {
            return;
        }
        let view = h.state.enmity_view().unwrap();
        if view.entry(target, 0).is_some_and(|(ce, ve)| ce + ve > 1) {
            break;
        }
        let left = h.state.real_magic.remaining(Spell::FireV);
        wait(&mut h, u64::from(left) + 60);
    }
    assert!(h
        .state
        .enmity_view()
        .unwrap()
        .entry(target, 0)
        .is_some_and(|(ce, ve)| ce + ve > 1));
    assert_eq!(h.state.post75_ability_blocker(Ability::EnmityDouse), None);
    assert!(use_it(&mut h, Ability::EnmityDouse));
    assert_eq!(
        h.state.enmity_view().unwrap().entry(target, 0),
        Some((1, 0))
    );
    assert_eq!(
        h.state.post75_abilities.recast(Ability::EnmityDouse),
        600 * 60
    );
}

#[test]
fn spirit_and_soul_jump_strike_through_the_jump_path_on_their_own_recasts() {
    use crate::dragoon::Ability as Drg;
    let mut h = dragoon_tests::fixture();
    raise(&mut h, 85);
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    h.state.player = Player::new(control_position(&h.state, enemy).unwrap() + Vec3::Z * 2.);
    h.state.selected_target = Some(enemy);
    let cp = h.checkpoint();
    // Spirit Jump lands a jump strike somewhere on the saved stream and
    // earns TP from it.
    let mut landed = false;
    for skip in 0..64 {
        h.restore(cp.clone()).unwrap();
        h.state.selected_target = Some(enemy);
        for _ in 0..skip {
            h.state.tactical.skills.percentile();
        }
        let before = h.state.practice.unwrap().enemy_hp;
        assert_eq!(h.state.post75_ability_blocker(Ability::SpiritJump), None);
        assert!(use_it(&mut h, Ability::SpiritJump));
        assert_eq!(
            h.state.post75_abilities.recast(Ability::SpiritJump),
            60 * 60
        );
        // Jump's own saved recast is untouched.
        assert_eq!(h.state.dragoon.recast(Drg::Jump), 0);
        if before > h.state.practice.unwrap().enemy_hp {
            assert!(h.state.tactical.amount() > 0);
            landed = true;
            break;
        }
    }
    assert!(landed, "Spirit Jump must land within the stream");
    assert_eq!(
        h.state.post75_ability_blocker(Ability::SpiritJump),
        Some("Ability recovering")
    );
    // Soul Jump has its own recast; out of reach it is refused unpaid.
    assert_eq!(h.state.post75_ability_blocker(Ability::SoulJump), None);
    assert!(use_it(&mut h, Ability::SoulJump));
    assert_eq!(h.state.post75_abilities.recast(Ability::SoulJump), 120 * 60);
    let mut far = h.clone();
    far.state.post75_abilities = Default::default();
    far.state.player = Player::new(control_position(&far.state, enemy).unwrap() + Vec3::Z * 30.);
    assert!(far
        .state
        .post75_ability_blocker(Ability::SoulJump)
        .is_some());
    assert!(!use_it(&mut far, Ability::SoulJump));
    assert!(far.state.post75_abilities.is_default());
    // The recasts come back from a checkpoint.
    let kept = h.state.post75_abilities;
    let cp = h.checkpoint();
    let mut b = h.clone();
    b.state.post75_abilities = Default::default();
    b.restore(cp).unwrap();
    assert_eq!(b.state.post75_abilities, kept);
}

/// A Dragoon past 75 can still call the wyvern.
#[test]
fn a_dragoon_past_seventy_five_calls_the_wyvern() {
    let mut h = exact(Job::Dragoon, 85);
    assert_eq!(
        h.state
            .dragoon_ability_blocker(crate::dragoon::Ability::CallWyvern),
        None
    );
    let sent = h.request(Request {
        sequence: h.next_sequence(),
        command: Command::UseDragoonAbility(crate::dragoon::Ability::CallWyvern),
    });
    assert!(matches!(sent, Ok(true)), "{sent:?}");
}

#[test]
fn the_late_abilities_give_what_they_say() {
    use crate::gear_mods::Mod;
    use crate::post75_abilities as late;
    let gives = |a: Ability, m: Mod| {
        let mut h = at(a.definition().job, 99);
        let before = h.state.gear(m);
        assert!(use_it(&mut h, a), "{a:?}");
        let more = h.state.gear(m) - before;
        for _ in 0..a.duration_frames() {
            late_tick(&mut h.state);
        }
        assert_eq!(h.state.gear(m), before, "{a:?} ends");
        more
    };
    fn late_tick(s: &mut State) {
        s.post75_abilities.tick();
    }
    assert_eq!(gives(Ability::PerfectCounter, Mod::Counter), 100);
    assert_eq!(gives(Ability::InnerStrength, Mod::HpPercent), 100);
    assert_eq!(gives(Ability::Sacrosanctity, Mod::MagicDefense), 75);
    assert_eq!(gives(Ability::Asylum, Mod::SleepResist), 98);
    assert_eq!(gives(Ability::Asylum, Mod::CharmResist), 98);
    assert_eq!(gives(Ability::SubtleSorcery, Mod::MagicAccuracy), 100);
    assert_eq!(gives(Ability::Conspirator, Mod::SubtleBlow), 20);
    assert_eq!(gives(Ability::Conspirator, Mod::Accuracy), 15);
    assert_eq!(gives(Ability::Sengikori, Mod::SkillchainDamage), 2500);
    let mut h = at(Job::Paladin, 99);
    let base = h.state.spell_magic_atk_potency(Spell::Banish, 100);
    let shield = h.state.block_bonus();
    assert!(use_it(&mut h, Ability::Palisade));
    assert_eq!(h.state.block_bonus(), shield + 30);
    assert!(use_it(&mut h, Ability::DivineEmblem));
    assert!(h.state.spell_magic_atk_potency(Spell::Banish, 100) > 2 * base);
    h.state.spend_elemental_seal(Spell::Banish as u16);
    assert_eq!(h.state.spell_magic_atk_potency(Spell::Banish, 100), base);
    let mut h = at(Job::Ninja, 99);
    let parry = h.state.parry_bonus();
    assert!(use_it(&mut h, Ability::Issekigan));
    assert_eq!(h.state.parry_bonus(), parry + 25);
    let mut h = at(Job::RedMage, 99);
    assert!(use_it(&mut h, Ability::Stymie));
    let native = Spell::Slow as u16;
    assert_eq!(h.state.elemental_seal_accuracy(native), 1000);
    assert_eq!(h.state.elemental_seal_accuracy(Spell::Stone as u16), 0);
    h.state.spend_elemental_seal(Spell::Stone as u16);
    assert!(h.state.post75_abilities.active(Ability::Stymie));
    h.state.spend_elemental_seal(native);
    assert!(!h.state.post75_abilities.active(Ability::Stymie));
    // Finishing Moves stay full; the jumps come back after ten seconds.
    let mut h = at(Job::Dancer, 99);
    assert!(use_it(&mut h, Ability::GrandPas));
    wait(&mut h, 1);
    assert_eq!(
        h.state.dancer_state.finishing_moves(),
        crate::dancer::MAX_FINISHING_MOVES
    );
    let mut h = at(Job::Dragoon, 99);
    assert!(use_it(&mut h, Ability::FlyHigh));
    h.state.post75_abilities.begin(Ability::SoulJump);
    wait(&mut h, 1);
    assert!(h.state.post75_abilities.recast(Ability::SoulJump) <= 10 * late::TICKS);
    // Astral Conduit fills the MP; Mana Cede needs an avatar.
    let mut h = at(Job::Summoner, 99);
    h.state.magic.mana = 0;
    assert_eq!(
        h.state.post75_ability_blocker(Ability::ManaCede),
        Some("Call an avatar first")
    );
    assert!(use_it(&mut h, Ability::AstralConduit));
    assert_eq!(h.state.magic.mana, h.state.resource_caps().mp);
}

#[test]
fn second_sp_abilities_and_conspirator_stay_with_the_main_job() {
    use crate::post75_abilities::learned;
    for a in Ability::ALL {
        let d = a.definition();
        assert!(learned(Some(d.job), d.level, None, a));
        let from_support = learned(Some(Job::Bard), 99, Some((d.job, 99)), a);
        assert_eq!(from_support, !a.main_only(), "{a:?}");
        assert!(!a.effect_text().is_empty());
    }
}
