//! Derived archery/marksmanship WS over the ordinary paid projectile channel.
//! All row names and coefficients are authored policy. RWS1 is an aiming tag;
//! RCH1 remains the only owner of target, paid gear and timing. No learned bits.
use crate::{
    inventory::Bag,
    jobs::{Career, Job},
    melee_skills::{self, Skill},
    ranged_combat,
    ranged_gear::Shot,
    weapon_skills::{Definition, Id, TpAxis},
};

pub const SOURCE: &str = include_str!("../content/campaign/ranged-weapon-skills.txt");
pub const RECORD_SIZE: usize = 32;
pub const EVERY: [Id; 10] = [
    Id::BowInitiate,
    Id::BowAdept,
    Id::BowPrecision,
    Id::BowVeteran,
    Id::BowMaster,
    Id::ShotInitiate,
    Id::ShotAdept,
    Id::ShotPrecision,
    Id::ShotVeteran,
    Id::ShotMaster,
];
const LABELS: [&str; 10] = [
    "Bow Initiate",
    "Bow Adept",
    "Bow Precision",
    "Bow Veteran",
    "Bow Master",
    "Shot Initiate",
    "Shot Adept",
    "Shot Precision",
    "Shot Veteran",
    "Shot Master",
];
// Authored tier requirements respect each family's frozen native grade table.
const ARCHERY_THRESHOLDS: [u16; 5] = [5, 40, 100, 175, 200];
const MARKSMANSHIP_THRESHOLDS: [u16; 5] = [5, 40, 100, 175, 225];
const fn def(strength: u16, agility: u16, ftp: [u16; 3], accuracy: [i16; 3]) -> Definition {
    Definition {
        hits: 1,
        tp_axis: if accuracy[0] > 0 {
            TpAxis::Accuracy
        } else {
            TpAxis::Damage
        },
        effect: None,
        wsc: [strength, 0, 0, agility, 0, 0, 0],
        ftp,
        accuracy,
    }
}
const DEFINITIONS: [Definition; 5] = [
    def(200, 200, [1200, 1500, 1800], [0; 3]),
    def(250, 250, [1400, 1700, 2000], [0; 3]),
    def(100, 400, [1500; 3], [10, 20, 30]),
    def(300, 400, [1800, 2200, 2600], [0; 3]),
    def(350, 450, [2100, 2600, 3100], [0; 3]),
];
pub fn index(id: Id) -> Option<usize> {
    EVERY.iter().position(|candidate| *candidate == id)
}
pub fn from_id(value: u16) -> Option<Id> {
    EVERY
        .into_iter()
        .find(|id| id.id() == value)
        .or_else(|| crate::retail_weapon_skills::from_id(value).filter(|id| retail(*id).is_some()))
}
/// re784: a retail archery or marksmanship row (LandSandBoat's table).
fn retail(id: Id) -> Option<&'static crate::retail_weapon_skills::Row> {
    crate::retail_weapon_skills::row(id)
        .filter(|r| matches!(r.family, Skill::Archery | Skill::Marksmanship))
}
/// An authored or retail row of the ranged channel.
pub fn is_ranged(id: Id) -> bool {
    index(id).is_some() || retail(id).is_some()
}
pub fn label(id: Id) -> &'static str {
    LABELS[index(id).expect("ranged WS ID")]
}
pub fn family(id: Id) -> Skill {
    if let Some(r) = retail(id) {
        return r.family;
    }
    if index(id).expect("ranged WS ID") < 5 {
        Skill::Archery
    } else {
        Skill::Marksmanship
    }
}
pub fn threshold(id: Id) -> u16 {
    if let Some(r) = retail(id) {
        return r.level;
    }
    let i = index(id).expect("ranged WS ID");
    if i < 5 {
        ARCHERY_THRESHOLDS[i]
    } else {
        MARKSMANSHIP_THRESHOLDS[i - 5]
    }
}
pub fn definition(id: Id) -> &'static Definition {
    if let Some(r) = retail(id) {
        return &r.definition;
    }
    &DEFINITIONS[index(id).expect("ranged WS ID") % 5]
}
pub fn permitted(id: Id, job: Job) -> bool {
    if let Some(r) = retail(id) {
        return r.permits(job);
    }
    melee_skills::cap(job, 75, family(id)) > 0
}
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}

