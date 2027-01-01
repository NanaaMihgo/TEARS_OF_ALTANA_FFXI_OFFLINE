//! Utsusemi and elemental ninjutsu consumers on an actual engaged encounter.
//! Analytical fixture; Ninja stays gated.
use super::*;
use crate::ninja_shadows::Tier;

const ENEMY: u32 = 0x0107c006;
fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}
fn engaged() -> Authority {
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    // Policy is normally configured before creation; this analytical fixture
    // enables it on the restored state.
    h.state.ninja_available = true;
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    h
}
fn absorbed(h: &Authority) -> Vec<u8> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::UtsusemiAbsorbed { remaining } => Some(remaining),
            _ => None,
        })
        .collect()
}

#[test]
fn utsusemi_shadows_absorb_actual_enemy_melee_then_hits_land_again() {
    let mut h = engaged();
    assert!(ninja_actions::release_utsusemi(&mut h.state, Tier::Ni).unwrap());
    assert!(!ninja_actions::release_utsusemi(&mut h.state, Tier::Ichi).unwrap());
    let hp = h.state.health.hp;
    let mut frames = 0;
    while absorbed(&h).len() < 3 && frames < 60000 {
        h.advance(1. / 60.).unwrap();
        frames += 1;
    }
    assert_eq!(absorbed(&h), vec![2, 1, 0]);
    assert_eq!(h.state.ninja_shadows.shadows(), 0);
    assert!(!h.state.ninja_shadows.used());
    // Dodged strikes keep their shadow; landed ones are absorbed, so HP is
    // unchanged through three absorbed hits.
    assert_eq!(h.state.health.hp, hp);
    // Afterwards the enemy's melee lands normally.
    for _ in 0..60000 {
        h.advance(1. / 60.).unwrap();
        if h.state.health.hp < hp {
            break;
        }
    }
    assert!(h.state.health.hp < hp);
}

#[test]
fn utsusemi_image_saves_restores_and_requires_its_policy() {
    let mut h = engaged();
    assert!(ninja_actions::release_utsusemi(&mut h.state, Tier::Ichi).unwrap());
    h.advance(1. / 60.).unwrap();
    let cp = h.checkpoint();
    assert!(cp.ninja_shadows.used());
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.ninja_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    let mut refuse = bard_actions::tests::hostile_fixture(75, true, true, true);
    let untouched = refuse.checkpoint();
    assert!(refuse
        .restore(cp)
        .unwrap_err()
        .contains("Utsusemi requires the Ninja policy"));
    assert_eq!(refuse.checkpoint(), untouched);
    // The policy is refused without its consumer setting.
    let mut off = engaged();
    off.state.ninja_available = false;
    assert!(ninja_actions::release_utsusemi(&mut off.state, Tier::Ni).is_err());
}

#[test]
fn utsusemi_ko_ends_the_image() {
    let mut h = engaged();
    assert!(ninja_actions::release_utsusemi(&mut h.state, Tier::Ni).unwrap());
    h.state.health.hp = 0;
    ninja_actions::tick(&mut h.state).unwrap();
    assert!(!h.state.ninja_shadows.used());
}

/// An analytical Ninja main career (job change, not admission), then engaged.
fn ninja(level: u8) -> Authority {
    let mut h = ninja_idle(level);
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    h
}
fn ninja_idle(level: u8) -> Authority {
    let base = bard_actions::tests::hostile_fixture(75, true, true, true);
    let mut cp = base.checkpoint();
    let mut career = cp.career;
    assert!(career
        .change_main(
            crate::jobs::Job::Ninja,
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
    for tool in [
        crate::inventory::Item::Shihei,
        crate::inventory::Item::Uchitake,
        crate::inventory::Item::MizuDeppo,
        crate::inventory::Item::Kaginawa,
        crate::inventory::Item::SairuiRan,
    ] {
        assert!(cp.inventory.add(tool, 30));
    }
    // Analytical knowledge for the rows these tests cast (learning is proven
    // separately through the scroll command).
    for native in [338, 339, 320, 335, 344, 348] {
        cp.ninja_runtime.learn(native).unwrap();
    }
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.ninja_available = true;
    h.restore(cp).unwrap();
    h
}
fn released(h: &Authority) -> Vec<(u16, bool)> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::NinjutsuReleased { native, applied } => Some((native, applied)),
            _ => None,
        })
        .collect()
}

