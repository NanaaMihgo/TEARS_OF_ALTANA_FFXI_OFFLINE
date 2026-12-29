//! Shared visible attributes. Primary early calculator tables are retained with
//! their stated accuracy limit; post50 extrapolation is explicitly approximate.
use crate::{
    inventory::Bag,
    jobs::{Career, Job},
    loadout::Slot,
    storage::Storage,
};
use std::sync::OnceLock;
pub const SOURCE: &str = include_str!("../content/campaign/attributes.txt");
pub const RECORD_SIZE: usize = 64;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Attribute {
    Strength,
    Dexterity,
    Vitality,
    Agility,
    Intelligence,
    Mind,
    Charisma,
}
impl Attribute {
    pub const ALL: [Self; 7] = [
        Self::Strength,
        Self::Dexterity,
        Self::Vitality,
        Self::Agility,
        Self::Intelligence,
        Self::Mind,
        Self::Charisma,
    ];
    pub fn label(self) -> &'static str {
        ["STR", "DEX", "VIT", "AGI", "INT", "MND", "CHR"][self as usize]
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Race {
    Hume = 1,
    Elvaan,
    Tarutaru,
    Mithra,
    Galka,
}
impl Race {
    pub const ALL: [Self; 5] = [
        Self::Hume,
        Self::Elvaan,
        Self::Tarutaru,
        Self::Mithra,
        Self::Galka,
    ];
}
struct Tables {
    grades: [(u16, u16); 7],
    races: [[usize; 7]; 5],
    jobs: [[usize; 7]; 6],
}
fn tables() -> Result<&'static Tables, String> {
    static DATA: OnceLock<Result<Tables, String>> = OnceLock::new();
    DATA.get_or_init(||{
        let lines=SOURCE.lines().collect::<Vec<_>>();
        if lines.len()!=26 || lines[..3]!=["FFXI_ATTRIBUTES 1","record ATS1 revision1 fixed64 Hume-current-appearance-only no-resource-refill","stats STR DEX VIT AGI INT MND CHR"] {
            return Err("Unknown attribute policy".into());
        }
        let mut out=Tables{grades:[(0,0);7],races:[[0;7];5],jobs:[[0;7];6]};
        for (i,row) in lines[3..10].iter().enumerate() {
            let f=row.split_whitespace().collect::<Vec<_>>();
            if f.len()!=4 || f[0]!="grade" || f[1].as_bytes()!=[b'A'+i as u8] {return Err("Unknown attribute grade".into());}
            let base=f[2].parse::<u16>().map_err(|_|"Attribute base")?;
            let scale=f[3].parse::<u16>().map_err(|_|"Attribute scale")?;
            if !(1..=10).contains(&base) || !(1..=20).contains(&scale) {return Err("Attribute grade bound".into());}out.grades[i]=(base,scale);
        }
        for (index,row) in lines[10..21].iter().enumerate() {
            let f=row.split_whitespace().collect::<Vec<_>>();
            let names=["Hume","Elvaan","Tarutaru","Mithra","Galka","WAR","MNK","WHM","BLM","RDM","THF"];
            if f.len()!=9 || f[0]!=if index<5 {"race"}else{"job"} || f[1]!=names[index] {return Err("Unknown attribute race/job row".into());}
            let mut values=[0;7];
            for (n,v) in f[2..].iter().enumerate() {if v.len()!=1 || !(b'A'..=b'G').contains(&v.as_bytes()[0]) {return Err("Invalid attribute rank".into());} values[n]=usize::from(v.as_bytes()[0]-b'A');}
            if index<5 {out.races[index]=values;}else{out.jobs[index-5]=values;}
        }
        if !lines[21..].iter().copied().eq([
            "policy grade-base-plus-floor-scale20-times-level-minus1 floor-each-contribution support-half-selected-earned-level solo-support-suppressed",
            "policy primary-calculator-accurate-through50 higher-level-linear-extrapolation-uncertain mark-approx no-hp-mp-rule-change",
            "policy total-base-plus-equipped-signed-modifiers clamp1-through999 equipped-copies-only old-equipment-identities-retained",
            "policy current-player-and-companions-Hume-stat-profile race-data-not-presentation-support no-gear-grant no-old-save-auto-adoption",
            "policy stoneskin-completion-mind Chakra-two-times-vitality before-hp-cap full-physical-and-other-magic-consumers-incomplete",
        ]) {return Err("Unknown attribute application policy".into());}Ok(out)
    }).as_ref().map_err(Clone::clone)
}
pub fn validate_definition() -> Result<(), String> {
    tables()?;
    crate::stat_gear::catalog()?;
    Ok(())
}
pub fn identity() -> u64 {
    crate::area::fingerprint(&[SOURCE.as_bytes(), crate::stat_gear::SOURCE.as_bytes()].concat())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Values(pub [u16; 7]);
impl Values {
    pub fn get(self, a: Attribute) -> u16 {
        self.0[a as usize]
    }
}
/// Main/support levels are validated by Career. Level0 omits the support job.
pub fn base(race: Race, job: Job, level: u8, support: Option<(Job, u8)>) -> Values {
    assert!((1..=crate::post75::MAX_LEVEL).contains(&level));
    // re791: above 75 the level-75 values stay and every attribute gains
    // retail's character-wide points (`post75::attribute_rise`).
    let rise = crate::post75::attribute_rise(level);
    let level = level.min(crate::post75::FROZEN_LEVEL);
    let t = tables().expect("validated attributes");
    let value = |rank: usize, l: u8| {
        let (b, s) = t.grades[rank];
        b + s * u16::from(l.saturating_sub(1)) / 20
    };
    // A roster-only job is graded in the appended roster table, never in the frozen
    // one: that table is a fingerprint of its own source and has no column for it.
    // An unauthored roster job contributes no job grade rather than a zero grade,
    // so it can never masquerade as a graded job.
    let job_grades = |j: Job| -> Option<[usize; 7]> {
        j.frozen()
            .map(|slot| t.jobs[slot])
            .or_else(|| crate::roster_ranks::stats(j))
    };
    Values(std::array::from_fn(|i| {
        value(t.races[race as usize - 1][i], level)
            + job_grades(job).map_or(0, |grades| value(grades[i], level))
            + support.filter(|(_, l)| *l > 0).map_or(0, |(j, l)| {
                assert!(l <= crate::post75::MAX_LEVEL);
                // The rise above 75 is the character's, once.
                let l = l.min(crate::post75::FROZEN_LEVEL);
                job_grades(j).map_or(0, |grades| value(grades[i], l) / 2)
            })
            + rise
    }))
}
pub fn equipped(bag: Bag) -> [i16; 7] {
    let mut out = [0i16; 7];
    for item in Slot::ALL.into_iter().filter_map(|s| bag.equipped(s)) {
        if let Some(def) = crate::loadout::definition(item) {
            for (total, amount) in out.iter_mut().zip(def.modifiers) {
                *total = total.saturating_add(amount);
            }
        }
    }
    out
}
pub fn player(c: Career, bag: Bag) -> Values {
    let values = base(
        Race::Hume,
        c.main().expect("active attribute career"),
        crate::melee_skills::career_level(c),
        c.support_level_for_selected(crate::job_content::rules_for(c).expect("validated career"))
            .expect("validated support"),
    );
    let gear = equipped(bag);
    Values(std::array::from_fn(|i| {
        (i32::from(values.0[i]) + i32::from(gear[i])).clamp(1, 999) as u16
    }))
}
/// Timed DRG inheritance is applied by State::player_attributes after the
/// existing race, gear, merit and other earned modifiers. Base ATS1 stays exact.
/// Derived melee/ranged attack and weapon-skill STR then see the same value.
pub fn apply_dragoon(values: &mut Values, career: Career, state: crate::dragoon::State) {
    if career.main() == Some(Job::Dragoon) && state.surge_remaining() > 0 {
        let i = Attribute::Strength as usize;
        values.0[i] = values.0[i]
            .saturating_add(state.surge_strength_bonus())
            .min(999);
    }
}
pub fn companion(m: crate::party::Member, level: u8) -> Values {
    base(Race::Hume, crate::party_battle::job(m), level, None)
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Context {
    enabled: bool,
}
impl Context {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn adopt(&mut self, c: Career, bag: Bag, ready: bool) -> Result<bool, String> {
        validate_definition()?;
        if !ready || !crate::campaign::nation_play(c.campaign()) || !bag.loadout.enabled() {
            return Err("Attributes require the complete campaign equipment pack".into());
        }
        let changed = !self.enabled;
        self.enabled = true;
        Ok(changed)
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if self.enabled {
            b[..4].copy_from_slice(b"ATS1");
            b[4..8].copy_from_slice(&1u32.to_le_bytes());
            b[8..16].copy_from_slice(&identity().to_le_bytes());
            b[16] = Race::Hume as u8;
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        validate_definition()?;
        if b.len() != RECORD_SIZE {
            return Err("Unknown attribute extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"ATS1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[16] != Race::Hume as u8
            || b[17..].iter().any(|v| *v != 0)
        {
            return Err("Unknown attribute revision/race/padding; preserve save".into());
        }
        Ok(Self { enabled: true })
    }
    pub fn validate(self, c: Career, bag: Bag, storage: Storage) -> Result<(), String> {
        validate_definition()?;
        if crate::stat_gear::catalog()?
            .iter()
            .any(|a| a.item.stars_rare() && bag.count(a.item) + storage.count(a.item) > 1)
        {
            return Err("Rare stat gear allows one owned copy across bag/storage".into());
        }
        if self.enabled && (!crate::campaign::nation_play(c.campaign()) || !bag.loadout.enabled())
            || !self.enabled
                && bag.stacks.iter().chain(storage.slots()).any(|s| {
                    s.item
                        .is_some_and(|i| crate::stat_gear::definition(i).is_some())
                })
        {
            return Err("Stat equipment requires its attribute context; preserve save".into());
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{campaign::Campaign, inventory::Item, journey::Journey};
    fn career(job: Job, level: u8) -> Career {
        let mut c = Career::start_campaign_encounters(job, Campaign::SanDoria).unwrap();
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
    #[test]
    fn attributes_grades_all_races_jobs_and_selected_support_are_bounded_and_explicit() {
        validate_definition().unwrap();
        assert_eq!(
            base(Race::Hume, Job::WhiteMage, 1, None).0,
            [6, 5, 6, 6, 6, 8, 7]
        );
        let hume = base(Race::Hume, Job::Monk, 50, None);
        let galka = base(Race::Galka, Job::Monk, 50, None);
        assert!(galka.get(Attribute::Vitality) > hume.get(Attribute::Vitality));
        for race in Race::ALL {
            for job in Job::ALL {
                let mut previous = [0; 7];
                for level in 1..=75 {
                    let v = base(race, job, level, None);
                    for (old, new) in previous.iter().zip(v.0) {
                        assert!(*old <= new && (1..=200).contains(&new));
                    }
                    previous = v.0;
                }
            }
        }
        let no = base(Race::Hume, Job::WhiteMage, 50, None);
        let sub = base(Race::Hume, Job::WhiteMage, 50, Some((Job::RedMage, 25)));
        assert!(sub.get(Attribute::Mind) > no.get(Attribute::Mind));
        assert_eq!(
            base(Race::Hume, Job::WhiteMage, 50, Some((Job::RedMage, 0))),
            no
        );
    }
    #[test]
    fn attributes_equipped_signed_modifiers_copies_and_strict_context_codec() {
        let c = career(Job::WhiteMage, 75);
        let mut bag = Bag::default();
        bag.enable_loadout(c, Journey::Available).unwrap();
        assert!(bag.add(Item::SaintlyRing, 2));
        assert!(!bag.add(Item::SaintlyRing, 98));
        assert!(bag.equip_slot(Slot::RingLeft, Some(Item::SaintlyRing), c));
        assert!(bag.equip_slot(Slot::RingRight, Some(Item::SaintlyRing), c));
        bag.validate(Journey::Available).unwrap();
        bag.loadout.validate(bag, c).unwrap();
        let naked = base(Race::Hume, Job::WhiteMage, 75, None);
        assert_eq!(
            player(c, bag).get(Attribute::Mind),
            naked.get(Attribute::Mind) + 4
        );
        assert!(bag.add(Item::FlameRing, 1));
        assert!(bag.equip_slot(Slot::RingLeft, Some(Item::FlameRing), c));
        assert_eq!(
            player(c, bag).get(Attribute::Mind),
            naked.get(Attribute::Mind)
        );
        assert_eq!(
            player(c, bag).get(Attribute::Strength),
            naked.get(Attribute::Strength) + 5
        );
        assert!(Context::default()
            .validate(c, bag, Storage::default())
            .is_err());
        let mut context = Context::default();
        assert!(context.adopt(c, bag, true).unwrap());
        assert!(!context.adopt(c, bag, true).unwrap());
        let bytes = context.encode();
        assert_eq!(Context::decode(&bytes).unwrap(), context);
        for i in [0, 4, 8, 16, 17, 63] {
            let mut bad = bytes;
            bad[i] ^= 1;
            assert!(Context::decode(&bad).is_err());
        }
        assert!(bag.add(Item::HeimsEarring, 1));
        assert!(!bag.add(Item::HeimsEarring, 1));
        context.validate(c, bag, Storage::default()).unwrap();
    }
}
