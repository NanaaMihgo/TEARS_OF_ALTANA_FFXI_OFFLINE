//! Actual paid Foe entry/wake/cold proofs. Prior career/books and flat native-ID
//! placement are analytical prerequisites, not an earned/native acquisition route.
use super::*;
use crate::{
    bard_catalog::SongId,
    bard_music::{Aim, Key, Source},
    pets::Target,
    spellbook::Spell,
};
const ENEMY: u32 = 0x01064006;
fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}
fn step(h: &mut Authority, ticks: u32) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}
pub(super) fn fixture(available: bool) -> Authority {
    let homes = std::array::from_fn(|i| {
        Vec3::new(
            if i == 0 { 9.5 } else { -8. - i as f32 * 1.2 },
            0.,
            if i == 0 { 0. } else { 8. },
        )
    });
    ambient_tests::configured_sleep_with_homes(75, true, available, Some(&homes))
}
fn learn(h: &mut Authority, id: u16) {
    let song = SongId::new(id).unwrap();
    let item = crate::bard_items::scroll(song).unwrap();
    assert!(h.state.inventory.add(item, 1));
    assert!(send(h, Command::LearnBardSong(song)));
}
fn cast(h: &mut Authority, id: u16) -> crate::bard_runtime::Pending {
    let song = SongId::new(id).unwrap();
    // The wait after the song before is not what these tests are about.
    h.state.aftercast = Default::default();
    assert_eq!(
        h.state
            .bard_song_blocker(song, BardTarget::Hostile(Target::Enemy(ENEMY))),
        None
    );
    assert!(send(
        h,
        Command::CastBardSong {
            song,
            target: BardTarget::Hostile(Target::Enemy(ENEMY))
        }
    ));
    h.state.bard_runtime.pending(Source::Player).unwrap()
}
fn key(p: crate::bard_runtime::Pending) -> Key {
    let Aim::Hostile(k) = p.aim else {
        panic!("native life")
    };
    k
}
pub(super) fn sleeping() -> (Authority, Key) {
    let mut h = fixture(true);
    learn(&mut h, crate::bard_sleep::FOE);
    let p = cast(&mut h, crate::bard_sleep::FOE);
    step(&mut h, u32::from(p.remaining));
    let k = key(p);
    assert!(
        h.state.bard_effects.sleep(k) > 0,
        "actual fresh release must land on this defined target"
    );
    (h, k)
}
#[test]
fn bard_sleep_actual_foe_pending_and_active_cold_preserve_costs_native_motion_and_expiry() {
    let mut h = fixture(true);
    learn(&mut h, crate::bard_sleep::FOE);
    learn(&mut h, 376);
    assert!(
        h.state
            .bard_song_blocker(
                SongId::new(376).unwrap(),
                BardTarget::Hostile(Target::Enemy(ENEMY))
            )
            .is_some(),
        "Horde cannot bypass its complete census gate"
    );
    let p = cast(&mut h, crate::bard_sleep::FOE);
    step(&mut h, 17);
    let pending = Box::new(h.checkpoint());
    // A save does not hold that the target had not noticed the cast yet.
    h.state.aggro.rouse(ENEMY);
    let mut cold = fixture(true);
    cold.restore((*pending).clone()).unwrap();
    for _ in 17..p.remaining {
        step(&mut h, 1);
        step(&mut cold, 1);
        assert_eq!(h.checkpoint(), cold.checkpoint());
    }
    let k = key(p);
    assert!(h.state.native_asleep(ENEMY));
    assert!(h.state.bard_effects.sleep(k) > 0);
    assert!(!h
        .state
        .mixed
        .control
        .asleep(&h.state.battle_group.controls, ENEMY));
    assert_eq!(h.state.bard_effects.counters().1, 1);
    assert!(h.state.practice.unwrap().enemy_swing.is_none());
    let active = Box::new(h.checkpoint());
    let mut absent = fixture(false);
    let before = Box::new(absent.checkpoint());
    assert!(absent.restore((*active).clone()).is_err());
    assert_eq!(absent.checkpoint(), *before);
    let pose = h.state.area_motion.pose(ENEMY).unwrap();
    let hp = h.state.health.hp;
    let duration = h.state.bard_effects.sleep(k);
    for _ in 0..duration - 1 {
        step(&mut h, 1);
        step(&mut cold, 1);
        assert_eq!(h.checkpoint(), cold.checkpoint());
    }
    let stopped = h.state.area_motion.pose(ENEMY).unwrap();
    assert_eq!(
        (
            stopped.position,
            stopped.heading,
            stopped.walked,
            stopped.phase
        ),
        (pose.position, pose.heading, pose.walked, pose.phase)
    );
    assert!(!stopped.moved);
    assert_eq!(h.state.health.hp, hp);
    step(&mut h, 1);
    assert!(!h.state.native_asleep(ENEMY));
    assert_eq!(h.state.bard_effects.counters().1, 1);
    let finished = Box::new(h.checkpoint());
    absent.restore((*finished).clone()).unwrap();
    assert_eq!(absent.checkpoint(), *finished);
}
#[test]
fn bard_sleep_actual_same_frame_earlier_requiem_hit_does_not_wake_new_foe_but_next_pulse_does() {
    let mut h = fixture(true);
    learn(&mut h, 368);
    learn(&mut h, crate::bard_sleep::FOE);
    let requiem = cast(&mut h, 368);
    step(&mut h, u32::from(requiem.remaining));
    step(&mut h, 60);
    let foe = cast(&mut h, crate::bard_sleep::FOE);
    let hp = h.state.practice.unwrap().enemy_hp;
    step(&mut h, u32::from(foe.remaining));
    assert!(
        h.state.practice.unwrap().enemy_hp < hp,
        "real Requiem pulse precedes this release in the same frame"
    );
    let k = key(foe);
    assert!(h.state.native_asleep(ENEMY));
    assert!(h.state.bard_effects.sleep(k) > 0);
    let cp = Box::new(h.checkpoint());
    let mut cold = fixture(true);
    cold.restore((*cp).clone()).unwrap();
    step(&mut h, 179);
    step(&mut cold, 179);
    assert!(h.state.native_asleep(ENEMY));
    let hp = h.state.practice.unwrap().enemy_hp;
    step(&mut h, 1);
    step(&mut cold, 1);
    assert!(h.state.practice.unwrap().enemy_hp < hp);
    assert!(!h.state.native_asleep(ENEMY));
    assert_eq!(h.checkpoint(), cold.checkpoint());
}
#[test]
fn bard_sleep_directional_adapter_preserves_failure_and_rejects_dual_store_restore() {
    for spell in [Spell::SleepII, Spell::SleepgaII, Spell::Repose] {
        let (mut h, k) = sleeping();
        let initial = Box::new(h.checkpoint());
        assert!(bard_sleep_actions::sleep_blocked(
            &h.state,
            Target::Enemy(ENEMY),
            Spell::Sleep
        ));
        assert!(bard_sleep_actions::sleep_blocked(
            &h.state,
            Target::Enemy(ENEMY),
            Spell::Sleepga
        ));
        assert!(!bard_sleep_actions::sleep_blocked(
            &h.state,
            Target::Enemy(ENEMY),
            spell
        ));
        bard_sleep_actions::sleep_landed(&mut h.state, Target::Enemy(ENEMY), spell, false);
        assert_eq!(h.checkpoint(), *initial);
        // Explicit canonical predecessor/control history checks the cross-store
        // adapter, not an ordinary paid player spell or inferred PET grade.
        let mut invalid = (*initial).clone();
        assert!(invalid.battle_group.controls.apply(ENEMY, spell, 1));
        assert!(h.preflight_restore(invalid.clone()).is_err());
        assert_eq!(h.checkpoint(), *initial);
        assert!(h.state.battle_group.controls.apply(ENEMY, spell, 1));
        bard_sleep_actions::sleep_landed(&mut h.state, Target::Enemy(ENEMY), spell, true);
        assert_eq!(h.state.bard_effects.sleep(k), 0);
        assert!(h.state.native_asleep(ENEMY));
        let cp = h.checkpoint();
        h.preflight_restore(cp.clone()).unwrap();
        h.state.battle_group.controls.clear_family(ENEMY, spell);
        assert!(
            !h.state.native_asleep(ENEMY),
            "a superseded Lullaby cannot resume"
        );
    }
}

