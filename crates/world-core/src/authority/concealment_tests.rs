//! What ends Invisible, Sneak, Hide and the like (`concealment_actions`).
use super::{
    aggro_tests::{field, send, step},
    concealment_actions::{self as concealment, Concealed, Shed},
    *,
};
use crate::{
    battle::Kind, item_uses::Event::WoreOff, party::Member, session_rules::Rules, spellbook::Spell,
};

const ORC: u32 = 0x0106_4084;

fn give(h: &mut Authority, actor: u32, spell: Spell) {
    if !h.state.real_magic.additional_enabled() {
        re801_tests::with_additional(h);
    }
    let effects = &mut h.state.real_magic.additional.effects;
    assert!(effects.apply(actor, spell, 1), "{spell:?}");
}
fn up(h: &Authority, actor: u32, spell: Spell) -> bool {
    h.state.real_magic.additional.effects.has(actor, spell)
}
/// The statuses whose wear-off line the log holds.
fn worn(h: &Authority) -> Vec<u16> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            Kind::Item(WoreOff(id)) => Some(id),
            _ => None,
        })
        .collect()
}
/// A player of `level` an orc fights.
fn beset(level: u8) -> Authority {
    let orc = (ORC, "Orcish Fodder", Vec3::new(0., 0., -2.));
    let mut h = field(level, &[orc], Rules::DEFAULT);
    re801_tests::with_additional(&mut h);
    assert!(aggro_actions::admit(&mut h.state, ORC, 0));
    h
}
/// Step until the orc's next swing is through: what it did.
fn swing(h: &mut Authority) -> u16 {
    for _ in 0..60 * 60 {
        h.state.health.hp = h.state.resource_caps().hp;
        h.state.battle = Default::default();
        step(h, 1);
        let blow = h.state.battle.entries().iter().find_map(|e| match e.kind {
            Kind::Hit {
                outgoing: false,
                amount,
                ..
            } => Some(amount),
            _ => None,
        });
        if let Some(amount) = blow {
            return amount;
        }
    }
    panic!("the orc never swung");
}

/// The user's report: an enemy's blow ends Sneak, whether a spell, Spectral
/// Jig or Silent Oil gave it; one that misses does not.
#[test]
fn a_blow_that_lands_ends_sneak_however_it_was_gained_and_a_miss_does_not() {
    const SILENT_OIL: u16 = 4165;
    for source in 0..3 {
        let mut h = beset(5);
        match source {
            0 => give(&mut h, 0, Spell::Sneak),
            1 => {
                let jig = crate::job_kit::Ability::SpectralJig;
                job_kit_actions::apply(&mut h.state, jig).unwrap();
                assert!(up(&h, 0, Spell::Invisible));
            }
            _ => {
                h.state.practice = None;
                assert!(h.state.craft_give(SILENT_OIL, 1));
                let used = Command::Craft(CraftIntent::Use(SILENT_OIL));
                assert!(send(&mut h, used));
                let cast = crate::item_uses::row(SILENT_OIL).unwrap().cast;
                step(&mut h, cast + 1);
                assert_eq!(h.state.craft_held(SILENT_OIL), 0);
                assert!(aggro_actions::admit(&mut h.state, ORC, 0));
            }
        }
        assert!(up(&h, 0, Spell::Sneak), "source {source}");
        while swing(&mut h) == 0 {
            assert!(up(&h, 0, Spell::Sneak), "a miss ended it ({source})");
            assert!(worn(&h).is_empty());
        }
        assert!(!up(&h, 0, Spell::Sneak), "source {source}");
        assert!(!h.state.unseen(0));
        // The line, once for each that was up.
        let expected: &[u16] = if source == 1 { &[69, 71] } else { &[71] };
        assert_eq!(worn(&h), expected, "source {source}");
    }
    // Enough swings to see some miss.
    let mut h = beset(30);
    give(&mut h, 0, Spell::Sneak);
    give(&mut h, 0, Spell::Invisible);
    let (mut hits, mut misses) = (0, 0);
    while hits < 2 || misses < 2 {
        if swing(&mut h) == 0 {
            assert!(up(&h, 0, Spell::Sneak) && h.state.unseen(0));
            misses += 1;
        } else {
            assert!(!up(&h, 0, Spell::Sneak) && !h.state.unseen(0));
            give(&mut h, 0, Spell::Sneak);
            give(&mut h, 0, Spell::Invisible);
            hits += 1;
        }
    }
}