#[test]
fn ninjutsu_command_casts_utsusemi_ni_into_shadows_with_paid_recast() {
    let mut h = ninja(40);
    assert!(send(
        &mut h,
        Command::CastNinjutsu(crate::ninja_shadows::NI)
    ));
    let p = h.state.ninja_runtime.pending().unwrap();
    assert_eq!(
        h.state.ninja_runtime.recast(crate::ninja_shadows::NI),
        p.quote.recast
    );
    // Busy: a second cast is refused without payment.
    assert!(!send(
        &mut h,
        Command::CastNinjutsu(crate::ninja_shadows::ICHI)
    ));
    for _ in 0..p.remaining {
        h.advance(1. / 60.).unwrap();
    }
    assert_eq!(released(&h), vec![(crate::ninja_shadows::NI, true)]);
    assert_eq!(h.state.ninja_shadows.shadows(), 3);
    // Mid-recast state restores exactly through the checkpoint.
    let cp = h.checkpoint();
    assert!(cp.ninja_runtime.used());
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.ninja_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    // Ichi over remaining shadows releases with no effect, its recast kept.
    assert!(send(
        &mut h,
        Command::CastNinjutsu(crate::ninja_shadows::ICHI)
    ));
    for _ in 0..240 {
        h.advance(1. / 60.).unwrap();
    }
    assert_eq!(
        released(&h).last(),
        Some(&(crate::ninja_shadows::ICHI, false))
    );
    assert!(h.state.ninja_runtime.recast(crate::ninja_shadows::ICHI) > 0);
}

#[test]
fn ninjutsu_command_refuses_gates_and_interrupts_without_refund() {
    // Below level, without the tool, or the wrong job: no payment.
    let mut low = ninja(20);
    assert!(!send(
        &mut low,
        Command::CastNinjutsu(crate::ninja_shadows::NI)
    ));
    assert!(
        !send(&mut low, Command::CastNinjutsu(353)),
        "no Shinobi-Tabi carried"
    );
    assert_eq!(low.state.ninja_runtime, known(&low), "unpaid");
    let mut bard = engaged();
    assert!(!send(
        &mut bard,
        Command::CastNinjutsu(crate::ninja_shadows::ICHI)
    ));
    // Interruption by KO returns the recast.
    let mut h = ninja(40);
    assert!(send(
        &mut h,
        Command::CastNinjutsu(crate::ninja_shadows::ICHI)
    ));
    h.state.health.hp = 0;
    ninja_actions::tick(&mut h.state).unwrap();
    assert!(h.state.ninja_runtime.pending().is_none());
    assert_eq!(h.state.ninja_runtime.recast(crate::ninja_shadows::ICHI), 0);
    assert!(released(&h).is_empty());
}

fn damage(h: &Authority) -> Vec<(u16, u16, u8)> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::NinjutsuDamage {
                native,
                amount,
                divisor,
                ..
            } => Some((native, amount, divisor)),
            _ => None,
        })
        .collect()
}
fn cast_and_wait(h: &mut Authority, native: u16) {
    assert!(send(h, Command::CastNinjutsu(native)));
    let p = h.state.ninja_runtime.pending().unwrap();
    for _ in 0..p.remaining {
        h.advance(1. / 60.).unwrap();
    }
    assert!(h.state.ninja_runtime.pending().is_none());
}

#[test]
fn katon_deals_actual_damage_and_its_water_rider_aids_suiton() {
    let mut h = ninja(40);
    // Find a Katon that lands (the shared draw may fully resist).
    let mut landed = None;
    for _ in 0..8 {
        let before = h.state.practice.unwrap().enemy_hp;
        h.state.ninja_runtime = known(&h);
        cast_and_wait(&mut h, 320);
        let (native, amount, divisor) = *damage(&h).last().unwrap();
        assert_eq!(native, 320);
        if divisor > 0 {
            landed = Some((before, amount, divisor));
            break;
        }
        assert_eq!(amount, 0);
    }
    let (before, amount, divisor) = landed.expect("a Katon lands");
    assert!(amount > 0 && amount <= 40 / u16::from(divisor));
    let hp = h.state.practice.unwrap().enemy_hp;
    assert!(hp < before, "actual enemy HP debit");
    let rider = h.state.ninja_runtime.rider().unwrap();
    assert_eq!((rider.target, rider.element, rider.bonus), (ENEMY, 5, 5));
    // The rider persists through the checkpoint and is validated.
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.ninja_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    let mut stale = cp.clone();
    stale.practice = None;
    let mut refuse = bard_actions::tests::hostile_fixture(75, true, true, true);
    refuse.state.ninja_available = true;
    assert!(refuse
        .restore(stale)
        .unwrap_err()
        .contains("rider lacks its engaged target"));
    // Suiton (water) resolves with the rider's bonus in its threshold.
    cast_and_wait(&mut h, 335);
    assert_eq!(damage(&h).last().unwrap().0, 335);
    // A lethal landed ninjutsu wins the encounter and ends the rider.
    let mut won = false;
    for _ in 0..8 {
        if let Some(r) = h.state.practice.as_mut() {
            r.enemy_hp = 1;
        }
        h.state.ninja_runtime = known(&h);
        cast_and_wait(&mut h, 320);
        if damage(&h).last().unwrap().2 > 0 {
            won = true;
            break;
        }
    }
    assert!(won);
    assert_eq!(
        h.state.practice.map(|r| r.outcome),
        Some(crate::practice::Outcome::Won)
    );
    assert!(h.state.ninja_runtime.rider().is_none());
}

