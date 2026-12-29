//! Explicit five-family skill/physical policy. SKL1/MEL1 sources, records and
//! old progress remain frozen; this context adds no RNG or automatic grants.
use crate::{
    jobs::{Career, Job},
    melee_skills::Skill,
};
pub const SOURCE: &str = include_str!("../content/campaign/combat-skills-extension.txt");
pub const RECORD_SIZE: usize = 256;
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.lines().filter(|l| !l.starts_with('#')).eq([
        "FFXI_COMBAT_SKILLS_EXTENSION 1",
        "skill greatsword B+ -- -- -- -- --",
        "skill axe A- -- -- -- -- --",
        "skill greataxe A+ -- -- -- -- --",
        "skill scythe B+ -- -- E -- --",
        "skill polearm B- -- -- -- -- --",
        "policy SKX1 revision1 fixed256 requires-SKL1-ATS1-MEL1 zero-new-skills preserve-old-records-and-rng no-resource-or-skill-grants",
        "policy native-ranks-and-earned-support-max frozen-grade-caps shared-SKL1-stream same-hit-and-skill-gain-policy",
        "policy new-twohand-greatsword-greataxe-scythe-polearm floor-three-quarters-STR-DEX cRatio-cap2250 axe-half-STR-DEX-cap2000",
        "policy new-family-ordinary-autoattack-only one-hit-per-round no-added-weaponskill ordinary-and-companion-recipient-policies-retained",
        "policy owned-weapon-DMG-fSTR-pDIF-critical-shared no-damage-draw-on-miss-range-immunity-cancel-terminal pause-freeze-travel-retain",
    ]) { return Err("Unknown extra combat skill policy".into()); }
    Ok(())
}
pub fn identity() -> u64 {
    let mut bytes = SOURCE.as_bytes().to_vec();
    bytes.extend(crate::melee_skills::identity().to_le_bytes());
    bytes.extend(crate::physical::identity().to_le_bytes());
    crate::area::fingerprint(&bytes)
}
pub fn rank(job: Job, skill: Skill) -> Option<&'static str> {
    // Roster-only jobs are graded only by the appended roster table.
    if job.frozen().is_none() {
        return crate::roster_ranks::grade(job, skill);
    }
    match (job, skill) {
        (Job::Warrior, Skill::GreatSword | Skill::Scythe) => Some("B+"),
        (Job::Warrior, Skill::Axe) => Some("A-"),
        (Job::Warrior, Skill::GreatAxe) => Some("A+"),
        (Job::Warrior, Skill::Polearm) => Some("B-"),
        (Job::BlackMage, Skill::Scythe) => Some("E"),
        _ => None,
    }
}
pub fn cap(job: Job, level: u8, skill: Skill) -> u16 {
    rank(job, skill).map_or(0, |r| crate::melee_skills::grade_cap(r, level))
}
pub fn two_handed(skill: Skill) -> bool {
    matches!(
        skill,
        Skill::GreatSword | Skill::GreatAxe | Skill::Scythe | Skill::Polearm
    )
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Progress {
    pub enabled: bool,
    pub values: [u16; 5],
}
impl Progress {
    pub fn validate(self, c: Career, old_enabled: bool) -> Result<(), String> {
        validate_definition()?;
        if !self.enabled {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Unused extended skills contain progress".into())
            };
        }
        if !old_enabled || !crate::campaign::nation_play(c.campaign()) {
            return Err("Extended skills require campaign SKL1".into());
        }
        for (i, skill) in Skill::EXTENDED.into_iter().enumerate() {
            let maximum = Job::ROSTER
                .into_iter()
                .map(|j| {
                    c.progress(j, crate::job_content::rules_for(c).unwrap())
                        .map(|p| cap(j, p.level, skill))
                })
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .max()
                .unwrap_or(0)
                * 10;
            if self.values[i] > maximum {
                return Err("Extended skill exceeds earned career caps".into());
            }
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.enabled {
            return b;
        }
        b[..4].copy_from_slice(b"SKX1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        let mut count = 0usize;
        for (skill, value) in Skill::EXTENDED.into_iter().zip(self.values) {
            if value == 0 {
                continue;
            }
            let at = 32 + count * 4;
            b[at..at + 2].copy_from_slice(&(skill as u16).to_le_bytes());
            b[at + 2..at + 4].copy_from_slice(&value.to_le_bytes());
            count += 1;
        }
        b[16..18].copy_from_slice(&(count as u16).to_le_bytes());
        b
    }
    pub fn decode(b: &[u8], c: Career, old_enabled: bool) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid extended skill extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        let count = usize::from(u16::from_le_bytes(b[16..18].try_into().unwrap()));
        if &b[..4] != b"SKX1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || count > 5
            || b[18..32].iter().any(|v| *v != 0)
            || b[32 + count * 4..].iter().any(|v| *v != 0)
        {
            return Err("Unknown extended skill revision/identity/padding".into());
        }
        let mut progress = Self {
            enabled: true,
            ..Self::default()
        };
        let mut previous = 0;
        for i in 0..count {
            let at = 32 + i * 4;
            let id = u16::from_le_bytes(b[at..at + 2].try_into().unwrap());
            let value = u16::from_le_bytes(b[at + 2..at + 4].try_into().unwrap());
            let index = Skill::EXTENDED
                .iter()
                .position(|s| *s as u16 == id)
                .ok_or("Unknown extended skill ID")?;
            if id <= previous || value == 0 {
                return Err("Unsorted/duplicate/empty extended skill entry".into());
            }
            progress.values[index] = value;
            previous = id;
        }
        progress.validate(c, old_enabled)?;
        Ok(progress)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        inventory::{Bag, Item},
        melee_skills,
        storage::Storage,
    };
    fn career(job: Job, level: u8) -> Career {
        let mut c =
            Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
        if level > 50 {
            c.unlock_first_limit_break().unwrap();
            c.unlock_mountains().unwrap();
            c.unlock_crests().unwrap();
            c.unlock_clouds().unwrap();
            c.unlock_stars().unwrap();
        }
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c
    }
    fn skills(c: Career) -> melee_skills::State {
        let mut s = melee_skills::State::default();
        s.adopt(c, [0; 4]).unwrap();
        s
    }
    #[test]
    fn skx1_sourced_native_ranks_and_frozen_caps_cover_all_six_jobs() {
        validate_definition().unwrap();
        for (skill, at1, at50, at75) in [
            (Skill::GreatSword, 5, 147, 256),
            (Skill::Axe, 6, 153, 269),
            (Skill::GreatAxe, 6, 153, 276),
            (Skill::Scythe, 5, 147, 256),
            (Skill::Polearm, 5, 147, 240),
        ] {
            for (level, expected) in [(1, at1), (50, at50), (75, at75)] {
                assert_eq!(cap(Job::Warrior, level, skill), expected);
            }
            for job in [Job::Monk, Job::WhiteMage, Job::RedMage, Job::Thief] {
                assert_eq!(cap(job, 75, skill), 0);
            }
            if skill != Skill::Scythe {
                assert_eq!(cap(Job::BlackMage, 75, skill), 0);
            }
        }
        assert_eq!(
            [1, 50, 75].map(|l| cap(Job::BlackMage, l, Skill::Scythe)),
            [4, 126, 200]
        );
        assert_eq!(melee_skills::identity(), 0x556e452d0539adec);
        assert_eq!(crate::physical::identity(), 0xd9b2c3e2d92a9557);
        assert_eq!(Skill::ALL.map(|s| s as u8), [1, 2, 3, 11, 12, 29]);
    }
    #[test]
    fn skx1_adoption_is_atomic_zero_and_preserves_old_prefix_and_saved_stream() {
        let c = career(Job::Warrior, 75);
        let mut s = skills(c);
        s.train(c, Skill::Sword, 50);
        s.roll(73);
        let before = s;
        assert!(s.adopt_extension(c, false).is_err());
        assert_eq!(s, before);
        let prefix = s.encode();
        assert!(s.adopt_extension(c, true).unwrap());
        assert_eq!(s.encode(), prefix);
        assert!(Skill::EXTENDED.into_iter().all(|skill| s.raw(skill) == 0));
        let adopted = s;
        assert!(!s.adopt_extension(c, true).unwrap());
        assert_eq!(s, adopted);
        let mut old = melee_skills::State::decode(&prefix, c).unwrap();
        assert_eq!(s.sample_below(1_000_001), old.sample_below(1_000_001));
        assert_eq!(s.encode(), old.encode());
        assert!(s
            .validate_extension_context(c, Bag::default(), Storage::default(), true, true)
            .is_ok());
        for (a, p) in [(false, true), (true, false), (false, false)] {
            assert!(s
                .validate_extension_context(c, Bag::default(), Storage::default(), a, p)
                .is_err());
        }
        let mut disabled = melee_skills::State::default();
        assert!(disabled.adopt_extension(c, true).is_err());
        assert_eq!(disabled, melee_skills::State::default());
    }
    #[test]
    fn skx1_strict_separate_codec_rejects_padding_unknown_ids_earned_caps_and_failed_restore_atomically(
    ) {
        let c = career(Job::Warrior, 75);
        let mut s = skills(c);
        s.adopt_extension(c, true).unwrap();
        let p = Progress {
            enabled: true,
            values: [50, 60, 70, 80, 90],
        };
        s.restore_extension(&p.encode(), c).unwrap();
        assert_eq!(s.encode_extension(), p.encode());
        let saved = s;
        let mut resumed = melee_skills::State::decode(&s.encode(), c).unwrap();
        assert!(!resumed.extension_enabled());
        resumed.restore_extension(&s.encode_extension(), c).unwrap();
        assert_eq!(resumed, s);
        for at in (0..16).chain(18..32).chain(52..RECORD_SIZE) {
            let mut b = p.encode();
            b[at] ^= 1;
            assert!(s.restore_extension(&b, c).is_err(), "offset{at}");
            assert_eq!(s, saved);
        }
        let mut b = p.encode();
        b[16..18].copy_from_slice(&6u16.to_le_bytes());
        assert!(s.restore_extension(&b, c).is_err());
        for id in [0u16, 1, 3, 9, 11, 29, u16::MAX] {
            let mut b = p.encode();
            b[32..34].copy_from_slice(&id.to_le_bytes());
            assert!(s.restore_extension(&b, c).is_err());
            assert_eq!(s, saved);
        }
        let mut b = p.encode();
        b[36..38].copy_from_slice(&4u16.to_le_bytes());
        assert!(s.restore_extension(&b, c).is_err());
        let mut b = p.encode();
        b[34..36].copy_from_slice(&0u16.to_le_bytes());
        assert!(s.restore_extension(&b, c).is_err());
        let mut b = p.encode();
        b[34..36].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(s.restore_extension(&b, c).is_err());
        assert!(s.restore_extension(&p.encode()[..255], c).is_err());
        assert!(s.restore_extension(&[0; 257], c).is_err());
        assert_eq!(s, saved);
        let mut b = s.encode();
        b[24..26].copy_from_slice(&1u16.to_le_bytes());
        b[32..34].copy_from_slice(&4u16.to_le_bytes());
        b[34..36].copy_from_slice(&1u16.to_le_bytes());
        assert!(
            melee_skills::State::decode(&b, c).is_err(),
            "old decoder acquired a new key"
        );
    }
    #[test]
    fn skx1_new_training_shares_old_rng_and_ineligible_or_disabled_training_draws_nothing() {
        let c = career(Job::Warrior, 75);
        let mut s = skills(c);
        let before = s;
        assert_eq!(s.train(c, Skill::Axe, 75), 0);
        assert_eq!(s, before);
        s.adopt_extension(c, true).unwrap();
        for skill in Skill::EXTENDED {
            let mut expected = s;
            let gain = if expected.roll(50) {
                expected.sample_below(5) as u16 + 1
            } else {
                0
            };
            assert_eq!(s.train(c, skill, 75), gain);
            assert_eq!(s.raw(skill), gain);
            assert_eq!(&s.encode()[16..24], &expected.encode()[16..24]);
            assert!(Skill::ALL.into_iter().all(|v| s.raw(v) == 0));
        }
        let c = career(Job::BlackMage, 75);
        let mut s = skills(c);
        s.adopt_extension(c, true).unwrap();
        let before = s;
        for skill in [
            Skill::GreatSword,
            Skill::Axe,
            Skill::GreatAxe,
            Skill::Polearm,
        ] {
            assert_eq!(s.train(c, skill, 75), 0);
        }
        assert_eq!(s, before);
        for _ in 0..100 {
            s.train(c, Skill::Scythe, 75);
        }
        assert!(s.raw(Skill::Scythe) > 0);
    }
    #[test]
    fn skx1_earned_support_caps_and_storage_gates_retain_character_global_progress() {
        let mut c = career(Job::Warrior, 50);
        assert!(c.accept_elder_memories().unwrap());
        let mut bag = Bag::default();
        for item in crate::support_job::ITEMS {
            assert!(bag.add(item, 1));
            assert_eq!(c.trade_elder_memories(&mut bag), Some(item));
        }
        assert!(c.observe_support_zone());
        let mut s = skills(c);
        s.adopt_extension(c, true).unwrap();
        s.restore_extension(
            &Progress {
                enabled: true,
                values: [0, 1000, 0, 1400, 0],
            }
            .encode(),
            c,
        )
        .unwrap();
        let context = crate::jobs::ChangeContext {
            alive: true,
            at_job_change_location: true,
            ..Default::default()
        };
        c.change_main(
            Job::BlackMage,
            context,
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(25)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        assert!(c.select_support(Some(Job::Warrior), context).unwrap());
        assert_eq!(s.effective(c, Skill::Axe), 78, "earned WAR25 support cap");
        assert_eq!(
            s.effective(c, Skill::Scythe),
            74,
            "the higher of BLM25's and WAR25's Scythe caps"
        );
        assert_eq!(s.raw(Skill::Axe), 1000);
        assert_eq!(s.raw(Skill::Scythe), 1400);
        let before = s;
        assert_eq!(s.train(c, Skill::Axe, 75), 0);
        assert_eq!(s, before);
        s.validate(c).unwrap();
        assert!(bag.add(Item::BronzeAxe, 1));
        let old = skills(c);
        assert!(old
            .validate_extension_context(c, bag, Storage::default(), true, true)
            .is_err());
        let mut stored = Storage::default();
        assert!(stored.transfer(&mut bag, Item::BronzeAxe, 1, 1, true));
        assert_eq!(bag.count(Item::BronzeAxe), 0);
        assert!(old
            .validate_extension_context(c, bag, stored, true, true)
            .is_err());
        assert!(s
            .validate_extension_context(c, bag, stored, true, true)
            .is_ok());
    }
    #[test]
    fn skx1_owned_new_families_use_actual_physical_class_and_skip_damage_draws_on_miss_range_or_immunity(
    ) {
        let world = crate::collision::CollisionWorld::new([
            [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
            [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
        ]);
        let authority = crate::authority::Authority::new(world, glam::Vec2::ZERO).unwrap();
        // Adoption never revises an existing MEL1 weapon's combat terms.
        let mut old = authority.state().clone();
        old.career = career(Job::Warrior, 75);
        old.inventory = Bag::default();
        old.inventory.add(Item::OnionSword, 1);
        old.inventory.weapon = Some(Item::OnionSword);
        old.tactical = crate::tactical::Tactical::start(old.career).unwrap();
        old.tactical.adopt_melee(old.career, [0; 4]).unwrap();
        let fighter = crate::physical::player(&old);
        let prefix = old.tactical.skills.encode();
        old.tactical
            .skills
            .adopt_extension(old.career, true)
            .unwrap();
        assert_eq!(crate::physical::player(&old), fighter);
        assert_eq!(old.tactical.skills.encode(), prefix);
        for item in [
            Item::Claymore,
            Item::BronzeAxe,
            Item::ButterflyAxe,
            Item::BronzeZaghnal,
            Item::Harpoon,
        ] {
            let mut state = authority.state().clone();
            state.career = career(Job::Warrior, 75);
            state.inventory = Bag::default();
            state
                .inventory
                .enable_loadout(state.career, crate::journey::Journey::Available)
                .unwrap();
            assert!(state.inventory.add(item, 1));
            assert!(state.inventory.equip(Some(item), state.career));
            state.tactical = crate::tactical::Tactical::start(state.career).unwrap();
            state.tactical.adopt_melee(state.career, [0; 4]).unwrap();
            state
                .party_battle
                .attributes
                .adopt(state.career, state.inventory, true)
                .unwrap();
            state
                .party_battle
                .physical
                .adopt(
                    state.career,
                    state.party_battle.attributes,
                    state.tactical.skills,
                    true,
                )
                .unwrap();
            state
                .tactical
                .skills
                .adopt_extension(state.career, true)
                .unwrap();
            state
                .tactical
                .skills
                .restore_extension(
                    &Progress {
                        enabled: true,
                        values: [1000; 5],
                    }
                    .encode(),
                    state.career,
                )
                .unwrap();
            let family = melee_skills::weapon(state.inventory);
            let f = crate::physical::player(&state);
            let w = crate::equipment::definition(item).unwrap();
            assert_eq!(f.damage, w.damage);
            assert_eq!(f.rank, w.damage / 9);
            assert_eq!(f.staff, two_handed(family));
            let factor = |v: u16| if two_handed(family) { v * 3 / 4 } else { v / 2 };
            assert_eq!(
                f.attack,
                108 + factor(f.stats.get(crate::attributes::Attribute::Strength))
            );
            assert_eq!(
                f.accuracy,
                100 + factor(f.stats.get(crate::attributes::Attribute::Dexterity))
            );
            assert_eq!(
                crate::physical::ratio(u16::MAX, 1, 75, 75, f.staff),
                if two_handed(family) { 2250 } else { 2000 }
            );
            assert_eq!(
                crate::campaign_timing::hands(state.career, state.inventory),
                1
            );
            for mode in 0..4 {
                let mut r = crate::practice::Round::default();
                assert!(r.attack_with_hands(20, w.client_delay, 1));
                r.player_swing = Some(14);
                if mode == 3 {
                    r.set_barrier(crate::shadow_battle::Barrier::Physical);
                }
                let duel = crate::physical::duel(&state, r, None).unwrap();
                let mut rng = state.tactical.skills;
                let initial = rng;
                let mut expected = rng;
                let damage = if mode == 0 {
                    duel.resolve(true, &mut expected).min(r.enemy_hp)
                } else {
                    0
                };
                let e = r.tick_resolved_events(
                    mode != 2,
                    false,
                    false,
                    30,
                    (true, 999),
                    false,
                    ([mode != 1, true], true),
                    999,
                    999,
                    false,
                    1,
                    |out, _| {
                        assert!(out);
                        duel.resolve(out, &mut rng)
                    },
                    |n| n,
                );
                assert_eq!(e[0].unwrap().amount, damage);
                assert_eq!(rng, expected);
                if mode != 0 {
                    assert_eq!(rng, initial);
                }
            }
            let mut absent = skills(state.career);
            assert!(absent
                .validate_extension_context(
                    state.career,
                    state.inventory,
                    Storage::default(),
                    true,
                    true
                )
                .is_err());
            absent.adopt_extension(state.career, true).unwrap();
            assert!(absent
                .validate_extension_context(
                    state.career,
                    state.inventory,
                    Storage::default(),
                    true,
                    true
                )
                .is_ok());
        }
    }
}
