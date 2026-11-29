//! re788: the 51-75 job-content gaps of re782's audit on analytical careers:
//! retail roll levels with Dancer's and Scholar's Rolls, the retail trait
//! tiers, the new Dancer and Scholar abilities and the saved-record rules
//! they keep.
use super::*;

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}

/// A hostile-fixture authority whose main job is `job` at `level`, with
/// every gated roster policy this module exercises adopted.
fn job_at(job: crate::jobs::Job, level: u8) -> Authority {
    let base = bard_actions::tests::hostile_fixture(75, true, true, true);
    let mut cp = base.checkpoint();
    let mut career = cp.career;
    if career.main() == Some(job) {
        // The fixture's own job: start it again from level 1.
        let rules = crate::job_content::rules_for(career).unwrap();
        career.lose_experience(u32::MAX, rules).unwrap();
    } else {
        assert!(career
            .change_main(
                job,
                crate::jobs::ChangeContext {
                    alive: true,
                    at_job_change_location: true,
                    ..Default::default()
                },
                crate::job_content::rules_for(career).unwrap(),
            )
            .unwrap());
    }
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
    h.state.dancer_available = true;
    h.state.scholar_available = true;
    h.restore(cp).unwrap();
    h
}
fn cold(cp: &Checkpoint) -> Authority {
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.corsair_available = true;
    h.state.dancer_available = true;
    h.state.scholar_available = true;
    h.restore(cp.clone()).unwrap();
    h
}
fn roll_index(name: &str) -> u8 {
    crate::corsair_rolls::ROLLS
        .iter()
        .position(|r| r.name == name)
        .unwrap() as u8
}

#[test]
fn corsairs_roll_opens_at_five_and_puppet_roll_waits_for_fifty_two() {
    use crate::jobs::Job;
    let mut low = job_at(Job::Corsair, 5);
    assert!(
        !send(&mut low, Command::PhantomRoll(roll_index("Ninja Roll"))),
        "Ninja Roll is level 8"
    );
    assert!(send(
        &mut low,
        Command::PhantomRoll(roll_index("Corsair's Roll"))
    ));
    let (row, _) = low.state.corsair_roll.active().unwrap();
    assert_eq!(row.name, "Corsair's Roll");
    let cp = low.checkpoint();
    assert_eq!(cold(&cp).checkpoint(), cp);
    let mut fifty = job_at(Job::Corsair, 51);
    assert!(!send(
        &mut fifty,
        Command::PhantomRoll(roll_index("Puppet Roll"))
    ));
    assert!(send(
        &mut fifty,
        Command::PhantomRoll(roll_index("Drachen Roll"))
    ));
    let mut puppet = job_at(Job::Corsair, 52);
    assert!(send(
        &mut puppet,
        Command::PhantomRoll(roll_index("Puppet Roll"))
    ));
}

#[test]
fn dancers_roll_regenerates_and_scholars_roll_feeds_conserve_mp() {
    use crate::corsair_rolls::Effect;
    use crate::jobs::Job;
    let dancer = roll_index("Dancer's Roll");
    let mut early = job_at(Job::Corsair, 60);
    assert!(!send(&mut early, Command::PhantomRoll(dancer)), "level 61");
    let mut h = job_at(Job::Corsair, 61);
    assert!(send(&mut h, Command::PhantomRoll(dancer)));
    let strength = h.state.corsair_roll.strength(Effect::Regen);
    assert!(strength > 0);
    h.state.health.hp = 10;
    let mut healed = false;
    for _ in 0..2 * authority_corsair_period() {
        h.advance(1. / 60.).unwrap();
        if h.state.health.hp >= 10 + u16::from(strength) {
            healed = true;
            break;
        }
    }
    assert!(healed, "a 3 s pulse regenerated {strength} HP");
    // The saved roll index 18 round-trips (an older build, with eighteen
    // rows, refuses it).
    let cp = h.checkpoint();
    assert_eq!(cold(&cp).checkpoint(), cp);
    let b = cp.corsair_roll.encode().unwrap();
    assert_eq!(b[8], 19, "index 18 + 1");
    // Scholar's Roll alone gives a Conserve MP chance.
    let mut s = job_at(Job::Corsair, 64);
    let none = (0..200)
        .map(|_| s.state.conserve_mp_cost_percent())
        .filter(|p| *p < 100)
        .count();
    assert_eq!(none, 0, "no Conserve MP without the roll");
    assert!(send(
        &mut s,
        Command::PhantomRoll(roll_index("Scholar's Roll"))
    ));
    assert!(s.state.corsair_roll.strength(Effect::ConserveMp) > 0);
    let halved = (0..2000)
        .map(|_| s.state.conserve_mp_cost_percent())
        .filter(|p| *p == crate::job_traits_extra::CONSERVE_MP_PERCENT)
        .count();
    assert!(halved > 0, "the roll's chance procs");
}
fn authority_corsair_period() -> u64 {
    corsair_actions::REFRESH_PERIOD
}