#[test]
fn elemental_ninjutsu_needs_a_target_and_spends_on_an_invalid_release() {
    let mut h = ninja_idle(40);
    assert!(
        !send(&mut h, Command::CastNinjutsu(320)),
        "no engaged target"
    );
    assert_eq!(h.state.ninja_runtime, known(&h), "unpaid");
    // In range at cast, out of range at release: no damage, recast stays paid.
    let mut h = ninja(40);
    assert!(send(&mut h, Command::CastNinjutsu(320)));
    for _ in 0..239 {
        h.advance(1. / 60.).unwrap();
    }
    // Out of reach at release (analytical displacement).
    h.state.player.position.x += 100.;
    h.advance(1. / 60.).unwrap();
    assert!(damage(&h).is_empty());
    assert_eq!(released(&h), vec![(320, false)]);
    assert!(h.state.ninja_runtime.recast(320) > 0);
}

fn enfeebled(h: &Authority) -> Vec<(u16, bool, u8)> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::NinjutsuEnfeeble {
                native,
                applied,
                divisor,
                ..
            } => Some((native, applied, divisor)),
            _ => None,
        })
        .collect()
}
fn control(h: &Authority) -> [crate::control_magic::Buff; crate::control_magic::KINDS] {
    h.state
        .mixed
        .control
        .buffs(&h.state.battle_group.controls, ENEMY)
}

#[test]
fn enfeebling_ninjutsu_lands_in_the_shared_control_store_and_restores() {
    let mut h = ninja(50);
    // Hojo: Ichi (Slow) until it lands; Ichi lasts at most half of Slow.
    let mut landed = false;
    for _ in 0..8 {
        h.state.ninja_runtime = known(&h);
        cast_and_wait(&mut h, 344);
        let (native, applied, divisor) = *enfeebled(&h).last().unwrap();
        assert_eq!(native, 344);
        if divisor > 0 {
            assert!(applied);
            landed = true;
            break;
        }
        assert!(!applied);
    }
    assert!(landed);
    let slow = control(&h)
        .into_iter()
        .find(|b| b.spell == Some(crate::spellbook::Spell::Slow))
        .expect("Slow in the shared store");
    assert!(slow.remaining <= crate::control_magic::duration(crate::spellbook::Spell::Slow) / 2);
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.ninja_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    // Kurayami: Ni (Blind) shares the store with enfeebling magic.
    for _ in 0..8 {
        h.state.ninja_runtime = known(&h);
        cast_and_wait(&mut h, 348);
        if enfeebled(&h).last().unwrap().2 > 0 {
            break;
        }
    }
    assert!(control(&h)
        .iter()
        .any(|b| b.spell == Some(crate::spellbook::Spell::Blind)));
    // Without an engaged target the cast is refused unpaid.
    let mut idle = ninja_idle(40);
    assert!(!send(&mut idle, Command::CastNinjutsu(344)));
    assert_eq!(idle.state.ninja_runtime, known(&idle), "unpaid");
}

#[test]
fn ninjutsu_consumes_one_family_tool_at_payment_without_refund() {
    use crate::inventory::Item;
    let mut h = ninja(40);
    let shihei = h.state.inventory.count(Item::Shihei);
    assert!(send(
        &mut h,
        Command::CastNinjutsu(crate::ninja_shadows::ICHI)
    ));
    assert_eq!(h.state.inventory.count(Item::Shihei), shihei - 1);
    // Interruption keeps the tool spent.
    h.state.health.hp = 0;
    ninja_actions::tick(&mut h.state).unwrap();
    assert_eq!(h.state.inventory.count(Item::Shihei), shihei - 1);
    // Without its family tool a cast is refused unpaid.
    let mut bare = ninja(40);
    let all = bare.state.inventory.count(Item::Uchitake);
    assert!(bare.state.inventory.remove(Item::Uchitake, all));
    assert!(!send(&mut bare, Command::CastNinjutsu(320)));
    assert_eq!(bare.state.ninja_runtime, known(&bare), "unpaid");
    assert_eq!(bare.state.inventory.count(Item::Shihei), shihei);
    // Tools round-trip through the inventory codec as typed items.
    let cp = bare.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.ninja_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
}

