//! A maximum may change from one build to the next (a trait's numbers were
//! corrected). A save keeps the companions' HP and MP as the build that wrote
//! it allowed them, and stays readable: what stands above today's maximum
//! comes down to it.
use super::*;
use world_core::{
    campaign::{progression, Campaign},
    jobs::{Career, Job},
    party::Member,
    party_battle::State,
    resources::MAX_RESOURCE,
    tactical::Tactical,
    trust,
};

/// A level 50 Warrior with the engine's companions, or with alter egos.
fn sample(alter_egos: bool) -> Snapshot {
    let mut s = retail_merit_save_tests::saved(&retail_merit_save_tests::area());
    let mut c = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
    c.award(
        progression().unwrap().threshold(50).unwrap(),
        world_core::job_content::rules_for(c).unwrap(),
    )
    .unwrap();
    for m in Member::ALL.into_iter().take(3) {
        c.recruit_companion(m).unwrap();
        c.invite_companion(m).unwrap();
    }
    s.career = c;
    s.sword_study = Default::default();
    s.staff_study = Default::default();
    s.dagger_study = Default::default();
    s.hand_study = Default::default();
    s.tactical = Tactical::start(c).unwrap();
    if alter_egos {
        let mut record = trust::Record::verification_seed().unwrap();
        record.area = s.area_identity;
        let mut all = trust::trusts().iter();
        for m in Member::ALL.into_iter().take(3) {
            let t = all.next().unwrap();
            record.learn(t.spell);
            record.seats[m as usize - 1] = trust::Seat {
                kind: trust::Kind::Trust(t.spell),
                job: Some(t.main),
                sub: t.sub,
                ..Default::default()
            };
        }
        s.trust = record;
        s.party_battle =
            State::adopt_for_alter_egos(c, Default::default(), s.real_magic.party_enabled())
                .unwrap();
        s.party_battle.bind_seats(trust::battle_seats(&record));
        for m in Member::ALL.into_iter().take(3) {
            s.party_battle.seat_joined(m);
        }
    } else {
        s.party_battle = State::adopt(c).unwrap();
    }
    let caps = world_core::resources::caps(c);
    s.health.hp = caps.hp;
    s.magic.mana = caps.mp;
    s.validate().unwrap();
    s
}

/// `bytes` as a build with other maximums wrote them: every companion's HP
/// and MP in the save's own record through `change`.
fn rewritten(mut bytes: Vec<u8>, change: impl Fn(u16) -> u16) -> Vec<u8> {
    let at = bytes
        .windows(8)
        .position(|w| w == b"FFXIPBT1")
        .expect("a companion battle");
    for seat in 0..6 {
        for n in 0..2 {
            let at = at + 32 + seat * 52 + n * 2;
            let v = u16::from_le_bytes([bytes[at], bytes[at + 1]]);
            bytes[at..at + 2].copy_from_slice(&change(v).to_le_bytes());
        }
    }
    let end = bytes.len() - 8;
    let check = crate::save::fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&check.to_le_bytes());
    bytes
}

#[test]
fn a_save_from_a_build_with_other_maximums_still_opens() {
    for alter_egos in [false, true] {
        let s = sample(alter_egos);
        let bytes = s.encode();
        assert_eq!(Snapshot::decode(&bytes).unwrap(), s, "{alter_egos}");
        // The maximums were higher then: everyone comes down to today's.
        let higher = rewritten(bytes.clone(), |v| if v > 0 { v + 500 } else { v });
        let back = Snapshot::decode(&higher).unwrap();
        for m in Member::ALL {
            let (now, caps) = (back.party_battle.actor(m), s.party_battle.member_caps(m));
            assert_eq!((now.hp, now.mp), (caps.hp, caps.mp), "{alter_egos} {m:?}");
        }
        assert_eq!(Snapshot::decode(&back.encode()).unwrap(), back);
        // They were lower: an alter ego keeps its own HP and MP (they are in
        // its own record), a companion of the engine has what was saved.
        let lower = rewritten(bytes.clone(), |v| v.saturating_sub(v / 10));
        let back = Snapshot::decode(&lower).unwrap();
        for m in Member::ALL {
            let (now, then) = (back.party_battle.actor(m), s.party_battle.actor(m));
            if s.trust.seat(m).is_bound() {
                assert_eq!((now.hp, now.mp), (then.hp, then.mp));
            } else {
                assert_eq!(now.hp, then.hp - then.hp / 10);
            }
        }
        assert_eq!(Snapshot::decode(&back.encode()).unwrap(), back);
        // No build ever allowed this much: a damaged file is still refused.
        let broken = rewritten(bytes, |v| if v > 0 { MAX_RESOURCE + 1 } else { v });
        assert!(Snapshot::decode(&broken).is_err(), "{alter_egos}");
    }
}
