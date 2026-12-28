use super::re796_tests::{engage, send, wait};
use super::re801_tests::{cast_real, expansion_99, learn, with_additional};
use super::*;
use crate::{
    expansion_magic as xm,
    gear_mods::Mod,
    job_kit::{Effect, Mark},
    jobs::Job,
    spellbook::{Scroll, Spell},
};

fn ready(job: Job) -> Authority {
    let mut h = expansion_99(job, 99);
    with_additional(&mut h);
    h
}

#[test]
fn every_new_spell_has_a_scroll_somebody_sells_and_a_place_in_the_catalog() {
    assert_eq!(xm::newest().len(), 38);
    for spell in xm::newest() {
        let item = crate::inventory::Item::decode(xm::row(*spell).scroll).unwrap();
        assert!(Spell::SHARED.contains(spell));
        assert!(
            crate::lsb_shops::sold_in_play(item)
                || crate::lsb_shops::late_scroll_supply(item)
                || crate::quest_log::given_items().contains(&(item as u16))
                || crate::lsb_shops::auction().iter().any(|o| o.item == item),
            "{spell:?} has no seller"
        );
        assert!(xm::resolves_itself(*spell));
    }
}

#[test]
fn a_storm_turns_the_weather_and_klimaform_reads_it() {
    let mut h = ready(Job::Scholar);
    for s in [Scroll::Firestorm, Scroll::Hailstorm, Scroll::Klimaform] {
        learn(&mut h, s);
    }
    cast_real(&mut h, Spell::Firestorm);
    let kit = &h.state.job_kit;
    assert!(kit.active(Effect::Firestorm));
    assert_eq!(
        h.state.weather_now().and_then(crate::zone_weather::element),
        Some(0)
    );
    assert_eq!(h.state.gear(Mod::Str), 2);
    // Fire gains and ice loses by it: ten in a hundred beside the day's.
    let day = h.state.day_element();
    let fire = h.state.day_weather(0).0;
    let plain = crate::magic_hit::day_weather(0, day, None).0;
    assert_eq!(fire, plain + 10);
    let id = 77;
    let before = kit_spells::accuracy(&h.state, id, Spell::Fire as u16);
    cast_real(&mut h, Spell::Klimaform);
    assert_eq!(
        kit_spells::accuracy(&h.state, id, Spell::Fire as u16),
        before + 15
    );
    assert_eq!(
        kit_spells::accuracy(&h.state, id, Spell::Stone as u16),
        before
    );
    // One storm at a time, and a save carries it.
    cast_real(&mut h, Spell::Hailstorm);
    assert!(!h.state.job_kit.active(Effect::Firestorm));
    let kept = h.state.job_kit.encode();
    let back = crate::job_kit::Record::decode(&kept).unwrap();
    assert!(back.active(Effect::Hailstorm));
}

#[test]
fn a_red_mages_new_spells_do_what_they_say() {
    let mut h = ready(Job::RedMage);
    for s in [
        Scroll::Flurry,
        Scroll::HasteII,
        Scroll::Temper,
        Scroll::Distract,
        Scroll::Frazzle,
        Scroll::Addle,
        Scroll::GravityII,
    ] {
        learn(&mut h, s);
    }
    let most = |h: &mut Authority| h.state.magic.mana = h.state.resource_caps().mp;
    for (spell, m, n) in [
        (Spell::Flurry, Mod::Snapshot, 15),
        (Spell::HasteII, Mod::Haste, 30),
        (Spell::Temper, Mod::DoubleAttack, {
            let skill = h.state.magic_skill(crate::magic_skills::Skill::Enhancing);
            if skill >= 360 {
                (i32::from(skill) - 300) / 10
            } else {
                5
            }
        }),
    ] {
        most(&mut h);
        let before = h.state.gear(m);
        cast_real(&mut h, spell);
        assert_eq!(h.state.gear(m), before + n, "{spell:?}");
    }
    engage(&mut h);
    let id = h.state.practice.unwrap().opponent.npc_id();
    let round = h.state.practice.unwrap();
    let s = h.state.as_mut();
    for (spell, mark) in [
        (Spell::Distract, Mark::Distracted),
        (Spell::Frazzle, Mark::Frazzled),
        (Spell::Addle, Mark::Addled),
    ] {
        assert!(!kit_spells::enfeeble(s, spell, round, 0).0, "resisted");
        assert!(kit_spells::enfeeble(s, spell, round, 1).0, "{spell:?}");
        assert!(s.job_kit.mark(id, mark).is_some());
    }
    assert!(kit_spells::accuracy(s, id, Spell::Slow as u16) > 0);
    assert!(kit_spells::enfeeble(s, Spell::GravityII, round, 1).0);
    // The whole cast, whatever the roll says.
    most(&mut h);
    cast_real(&mut h, Spell::Distract);
    assert!(h.state.real_magic.remaining(Spell::Distract) > 0);
}