#[test]
fn dual_wield_pairs_two_knives_into_a_two_hand_round_that_restores() {
    use crate::{inventory::Item, loadout::Slot};
    let base = ninja_idle(40);
    let mut cp = base.checkpoint();
    assert!(cp.inventory.add(Item::BronzeKnife, 1));
    assert!(cp.inventory.add(Item::OnionDagger, 1));
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.ninja_available = true;
    h.restore(cp).unwrap();
    assert!(h.state.inventory.loadout.enabled());
    assert!(send(&mut h, Command::EquipWeapon(Some(Item::BronzeKnife))));
    assert_eq!(h.state.weapon_hands(), 1, "one knife swings one hand");
    assert!(send(
        &mut h,
        Command::EquipSlot {
            slot: Slot::Sub,
            item: Some(Item::OnionDagger),
        }
    ));
    assert_eq!(h.state.weapon_hands(), 2);
    // Dual Wield II at 40: (195 + 193) * 85% = 329 ticks.
    assert_eq!(
        crate::dual_wield::cycle(h.state.career, h.state.inventory),
        Some(329)
    );
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    assert!(send(&mut h, Command::Engage));
    let mut paired = false;
    for _ in 0..600 {
        h.advance(1. / 60.).unwrap();
        if let Some(r) = h.state.practice.filter(|r| r.player_swing.is_some()) {
            assert_eq!((r.hands(), r.cycle_ticks), (2, 329));
            paired = true;
            break;
        }
    }
    assert!(paired, "the round swings both hands");
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.ninja_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    // A non-Ninja career cannot hold a Sub weapon.
    let mut warrior = engaged();
    assert!(warrior.state.inventory.add(Item::OnionDagger, 1));
    assert!(!send(
        &mut warrior,
        Command::EquipSlot {
            slot: Slot::Sub,
            item: Some(Item::OnionDagger),
        }
    ));
}

/// A fresh runtime keeping only the fixture's learned rows.
fn known(h: &Authority) -> crate::ninja_runtime::Runtime {
    let mut rt = crate::ninja_runtime::Runtime::default();
    for n in crate::ninja_catalog::NINJUTSU {
        if h.state.ninja_runtime.knows(n.native) {
            rt.learn(n.native).unwrap();
        }
    }
    rt
}

/// Tonko hides the ninja as Invisible does and Monomi as Sneak does; each
/// takes its own tool and recast, and a blow that lands ends them.
#[test]
fn tonko_and_monomi_hide_the_ninja() {
    use crate::spellbook::Spell;
    for (native, spell, recast) in [
        (353, Spell::Invisible, 30),
        (354, Spell::Invisible, 45),
        (318, Spell::Sneak, 30),
    ] {
        let row = crate::ninja_catalog::by_native(native).unwrap();
        let tool = row.family.tool_item();
        let mut h = ninja_idle(40);
        h.state.ninja_runtime = Default::default();
        h.state.ninja_runtime.learn(native).unwrap();
        assert!(h.state.inventory.add(tool, 2));
        assert!(!send(&mut h, Command::CastNinjutsu(native)), "no record");
        re801_tests::with_additional(&mut h);
        h.state.party_battle.adopt_additional().unwrap();
        assert!(h.state.inventory.remove(tool, 2));
        assert!(!send(&mut h, Command::CastNinjutsu(native)), "no tool");
        assert!(h.state.inventory.add(tool, 2));
        assert_eq!(h.state.concealed_by(spell), 0);
        assert!(send(&mut h, Command::CastNinjutsu(native)));
        assert_eq!(h.state.inventory.count(tool), 1);
        assert_eq!(h.state.other_magic().unwrap().spell, native);
        for _ in 0..91 {
            h.advance(1. / 60.).unwrap();
        }
        assert_eq!(released(&h).last(), Some(&(native, true)));
        let left = h.state.concealed_by(spell);
        let full = crate::complete_magic::duration(spell);
        assert!(left > full - 60 && left <= full, "{left}");
        assert!(h.state.ninja_runtime.recast(native) > (recast - 3) * 60);
        assert!(h.state.ninja_runtime.recast(native) <= recast * 60);
        // It is kept in a save.
        let saved = h.checkpoint();
        h.restore(saved.clone()).unwrap();
        assert_eq!(h.checkpoint(), saved);
        assert_eq!(h.state.concealed_by(spell), left);
    }
}

