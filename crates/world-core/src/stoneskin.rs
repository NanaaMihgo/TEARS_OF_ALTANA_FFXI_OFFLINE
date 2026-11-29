//! Stoneskin spell and earned enhancing progression. Base MND remains an
//! explicitly authored approximation until the broader attributes/gear pass.
use crate::{
    jobs::{Career, Job},
    party::Member,
    spellbook::{Definition, Effect, Scroll, Spell, TimingSource},
};
pub const SOURCE: &str = include_str!("../content/campaign/stoneskin-magic.txt");
pub const SUPPLY_SOURCE: &str = include_str!("../content/campaign/stoneskin-supply.txt");
pub const PROGRESSION_SOURCE: &str = include_str!("../content/campaign/enhancing-progression.txt");
pub const RECORD_SIZE: usize = 256;
pub const DURATION: u16 = 18000;
pub const DEFINITION: Definition = Definition {
    spell: Spell::Stoneskin,
    scroll: Scroll::Stoneskin,
    label: "Stoneskin",
    mp: 29,
    casting_ticks: 420,
    recast_ticks: 1800,
    initial_job_levels: [0, 0, 28, 0, 34, 0],
    roster_job_levels: [0; crate::jobs::ROSTER_EXTRA],
    effect: Effect::Absorption,
    timing_source: TimingSource::OwnedClient,
};
pub fn validate_definition() -> Result<(), String> {
    if SOURCE != "spell.stoneskin|1|54|4662|Stoneskin|29|420|1800|0,0,28,0,34,0|Absorption|18000|3000\n"
        || SUPPLY_SOURCE != "FFXI_STONESKIN_SUPPLY 1\nsource 1 spell.stoneskin.valeriano 230 17719424 4662 gil 3000 no-resale\n"
        || !PROGRESSION_SOURCE.lines().eq([
            "FFXI_ENHANCING_PROGRESSION 1",
            "record ENH1 revision1 fixed256 player-skill six-npc-skills six-npc-stoneskin-recasts-and-cast-envelopes",
            "skill enhancing tenths0-through2560 main-or-selected-subjob-cap WHM-C+ BLM-E RDM-B+",
            "policy initial-zero no-free-cap successful-support-or-stoneskin-cast-gain10 up-to-active-cap authored-learning-rate",
            "policy shared-paid-channel self-only no-overwrite cancellation-no-refund pause-freeze travel-retain no-offline-recharge",
            "policy npc-critical-cure-and-status-removal-first self-stoneskin-before-offense assist-combat-only own-mp-reserve",
            "policy mind-approx base10 plus-job-level-times-rate100 WAR50 MNK55 WHM80 BLM55 RDM70 THF45 selected-sub-level-div3",
            "policy potency floor-skill-div3-plus-mind x-lt80-x x-through130-two-x-minus60 else-three-x-minus190 cap350",
            "policy full-race-equipment-mind-and-gear-bonuses-incomplete no-fixed-potency-placeholder",
        ]) { return Err("Unknown Stoneskin/enhancing policy; preserve save".into()); }
    crate::absorption::validate_definition()
}
pub fn identity() -> u64 {
    crate::area::fingerprint(PROGRESSION_SOURCE.as_bytes())
}
pub fn fingerprint() -> u64 {
    crate::area::fingerprint(SOURCE.trim_end().rsplit_once('|').unwrap().0.as_bytes())
}
pub fn offer() -> crate::area_shop::Offer {
    crate::area_shop::Offer {
        item: Scroll::Stoneskin.item(),
        buy: 3000,
        sell: 0,
    }
}
pub fn validate_sources(shops: &[&crate::area_shop::Definition]) -> Result<bool, String> {
    validate_definition()?;
    if !shops
        .iter()
        .any(|s| s.offer(Scroll::Stoneskin.item()).is_some())
    {
        return Ok(false);
    }
    if !crate::additional_magic::validate_damage_sources(shops)?
        || shops
            .iter()
            .filter(|s| s.actor() == crate::additional_magic::SUPPLIER)
            .count()
            != 1
        || shops
            .iter()
            .filter(|s| s.offer(Scroll::Stoneskin.item()).is_some())
            .count()
            != 1
        || shops
            .iter()
            .find(|s| s.actor() == crate::additional_magic::SUPPLIER)
            .unwrap()
            .offer(Scroll::Stoneskin.item())
            != Some(offer())
    {
        return Err("Missing/conflicting Stoneskin acquisition source".into());
    }
    Ok(true)
}
pub fn cap(job: Job, level: u8) -> u16 {
    match job {
        Job::WhiteMage => crate::melee_skills::grade_cap("C+", level),
        Job::BlackMage => crate::melee_skills::grade_cap("E", level),
        Job::RedMage => crate::melee_skills::grade_cap("B+", level),
        _ => 0,
    }
}
pub fn active_cap(c: Career) -> u16 {
    let main = c
        .main()
        .map_or(0, |j| cap(j, crate::melee_skills::career_level(c)));
    let sub = c
        .support_level_for_selected(crate::job_content::rules_for(c).expect("validated career"))
        .ok()
        .flatten()
        .map_or(0, |(j, l)| cap(j, l));
    main.max(sub)
}
pub fn mind(job: Job, level: u8) -> u16 {
    10 + u16::from(level) * [50, 55, 80, 55, 70, 45][job as usize - 1] / 100
}
pub fn player_mind(c: Career) -> u16 {
    let base = c
        .main()
        .map_or(10, |j| mind(j, crate::melee_skills::career_level(c)));
    base + c
        .support_level_for_selected(crate::job_content::rules_for(c).expect("validated career"))
        .ok()
        .flatten()
        .map_or(0, |(_, l)| u16::from(l) / 3)
}
pub fn potency(skill: u16, mind: u16) -> u16 {
    let x = u32::from(skill) / 3 + u32::from(mind);
    (if x < 80 {
        x
    } else if x <= 130 {
        x * 2 - 60
    } else {
        x * 3 - 190
    })
    .clamp(1, 350) as u16
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    enabled: bool,
    pub(crate) player: u16,
    pub(crate) npc: [u16; 6],
    pub(crate) recasts: [u16; 6],
}
impl Progress {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn adopt(&mut self) {
        self.enabled = true;
    }
    pub fn player_skill(self, c: Career) -> u16 {
        self.player.min(active_cap(c) * 10) / 10
    }
    pub fn player_raw(self) -> u16 {
        self.player
    }
    pub fn member_skill(self, m: Member, level: u8) -> u16 {
        self.npc[m as usize - 1].min(cap(crate::party_battle::job(m), level) * 10) / 10
    }
    pub fn recast(self, m: Member) -> u16 {
        self.recasts[m as usize - 1]
    }
    pub fn start(&mut self, m: Member) {
        self.adopt();
        self.recasts[m as usize - 1] = DEFINITION.recast_ticks;
    }
    pub fn train_player(&mut self, c: Career) {
        self.adopt();
        self.player = self
            .player
            .saturating_add(10)
            .min((active_cap(c) * 10).max(self.player));
    }
    pub fn train_member(&mut self, m: Member, level: u8) {
        self.adopt();
        let i = m as usize - 1;
        self.npc[i] = self.npc[i]
            .saturating_add(10)
            .min((cap(crate::party_battle::job(m), level) * 10).max(self.npc[i]));
    }
    /// re851: a companion seat's alter ego left: its Stoneskin recast goes
    /// with it, and so does the seat's skill when no authored companion is
    /// recruited there (`keep_skill` false). Effects it cast stay on their
    /// targets (retail: a despawned Trust's buffs persist).
    pub fn release_member(&mut self, m: Member, keep_skill: bool) {
        let i = m as usize - 1;
        self.recasts[i] = 0;
        if !keep_skill {
            self.npc[i] = 0;
        }
    }
    /// re851: whether seat `m` holds enhancing skill or a recast.
    pub fn holds(self, m: Member) -> bool {
        let i = m as usize - 1;
        self.npc[i] != 0 || self.recasts[i] != 0
    }
    pub fn tick(&mut self) {
        for n in &mut self.recasts {
            *n = n.saturating_sub(1);
        }
    }
    pub fn validate(self) -> Result<(), String> {
        validate_definition()?;
        if !self.enabled && self != Self::default()
            || self.player > 2560
            || self.npc.iter().any(|n| *n > 2560)
            || self.recasts.iter().any(|n| *n > DEFINITION.recast_ticks)
        {
            return Err("Invalid enhancing progression/recasts".into());
        }
        Ok(())
    }
}
/// References and earned progression cannot silently appear in an older save.
pub fn validate_character(
    real: crate::real_magic::State,
    party: crate::party_battle::State,
    career: Career,
    bag: crate::inventory::Bag,
    storage: crate::storage::Storage,
) -> Result<(), String> {
    party.enhancing.validate()?;
    let referenced = real.knows(career, Spell::Stoneskin)
        || bag.count(Scroll::Stoneskin.item()) > 0
        || storage.count(Scroll::Stoneskin.item()) > 0
        || real.cast().is_some_and(|c| c.spell == Spell::Stoneskin);
    if referenced && !party.enhancing.enabled()
        || party.enhancing.enabled() && !real.additional_enabled()
    {
        return Err(
            "Stoneskin requires its enhancing progression and additional magic records".into(),
        );
    }
    if real
        .cast()
        .is_some_and(|c| c.spell == Spell::Stoneskin && c.friend.is_some())
    {
        return Err("Stoneskin is self only".into());
    }
    for m in Member::ALL {
        if (!party.used() || !career.party().is_recruited(m)) && party.enhancing.holds(m) {
            return Err("Enhancing resources belong to an absent companion".into());
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stoneskin_potency_breakpoints_and_earned_caps() {
        validate_definition().unwrap();
        assert_eq!(
            (
                potency(0, 79),
                potency(0, 80),
                potency(0, 130),
                potency(0, 131)
            ),
            (79, 100, 200, 203)
        );
        assert_eq!(potency(230, 66), 236); // Firsthand 2005 Needles observation.
        assert_eq!(potency(231, 66), 239);
        assert_eq!(potency(256, 115), 350);
        assert_eq!((cap(Job::WhiteMage, 75), cap(Job::RedMage, 75)), (230, 256));
        let c =
            Career::start_campaign_encounters(Job::WhiteMage, crate::campaign::Campaign::SanDoria)
                .unwrap();
        let mut p = Progress::default();
        p.adopt();
        assert_eq!(p.player_skill(c), 0);
        for _ in 0..100 {
            p.train_player(c);
        }
        assert_eq!(p.player_skill(c), active_cap(c));
        let mut high = p;
        high.player = 2300;
        assert_eq!(high.player_raw(), 2300);
        assert_eq!(high.player_skill(c), active_cap(c));
        high.validate().unwrap();
    }
}
