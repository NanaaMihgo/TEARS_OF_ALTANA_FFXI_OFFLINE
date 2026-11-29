//! Bard Maat trial (step 3 of `docs/BARD_ENEMY_SONG_CONTRACT.md`) on the
//! retained Horlais arena fixture. Analytical Bard career; no Bard admission.
use super::summoner_tests::{approach_maat, maat_host_for, send, step};
use super::*;
use crate::{
    bard_music::Source,
    jobs::Job,
    limit_break::stars,
    pets::{Recipient, Target},
};

fn bard_maat_host() -> Authority {
    let mut h = maat_host_for(Job::Bard, |h| {
        h.with_bard_content(true)
            .unwrap()
            .with_bard_hostile_content(true)
            .unwrap()
            .with_bard_enfeebling_content(true)
            .unwrap()
    });
    // Analytical: the arena has no Endracion station, so the three records
    // are adopted together on the checkpoint, exactly as AdoptBard does.
    let mut cp = h.checkpoint();
    {
        let d = cp.data_mut();
        d.bard_knowledge.adopt();
        d.bard_runtime.adopt();
        d.bard_effects.adopt();
        assert!(d.inventory.add(crate::inventory::Item::BardTestimony, 1));
        let (career, bag) = (d.career, d.inventory);
        assert!(d.stars.invite(career, bag));
    }
    h.restore(cp).unwrap();
    h
}
fn engaged() -> Authority {
    let mut h = bard_maat_host();
    assert!(h.admit_stars_trial().unwrap());
    approach_maat(&mut h);
    assert!(send(&mut h, Command::SelectTarget(Some(stars::BARD_MAAT))));
    assert!(send(&mut h, Command::Engage));
    h
}
fn maat_pending(h: &Authority) -> Option<crate::bard_runtime::Pending> {
    h.state
        .bard_runtime
        .enemy_key()
        .and_then(|k| h.state.bard_runtime.pending(Source::Enemy(k)))
}
fn resolved_on_player(h: &Authority, id: u16) -> usize {
    h.state
        .battle
        .entries()
        .iter()
        .filter(|e| {
            matches!(e.kind, crate::battle::Kind::BardSongResolved {
                song,
                target: Target::Friendly(Recipient::Player),
                ..
            } if song.native() == id)
        })
        .count()
}

#[test]
fn bard_maat_trial_definition_is_unique_and_identity_extends_summoner() {
    stars::validate_definition().unwrap();
    let row = stars::BARD_SOURCE_ROW;
    for other in stars::SOURCES.iter().chain([
        &stars::PALADIN_SOURCE_ROW,
        &stars::DARK_KNIGHT_SOURCE_ROW,
        &stars::RANGER_SOURCE_ROW,
        &stars::SAMURAI_SOURCE_ROW,
        &stars::BEASTMASTER_SOURCE_ROW,
        &stars::DRAGOON_SOURCE_ROW,
        &stars::SUMMONER_SOURCE_ROW,
    ]) {
        assert_ne!(
            (other.ordinal, other.actor, other.kind),
            (row.ordinal, row.actor, row.kind)
        );
        assert_ne!(other.actor, row.actor);
    }
    assert_eq!(
        stars::trial(Job::Bard).testimony,
        crate::inventory::Item::BardTestimony
    );
    assert_eq!(stars::maat_actor(Job::Bard), stars::SUMMONER_MAAT);
    assert_ne!(stars::bard_identity(), stars::summoner_identity());
    assert_eq!(stars::Progress::arena_name(Job::Bard), "Horlais Peak");
}

/// Step until Maat has a pending song of `id`, returning it.
fn until_song(h: &mut Authority, id: u16, frames: usize) -> crate::bard_runtime::Pending {
    for _ in 0..frames {
        step(h, 1);
        if let Some(p) = maat_pending(h).filter(|p| p.quote.song.native() == id) {
            return p;
        }
    }
    panic!("Maat never began song {id}");
}
fn resolved(h: &Authority, id: u16) -> usize {
    h.state
        .battle
        .entries()
        .iter()
        .filter(|e| {
            matches!(e.kind, crate::battle::Kind::BardSongResolved { song, .. }
                if song.native() == id)
        })
        .count()
}