/// The user's Ninja could cast only once a fight was running: hostile
/// ninjutsu begins one with the selected enemy, as every other spell does.
#[test]
fn hostile_ninjutsu_begins_the_fight() {
    let mut h = ninja_idle(40);
    h.state.ninja_runtime = Default::default();
    h.state.ninja_runtime.learn(321).unwrap();
    assert!(h
        .state
        .inventory
        .add(crate::ninja_catalog::Family::Katon.tool_item(), 2));
    let why = |h: &Authority| {
        h.state
            .ninja_menu_blocker(Command::CastNinjutsu(321), false)
    };
    assert_eq!(h.state.combat_target(), None);
    assert!(why(&h).is_some(), "nobody selected");
    assert!(!send(&mut h, Command::CastNinjutsu(321)));
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    assert_eq!(why(&h), None);
    assert!(send(&mut h, Command::CastNinjutsu(321)));
    assert_eq!(h.state.combat_target(), Some(ENEMY));
    assert_eq!(h.state.auto_attack, None, "no blow with it");
    let shown = h.state.other_magic().unwrap();
    assert_eq!(shown.target, crate::pets::Target::Enemy(ENEMY));
    for _ in 0..91 {
        h.advance(1. / 60.).unwrap();
    }
    assert!(h.state.battle.entries().iter().any(|e| matches!(
        e.kind,
        crate::battle::Kind::NinjutsuDamage { native: 321, .. }
    )));
}

/// What the item list uses has a reason of its own kind when it cannot be
/// used: only what goes into the weapon slot is refused as no weapon.
#[test]
fn only_a_weapon_is_refused_as_no_weapon() {
    use crate::inventory::Item;
    let base = ninja_idle(40);
    let mut seen = 0;
    for item in (0..=u16::MAX).filter_map(|id| Item::decode(u32::from(id)).ok()) {
        let Some(command) = item_use_command(item) else {
            continue;
        };
        if matches!(command, Command::EquipWeapon(_) | Command::EquipSlot { .. }) {
            continue;
        }
        let mut state = base.state.clone();
        state.inventory = Default::default();
        if !state.inventory.add(item, 1) {
            continue;
        }
        seen += 1;
        assert_ne!(
            state.item_use_blocker(item),
            Some("Not a weapon"),
            "{}",
            item.label()
        );
    }
    assert!(seen > 300, "{seen}");
}

#[test]
fn ninjutsu_scrolls_teach_once_and_gate_casting() {
    use crate::inventory::Item;
    let base = ninja_idle(40);
    let mut cp = base.checkpoint();
    assert!(cp.inventory.add(Item::KatonNiScroll, 1));
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.ninja_available = true;
    h.restore(cp).unwrap();
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    assert!(send(&mut h, Command::Engage));
    assert!(!send(&mut h, Command::CastNinjutsu(321)), "unlearned");
    assert_eq!(
        item_use_command(Item::KatonNiScroll),
        Some(Command::LearnNinjutsu(321))
    );
    // The item list offers it too.
    assert_eq!(h.state.item_use_blocker(Item::KatonNiScroll), None);
    assert!(send(&mut h, Command::LearnNinjutsu(321)));
    assert!(h.state.ninja_runtime.knows(321));
    assert_eq!(h.state.inventory.count(Item::KatonNiScroll), 0);
    assert!(
        !send(&mut h, Command::LearnNinjutsu(321)),
        "no second scroll"
    );
    assert!(send(&mut h, Command::CastNinjutsu(321)));
    // The presentation shows that very spell, on its target.
    let shown = h.state.other_magic().unwrap();
    assert_eq!(shown.spell, 321);
    assert_eq!(shown.target, crate::pets::Target::Enemy(ENEMY));
    assert!(shown.left > 0);
    // Knowledge restores exactly.
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.ninja_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    // Below level, or a row without a retained scroll, cannot be learned.
    let mut low = ninja_idle(20);
    let mut cp = low.checkpoint();
    assert!(cp.inventory.add(Item::KatonNiScroll, 1));
    low.restore(cp).unwrap();
    assert_eq!(
        low.state.item_use_blocker(Item::KatonNiScroll),
        Some("Current job/level cannot learn")
    );
    assert!(!send(&mut low, Command::LearnNinjutsu(321)));
    assert_eq!(low.state.inventory.count(Item::KatonNiScroll), 1);
    let mut bytes = Request {
        sequence: 1,
        command: Command::LearnNinjutsu(321),
    }
    .encode()
    .unwrap();
    bytes[20..22].copy_from_slice(&342u16.to_le_bytes());
    assert!(Request::decode(&bytes).is_err(), "Jubaku: Ni has no scroll");
}