#[test]
fn resist_silence_bind_and_paralyze_shorten_the_players_status() {
    use crate::friendly_afflictions::Effect;
    use crate::jobs::Job;
    let applied = |job, level, effect| {
        let mut h = job_at(job, level);
        assert!(h.state.apply_affliction(0, effect, 600));
        h.state.afflictions.remaining(0, effect)
    };
    let silence = applied(Job::Bard, 4, Effect::Silence);
    assert_eq!(applied(Job::Bard, 5, Effect::Silence), silence * 90 / 100);
    assert_eq!(applied(Job::Bard, 65, Effect::Silence), silence * 75 / 100);
    assert_eq!(
        applied(Job::Scholar, 70, Effect::Silence),
        silence * 80 / 100
    );
    let paralyze = applied(Job::Corsair, 4, Effect::Paralyze);
    assert_eq!(
        applied(Job::Corsair, 65, Effect::Paralyze),
        paralyze * 75 / 100
    );
    // NIN Resist Bind (the monster-move Bind path reads this value).
    let nin = |l| crate::retail_traits::resist_bind(job_at(Job::Ninja, l).state.career);
    assert_eq!([nin(9), nin(10), nin(50), nin(70)], [0, 10, 20, 25]);
    // Resist Slow is carried with no consumer (nothing slows the player).
    let slow = |job, l| crate::retail_traits::resist_slow(job_at(job, l).state.career);
    assert_eq!([slow(Job::Summoner, 60), slow(Job::Dancer, 55)], [20, 15]);
}

#[test]
fn dancer_evasion_accuracy_and_scholar_mp_traits_reach_their_consumers() {
    use crate::jobs::Job;
    let evasion = |l| {
        let h = job_at(Job::Dancer, l);
        h.state.player_evasion() - h.state.tactical.skills.evasion(h.state.career)
    };
    assert_eq!(evasion(14), 0);
    assert_eq!(evasion(15), 10);
    assert_eq!(evasion(75), 35);
    let dnc = |l| crate::retail_traits::dancer_accuracy(job_at(Job::Dancer, l).state.career);
    assert_eq!([dnc(29), dnc(30), dnc(60)], [0, 10, 22]);
    // DRG Accuracy Bonus II at 60.
    assert_eq!(
        [
            crate::dragoon::accuracy_bonus_for(59),
            crate::dragoon::accuracy_bonus_for(60)
        ],
        [10, 22]
    );
    // SMN Clear Mind's fifth tier at 70.
    assert_eq!(
        [
            crate::summoner::clear_mind_percent(69),
            crate::summoner::clear_mind_percent(70)
        ],
        [40, 50]
    );
    let sch = |l| crate::retail_traits::scholar_max_mp(job_at(Job::Scholar, l).state.career);
    assert_eq!([sch(29), sch(30)], [0, 10]);
    let c29 = job_at(Job::Scholar, 29).state.career;
    let c30 = job_at(Job::Scholar, 30).state.career;
    assert!(crate::resources::caps(c30).mp > crate::resources::caps(c29).mp * 110 / 100);
}

