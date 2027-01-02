//! Riding on the Clouds. Source identities are owned; clue wording, selection,
//! seal chance and world staging are independently authored offline policies.
use crate::{
    area::{Definition as Area, Role},
    inventory::{Bag, Item},
    jobs::Career,
};
use std::sync::OnceLock;
pub const QUEST_ID: u32 = 7;
const SOURCE: &str = include_str!("../../content/campaign/clouds.txt");
pub const STONES: [&str; 4] = [
    "Smiling stone",
    "Scowling stone",
    "Somber stone",
    "Spirited stone",
];
#[derive(Clone, Debug)]
pub struct Recipient {
    pub group: usize,
    pub option: u8,
    pub ordinal: u16,
    pub slot: u32,
    pub actor: u32,
    pub name: &'static str,
    pub clue: &'static str,
    pub location: &'static str,
}
pub fn identity() -> u64 {
    crate::area::fingerprint(
        SOURCE
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n")
            .as_bytes(),
    )
}
pub fn recipients() -> Result<&'static [Recipient], String> {
    static DATA: OnceLock<Result<Vec<Recipient>, String>> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut lines = SOURCE
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'));
        for expected in [
            "FFXI_CLOUDS 1",
            "quest 7 1 jeuno.riding.on.the.clouds 61 70",
            "policy saved-four-by-eight-v1 seal-chance-one-in-five-v1 normal50-69-exp-positive",
        ] {
            if lines.next() != Some(expected) {
                return Err("Unknown Clouds definition; preserve the save".into());
            }
        }
        let mut out = Vec::new();
        for line in lines {
            let f: Vec<_> = line.split('\t').collect();
            if f.len() != 8 {
                return Err("Invalid Clouds recipient row".into());
            }
            let r = Recipient {
                group: f[0].parse().map_err(|_| "Invalid group")?,
                option: f[1].parse().map_err(|_| "Invalid option")?,
                ordinal: f[2].parse().map_err(|_| "Invalid area")?,
                slot: f[3].parse().map_err(|_| "Invalid slot")?,
                actor: u32::from_str_radix(f[4].trim_start_matches("0x"), 16)
                    .map_err(|_| "Invalid actor")?,
                name: f[5],
                clue: f[6],
                location: f[7],
            };
            if r.group != out.len() / 8
                || usize::from(r.option) != out.len() % 8
                || r.slot != 6720 + u32::from(r.ordinal)
                || r.actor == 0
                || r.name.is_empty()
                || r.clue.is_empty()
                || r.location.is_empty()
            {
                return Err("Invalid Clouds recipient identity/order".into());
            }
            out.push(r);
        }
        if out.len() != 32 {
            return Err("Clouds needs four groups of eight recipients".into());
        }
        Ok(out)
    })
    .as_ref()
    .map(|r| r.as_slice())
    .map_err(Clone::clone)
}
pub fn recipient(ordinal: u16, actor: u32) -> Option<&'static Recipient> {
    recipients()
        .ok()?
        .iter()
        .find(|r| r.ordinal == ordinal && r.actor == actor)
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    stage: u8,
    stones: u8,
    choices: u16,
}
impl Progress {
    pub fn used(self) -> bool {
        self.stage != 0
    }
    pub fn accepted(self) -> bool {
        self.stage == 1
    }
    pub fn completed(self) -> bool {
        self.stage == 2
    }
    pub fn has(self, group: usize) -> bool {
        group < 4 && self.stones & (1 << group) != 0
    }
    pub fn option(self, group: usize) -> u8 {
        if group < 4 {
            ((self.choices >> (group * 3)) & 7) as u8
        } else {
            0
        }
    }
    pub fn validate(self, c: Career, prior: bool) -> Result<(), String> {
        recipients()?;
        let cap = crate::job_content::rules_for(c)?.level_cap();
        if self.stage > 2
            || self.stones > 15
            || self.choices > 0xfff
            || (!self.used() && self != Self::default())
            || self.used() && !prior
            || self.completed() != (cap >= 70)
            || self.accepted() && cap != 65
            || self.completed() && self.stones != 15
        {
            return Err(
                "Clouds stones/assignment and earned cap disagree; preserve the save".into(),
            );
        }
        Ok(())
    }
    pub fn accept(&mut self, c: Career, seed: u64) -> Result<bool, String> {
        if self.used() {
            return Ok(false);
        }
        let r = crate::job_content::rules_for(c)?;
        if r.level_cap() != 65
            || c.main()
                .is_none_or(|j| c.progress(j, r).map_or(true, |p| p.level < 61))
        {
            return Ok(false);
        }
        // Authored selector; freeze every choice at acceptance, never on reload.
        let mut n = seed.wrapping_add(0x9e3779b97f4a7c15);
        n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
        self.choices = ((n ^ (n >> 31)) & 0xfff) as u16;
        self.stage = 1;
        Ok(true)
    }
    pub fn trade_blocker(self, r: &Recipient, bag: Bag) -> Option<&'static str> {
        if !self.accepted() {
            Some("Accept Riding on the Clouds from Maat at main level 61+ after Whence Blows the Wind")
        } else if self.option(r.group) != r.option {
            Some(
                "This person is not one of your four assigned recipients; check Maat's clues in F4",
            )
        } else if self.has(r.group) {
            Some("This person has already given you a stone")
        } else if bag.count(Item::KindredSeal) == 0 {
            Some("Bring one Kindred's Seal in your bag")
        } else {
            None
        }
    }
    pub fn trade(&mut self, r: &Recipient, bag: &mut Bag) -> bool {
        if self.trade_blocker(r, *bag).is_some() {
            return false;
        }
        let mut b = *bag;
        if !b.remove(Item::KindredSeal, 1) {
            return false;
        }
        self.stones |= 1 << r.group;
        *bag = b;
        true
    }
    pub fn hand_in_blocker(self) -> Option<&'static str> {
        if self.completed() {
            Some("Riding on the Clouds is already completed")
        } else if !self.accepted() {
            Some("Speak with Maat at main level 61+ after Whence Blows the Wind")
        } else if self.stones != 15 {
            Some("Trade one Kindred's Seal to each of your four assigned recipients")
        } else {
            None
        }
    }
    pub fn finish(&mut self, c: &mut Career) -> Result<bool, String> {
        if self.hand_in_blocker().is_some() {
            return Ok(false);
        }
        let mut n = *c;
        n.unlock_clouds()?;
        let mut p = *self;
        p.stage = 2;
        p.validate(n, true)?;
        *self = p;
        *c = n;
        Ok(true)
    }
    pub fn pages(self) -> Vec<String> {
        if self.completed() {
            return vec!["Riding on the Clouds completed. Your earned level limit is70. No EXP, gil or resources were granted. Shattering Stars is next; it is not offered yet.".into()];
        }
        let mut p=vec!["Riding on the Clouds: after Whence Blows the Wind, speak with Maat at main61+. Earn four Kindred's Seals from normal level 50–69 enemies worth EXP. Deliver one to each person described by your saved clues, then return to Maat. Seals are not provided.".into()];
        if self.accepted() {
            for (g, stone) in STONES.iter().enumerate() {
                if let Some(r) = recipients()
                    .ok()
                    .and_then(|rows| rows.get(g * 8 + usize::from(self.option(g))))
                {
                    p.push(format!(
                        "Clue {}: {} Region: {}. {}",
                        g + 1,
                        r.clue,
                        r.location,
                        if self.has(g) {
                            format!("Key item: {stone} obtained.")
                        } else {
                            "Trade one Kindred's Seal to the matching person (G during dialogue)."
                                .into()
                        }
                    ));
                }
            }
        }
        p
    }
    pub fn actor_pages(self, r: &Recipient, bag: Bag) -> Vec<String> {
        let mut p = vec![format!("{}: {}", r.name, r.clue)];
        p.push(match self.trade_blocker(r,bag){Some(reason)=>reason.into(),None=>format!("Maat spoke to me about you. Trade one Kindred's Seal (G) for the {}. You can deliver the four seals in any order.",STONES[r.group])});
        p
    }
    /// Kupipi also advances Journey Abroad. Keep her mission dialogue available;
    /// merely adding this quest must not replace the earlier campaign interaction.
    pub fn dialogue_pages(
        self,
        r: &Recipient,
        bag: Bag,
        mission: crate::nation_mission::Progress,
    ) -> Option<Vec<String>> {
        let shared = r.actor == crate::nation_mission::journey::KUPIPI;
        if shared && !self.used() {
            return None;
        }
        let mut pages = if shared {
            mission
                .journey_pages(crate::nation_mission::journey::TOWER, r.actor)
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        pages.extend(self.actor_pages(r, bag));
        Some(pages)
    }
    // Schema4 uses the previous header's low8-bit quest ID plus18 new bits.
    pub(super) fn header(self) -> u32 {
        super::QUEST_ID
            | (u32::from(self.stage) << 8)
            | (u32::from(self.stones) << 10)
            | (u32::from(self.choices) << 14)
    }
    pub(super) fn from_header(v: u32) -> Result<Self, String> {
        if v & 0xfc00_00ff != super::QUEST_ID {
            return Err("Invalid Clouds header/reserved bits".into());
        }
        let p = Self {
            stage: ((v >> 8) & 3) as u8,
            stones: ((v >> 10) & 15) as u8,
            choices: ((v >> 14) & 0xfff) as u16,
        };
        if !p.used() {
            return Err("Schema4 requires an accepted Clouds assignment".into());
        }
        Ok(p)
    }
}
/// Authored20% independent victory chance. Eligibility follows the documented
/// normal50–69/EXP-positive rule; no invented retail rate or global timer claim.
pub fn seal_drop(
    enemy: &crate::enemies::Definition,
    player_level: u8,
    clock: u64,
    wins: u32,
    actor: u32,
) -> bool {
    seal_drop_at(
        crate::session_rules::Rules::DEFAULT,
        enemy,
        player_level,
        clock,
        wins,
        actor,
    )
}
/// re754: [`seal_drop`] at the session drop rate (one in five by default).
pub fn seal_drop_at(
    rules: crate::session_rules::Rules,
    enemy: &crate::enemies::Definition,
    player_level: u8,
    clock: u64,
    wins: u32,
    actor: u32,
) -> bool {
    if !(50..=69).contains(&enemy.level)
        || enemy.reward(player_level) == 0
        || [103, 104, 105, 110, 112].contains(&enemy.reference.id)
    {
        return false;
    }
    let mut n = clock ^ (u64::from(wins) << 32) ^ u64::from(actor);
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
    rules.one_in(n ^ (n >> 31), 5)
}
pub fn validate_pack(areas: &[Area]) -> Result<(), String> {
    let rows = recipients()?;
    if !areas.iter().any(|a| {
        a.actors().iter().any(|actor| {
            rows.iter().any(|r| {
                r.ordinal == a.binding().area_ordinal
                    && r.actor == actor.id
                    && !(r.ordinal == 242 && r.name == "Kupipi")
            })
        })
    }) {
        return Ok(());
    }
    for r in rows {
        let a = areas
            .iter()
            .find(|a| a.binding().area_ordinal == r.ordinal)
            .ok_or_else(|| format!("Clouds needs {}", r.location))?;
        crate::landscapes::validate(a)?;
        if a.binding().entity_slot != r.slot
            || a.actor(r.actor)
                .is_none_or(|actor| actor.role != Role::Interactable || actor.name != r.name)
        {
            return Err(format!(
                "Clouds recipient missing or incompatible: {}",
                r.name
            ));
        }
    }
    if !areas
        .iter()
        .any(|a| a.binding().scene == super::RULUDE && a.actor(super::MAAT).is_some())
    {
        return Err("Clouds needs Maat".into());
    }
    Ok(())
}