/// The Ninja fixture standing by the authored supplier: a synthetic Southern
/// San d'Oria binding carrying Valeriano (analytical; no scene travel).
pub(super) fn at_supplier(level: u8) -> Authority {
    use crate::area::{Actor, Binding, Definition, Role};
    let mut h = ninja_idle(level);
    let area = h.state.area.as_ref().unwrap();
    let binding = Binding {
        scene: crate::campaign::SOUTHERN_SAN_DORIA,
        area_ordinal: crate::bard_items::SUPPLIER_AREA,
        ..area.binding()
    };
    let actors = vec![
        Actor {
            id: crate::bard_items::SUPPLIER,
            source_row: 128,
            name: "Valeriano".into(),
            home: Vec3::new(1., 0., 0.),
            radius: 0.3,
            height: 1.8,
            role: Role::Interactable,
        },
        Actor {
            id: 0x010e6061,
            source_row: 1,
            name: "Endracion".into(),
            home: Vec3::new(0., 0., 2.),
            radius: 0.3,
            height: 1.8,
            role: Role::Interactable,
        },
    ];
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
    h.state.wallet = h.state.wallet.prepare();
    assert!(h.state.wallet.credit(5000));
    h
}

#[test]
fn valeriano_supplies_ninja_scrolls_and_tool_sets_for_gil() {
    use crate::inventory::Item;
    let mut h = at_supplier(40);
    assert_eq!(h.state.ninja_supply_blocker(Item::HyotonIchiScroll), None);
    assert!(send(&mut h, Command::BuyNinjaItem(Item::HyotonIchiScroll)));
    assert_eq!(h.state.wallet.gil(), 5000 - 1000);
    assert_eq!(h.state.inventory.count(Item::HyotonIchiScroll), 1);
    assert!(
        !send(&mut h, Command::BuyNinjaItem(Item::HyotonIchiScroll)),
        "already carried"
    );
    assert!(send(&mut h, Command::LearnNinjutsu(323)));
    assert!(
        !send(&mut h, Command::BuyNinjaItem(Item::HyotonIchiScroll)),
        "already learned"
    );
    let tsurara = h.state.inventory.count(Item::Tsurara);
    assert!(send(&mut h, Command::BuyNinjaItem(Item::Tsurara)));
    assert_eq!(h.state.inventory.count(Item::Tsurara), tsurara + 12);
    assert_eq!(h.state.wallet.gil(), 4000 - 360);
    // Out of reach, without gil, without the policy, or not stock: refused.
    let mut far = at_supplier(40);
    far.state.player.position = Vec3::new(30., 0., 0.);
    assert!(!send(&mut far, Command::BuyNinjaItem(Item::Tsurara)));
    let mut poor = at_supplier(40);
    assert!(poor.state.wallet.debit(poor.state.wallet.gil()));
    assert!(!send(&mut poor, Command::BuyNinjaItem(Item::Tsurara)));
    let mut off = at_supplier(40);
    off.state.ninja_available = false;
    assert!(!send(&mut off, Command::BuyNinjaItem(Item::Tsurara)));
    let mut bytes = Request {
        sequence: 1,
        command: Command::BuyNinjaItem(Item::Tsurara),
    }
    .encode()
    .unwrap();
    bytes[20..24].copy_from_slice(&(Item::EchoDrops as u32).to_le_bytes());
    assert!(Request::decode(&bytes).is_err());
}

fn mijin(h: &Authority) -> Vec<u16> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::MijinGakure { amount, .. } => Some(amount),
            _ => None,
        })
        .collect()
}

#[test]
fn mijin_gakure_trades_current_hp_for_actual_damage_and_pays_the_shared_special() {
    let mut h = ninja(40);
    let hp = h.state.health.hp;
    let enemy = h.state.practice.unwrap().enemy_hp;
    assert!(enemy > hp, "fixture survives the blast");
    assert!(send(&mut h, Command::UseMijinGakure));
    assert_eq!(mijin(&h), vec![hp]);
    assert_eq!(h.state.practice.unwrap().enemy_hp, enemy - hp);
    assert_eq!(h.state.health.hp, 0, "the caster is knocked out");
    assert_eq!(
        h.state.shared_special_recast(),
        crate::ninja_runtime::MIJIN_RECAST
    );
    // The next frame settles the KO through the ordinary loss path.
    h.advance(1. / 60.).unwrap();
    assert_eq!(
        h.state.practice.map(|r| r.outcome),
        Some(crate::practice::Outcome::Lost)
    );
    let cp = h.checkpoint();
    assert_eq!(
        cp.ninja_runtime.mijin_recast(),
        crate::ninja_runtime::MIJIN_RECAST - 1
    );
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.ninja_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    // A lethal blast wins the encounter.
    let mut h = ninja(40);
    if let Some(r) = h.state.practice.as_mut() {
        r.enemy_hp = 1;
    }
    assert!(send(&mut h, Command::UseMijinGakure));
    assert_eq!(mijin(&h), vec![1]);
    assert_eq!(
        h.state.practice.map(|r| r.outcome),
        Some(crate::practice::Outcome::Won)
    );
    // Not without an engaged target, the policy, or while another special
    // recasts; a refusal pays nothing.
    let mut idle = ninja_idle(40);
    assert!(!send(&mut idle, Command::UseMijinGakure));
    let mut off = ninja(40);
    off.state.ninja_available = false;
    assert!(!send(&mut off, Command::UseMijinGakure));
    let mut busy = ninja(40);
    busy.state.ninja_runtime.pay_mijin();
    let hp = busy.state.health.hp;
    assert!(!send(&mut busy, Command::UseMijinGakure));
    assert_eq!(busy.state.health.hp, hp);
}