pub fn validate_definition() -> Result<(), String> {
    let mut lines = SOURCE
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'));
    if lines.next()!=Some("FFXI_RANGED_WEAPON_SKILLS 1")||lines.next()!=Some("record RWS1 revision1 fixed32 aiming-mode-and-spent-tp no-frozen-WSK1-identity-change"){return Err("Unknown ranged WS record".into());}
    for id in EVERY {
        let d = definition(id);
        let expected = format!(
            "ws {} {} {} {} {} {} {}-{}-{} {}-{}-{}",
            id.id(),
            label(id).replace(' ', "_"),
            family(id).key(),
            threshold(id),
            d.wsc[0],
            d.wsc[3],
            d.ftp[0],
            d.ftp[1],
            d.ftp[2],
            d.accuracy[0],
            d.accuracy[1],
            d.accuracy[2]
        );
        if lines.next() != Some(expected.as_str()) {
            return Err("Ranged WS row differs from runtime".into());
        }
        if !Job::ROSTER
            .into_iter()
            .any(|job| melee_skills::cap(job, 75, family(id)) >= threshold(id))
        {
            return Err("Unreachable ranged WS threshold".into());
        }
    }
    if !lines.eq([
        "policy derived-current-earned-family-skill native-main-or-earned-support no-learned-bits no-fee",
        "policy one-hit one-compatible-ammo-and-all-current-TP-at-admission minimum1000 maximum3000 no-refunds-on-cancel",
        "policy RCH1-owns-target-scene-paid-shot-start-heading-windup-aftershot-recovery RWS1-only-while-aiming clear-at-release-cancel-or-arrival",
        "policy release-current-ranged-stats base-max0-launcher-ammo-DMG-plus-fSTR2-plus-floor-STR-WSC-plus-floor-AGI-WSC then-fTP-linear1000-3000",
        "policy ordinary-ranged-distance-ratio-hit-Shield-critical-fuzz-draw-order no-melee-Guard-Parry no-throwing-WS",
        "policy positive-landed-WS-one-normal-delay-TP-return no-ordinary-shot-TP-or-skill-gain geometry-immunity-cancel-draw-no-RNG",
        "policy release-existing-Savagery-then-WarriorsCharge-once completed-miss-or-immunity-consumes-charge cancelled-aim-retains-charge",
        "policy appended-capability-supersedes-frozen-no-rangedWS-line old-WSK1-and-RCH1-records-stay-readable",
    ]){return Err("Unknown ranged WS policy".into());}
    Ok(())
}
pub fn eligibility_for_shot(
    id: Id,
    c: Career,
    skills: melee_skills::State,
    shot: Shot,
) -> Option<&'static str> {
    if !is_ranged(id) {
        return Some("Choose an archery or marksmanship weapon skill");
    }
    let Ok(rules) = crate::job_content::rules_for(c) else {
        return Some("Invalid career rules");
    };
    if c.validate(rules).is_err() || c.main().is_none() {
        return Some("Earned campaign job required");
    }
    if !skills.ranged_enabled() {
        return Some("Starts by itself once you are out of combat");
    }
    if shot.skill != family(id) || shot.consume.is_none() {
        return Some("Equip compatible archery or marksmanship gear and ammunition");
    }
    if crate::ranged_gear::shot(shot.range, shot.ammo, c).ok() != Some(shot) {
        return Some("Ranged weapon or ammunition is ineligible");
    }
    if melee_skills::active_cap(c, shot.skill) == 0 {
        return Some("Native main or earned support ranged skill required");
    }
    if skills.effective(c, shot.skill) < threshold(id) {
        return Some("Earn the required ranged combat skill");
    }
    None
}
pub fn eligibility(
    id: Id,
    c: Career,
    bag: Bag,
    skills: melee_skills::State,
) -> Option<&'static str> {
    if !bag.loadout.enabled() || bag.loadout.validate(bag, c).is_err() {
        return Some("Legal owned ranged equipment required");
    }
    let Ok(shot) = crate::ranged_gear::shot(
        bag.loadout.get(crate::loadout::Slot::Range),
        bag.loadout.get(crate::loadout::Slot::Ammo),
        c,
    ) else {
        return Some("Equip compatible ranged weapon and ammunition");
    };
    if shot.range.is_some_and(|item| bag.count(item) == 0)
        || shot.ammo.is_some_and(|item| bag.count(item) == 0)
    {
        return Some("Carry the equipped launcher and ammunition");
    }
    eligibility_for_shot(id, c, skills, shot)
}
fn interpolate(values: [i32; 3], tp: u16) -> i32 {
    let tp = i32::from(tp.clamp(1000, 3000)) - 1000;
    let i = (tp / 1000).min(1) as usize;
    values[i] + (values[i + 1] - values[i]) * (tp - i as i32 * 1000) / 1000
}
pub fn base_damage(id: Id, tp: u16, a: ranged_combat::Fighter, d: crate::physical::Fighter) -> u32 {
    let row = definition(id);
    let wsc = u32::from(a.strength) * u32::from(row.wsc[0]) / 1000
        + u32::from(a.agility) * u32::from(row.wsc[3]) / 1000;
    let ordinary = (i32::from(a.damage)
        + 2 * crate::physical::fstr(
            a.strength,
            d.stats.get(crate::attributes::Attribute::Vitality),
            a.damage / 9,
        ))
    .max(0) as u32;
    ((u64::from(ordinary + wsc) * interpolate(row.ftp.map(i32::from), tp) as u64) / 1000)
        .min(u64::from(u32::MAX)) as u32
}
pub fn resolve(
    id: Id,
    tp: u16,
    a: ranged_combat::Fighter,
    d: crate::physical::Fighter,
    distance: f32,
    profile: crate::physical::DefenseProfile,
    rng: &mut melee_skills::State,
) -> ranged_combat::Resolution {
    if !is_ranged(id)
        || !(1000..=3000).contains(&tp)
        || !matches!(
            (family(id), a.class),
            (Skill::Archery, crate::ranged_gear::Class::Bow)
                | (
                    Skill::Marksmanship,
                    crate::ranged_gear::Class::Crossbow | crate::ranged_gear::Class::Gun
                )
        )
    {
        return ranged_combat::Resolution {
            hit: false,
            damage: 0,
            defense: None,
        };
    }
    let accuracy = interpolate(definition(id).accuracy.map(i32::from), tp) as i16;
    ranged_combat::resolve_weapon_skill(
        a,
        d,
        distance,
        profile,
        base_damage(id, tp, a, d),
        accuracy,
        rng,
    )
}
#[allow(clippy::too_many_arguments)]
pub fn resolve_ranger(
    id: Id,
    tp: u16,
    a: ranged_combat::Fighter,
    d: crate::physical::Fighter,
    distance: f32,
    profile: crate::physical::DefenseProfile,
    policy: ranged_combat::Policy,
    rng: &mut melee_skills::State,
) -> ranged_combat::Resolution {
    if policy == ranged_combat::Policy::default() {
        return resolve(id, tp, a, d, distance, profile, rng);
    }
    if !is_ranged(id)
        || !(1000..=3000).contains(&tp)
        || !matches!(
            (family(id), a.class),
            (Skill::Archery, crate::ranged_gear::Class::Bow)
                | (
                    Skill::Marksmanship,
                    crate::ranged_gear::Class::Crossbow | crate::ranged_gear::Class::Gun
                )
        )
    {
        return ranged_combat::Resolution {
            hit: false,
            damage: 0,
            defense: None,
        };
    }
    let accuracy = interpolate(definition(id).accuracy.map(i32::from), tp) as i16;
    ranged_combat::resolve_ranger(
        a,
        d,
        distance,
        profile,
        Some(base_damage(id, tp, a, d)),
        accuracy,
        policy,
        rng,
    )
}
pub fn tp_return(shot: Shot) -> u16 {
    melee_skills::tp_for_delay(shot.delay())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Channel {
    id: Option<Id>,
    spent_tp: u16,
}
impl Channel {
    pub fn used(self) -> bool {
        self.id.is_some()
    }
    pub fn pending(self) -> Option<(Id, u16)> {
        self.id.map(|id| (id, self.spent_tp))
    }
    pub fn begin(&mut self, id: Id, tp: u16, shot: Shot) -> Result<bool, String> {
        if self.used() {
            return Ok(false);
        }
        if !is_ranged(id)
            || !(1000..=3000).contains(&tp)
            || shot.skill != family(id)
            || shot.consume.is_none()
            || crate::ranged_gear::shot_definition(shot.range, shot.ammo).ok() != Some(shot)
        {
            return Err("Invalid ranged WS admission snapshot".into());
        }
        *self = Self {
            id: Some(id),
            spent_tp: tp,
        };
        Ok(true)
    }
    pub fn clear(&mut self) -> bool {
        let used = self.used();
        *self = Self::default();
        used
    }
    pub fn validate(
        self,
        projectile: ranged_combat::State,
        c: Career,
        bag: Bag,
        scene: u64,
        skills: melee_skills::State,
    ) -> Result<(), String> {
        if !self.used() {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Empty ranged WS retains TP".into())
            };
        }
        projectile.validate(c, bag, scene, skills)?;
        let (id, tp) = self.pending().unwrap();
        if !projectile.aiming() || !(1000..=3000).contains(&tp) {
            return Err("Ranged WS mode requires its paid aiming channel".into());
        }
        let paid = projectile
            .pending()
            .ok_or("Ranged WS lacks its paid shot")?;
        if let Some(reason) = eligibility_for_shot(id, c, skills, paid.shot) {
            return Err(reason.into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut bytes = [0; RECORD_SIZE];
        let Some((id, tp)) = self.pending() else {
            return bytes;
        };
        bytes[..4].copy_from_slice(b"RWS1");
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        bytes[8..16].copy_from_slice(&identity().to_le_bytes());
        bytes[16..18].copy_from_slice(&id.id().to_le_bytes());
        bytes[18..20].copy_from_slice(&tp.to_le_bytes());
        bytes
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid ranged WS record extent".into());
        }
        if bytes.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        if &bytes[..4] != b"RWS1"
            || bytes[4..8] != 1u32.to_le_bytes()
            || bytes[8..16] != identity().to_le_bytes()
            || bytes[20..].iter().any(|n| *n != 0)
        {
            return Err("Unknown ranged WS record; preserve save".into());
        }
        let id = from_id(u16::from_le_bytes(bytes[16..18].try_into().unwrap()))
            .ok_or("Unknown ranged WS ID")?;
        let tp = u16::from_le_bytes(bytes[18..20].try_into().unwrap());
        if !(1000..=3000).contains(&tp) {
            return Err("Ranged WS paid TP out of range".into());
        }
        Ok(Self {
            id: Some(id),
            spent_tp: tp,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{inventory::Item, loadout::Slot};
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
    fn skills(c: Career, family: Skill, threshold: u16) -> melee_skills::State {
        assert!(
            melee_skills::active_cap(c, family) >= threshold,
            "fixture target exceeds the earned native/support family cap"
        );
        let mut s = melee_skills::State::default();
        s.adopt(c, [0; 4]).unwrap();
        s.adopt_extension(c, true).unwrap();
        s.adopt_defense(c, true).unwrap();
        s.adopt_ranged(c, true).unwrap();
        for _ in 0..20_000 {
            if s.effective(c, family) >= threshold {
                return s;
            }
            s.train(c, family, 75);
        }
        panic!("fixture failed to earn ranged skill threshold")
    }
    fn bag(c: Career) -> Bag {
        let mut b = Bag::default();
        b.enable_loadout(c, crate::journey::Journey::Available)
            .unwrap();
        assert!(b.add(Item::Shortbow, 1));
        assert!(b.add(Item::StoneArrow, 1));
        assert!(b.equip_slot(Slot::Range, Some(Item::Shortbow), c));
        assert!(b.equip_slot(Slot::Ammo, Some(Item::StoneArrow), c));
        b
    }
    fn fighters() -> (ranged_combat::Fighter, crate::physical::Fighter) {
        (
            ranged_combat::Fighter {
                level: 75,
                attack: 300,
                accuracy: 300,
                strength: 70,
                agility: 80,
                damage: 50,
                class: crate::ranged_gear::Class::Bow,
                damage_limit: 0,
            },
            crate::physical::Fighter {
                level: 75,
                stats: crate::attributes::Values([60; 7]),
                damage: 30,
                rank: 3,
                attack: 200,
                defense: 200,
                accuracy: 200,
                evasion: 200,
                staff: false,
                critical: false,
                critical_bonus: 0,
                critical_evasion: 0,
                critical_damage: 0,
                critical_defense: 0,
                damage_limit: 0,
                immune: false,
            },
        )
    }
    #[test]
    fn ranged_rows_are_derived_reachable_and_do_not_widen_frozen_catalog() {
        validate_definition().unwrap();
        assert_eq!(crate::weapon_skills::Id::ALL.len(), 8);
        assert_eq!(threshold(Id::BowMaster), 200);
        assert_eq!(threshold(Id::ShotMaster), 225);
        for id in EVERY {
            assert_eq!(Id::from_id(id.id()).unwrap(), id);
            assert_eq!(id.name(), label(id));
            assert_eq!(id.family(), family(id));
            assert_eq!(id.required_skill(), threshold(id));
            assert!(Job::ROSTER
                .into_iter()
                .any(|job| melee_skills::cap(job, 75, family(id)) >= threshold(id)));
        }
        assert_eq!(from_id(42070), None);
        assert_eq!(from_id(Skill::Throwing as u16), None);
    }
    #[test]
    fn admission_requires_earned_skill_and_channel_accepts_consumed_last_arrow() {
        let c = career(Job::Warrior, 50);
        let s = skills(c, Skill::Archery, 5);
        let mut b = bag(c);
        assert_eq!(eligibility(Id::BowInitiate, c, b, s), None);
        assert!(eligibility(Id::BowAdept, c, b, s).is_some());
        assert!(eligibility(Id::ShotInitiate, c, b, s).is_some());
        let shot =
            crate::ranged_gear::shot(b.loadout.get(Slot::Range), b.loadout.get(Slot::Ammo), c)
                .unwrap();
        let mut channel = Channel::default();
        assert!(channel.begin(Id::BowInitiate, 2400, shot).unwrap());
        b.pay_projectile(Item::StoneArrow).unwrap();
        assert_eq!(b.count(Item::StoneArrow), 0);
        assert_eq!(b.loadout.get(Slot::Ammo), None);
        let mut projectile = ranged_combat::State::default();
        projectile
            .begin(42, 123, shot, glam::Vec3::ZERO, 0.)
            .unwrap();
        channel.validate(projectile, c, b, 42, s).unwrap();
        let paid = Channel::decode(&channel.encode()).unwrap();
        assert_eq!(channel, paid);
        assert!(!channel.begin(Id::BowInitiate, 3000, shot).unwrap());
        for _ in 1..ranged_combat::aim_ticks(shot) {
            assert_eq!(projectile.tick(), None);
        }
        assert!(projectile.tick().is_some());
        assert!(
            channel.validate(projectile, c, b, 42, s).is_err(),
            "WS mode must clear on paid release"
        );
        assert_eq!(channel.pending(), Some((Id::BowInitiate, 2400)));
        assert!(channel.clear());
        assert!(!channel.clear());
        channel.validate(projectile, c, b, 42, s).unwrap();
        assert_eq!(b.count(Item::StoneArrow), 0, "release never debits again");
    }
    #[test]
    fn cancelled_aim_keeps_paid_projectile_recovery_and_clears_only_ws_mode() {
        let c = career(Job::Warrior, 50);
        let s = skills(c, Skill::Archery, 5);
        let mut b = bag(c);
        let shot =
            crate::ranged_gear::shot(b.loadout.get(Slot::Range), b.loadout.get(Slot::Ammo), c)
                .unwrap();
        let mut projectile = ranged_combat::State::default();
        projectile
            .begin(42, 123, shot, glam::Vec3::ZERO, 0.)
            .unwrap();
        let mut channel = Channel::default();
        channel.begin(Id::BowInitiate, 1000, shot).unwrap();
        b.pay_projectile(Item::StoneArrow).unwrap();
        assert!(projectile.cancel());
        assert!(channel.clear());
        assert_eq!(projectile.remaining(), ranged_combat::RECOVERY);
        channel.validate(projectile, c, b, 42, s).unwrap();
        assert_eq!(b.count(Item::StoneArrow), 0);
        for _ in 0..ranged_combat::RECOVERY {
            assert_eq!(projectile.tick(), None);
        }
        assert!(projectile.idle());
    }
    #[test]
    fn invalid_mode_geometry_immunity_and_throwing_never_consume_rng() {
        let c = career(Job::Warrior, 50);
        let mut rng = skills(c, Skill::Archery, 5);
        let before = rng;
        let (a, d) = fighters();
        for (id, tp, distance, defender) in [
            (Id::BowInitiate, 999, 10., d),
            (Id::BowInitiate, 1000, 26., d),
            (Id::BowInitiate, 1000, f32::NAN, d),
            (
                Id::BowInitiate,
                1000,
                10.,
                crate::physical::Fighter { immune: true, ..d },
            ),
            (Id::ShotInitiate, 1000, 10., d),
        ] {
            assert_eq!(
                resolve(id, tp, a, defender, distance, Default::default(), &mut rng).damage,
                0
            );
            assert_eq!(rng, before);
        }
    }
    #[test]
    fn ranged_tp_damage_and_accuracy_axes_share_current_stat_resolution() {
        let c = career(Job::Warrior, 50);
        let rng = skills(c, Skill::Archery, 5);
        let (a, d) = fighters();
        assert!(base_damage(Id::BowMaster, 3000, a, d) > base_damage(Id::BowMaster, 1000, a, d));
        assert_eq!(
            base_damage(Id::BowPrecision, 1000, a, d),
            base_damage(Id::BowPrecision, 3000, a, d)
        );
        assert!(
            base_damage(
                Id::BowInitiate,
                1000,
                ranged_combat::Fighter { strength: 100, ..a },
                d
            ) > base_damage(Id::BowInitiate, 1000, a, d)
        );
        // At a 1.0 fTP with no WSC, the shared helper must be exactly the
        // ordinary shot, including critical, shield and saved stream position.
        let ordinary = (i32::from(a.damage)
            + 2 * crate::physical::fstr(
                a.strength,
                d.stats.get(crate::attributes::Attribute::Vitality),
                a.damage / 9,
            ))
        .max(0) as u32;
        let mut stream = rng;
        for _ in 0..128 {
            let mut old = stream;
            let mut new = stream;
            assert_eq!(
                ranged_combat::resolve(a, d, 10., Default::default(), &mut old),
                ranged_combat::resolve_weapon_skill(
                    a,
                    d,
                    10.,
                    Default::default(),
                    ordinary,
                    0,
                    &mut new
                )
            );
            assert_eq!(old, new);
            stream.roll(100);
        }
        let mut zero = Channel::default();
        let shot =
            crate::ranged_gear::shot(Some(Item::Shortbow), Some(Item::StoneArrow), c).unwrap();
        assert!(zero.begin(Id::BowInitiate, 999, shot).is_err());
        assert!(!zero.used());
    }
    #[test]
    fn ranged_mode_codec_rejects_forged_tp_identity_padding_and_melee_ids() {
        assert_eq!(
            Channel::decode(&[0; RECORD_SIZE]).unwrap(),
            Channel::default()
        );
        let c = career(Job::Warrior, 50);
        let shot =
            crate::ranged_gear::shot(Some(Item::Shortbow), Some(Item::StoneArrow), c).unwrap();
        let mut mode = Channel::default();
        mode.begin(Id::BowInitiate, 1000, shot).unwrap();
        for at in [0, 4, 8, 20, 31] {
            let mut bytes = mode.encode();
            bytes[at] ^= 1;
            assert!(Channel::decode(&bytes).is_err());
        }
        let mut bytes = mode.encode();
        bytes[16..18].copy_from_slice(&Id::HardSlash.id().to_le_bytes());
        assert!(Channel::decode(&bytes).is_err());
        let mut bytes = mode.encode();
        bytes[18..20].copy_from_slice(&999u16.to_le_bytes());
        assert!(Channel::decode(&bytes).is_err());
    }
    #[test]
    fn both_families_have_all_five_tiers_reachable_with_earned_skill_and_legal_gear() {
        let c = career(Job::Thief, 75);
        for family in [Skill::Archery, Skill::Marksmanship] {
            let highest = if family == Skill::Archery {
                Id::BowMaster
            } else {
                Id::ShotMaster
            };
            let s = skills(c, family, threshold(highest));
            let mut b = Bag::default();
            b.enable_loadout(c, crate::journey::Journey::Available)
                .unwrap();
            let (range, ammo) = if family == Skill::Archery {
                (Item::Shortbow, Item::StoneArrow)
            } else {
                (Item::decode(17257).unwrap(), Item::decode(17340).unwrap())
            };
            assert!(b.add(range, 1));
            assert!(b.add(ammo, 1));
            assert!(b.equip_slot(Slot::Range, Some(range), c));
            assert!(b.equip_slot(Slot::Ammo, Some(ammo), c));
            for id in EVERY.into_iter().filter(|id| super::family(*id) == family) {
                assert_eq!(eligibility(id, c, b, s), None, "{}", label(id));
            }
        }
    }
}