#[test]
fn enlight_and_endark_light_the_weapon() {
    for (job, scroll, spell) in [
        (Job::Paladin, Scroll::Enlight, Spell::Enlight),
        (Job::DarkKnight, Scroll::Endark, Spell::Endark),
    ] {
        let mut h = ready(job);
        learn(&mut h, scroll);
        cast_real(&mut h, spell);
        let (of, power) = kit_spells::strike(&h.state).unwrap();
        assert_eq!(of, spell);
        assert!(power >= 12);
    }
}

#[test]
fn the_older_expansion_table_still_decodes() {
    // The record of the thirty-nine spells before these joined names the
    // identity `predecessors` keeps last.
    let mut h = ready(Job::WhiteMage);
    learn(&mut h, Scroll::ShellV);
    let now = h.state.real_magic;
    for old in xm::predecessors() {
        let mut b = now.encode_expansion().unwrap();
        b[8..16].copy_from_slice(&old.to_le_bytes());
        let back = crate::real_magic::State::decode_expansion(now.without_expansion(), &b).unwrap();
        assert_eq!(back, now);
        assert_ne!(*old, xm::identity());
    }
}

/// Gain and Boost raise one attribute; the record beside the save keeps the
/// spells the older one has no room for, which stays as it was.
#[test]
fn boost_and_gain_raise_an_attribute_and_are_kept_beside_the_save() {
    for (job, scroll, spell) in [
        (Job::RedMage, Scroll::GainInt, Spell::GainInt),
        (Job::WhiteMage, Scroll::BoostInt, Spell::BoostInt),
    ] {
        let mut h = ready(job);
        let before = h.state.gear(Mod::Int);
        learn(&mut h, scroll);
        cast_real(&mut h, spell);
        let more = h.state.gear(Mod::Int) - before;
        assert!((5..=25).contains(&more), "{spell:?} {more}");
        let real = h.state.real_magic;
        assert!(!real.expansion_used(), "the old record is not needed");
        assert!(real.encode_expansion().unwrap().iter().all(|b| *b == 0));
        let kept = real.expansion_book().more();
        assert_eq!(kept.len(), 1);
        assert!(kept[0].1 > 0, "its recast runs");
        let mut back = crate::real_magic::State::decode_expansion(
            real.without_expansion(),
            &real.encode_expansion().unwrap(),
        )
        .unwrap();
        assert!(!back.knows(h.state.career, spell));
        back.restore_more_spells(&kept).unwrap();
        assert_eq!(back.expansion_book(), real.expansion_book());
        assert!(back.restore_more_spells(&[(Spell::ShellV, 0)]).is_err());
    }
}

#[test]
fn break_holds_its_target_and_absorb_attri_takes_an_enhancement() {
    let mut h = ready(Job::BlackMage);
    engage(&mut h);
    let round = h.state.practice.unwrap();
    let id = round.opponent.npc_id();
    let s = h.state.as_mut();
    assert!(!kit_spells::enfeeble(s, Spell::Break, round, 0).0);
    assert!(kit_spells::enfeeble(s, Spell::Break, round, 1).0);
    assert_eq!(s.job_kit.mark(id, Mark::Petrified).unwrap().left, 30 * 60);
    job_kit_actions::tick(s);
    assert!(s.mixed.control.stunned(&s.battle_group.controls, id));
    let mut h = ready(Job::DarkKnight);
    learn(&mut h, Scroll::AbsorbAttri);
    engage(&mut h);
    cast_real(&mut h, Spell::AbsorbAttri);
    assert!(h.state.real_magic.remaining(Spell::AbsorbAttri) > 0);
}

/// Haste II and Arise take a companion: a living one, and a fallen one.
#[test]
fn a_companion_can_be_the_target_of_haste_ii_and_arise() {
    use crate::party::Member;
    for (job, scroll, spell) in [
        (Job::RedMage, Scroll::HasteII, Spell::HasteII),
        (Job::WhiteMage, Scroll::Arise, Spell::Arise),
    ] {
        let mut h = ready(job);
        learn(&mut h, scroll);
        let m = h.state.career.party().members().next().unwrap_or_else(|| {
            let m = Member::SanDoriaHealer;
            h.state.career.recruit_companion(m).unwrap();
            h.state.career.invite_companion(m).unwrap();
            m
        });
        if !h.state.party_battle.used() {
            h.state.party_battle = crate::party_battle::State::adopt(h.state.career).unwrap();
        }
        h.state.aftercast = Default::default();
        wait(&mut h, 2);
        assert!(h.state.party_battle.actor(m).placed);
        let blocked = |h: &Authority| h.state.friendly_spell_blocker(spell, Some(m));
        if spell == Spell::Arise {
            assert_eq!(blocked(&h), Some("Companion is not defeated"));
            assert!(h.state.friendly_spell_blocker(spell, None).is_some());
            h.state.party_battle.hurt(m, u16::MAX);
        }
        assert_eq!(blocked(&h), None);
        let command = Command::CastFriendly {
            spell,
            member: Some(m),
        };
        assert!(send(&mut h, command));
        wait(&mut h, u64::from(spell.definition().casting_ticks) + 2);
        assert!(h.state.party_battle.actor(m).hp > 0);
        if spell == Spell::HasteII {
            assert!(h.state.real_magic.effects.haste_percent(m as u8) > 0);
        }
    }
}