#[test]
fn bard_maat_opens_with_its_own_minuet_which_raises_its_actual_melee() {
    let mut h = engaged();
    let p = until_song(&mut h, bard_enemy_actions::MAAT_MINUET, 900);
    assert_eq!(p.aim, crate::bard_music::Aim::EnemyParty);
    assert!(h.state.battle.entries().iter().any(|e| matches!(
        e.kind,
        crate::battle::Kind::MaatAction(crate::maat::Event::BardSong)
    )));
    let key = h.state.bard_runtime.enemy_key().unwrap();
    let before = bard_enemy_actions::melee_percent(
        &h.state.bard_runtime,
        &h.state.bard_effects,
        &h.state.mixed.bard,
        stars::BARD_MAAT,
        100,
    );
    assert_eq!(before, 100);
    step(&mut h, usize::from(p.remaining) + 1);
    assert!(matches!(
        h.state
            .battle
            .entries()
            .iter()
            .rev()
            .find_map(|e| match e.kind {
                crate::battle::Kind::BardSongResolved {
                    song,
                    target,
                    applied,
                    ..
                } if song.native() == bard_enemy_actions::MAAT_MINUET => Some((target, applied)),
                _ => None,
            }),
        Some((Target::Enemy(stars::BARD_MAAT), true))
    ));
    let attack = h
        .state
        .bard_effects
        .expanded(&h.state.mixed.bard)
        .enemy_modifiers(key)
        .attack;
    assert!(attack > 0);
    assert_eq!(
        bard_enemy_actions::melee_percent(
            &h.state.bard_runtime,
            &h.state.bard_effects,
            &h.state.mixed.bard,
            stars::BARD_MAAT,
            100,
        ),
        100 + 2 * attack
    );
    // Another body is unaffected.
    assert_eq!(
        bard_enemy_actions::melee_percent(
            &h.state.bard_runtime,
            &h.state.bard_effects,
            &h.state.mixed.bard,
            stars::BARD_MAAT + 1,
            100,
        ),
        100
    );
    // The buffed singer saves and restores exactly.
    let cp = h.checkpoint();
    let mut cold = bard_maat_host();
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
}

#[test]
fn bard_maat_sings_foe_requiem_on_the_player_and_its_song_restores_exactly() {
    let mut h = engaged();
    let p = until_song(&mut h, bard_enemy_actions::MAAT_REQUIEM, 3000);
    // Mid-song save restores exactly.
    let cp = h.checkpoint();
    h.preflight_restore(cp).unwrap();
    step(&mut h, usize::from(p.remaining) + 1);
    assert_eq!(resolved_on_player(&h, 373), 1);
    let source = Source::Enemy(h.state.bard_runtime.enemy_key().unwrap());
    assert!(h.state.bard_runtime.song_recast(source, p.quote.song) > 0);
    let cp = h.checkpoint();
    h.preflight_restore(cp).unwrap();
}

#[test]
fn bard_maat_silence_interrupts_its_song_without_refund() {
    let mut h = engaged();
    let p = until_song(&mut h, bard_enemy_actions::MAAT_MINUET, 900);
    let id = p.quote.song.native();
    let source = Source::Enemy(h.state.bard_runtime.enemy_key().unwrap());
    pet_actions::cancel_enemy_cast(&mut h.state, stars::BARD_MAAT);
    assert!(maat_pending(&h).is_none());
    assert!(h.state.bard_runtime.song_recast(source, p.quote.song) > 0);
    step(&mut h, usize::from(p.remaining) + 1);
    assert_eq!(resolved(&h, id), 0);
}

#[test]
fn bard_maat_records_use_revision_nine_and_the_bard_win_bit() {
    use crate::campaign::Campaign;
    use crate::jobs::Career;
    let mut duel = crate::maat::Duel::default();
    duel.start(Job::Bard, 1).unwrap();
    let bytes = duel.encode().unwrap();
    assert_eq!(bytes[8..12], 9u32.to_le_bytes());
    assert_eq!(crate::maat::Duel::decode(&bytes).unwrap(), duel);
    let mut forged = bytes;
    forged[8..12].copy_from_slice(&8u32.to_le_bytes());
    assert!(crate::maat::Duel::decode(&forged).is_err());

    let mut career = Career::start_campaign_encounters(Job::Bard, Campaign::SanDoria).unwrap();
    for unlock in [
        Career::unlock_first_limit_break,
        Career::unlock_mountains,
        Career::unlock_crests,
        Career::unlock_clouds,
    ] {
        unlock(&mut career).unwrap();
    }
    career
        .award(
            crate::campaign::progression()
                .unwrap()
                .threshold(66)
                .unwrap(),
            crate::job_content::rules_for(career).unwrap(),
        )
        .unwrap();
    let mut progress = stars::Progress::default();
    progress.adopt(career, true, true).unwrap();
    assert!(progress.accept(career, true).unwrap());
    let mut bag = crate::inventory::Bag::default();
    assert!(bag.add(crate::inventory::Item::BardTestimony, 1));
    assert!(progress.invite(career, bag));
    assert!(progress.admit(&mut career, stars::BARD_TRIAL.ordinal, &mut bag));
    assert_eq!(bag.count(crate::inventory::Item::BardTestimony), 0);
    let mid = progress.encode().unwrap();
    assert_eq!(mid[8..12], 9u32.to_le_bytes());
    assert!(progress.engage());
    assert!(progress.damage_resolved(true, 0));
    assert!(progress.won(Job::Bard));
    let won = progress.encode().unwrap();
    assert_eq!(won[8..12], 9u32.to_le_bytes());
    assert_eq!(stars::Progress::decode(&won).unwrap(), progress);
    let mut forged = won;
    forged[8..12].copy_from_slice(&8u32.to_le_bytes());
    forged[12..20].copy_from_slice(&stars::summoner_identity().to_le_bytes());
    assert!(stars::Progress::decode(&forged).is_err());
}

