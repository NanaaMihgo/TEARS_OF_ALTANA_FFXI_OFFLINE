//! Actual PET-targeted songs on the retained analytical Bard field. Typed
//! called-pet/resources and prior career history are explicit prerequisites,
//! not an earned PET source, ordinary Bard admission or a native route claim.
use super::*;
use crate::{
    bard_catalog::{self, Element, SongId},
    bard_music::{Aim, Source},
    bard_runtime::Pending,
    jobs::{ChangeContext, Job},
    pets::{Admission, Benefit, Owner, Recipient, Status, Target},
    spellbook::{Scroll, Spell},
};
const OWNER: u32 = 0x0107c006;
fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}
fn step(h: &mut Authority, ticks: u16) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}
fn configured(available: bool) -> Authority {
    bard_actions::tests::enfeebling_fixture(75, true, true, available)
}
fn spawn(h: &mut Authority) -> Recipient {
    let (scene, population) = pet_actions::scene(&h.state);
    let level = crate::melee_skills::foe_level(h.state.practice.unwrap());
    assert!(h
        .state
        .pets
        .hostile_mut()
        .admit(Admission::called(Owner::Hostile(OWNER), 2, level, scene, population).unwrap())
        .unwrap());
    assert!(h
        .state
        .pets
        .hostile_mut()
        .place(scene, population, Vec3::X * 1.2, 0.));
    assert!(h
        .state
        .pets
        .hostile_mut()
        .apply_status(Status::Stun, 10000, 1));
    let generation = h.state.pets.hostile().generation();
    assert!(send(
        h,
        Command::SelectHostilePet {
            owner: OWNER,
            generation
        }
    ));
    Recipient::HostilePet {
        owner: OWNER,
        generation,
    }
}
fn fixture() -> (Authority, Recipient) {
    let mut h = configured(true);
    // Supply finite analytical scroll prerequisites and consume each through
    // the actual learning command before entering the encounter.
    for id in 454..=462 {
        let song = SongId::new(id).unwrap();
        let item = crate::bard_items::scroll(song).unwrap();
        assert!(h.state.inventory.add(item, 1));
        assert!(send(&mut h, Command::LearnBardSong(song)));
        assert_eq!(h.state.inventory.count(item), 0);
    }
    assert!(send(&mut h, Command::SelectTarget(Some(OWNER))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    step(&mut h, 1);
    let recipient = spawn(&mut h);
    (h, recipient)
}
fn cast(h: &mut Authority, recipient: Recipient, id: u16) -> Pending {
    let song = SongId::new(id).unwrap();
    assert!(h.state.bard_knowledge.knows(song));
    let target = bard_actions::BardTarget::Hostile(Target::Friendly(recipient));
    assert_eq!(h.state.bard_song_blocker(song, target), None);
    assert!(send(h, Command::CastBardSong { song, target }));
    h.state.bard_runtime.pending(Source::Player).unwrap()
}

#[test]
fn bard_enfeebling_actual_eight_pet_threnodies_match_only_their_element_and_life() {
    for (id, spell) in [
        (454, Spell::Fire),
        (455, Spell::Blizzard),
        (456, Spell::Aero),
        (457, Spell::Stone),
        (458, Spell::Thunder),
        (459, Spell::Water),
        (460, Spell::Banish),
        (461, Spell::Drain),
    ] {
        let (mut h, recipient) = fixture();
        let pending = cast(&mut h, recipient, id);
        let Aim::Hostile(key) = pending.aim else {
            unreachable!()
        };
        let hp = h.state.pets.hostile().hp();
        let owner_hp = h.state.practice.unwrap().enemy_hp;
        step(&mut h, pending.remaining);
        assert_eq!(h.state.bard_effects.counters().1, 1);
        assert_eq!(h.state.pets.hostile().hp(), hp);
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
        let element = bard_catalog::definition(pending.quote.song)
            .affected_element
            .unwrap();
        assert_eq!(
            bard_enfeebling_actions::element_bonus(&h.state, Target::Friendly(recipient), element),
            pending.quote.power as i16
        );
        assert_eq!(
            bard_enfeebling_actions::threshold_bonus(&h.state, Target::Friendly(recipient), spell),
            pending.quote.power as i16
        );
        assert_eq!(
            bard_enfeebling_actions::threshold_bonus(&h.state, Target::Enemy(OWNER), spell),
            0
        );
        let other = if element == Element::Fire {
            Spell::Water
        } else {
            Spell::Fire
        };
        assert_eq!(
            bard_enfeebling_actions::threshold_bonus(&h.state, Target::Friendly(recipient), other),
            0
        );
        if id == 461 {
            for dark in crate::dark_magic::Spell::EVERY
                .into_iter()
                .filter(|s| s.hostile())
            {
                assert_eq!(
                    bard_enfeebling_actions::dark_bonus(
                        &h.state,
                        Target::Friendly(recipient),
                        dark
                    ),
                    pending.quote.power as i16
                );
            }
            assert_eq!(
                bard_enfeebling_actions::threshold_bonus(
                    &h.state,
                    Target::Friendly(recipient),
                    Spell::Aspir
                ),
                pending.quote.power as i16
            );
            assert_eq!(
                bard_enfeebling_actions::threshold_bonus(
                    &h.state,
                    Target::Friendly(recipient),
                    Spell::Sleep
                ),
                pending.quote.power as i16
            );
        }
        step(&mut h, 37);
        h.preflight_restore(h.checkpoint()).unwrap();
        let mut continued = configured(true);
        continued.restore(h.checkpoint()).unwrap();
        assert_eq!(
            continued.state.bard_effects.encode().unwrap(),
            h.state.bard_effects.encode().unwrap()
        );
        assert_eq!(
            bard_enfeebling_actions::threshold_bonus(
                &continued.state,
                Target::Friendly(recipient),
                spell
            ),
            pending.quote.power as i16
        );
        let mut legacy = configured(false);
        assert!(legacy.preflight_restore(h.checkpoint()).is_err());
        assert_eq!(
            bard_enfeebling_actions::threshold_bonus(
                &legacy.state,
                Target::Friendly(recipient),
                spell
            ),
            0
        );
        // Isolate the actual retained pure effect's final duration boundary;
        // this does not stand in for native combat over a full song lifetime.
        let mut field = continued.state.bard_effects;
        for _ in 0..pending.quote.duration - 37 - 1 {
            field.tick([true; 7]).unwrap();
        }
        assert_eq!(field.element_down(key, element), pending.quote.power);
        field.tick([true; 7]).unwrap();
        assert_eq!(field.element_down(key, element), 0);
        continued.state.pets.hostile_mut().retire();
        let successor = spawn(&mut continued);
        assert_ne!(successor, recipient);
        assert_eq!(
            bard_enfeebling_actions::threshold_bonus(
                &continued.state,
                Target::Friendly(successor),
                spell
            ),
            0
        );
        assert_eq!(
            bard_enfeebling_actions::threshold_bonus(
                &continued.state,
                Target::Friendly(recipient),
                spell
            ),
            0
        );
        step(&mut continued, 1);
        assert!(!continued.state.bard_effects.keys().any(|k| k == key));
        continued.preflight_restore(continued.checkpoint()).unwrap();
    }
}

#[test]
fn bard_enfeebling_actual_finale_removes_pet_stoneskin_only_and_preserves_regen_phase() {
    let (mut h, recipient) = fixture();
    assert!(h.state.pets.hostile_mut().apply_benefit(Benefit {
        spell: Some(Spell::Stoneskin),
        remaining: 18000,
        pool: 37
    }));
    assert!(h.state.pets.hostile_mut().apply_benefit(Benefit {
        spell: Some(Spell::RegenII),
        remaining: 3600,
        pool: 0
    }));
    let pending = cast(&mut h, recipient, 462);
    step(&mut h, pending.remaining - 1);
    let before = h.state.pets.hostile();
    let phase = before.regen_phase();
    step(&mut h, 1);
    let pet = h.state.pets.hostile();
    assert_eq!(pet.benefit(Spell::Stoneskin), Benefit::default());
    assert_eq!(
        pet.benefit(Spell::RegenII).remaining,
        before.benefit(Spell::RegenII).remaining - 1
    );
    assert_eq!(pet.regen_phase(), if phase == 1 { 180 } else { phase - 1 });
    assert_eq!(pet.hp(), before.hp());
    assert_eq!(pet.tp(), before.tp());
    assert!(pet.remaining(Status::Stun) > 0);
    assert_eq!(h.state.bard_effects.counters().1, 1);
    assert!(h.state.bard_effects.harmful_songs().next().is_none());
    // The ephemeral typed benefits exercise actual removal, but no authored
    // NPC buff producer exists yet. Retaining Regen is deliberately not a
    // compatible saved prerequisite, even after a real successful Finale.
    let with_survivor = h.checkpoint();
    assert_eq!(
        h.preflight_restore(with_survivor.clone()).unwrap_err(),
        "NPC pet benefits have no authored acquisition producer"
    );
    assert_eq!(h.checkpoint(), with_survivor);
    // Separate analytical cleanup before testing inert finished-song history;
    // this is not a second paid Finale or survivor cold compatibility.
    assert_eq!(
        h.state.pets.hostile_mut().dispel_benefit(),
        Some(Spell::RegenII)
    );
    assert_eq!(h.state.pets.hostile().regen_phase(), 0);
    h.preflight_restore(h.checkpoint()).unwrap();
    let mut legacy = configured(false);
    legacy.restore(h.checkpoint()).unwrap();
    // Finished removal, watermark and paid recast are inert compatible history.
    assert_eq!(
        legacy.state.pets.hostile().benefit(Spell::Stoneskin),
        Benefit::default()
    );
    assert!(
        legacy
            .state
            .bard_runtime
            .song_recast(Source::Player, pending.quote.song)
            > 0
    );
}

fn red_mage(h: &mut Authority, recipient: Recipient, level: u8) {
    let context = ChangeContext {
        at_job_change_location: true,
        alive: true,
        ..Default::default()
    };
    let mut cp = h.checkpoint();
    // Explicit prior RDM training/setup on the analytical fixture. This is not
    // an in-field job-change service, source reward or a gated support job.
    {
        let cp = cp.data_mut();
        cp.career
            .change_main(
                Job::RedMage,
                context,
                crate::job_content::rules_for(cp.career).unwrap(),
            )
            .unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(level)
                    .unwrap(),
                crate::job_content::rules_for(cp.career).unwrap(),
            )
            .unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt(cp.career).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_party(cp.career).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_support(cp.career).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.tactical.abilities.adopt(cp.career, true).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_control(cp.career, true).unwrap();
    }
    if level >= 32 {
        // Dispel is exposed by the existing complete magic extension, with
        // its paired companion/status prerequisites. Keep the frozen older
        // control table and its available spells unchanged.
        {
            let cp = cp.data_mut();
            cp.afflictions.adopt(cp.career, true).unwrap();
        }
        {
            let cp = cp.data_mut();
            cp.real_magic.adopt_additional(cp.career, true).unwrap();
        }
        cp.party_battle.adopt_additional().unwrap();
    }
    // Typed earlier learning is part of the explicit prior RDM setup, not
    // permission to learn during this live encounter. Eligibility and real
    // scroll consumption still use the existing domain transaction.
    for scroll in [Scroll::Bind, Scroll::Dispel] {
        if scroll == Scroll::Dispel && level < 32 {
            continue;
        }
        if cp.real_magic.knows(cp.career, scroll.spell()) {
            // Preserve knowledge inherited from the canonical fixture;
            // duplicate learning is correctly refused and consumes no scroll.
            continue;
        }
        assert!(cp.inventory.add(scroll.item(), 1));
        {
            let cp = cp.data_mut();
            assert!(cp
                .real_magic
                .learn_scroll(&mut cp.career, &mut cp.inventory, scroll, cp.journey)
                .unwrap());
        }
        assert_eq!(cp.inventory.count(scroll.item()), 0);
    }
    {
        let cp = cp.data_mut();
        cp.health.hp = crate::resources::caps(cp.career).hp;
    }
    {
        let cp = cp.data_mut();
        cp.magic.mana = crate::resources::caps(cp.career).mp;
    }
    {
        let cp = cp.data_mut();
        cp.practice
            .as_mut()
            .unwrap()
            .sync_character(cp.career, cp.health.hp)
            .unwrap();
    }
    h.restore(cp.clone()).unwrap();
    let Recipient::HostilePet { owner, generation } = recipient else {
        unreachable!()
    };
    assert!(send(h, Command::SelectHostilePet { owner, generation }));
}

#[test]
fn bard_enfeebling_actual_player_pet_dispel_pays_once_draws_once_and_removes_one() {
    let (mut h, recipient) = fixture();
    red_mage(&mut h, recipient, 35);
    assert!(h.state.real_magic.knows(h.state.career, Spell::Dispel));
    assert!(h.state.pets.hostile_mut().apply_benefit(Benefit {
        spell: Some(Spell::ProtectII),
        remaining: 108000,
        pool: 0
    }));
    assert!(h.state.pets.hostile_mut().apply_benefit(Benefit {
        spell: Some(Spell::ShellII),
        remaining: 108000,
        pool: 0
    }));
    // Select a retained ordinary control percentile that succeeds. Other native
    // consumers keep running; the frozen RNG stream is compared at impact.
    let cast_ticks = h.state.real_magic.definition(Spell::Dispel).casting_ticks;
    let mana = h.state.magic.mana;
    assert_eq!(h.state.pet_spell_blocker(Spell::Dispel), None);
    assert!(send(&mut h, Command::CastReal(Spell::Dispel)));
    assert_eq!(
        h.state.magic.mana,
        mana - h.state.real_magic.definition(Spell::Dispel).mp
    );
    step(&mut h, cast_ticks - 1);
    for _ in 0..512 {
        let mut rng = h.state.tactical.skills;
        if rng.percentile() < 70 {
            break;
        }
        h.state.tactical.skills.roll(100);
    }
    let mut expected_rng = h.state.tactical.skills;
    expected_rng.percentile();
    step(&mut h, 1);
    assert_eq!(h.state.tactical.skills, expected_rng);
    assert_eq!(
        h.state.pets.hostile().benefit(Spell::ProtectII),
        Benefit::default()
    );
    assert!(h.state.pets.hostile().benefit(Spell::ShellII).remaining > 0);
    assert_eq!(
        h.state.magic.mana,
        mana - h.state.real_magic.definition(Spell::Dispel).mp
    );
    // A surviving typed NPC Shell has no authored acquisition producer; the
    // valid one-effect runtime proof must not assert ordinary save support.
    let with_survivor = h.checkpoint();
    assert_eq!(
        h.preflight_restore(with_survivor.clone()).unwrap_err(),
        "NPC pet benefits have no authored acquisition producer"
    );
    assert_eq!(h.checkpoint(), with_survivor);
    // Explicit analytical cleanup only; no additional spell or RNG draw.
    assert_eq!(
        h.state.pets.hostile_mut().dispel_benefit(),
        Some(Spell::ShellII)
    );
    h.preflight_restore(h.checkpoint()).unwrap();
}

#[test]
fn bard_enfeebling_actual_ice_threnody_improves_a_paid_pet_bind_duration() {
    let (mut h, recipient) = fixture();
    let pending = cast(&mut h, recipient, 455);
    step(&mut h, pending.remaining);
    red_mage(&mut h, recipient, 20);
    assert!(h.state.real_magic.knows(h.state.career, Spell::Bind));
    let ordinary_threshold =
        crate::control_magic::resist_threshold(20, h.state.pets.hostile().level());
    let bonus = bard_enfeebling_actions::threshold_bonus(
        &h.state,
        Target::Friendly(recipient),
        Spell::Bind,
    );
    assert!(bonus > 0);
    let threshold = (i16::from(ordinary_threshold) + bonus).clamp(0, 95) as u8;
    assert!(threshold > ordinary_threshold);
    let mp = h.state.magic.mana;
    assert!(send(&mut h, Command::CastReal(Spell::Bind)));
    assert_eq!(
        h.state.magic.mana,
        mp - h.state.real_magic.definition(Spell::Bind).mp
    );
    let casting = h.state.real_magic.definition(Spell::Bind).casting_ticks;
    step(&mut h, casting - 1);
    // An explicit retained RNG prerequisite isolates the two actual resistance
    // thresholds. The song does not consume an extra tactical RNG draw.
    let mut found = false;
    for _ in 0..512 {
        let mut rng = h.state.tactical.skills;
        let roll = rng.percentile();
        if (ordinary_threshold..threshold).contains(&roll) {
            assert_ne!(
                crate::control_magic::resist_divisor(roll, ordinary_threshold),
                1
            );
            assert_eq!(crate::control_magic::resist_divisor(roll, threshold), 1);
            found = true;
            break;
        }
        h.state.tactical.skills.roll(100);
    }
    assert!(found);
    let mut expected_rng = h.state.tactical.skills;
    expected_rng.percentile();
    step(&mut h, 1);
    assert_eq!(h.state.tactical.skills, expected_rng);
    assert_eq!(
        h.state.pets.hostile().remaining(Status::Bind),
        crate::control_magic::duration(Spell::Bind)
    );
    assert_eq!(
        h.state.magic.mana,
        mp - h.state.real_magic.definition(Spell::Bind).mp
    );
    h.preflight_restore(h.checkpoint()).unwrap();
    let mut continued = configured(true);
    continued.restore(h.checkpoint()).unwrap();
    step(&mut h, 1);
    step(&mut continued, 1);
    assert_eq!(continued.state.pets.hostile(), h.state.pets.hostile());
}