#[test]
fn curing_waltz_iv_and_aspir_samba_ii_open_at_their_levels() {
    use crate::dancer::{Samba, Waltz};
    use crate::jobs::Job;
    let mut low = job_at(Job::Dancer, 69);
    low.state.tactical.weapon_skill_return(1000);
    assert!(!send(&mut low, Command::UseWaltz(Waltz::CuringWaltzIV)));
    let mut h = job_at(Job::Dancer, 70);
    h.state.tactical.weapon_skill_return(1000);
    h.state.health.hp = 10;
    let tp = h.state.tactical.amount();
    assert!(send(&mut h, Command::UseWaltz(Waltz::CuringWaltzIV)));
    assert_eq!(h.state.tactical.amount(), tp - 650);
    assert!(h.state.health.hp > 10);
    let mut samba = job_at(Job::Dancer, 60);
    samba.state.tactical.weapon_skill_return(1000);
    assert!(send(&mut samba, Command::UseSamba(Samba::AspirSambaII)));
    assert_eq!(samba.state.dancer_state.samba(), Some(Samba::AspirSambaII));
    assert_eq!(dancer_actions::drain_percent(&samba.state.dancer_state), 0);
    assert_eq!(dancer_actions::aspir_percent(&samba.state.dancer_state), 10);
    let cp = samba.checkpoint();
    assert_eq!(cold(&cp).checkpoint(), cp);
    // The saved Samba code 4 is new (an older build's decoder refuses it).
    assert_eq!(cp.dancer_state.encode().unwrap()[10], 4);
    for c in [
        Command::UseWaltz(Waltz::CuringWaltzIV),
        Command::UseSamba(Samba::AspirSambaII),
        Command::UseFlourish(crate::dancer::Flourish::WildFlourish),
    ] {
        let r = Request {
            sequence: 3,
            command: c,
        };
        assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
    }
}