#[test]
fn bard_maat_finales_the_players_own_song_first() {
    let mut h = bard_maat_host();
    let scroll = crate::bard_items::scroll(crate::bard_catalog::SongId::new(394).unwrap()).unwrap();
    assert!(h.state.inventory.add(scroll, 1));
    let minuet = crate::bard_catalog::SongId::new(394).unwrap();
    assert!(send(&mut h, Command::LearnBardSong(minuet)));
    assert!(h.admit_stars_trial().unwrap());
    approach_maat(&mut h);
    assert!(send(
        &mut h,
        Command::CastBardSong {
            song: minuet,
            target: BardTarget::Party
        }
    ));
    let p = h.state.bard_runtime.pending(Source::Player).unwrap();
    step(&mut h, usize::from(p.remaining) + 1);
    let mine = |h: &Authority| {
        h.state
            .bard_effects
            .beneficial_songs()
            .filter(|(t, _)| *t == crate::bard_effects::BuffTarget::Friendly(Recipient::Player))
            .count()
    };
    assert_eq!(mine(&h), 1);
    assert!(send(&mut h, Command::SelectTarget(Some(stars::BARD_MAAT))));
    assert!(send(&mut h, Command::Engage));
    let mut first = None;
    for _ in 0..900 {
        step(&mut h, 1);
        if let Some(p) = maat_pending(&h) {
            first = Some(p);
            break;
        }
    }
    let p = first.expect("Maat begins a song");
    assert_eq!(p.quote.song.native(), bard_enemy_actions::MAAT_FINALE);
    step(&mut h, usize::from(p.remaining) + 1);
    assert_eq!(resolved_on_player(&h, 462), 1);
}

#[test]
fn bard_maat_soul_voice_at_half_hp_empowers_its_later_songs_and_restores() {
    let mut h = engaged();
    // The opening Minuet binds Maat's channel.
    let minuet = until_song(&mut h, bard_enemy_actions::MAAT_MINUET, 900);
    step(&mut h, usize::from(minuet.remaining) + 1);
    let source = Source::Enemy(h.state.bard_runtime.enemy_key().unwrap());
    let ability = crate::bard_music::Ability::SoulVoice;
    assert_eq!(h.state.bard_runtime.ability_remaining(source, ability), 0);
    let half = stars::BARD_TRIAL.hp / 2;
    h.state.practice.as_mut().unwrap().enemy_hp = half;
    let p = until_song(&mut h, bard_enemy_actions::MAAT_REQUIEM, 3000);
    assert!(h.state.bard_runtime.ability_remaining(source, ability) > 0);
    assert!(h.state.bard_runtime.ability_recast(source, ability) > 0);
    assert!(p.quote.capture.soul_voice, "the window reaches the quote");
    let plain = crate::bard_music::quote(
        p.quote.song,
        crate::bard_music::Capture {
            soul_voice: false,
            ..p.quote.capture
        },
    )
    .unwrap();
    assert!(p.quote.power > plain.power);
    assert!(h.state.battle.entries().iter().any(|e| matches!(
        e.kind,
        crate::battle::Kind::LimitBreakEvent("Maat uses Soul Voice.")
    )));
    // The singer's Soul Voice window saves and restores exactly.
    let cp = h.checkpoint();
    let mut cold = bard_maat_host();
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
}