/// Runtime availability is derived from a complete validated catalog, never
/// from merely finding Maat or the shared early-mission recipient Kupipi.
pub fn available_in(areas: &[Area]) -> Result<bool, String> {
    validate_pack(areas)?;
    Ok(areas.iter().any(|a| {
        a.actors().iter().any(|actor| {
            recipient(a.binding().area_ordinal, actor.id).is_some()
                && actor.id != crate::nation_mission::journey::KUPIPI
        })
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        campaign::{self, Campaign},
        jobs::Job,
        limit_break as lb,
    };
    fn prior(level: u8) -> (Career, lb::Progress) {
        let mut c = Career::start_campaign_encounters(Job::WhiteMage, Campaign::SanDoria).unwrap();
        c.unlock_first_limit_break().unwrap();
        c.unlock_mountains().unwrap();
        c.unlock_crests().unwrap();
        let r = crate::job_content::rules_for(c).unwrap();
        let have = c.progress(Job::WhiteMage, r).unwrap().total_xp;
        c.award(
            campaign::progression().unwrap().threshold(level).unwrap() - have,
            r,
        )
        .unwrap();
        let mut b = [0; 32];
        b[..8].copy_from_slice(b"FFXILIMT");
        b[8..12].copy_from_slice(&3u32.to_le_bytes());
        b[12..16].copy_from_slice(&lb::QUEST_ID.to_le_bytes());
        b[16..24].copy_from_slice(
            &(lb::identity() ^ lb::mountains::identity() ^ lb::crests::identity()).to_le_bytes(),
        );
        b[24] = 2;
        b[25] = 30;
        b[26] = 190;
        b[27] = 15;
        b[28] = 128;
        (c, lb::Progress::decode(&b, c).unwrap())
    }
    #[test]
    fn shared_kupipi_preserves_journey_dialogue_before_and_during_clouds() {
        let r = recipient(242, crate::nation_mission::journey::KUPIPI).unwrap();
        let mission = crate::nation_mission::Progress::default();
        assert!(Progress::default()
            .dialogue_pages(r, Bag::default(), mission)
            .is_none());
        let (mut c, mut q) = prior(61);
        q.visit_maat_with_seed(&mut c, 10).unwrap();
        let pages = q.clouds.dialogue_pages(r, Bag::default(), mission).unwrap();
        let original = mission
            .journey_pages(crate::nation_mission::journey::TOWER, r.actor)
            .unwrap_or_default();
        assert!(pages.starts_with(&original));
        assert!(pages.len() > original.len());
    }
    #[test]
    fn all_thirty_two_assignments_trade_once_and_save_seventy_without_reinterpreting_xp() {
        let (mut c, mut q) = prior(60);
        let old = q.encode();
        assert_eq!(u32::from_le_bytes(old[8..12].try_into().unwrap()), 3);
        assert_eq!(q.visit_maat_with_seed(&mut c, 91).unwrap(), None);
        assert_eq!(q.encode(), old);
        let r = crate::job_content::rules_for(c).unwrap();
        let xp = c.progress(Job::WhiteMage, r).unwrap().total_xp;
        c.award(
            campaign::progression().unwrap().threshold(61).unwrap() - xp,
            r,
        )
        .unwrap();
        assert_eq!(
            q.visit_maat_with_seed(&mut c, 91).unwrap(),
            Some((QUEST_ID, false))
        );
        let accepted = q.encode();
        assert_eq!(u32::from_le_bytes(accepted[8..12].try_into().unwrap()), 4);
        assert_eq!(lb::Progress::decode(&accepted, c).unwrap(), q);
        let copy = q;
        assert_eq!(q.visit_maat_with_seed(&mut c, 999).unwrap(), None);
        assert_eq!(q, copy);
        // Each option in every region uses the same atomic one-seal rule.
        for option in 0..8 {
            let choices = (0..4).map(|g| option << (g * 3)).sum();
            let mut p = Progress {
                stage: 1,
                choices,
                stones: 0,
            };
            let mut bag = Bag::default();
            assert!(bag.add(Item::KindredSeal, 4));
            for g in [3, 1, 0, 2] {
                let r = &recipients().unwrap()[g * 8 + option as usize];
                let wrong = &recipients().unwrap()[g * 8 + (option as usize + 1) % 8];
                assert!(!p.trade(wrong, &mut bag));
                let before = bag.count(Item::KindredSeal);
                assert!(p.trade(r, &mut bag));
                assert_eq!(bag.count(Item::KindredSeal), before - 1);
                assert!(!p.trade(r, &mut bag));
                p = Progress::from_header(p.header()).unwrap();
                p.validate(c, true).unwrap();
            }
            assert_eq!(bag.count(Item::KindredSeal), 0);
            assert_eq!(p.stones, 15);
        }
        let mut bag = Bag::default();
        let before = q;
        let assigned = &recipients().unwrap()[usize::from(q.clouds.option(0))];
        assert!(!q.clouds.trade(assigned, &mut bag));
        assert_eq!(q, before);
        assert!(bag.add(Item::KindredSeal, 4));
        for g in 0..4 {
            let assigned = &recipients().unwrap()[g * 8 + usize::from(q.clouds.option(g))];
            assert!(q.clouds.trade(assigned, &mut bag));
            q = lb::Progress::decode(&q.encode(), c).unwrap();
        }
        let oldcareer = c.encode(r).unwrap();
        assert_eq!(q.visit_maat(&mut c).unwrap(), Some((QUEST_ID, true)));
        let earned = crate::job_content::rules_for(c).unwrap();
        assert_eq!(earned.level_cap(), 70);
        let new = c.encode(earned).unwrap();
        assert_eq!(oldcareer[..8], new[..8]);
        assert_eq!(oldcareer[16..], new[16..]);
        assert_eq!(q.visit_maat(&mut c).unwrap(), None);
        assert_eq!(lb::Progress::decode(&q.encode(), c).unwrap(), q);
        assert!(lb::Progress::decode(&old, c).is_err());
        let mut malformed = q.encode();
        malformed[15] |= 128;
        assert!(lb::Progress::decode(&malformed, c).is_err());
        malformed = q.encode();
        malformed[16] ^= 1;
        assert!(lb::Progress::decode(&malformed, c).is_err());
        let xp = c.progress(Job::WhiteMage, earned).unwrap().total_xp;
        c.award(
            campaign::progression().unwrap().threshold(70).unwrap() - xp,
            earned,
        )
        .unwrap();
        c.recruit_companion(crate::party::Member::SanDoriaHealer)
            .unwrap();
        let party = crate::party_battle::State::adopt(c).unwrap();
        assert_eq!(party.level(), 70);
        assert_eq!(
            crate::party_battle::State::decode(&party.encode(), c, None).unwrap(),
            party
        );
        assert_eq!(campaign::rules(Campaign::SanDoria).unwrap().level_cap(), 50);
    }
    #[test]
    fn seals_require_normal_level50_to69_exp_positive_enemies_and_chance_varies() {
        let enemies = crate::enemies::builtin().unwrap();
        let normal = enemies.actor(0x01096036).unwrap();
        let nm = enemies.actor(0x010700ea).unwrap();
        let high = enemies.actor(0x01094009).unwrap();
        let mut low = normal.clone();
        low.level = 49;
        // Too weak to a level 75 player: no EXP, no seal.
        let mut faded = normal.clone();
        faded.level = 55;
        let drops = (0..100)
            .filter(|tick| seal_drop(normal, 69, *tick, 1, 0x01096036))
            .count();
        assert!(drops > 0 && drops < 100);
        for tick in 0..100 {
            assert!(!seal_drop(&faded, 75, tick, 1, 0x01096036));
            assert!(!seal_drop(nm, 58, tick, 1, 0x010700ea));
            assert!(!seal_drop(high, 70, tick, 1, 0x01094009));
            assert!(!seal_drop(&low, 49, tick, 1, 0x01096036));
        }
    }
}