#[test]
fn wild_flourish_spends_two_moves_and_binds_the_next_weapon_skill() {
    use crate::dancer::{Flourish, Step};
    use crate::jobs::Job;
    let mut h = job_at(Job::Dancer, 75);
    h.state.tactical.weapon_skill_return(3000);
    assert!(send(&mut h, Command::SelectTarget(Some(0x0107c006))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    for _ in 0..40 {
        if h.state.dancer_state.finishing_moves() >= 2 {
            break;
        }
        while h.state.dancer_state.step_recast() > 0 {
            h.advance(1. / 60.).unwrap();
        }
        assert!(send(&mut h, Command::UseStep(Step::Quickstep)));
    }
    let moves = h.state.dancer_state.finishing_moves();
    assert!(moves >= 2);
    assert!(send(&mut h, Command::UseFlourish(Flourish::WildFlourish)));
    assert_eq!(h.state.dancer_state.finishing_moves(), moves - 2);
    let (target, at) = h.state.dancer_chainbound.unwrap();
    assert_eq!(target, 0x0107c006);
    // Not before 2 s, and spent once taken.
    assert!(!dancer_actions::take_chainbound(&mut h.state, target));
    while h.state.clock.ticks() < at + crate::dancer::CHAINBOUND_DELAY {
        h.advance(1. / 60.).unwrap();
    }
    assert!(dancer_actions::take_chainbound(&mut h.state, target));
    assert!(!dancer_actions::take_chainbound(&mut h.state, target));
    // Chainbound closes a retail skill against the level-1 resonance.
    let mut chain = crate::skillchains::State::default();
    assert_eq!(
        chain.chainbound_closing(h.state.career, crate::weapon_skills::Id::FastBlade),
        crate::skillchains::Closing::Closed {
            chain: crate::skillchains::Chain::Scission
        }
    );
    // One Finishing Move is not enough.
    let mut one = job_at(Job::Dancer, 75);
    assert!(!send(
        &mut one,
        Command::UseFlourish(Flourish::WildFlourish)
    ));
}

#[test]
fn rapture_and_ebullience_multiply_their_next_spell_once() {
    use crate::jobs::Job;
    use crate::scholar::{Arts, Stratagem};
    use crate::spellbook::Spell;
    let mut low = job_at(Job::Scholar, 54);
    assert!(send(&mut low, Command::UseArts(Arts::Light)));
    assert!(!send(&mut low, Command::UseStratagem(Stratagem::Rapture)));
    let mut h = job_at(Job::Scholar, 55);
    assert!(send(&mut h, Command::UseArts(Arts::Light)));
    let plain = h.state.spell_healing_potency(Spell::Cure, 100);
    assert!(
        !send(&mut h, Command::UseStratagem(Stratagem::Ebullience)),
        "Dark"
    );
    assert!(send(&mut h, Command::UseStratagem(Stratagem::Rapture)));
    assert_eq!(
        h.state.spell_healing_potency(Spell::Cure, 100),
        plain * 3 / 2
    );
    // The halving at cast start leaves it armed; the resolution spends it.
    scholar_actions::consume(&mut h.state, Spell::Cure as u16);
    assert_eq!(h.state.scholar_state.armed(), Some(Stratagem::Rapture));
    assert_eq!(
        scholar_actions::cost_percent(&h.state, Spell::Cure as u16, 100),
        90
    );
    let cp = h.checkpoint();
    assert_eq!(cold(&cp).checkpoint(), cp);
    assert_eq!(cp.scholar_state.encode().unwrap()[13], 3, "a new code");
    scholar_actions::consume_resolved(&mut h.state, Spell::Stone as u16);
    assert_eq!(h.state.scholar_state.armed(), Some(Stratagem::Rapture));
    scholar_actions::consume_resolved(&mut h.state, Spell::Cure as u16);
    assert_eq!(h.state.scholar_state.armed(), None);
    assert_eq!(h.state.spell_healing_potency(Spell::Cure, 100), plain);
    // Ebullience: the next black damage spell x1.2.
    let mut d = job_at(Job::Scholar, 55);
    assert!(send(&mut d, Command::UseArts(Arts::Dark)));
    let plain = d.state.spell_magic_atk_potency(Spell::Stone, 1000);
    assert!(send(&mut d, Command::UseStratagem(Stratagem::Ebullience)));
    assert_eq!(
        d.state.spell_magic_atk_potency(Spell::Stone, 1000),
        plain * 6 / 5
    );
    assert_eq!(d.state.spell_healing_potency(Spell::Cure, 100), 100);
}

#[test]
fn modus_veritas_doubles_the_helix_once_and_old_scholar_records_still_load() {
    use crate::jobs::Job;
    use crate::scholar::{Ability, HelixDot, MODUS_VERITAS_RECAST};
    let mut h = job_at(Job::Scholar, 65);
    assert!(send(&mut h, Command::SelectTarget(Some(0x0107c006))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    let target = h.state.combat_target().unwrap();
    assert!(
        !send(&mut h, Command::UseScholarAbility(Ability::ModusVeritas)),
        "no Helix"
    );
    // An older build's record (bytes 9 and 39 zero, no bit 7 at 17).
    h.state.scholar_state.set_dot(HelixDot {
        index: 3,
        target,
        per: 11,
        remaining: 1000,
    });
    let old = h.state.scholar_state.encode().unwrap();
    assert_eq!((old[9], old[39], old[17] & 0x80), (0, 0, 0));
    assert_eq!(
        crate::scholar::State::decode(&old).unwrap(),
        h.state.scholar_state
    );
    assert!(send(
        &mut h,
        Command::UseScholarAbility(Ability::ModusVeritas)
    ));
    let dot = h.state.scholar_state.dot().unwrap();
    assert_eq!((dot.per, dot.remaining), (22, 500));
    assert_eq!(h.state.scholar_state.modus_recast(), MODUS_VERITAS_RECAST);
    assert!(!send(
        &mut h,
        Command::UseScholarAbility(Ability::ModusVeritas)
    ));
    // The new bytes (which an older build's canonical check refuses).
    let new = h.state.scholar_state.encode().unwrap();
    assert_ne!(new[17] & 0x80, 0);
    assert_eq!(u16::from_le_bytes([new[9], new[39]]), MODUS_VERITAS_RECAST);
    let cp = h.checkpoint();
    assert_eq!(cold(&cp).checkpoint(), cp);
    let r = Request {
        sequence: 5,
        command: Command::UseScholarAbility(Ability::ModusVeritas),
    };
    assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
    let mut low = job_at(Job::Scholar, 64);
    assert!(send(&mut low, Command::SelectTarget(Some(0x0107c006))));
    assert!(send(&mut low, Command::Engage));
    low.state.scholar_state.set_dot(HelixDot {
        index: 3,
        target,
        per: 11,
        remaining: 1000,
    });
    assert!(!send(
        &mut low,
        Command::UseScholarAbility(Ability::ModusVeritas)
    ));
}