#[test]
fn bard_sleep_actual_charm_refusal_preserves_life_rng_costs_and_sleep_until_transfer_is_delivered()
{
    use crate::{
        beastmaster::Ability,
        jobs::{ChangeContext, Job},
    };
    let (mut h, key) = sleeping();
    // Typed prior BST75 history, exactly as the existing ordinary Charm proof.
    // This does not assert a legal in-combat career change or earned BST route.
    let mut cp = h.checkpoint();
    let rules = crate::job_content::rules_for(cp.career).unwrap();
    assert!(cp
        .career
        .change_main(
            Job::Beastmaster,
            ChangeContext {
                alive: true,
                at_job_change_location: true,
                ..Default::default()
            },
            rules
        )
        .unwrap());
    let xp = crate::campaign::progression()
        .unwrap()
        .threshold(75)
        .unwrap()
        .saturating_sub(cp.career.xp_of(Job::Beastmaster));
    cp.career.award(xp, rules).unwrap();
    {
        let cp = cp.data_mut();
        cp.inventory.reconcile_loadout(cp.career);
    }
    {
        let cp = cp.data_mut();
        cp.party_battle.reconcile_level(cp.career);
    }
    {
        let cp = cp.data_mut();
        cp.tactical
            .abilities
            .reconcile(cp.career, true, cp.party_battle);
    }
    cp.bard_runtime.ko_or_job_change();
    let caps = checkpoint_resource_caps(&cp);
    {
        let cp = cp.data_mut();
        cp.health.hp = cp.health.hp.min(caps.hp);
    }
    cp.magic.clamp_to_cap(caps.mp);
    {
        let cp = cp.data_mut();
        cp.practice
            .as_mut()
            .unwrap()
            .sync_character(cp.career, cp.health.hp)
            .unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.ambient
            .synchronize(cp.practice, cp.career, cp.health.hp)
            .unwrap();
    }
    crate::melee_skills::project_studies(&mut cp);
    h.restore(cp.clone()).unwrap();
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    assert_eq!(
        h.state.beastmaster_ability_blocker(Ability::Charm),
        Some("Sleeping song target awaits authenticated Charm transfer support")
    );
    let before = Box::new(h.checkpoint());
    assert!(!send(
        &mut h,
        Command::UseBeastmasterAbility(Ability::Charm)
    ));
    assert_eq!(h.checkpoint(), *before);
    assert!(h.state.bard_effects.sleep(key) > 0);
    assert!(!h.state.pets.player().present());
}