#[test]
fn yonin_and_innin_change_the_shared_fighter_share_a_recast_and_end_at_ko() {
    use crate::ninja_runtime::Stance;
    let mut h = ninja(40);
    let base = crate::physical::player(&h.state);
    assert!(send(&mut h, Command::UseNinjaStance(Stance::Yonin)));
    let yonin = crate::physical::player(&h.state);
    assert_eq!(yonin.evasion, base.evasion + 20);
    assert_eq!(yonin.critical_bonus, base.critical_bonus);
    assert!(
        !send(&mut h, Command::UseNinjaStance(Stance::Innin)),
        "shared recast"
    );
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.ninja_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    h.state.health.hp = 0;
    ninja_actions::tick(&mut h.state).unwrap();
    assert_eq!(h.state.ninja_runtime.stance(), None);
    assert!(h.state.ninja_runtime.stance_recast() > 0, "recast kept");

    let mut h = ninja(40);
    assert!(send(&mut h, Command::UseNinjaStance(Stance::Innin)));
    let innin = crate::physical::player(&h.state);
    assert_eq!(innin.evasion, base.evasion.saturating_sub(10));
    assert_eq!(innin.critical_bonus, base.critical_bonus + 10);
    // Below level 40 or without the policy: refused, nothing paid.
    let mut low = ninja(39);
    assert!(!send(&mut low, Command::UseNinjaStance(Stance::Yonin)));
    assert_eq!(low.state.ninja_runtime.stance_recast(), 0);
    let mut off = ninja(40);
    off.state.ninja_available = false;
    assert!(!send(&mut off, Command::UseNinjaStance(Stance::Yonin)));
}

#[test]
fn ninja_command_intents_round_trip_through_the_wire_codec() {
    use crate::artifact_chains::Piece;
    use crate::ninja_runtime::Stance;
    for command in [
        Command::CastNinjutsu(320),
        Command::LearnNinjutsu(321),
        Command::BuyNinjaItem(crate::inventory::Item::Shihei),
        Command::UseMijinGakure,
        Command::UseNinjaStance(Stance::Yonin),
        Command::UseNinjaStance(Stance::Innin),
        Command::ClaimNinjaArtifact(Piece::Head),
    ] {
        let request = Request {
            sequence: 7,
            command,
        };
        let bytes = request.encode().unwrap();
        assert_eq!(Request::decode(&bytes).unwrap(), request, "{command:?}");
        for at in 24..32 {
            let mut bad = bytes;
            bad[at] = 1;
            assert!(
                Request::decode(&bad).is_err(),
                "{command:?} reserved byte {at}"
            );
        }
    }
}

#[test]
fn ninja_artifacts_need_their_route_and_level_and_never_duplicate() {
    use crate::artifact_chains::Piece;
    // Level 40: below every piece; the hostile fixture is no artifact area.
    let h = ninja(40);
    assert!(h.state.ninja_artifact_blocker(Piece::Weapon).is_some());
    let mut h = ninja(40);
    assert!(!send(&mut h, Command::ClaimNinjaArtifact(Piece::Feet)));
    // Without the policy nothing is previewed as claimable.
    let mut off = ninja(40);
    off.state.ninja_available = false;
    assert_eq!(
        off.state.ninja_artifact_blocker(Piece::Feet),
        Some("This catalog lacks the Ninja policy")
    );
    // A claimed piece persists and refuses a second claim.
    let mut rt = h.state.ninja_runtime;
    assert!(rt.claim_artifact(Piece::Feet));
    h.state.ninja_runtime = rt;
    assert_eq!(
        h.state.ninja_artifact_blocker(Piece::Feet),
        Some("This Ninja artifact is already earned")
    );
}