/// Every other way an enemy hurts somebody goes through the same place.
#[test]
fn any_damage_of_an_enemy_ends_them_and_an_ailment_taking_its_toll_does_not() {
    let all = [Spell::Invisible, Spell::Sneak, Spell::Deodorize];
    let mut h = beset(20);
    for spell in all {
        give(&mut h, 0, spell);
        give(&mut h, 1, spell);
    }
    // Nothing came through.
    assert_eq!(hurt_player(&mut h.state, 0), 0);
    assert!(all.iter().all(|s| up(&h, 0, *s)));
    // A spell's, a shot's or a move's damage.
    assert!(hurt_player(&mut h.state, 20) > 0);
    assert!(all.iter().all(|s| !up(&h, 0, *s)));
    // A companion loses its own, and only it.
    assert!(all.iter().all(|s| up(&h, 1, *s)));
    let member = Member::ALL[0];
    give(&mut h, 0, Spell::Sneak);
    assert!(hurt_companion(&mut h.state, member, 5) > 0);
    assert!(all.iter().all(|s| !up(&h, 1, *s)));
    assert!(up(&h, 0, Spell::Sneak));
    // A swing at it: the miss leaves them, the hit does not.
    give(&mut h, 1, Spell::Sneak);
    for (amount, holds) in [(0, true), (9, false)] {
        let tick = concealment::Step::begin(&h.state);
        let event = crate::party_battle::Event::Hurt(member, amount);
        let now = h.state.clock.ticks();
        h.state.battle.push(now, Kind::CompanionAction(event));
        tick.end(&mut h.state);
        assert_eq!(up(&h, 1, Spell::Sneak), holds, "{amount}");
    }
    // What Stoneskin takes whole has landed.
    let career = h.state.career;
    let _ = h.state.party_battle.absorption.adopt(career, true);
    assert!(h.state.party_battle.absorption.apply(0, 100, 600));
    let tick = concealment::Step::begin(&h.state);
    assert_eq!(hurt_player(&mut h.state, 10), 0);
    tick.end(&mut h.state);
    assert!(!up(&h, 0, Spell::Sneak));
    // Poison works on without giving anybody away.
    let mut h = field(20, &[], Rules::DEFAULT);
    let career = h.state.career;
    let _ = h.state.afflictions.adopt(career, true);
    give(&mut h, 0, Spell::Sneak);
    give(&mut h, 0, Spell::Invisible);
    let poison = crate::friendly_afflictions::Effect::Poison;
    assert!(h.state.apply_affliction(0, poison, 1800));
    let hp = h.state.health.hp;
    step(&mut h, 900);
    assert!(h.state.health.hp < hp);
    assert!(up(&h, 0, Spell::Sneak) && up(&h, 0, Spell::Invisible));
}

#[test]
fn what_is_done_ends_what_it_gives_away() {
    let of = concealment::of_command;
    use crate::job_kit::Ability as Kit;
    // Spoken to, opened, traded with: Invisible alone.
    assert_eq!(of(&Command::Interact), Some(Shed::Invisible));
    // The cast's beginning shows the caster; Sneak goes on.
    for spell in [Spell::Cure, Spell::Fire, Spell::Sneak] {
        assert_eq!(of(&Command::CastReal(spell)), Some(Shed::Unseen));
    }
    // A blow of one's own ends all.
    assert_eq!(of(&Command::HeavySwing), Some(Shed::Detectable));
    // An ability on oneself and one aimed at an enemy.
    assert_eq!(of(&Command::JobKit(Kit::SpectralJig)), Some(Shed::Unseen));
    assert_eq!(
        of(&Command::JobKit(Kit::StutterStep)),
        Some(Shed::Detectable)
    );
    // Looking around and walking are nobody's business.
    for idle in [
        Command::SelectTarget(Some(ORC)),
        Command::Input {
            movement: Vec2::Y,
            yaw: 0.,
        },
    ] {
        assert_eq!(of(&idle), None, "{idle:?}");
    }
}

/// Invisible is gone as the cast begins, by the whole way a request goes;
/// Sneak is not.
#[test]
fn beginning_a_cast_ends_invisible_and_leaves_sneak() {
    let mut h = re801_tests::expansion_99(crate::jobs::Job::RuneFencer, 99);
    re801_tests::with_additional(&mut h);
    re801_tests::learn(&mut h, crate::spellbook::Scroll::ShellV);
    give(&mut h, 0, Spell::Invisible);
    give(&mut h, 0, Spell::Sneak);
    assert!(h.state.unseen(0));
    let begun = Command::CastReal(Spell::ShellV);
    assert!(super::aggro_tests::send(&mut h, begun));
    assert!(h.state.real_magic.cast().is_some());
    assert!(!h.state.unseen(0));
    assert!(up(&h, 0, Spell::Sneak));
    assert_eq!(worn(&h), [69]);
}

#[test]
fn an_interaction_ends_invisible_and_what_a_command_gave_stays() {
    let mut h = field(30, &[], Rules::DEFAULT);
    give(&mut h, 0, Spell::Invisible);
    give(&mut h, 0, Spell::Sneak);
    let before = concealment::before(&h.state);
    concealment::commanded(&mut h.state, &Command::Interact, before);
    assert!(!h.state.unseen(0) && up(&h, 0, Spell::Sneak));
    // Spectral Jig gives both anew: used again, it does not end its own.
    let jig = crate::job_kit::Ability::SpectralJig;
    let before = concealment::before(&h.state);
    job_kit_actions::apply(&mut h.state, jig).unwrap();
    concealment::commanded(&mut h.state, &Command::JobKit(jig), before);
    assert!(h.state.unseen(0) && up(&h, 0, Spell::Sneak));
    // The lines: none after a fall, and none in another area.
    let up_now = Concealed::of(&h.state);
    concealment::shed(&mut h.state, Shed::Detectable);
    let scene = concealment::scene(&h.state);
    concealment::announce(&mut h.state, up_now, None);
    let hp = std::mem::take(&mut h.state.health.hp);
    concealment::announce(&mut h.state, up_now, scene);
    assert!(worn(&h).is_empty());
    h.state.health.hp = hp;
    concealment::announce(&mut h.state, up_now, scene);
    assert_eq!(worn(&h), [69, 71]);
}