#[test]
fn a_level_75_ninja_earns_yoshimitsu_at_the_authored_quest_placement_once() {
    use crate::{artifact_chains::Piece, inventory::Item};
    let mut h = at_supplier(75);
    assert_eq!(h.state.ninja_artifact_blocker(Piece::Weapon), None);
    assert!(send(&mut h, Command::ClaimNinjaArtifact(Piece::Weapon)));
    assert_eq!(h.state.inventory.count(Item::Yoshimitsu), 1);
    assert!(h.state.ninja_runtime.artifact_claimed(Piece::Weapon));
    assert!(!send(&mut h, Command::ClaimNinjaArtifact(Piece::Weapon)));
    assert_eq!(h.state.inventory.count(Item::Yoshimitsu), 1);
    // The katana equips for the Ninja main and reaches the Katana skill.
    assert!(send(&mut h, Command::EquipWeapon(Some(Item::Yoshimitsu))));
    assert_eq!(
        crate::melee_skills::weapon(h.state.inventory),
        crate::melee_skills::Skill::Katana
    );
    let cp = h.checkpoint();
    let mut cold = at_supplier(75);
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    // Level 74 is below the weapon's native level.
    let low = at_supplier(74);
    assert_eq!(
        low.state.ninja_artifact_blocker(Piece::Weapon),
        Some("Main job level is below this Ninja artifact")
    );
}

#[test]
fn ninja_merits_spend_the_shared_pool_and_reach_their_consumers() {
    use crate::ninja_merits::Merit;
    let mut h = ninja(75);
    assert!(
        !send(&mut h, Command::SpendNinjaMerit(Merit::Katon)),
        "no points"
    );
    h.state.merits.earn(crate::merits::POINTS_PER_EXCESS * 12);
    let points = h.state.merits.points();
    assert!(points >= 12);
    let base_sb = super::player_subtle_blow(&h.state);
    assert!(send(&mut h, Command::SpendNinjaMerit(Merit::SubtleBlow)));
    assert_eq!(super::player_subtle_blow(&h.state), base_sb + 1);
    for _ in 0..5 {
        assert!(send(&mut h, Command::SpendNinjaMerit(Merit::Katon)));
    }
    assert!(
        !send(&mut h, Command::SpendNinjaMerit(Merit::Katon)),
        "row cap"
    );
    assert_eq!(h.state.ninja_runtime.merits().element_percent(0), 10);
    for _ in 0..4 {
        assert!(send(&mut h, Command::SpendNinjaMerit(Merit::Hyoton)));
    }
    assert!(
        !send(&mut h, Command::SpendNinjaMerit(Merit::Huton)),
        "group 1 total of 10"
    );
    assert!(send(
        &mut h,
        Command::SpendNinjaMerit(Merit::NinjutsuAccuracy)
    ));
    assert_eq!(h.state.ninja_runtime.merits().accuracy(), 5);
    assert_eq!(h.state.merits.points(), points - 11);
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.ninja_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    assert!(send(&mut h, Command::RespecNinjaMerits));
    assert_eq!(h.state.merits.points(), points);
    assert_eq!(h.state.ninja_runtime.merits().spent(), 0);
    assert_eq!(super::player_subtle_blow(&h.state), base_sb);
    // Below the earned level, no spend.
    let mut low = ninja(60);
    low.state.merits.earn(crate::merits::POINTS_PER_EXCESS * 2);
    assert!(!send(&mut low, Command::SpendNinjaMerit(Merit::Katon)));
    let r = Request {
        sequence: 1,
        command: Command::SpendNinjaMerit(Merit::Suiton),
    };
    assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
}

#[test]
fn katon_merit_raises_the_actual_katon_damage_on_identical_draws() {
    use crate::ninja_merits::Merit;
    let mut plain = ninja(75);
    plain.state.ninja_runtime = known(&plain);
    let mut merited = plain.clone();
    for _ in 0..5 {
        assert!(merited.state.ninja_runtime.add_merit(Merit::Katon));
    }
    for _ in 0..8 {
        for h in [&mut plain, &mut merited] {
            while h.state.ninja_runtime.recast(320) > 0 {
                h.advance(1. / 60.).unwrap();
            }
            cast_and_wait(h, 320);
        }
        let (_, a, da) = *damage(&plain).last().unwrap();
        let (_, b, db) = *damage(&merited).last().unwrap();
        assert_eq!(da, db, "identical shared draws");
        if da > 0 {
            assert!(b > a, "Katon merit: plain {a}, merited {b}");
            return;
        }
    }
    panic!("no Katon landed");
}
