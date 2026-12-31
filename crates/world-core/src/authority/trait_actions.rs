//! What the character's job traits ([`crate::trait_book`]) add to the rules.
//! Most join [`State::gear`], the sum every modifier reader asks; a trait
//! counts from the main and the support job, the strongest tier once.
use super::*;
use crate::{
    gear_mods::Mod,
    trait_book::{self, id},
};

/// A job trait as a list shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraitLine {
    /// The name and, above the first, the tier.
    pub name: String,
    /// The job and level that gives it, or the set spells.
    pub from: String,
    pub effect: String,
}

fn roman(rank: u8) -> &'static str {
    [
        "", "", " II", " III", " IV", " V", " VI", " VII", " VIII", " IX", " X",
    ]
    .get(usize::from(rank))
    .copied()
    .unwrap_or("")
}

impl State {
    /// Every job trait that counts now, the main job's first: one line a
    /// trait, the tier in force.
    pub fn trait_lines(&self) -> Vec<TraitLine> {
        let main = self.career.main();
        let mut ids: Vec<u16> = trait_book::rows().iter().map(|r| r.id).collect();
        ids.sort_unstable();
        ids.dedup();
        let mut out: Vec<(bool, TraitLine)> = Vec::new();
        for id in ids {
            let row = self.trait_row(id);
            let blue = self.blue_trait_tiers().value(id);
            let Some(label) = trait_book::label(id) else {
                continue;
            };
            if let Some(row) = row.filter(|r| r.value >= blue) {
                // Names that end in a numeral of their own write the tier out.
                let name = if row.rank > 1 && (label.ends_with(" II") || label.ends_with(" III")) {
                    format!("{label} (tier {})", row.rank)
                } else {
                    format!("{label}{}", roman(row.rank))
                };
                out.push((
                    main != Some(row.job),
                    TraitLine {
                        name,
                        from: format!("{} {}", trait_book::code(row.job), row.level),
                        effect: trait_book::effect(row),
                    },
                ));
            } else if blue > 0 {
                let row = trait_book::Row {
                    job: crate::jobs::Job::BlueMage,
                    id,
                    level: 1,
                    rank: 1,
                    value: blue,
                    second: 0,
                };
                out.push((
                    main != Some(row.job),
                    TraitLine {
                        name: label.into(),
                        from: "Set spells".into(),
                        effect: trait_book::effect(&row),
                    },
                ));
            }
        }
        out.sort_by(|a, b| (a.0, &a.1.name).cmp(&(b.0, &b.1.name)));
        out.into_iter().map(|(_, line)| line).collect()
    }
    /// The jobs whose traits count, with their levels. The six first jobs'
    /// wait for their trait records (`automatic_packs` starts them).
    fn trait_sources(&self) -> [Option<(crate::jobs::Job, u8)>; 2] {
        use crate::jobs::Job::*;
        trait_book::sources(self.career).map(|source| {
            source.filter(|(job, _)| match job {
                Warrior | Monk => self.party_battle.traits.enabled(),
                WhiteMage | BlackMage | RedMage | Thief => self.party_battle.traits_extra.enabled(),
                _ => true,
            })
        })
    }
    /// The tier of a trait that counts now.
    pub fn trait_row(&self, id: u16) -> Option<&'static trait_book::Row> {
        trait_book::best_of(self.trait_sources(), id)
    }
    /// What a trait is worth now: the jobs' tier, or that of a Blue Mage's set
    /// spells where it is stronger.
    pub fn trait_value(&self, id: u16) -> u16 {
        self.trait_row(id)
            .map_or(0, |r| r.value)
            .max(self.blue_trait_tiers().value(id))
    }
    /// What Battuta and Inquartata add to the player's parry rate, in percent.
    pub(crate) fn parry_bonus(&self) -> u8 {
        self.battuta_parry()
            .saturating_add(self.trait_value(id::INQUARTATA).min(100) as u8)
            .saturating_add(
                self.post75_abilities
                    .rate(crate::post75_abilities::Ability::Issekigan),
            )
    }
    /// The damage a shield block takes off beyond the shield's own share.
    pub(crate) fn shield_bonus(&self) -> u16 {
        self.trait_value(id::SHIELD_DEFENSE)
    }
    /// What Palisade adds to the shield's block rate, in percent.
    pub(crate) fn block_bonus(&self) -> u8 {
        self.post75_abilities
            .rate(crate::post75_abilities::Ability::Palisade)
    }
    /// Dead Aim's percent for an ordinary shot's critical hit.
    pub(super) fn dead_aim(&self) -> u8 {
        self.trait_value(id::DEAD_AIM).min(100) as u8
    }
    /// True Shot's percent from the best distance.
    pub(super) fn true_shot(&self) -> u8 {
        self.trait_value(id::TRUE_SHOT).min(100) as u8
    }
    /// The TP a parry or a guard gives (Tactical Parry, Tactical Guard).
    pub(super) fn tactical_tp(&mut self, skill: crate::melee_skills::Skill) {
        use crate::melee_skills::Skill;
        let tp = self.trait_value(match skill {
            Skill::Parry => id::TACTICAL_PARRY,
            Skill::Guard => id::TACTICAL_GUARD,
            _ => return,
        });
        if tp > 0
            && self.health.hp > 0
            && !self.samurai.active(crate::samurai::Ability::MeikyoShisui)
        {
            self.tactical.weapon_skill_return(tp);
        }
    }
    /// Conserve TP: a weapon skill leaves 10 to 200 TP at the trait's chance.
    pub(super) fn conserve_tp(&mut self) {
        let chance = self.trait_value(id::CONSERVE_TP).min(100) as u8;
        if chance > 0 && self.tactical.skills.roll(chance) {
            let left = 10 + self.tactical.skills.sample_below(191) as u16;
            self.tactical.weapon_skill_return(left);
        }
    }
    /// Tranquil Heart: healing draws less enmity, 1 percent less for each 20
    /// points of healing magic skill to 25 at 500.
    pub(super) fn tranquil(&self, hp: u16) -> u16 {
        if self.trait_row(id::TRANQUIL_HEART).is_none() {
            return hp;
        }
        let skill = self.magic_skill(crate::magic_skills::Skill::Healing);
        (u32::from(hp) * u32::from(100 - (skill / 20).min(25)) / 100) as u16
    }
    /// Whether the player's pet fights the player's own target (Tandem Strike,
    /// Tandem Blow).
    pub(super) fn tandem(&self) -> bool {
        let pet = self.pets.player();
        pet.alive()
            && self.combat_target().is_some_and(|id| {
                self.auto_attack.is_some() && pet.target() == Some(crate::pets::Target::Enemy(id))
            })
    }
    /// The traits that count only while something else is so.
    fn trait_moment(&self, m: Mod) -> i32 {
        match m {
            // Desperate Blows: Last Resort speeds a two-handed weapon.
            Mod::Haste
                if self
                    .dark_knight
                    .active(crate::dark_knight::Ability::LastResort)
                    && crate::loadout::two_handed_weapon(self.inventory.weapon) =>
            {
                self.trait_value(id::DESPERATE_BLOWS).into()
            }
            Mod::Accuracy if self.trait_value(id::TANDEM_STRIKE) > 0 && self.tandem() => {
                self.trait_value(id::TANDEM_STRIKE).into()
            }
            Mod::SubtleBlow if self.trait_value(id::TANDEM_BLOW) > 0 && self.tandem() => {
                self.trait_value(id::TANDEM_BLOW).into()
            }
            // `campaign_timing` has the tiers to level 75: what is beyond them.
            Mod::MartialArts => {
                let counted =
                    crate::puppetmaster_toolkit_master::martial_arts_reduction(true, self.career);
                self.trait_value(id::MARTIAL_ARTS)
                    .saturating_sub(counted)
                    .into()
            }
            // Shield Barrier: Protect grows by the defense of the shield worn.
            // ENGINE: of the one worn now, where the original counts the one
            // worn at the cast.
            Mod::Defense
                if self.trait_value(id::SHIELD_BARRIER) > 0
                    && self.real_magic.effects.power(0, 0) > 0 =>
            {
                self.inventory
                    .equipped(crate::loadout::Slot::Sub)
                    .filter(|i| crate::shield_gear::kind(*i).is_some())
                    .and_then(crate::loadout::definition)
                    .map_or(0, |d| d.defense.into())
            }
            _ => 0,
        }
    }
    /// What the traits add to a modifier.
    pub(super) fn trait_bonus(&self, m: Mod) -> i32 {
        self.trait_moment(m) + self.trait_always(m)
    }
    fn trait_always(&self, m: Mod) -> i32 {
        let ids = trait_book::feeding(m);
        if ids.is_empty() {
            // `resources` counts the jobs' Max HP and MP Boost: here is what set
            // blue magic gives beyond them.
            let id = match m {
                Mod::Hp => id::MAX_HP_BOOST,
                Mod::Mp => id::MAX_MP_BOOST,
                _ => return 0,
            };
            let blue = self.blue_trait_tiers().value(id);
            return if blue == 0 {
                0
            } else {
                i32::from(blue.saturating_sub(trait_book::value(self.career, id)))
            };
        }
        let sources = self.trait_sources();
        ids.iter()
            .map(|id| {
                let jobs = trait_book::best_of(sources, *id).map_or(0, |r| trait_book::given(r, m));
                let blue = trait_book::Row {
                    job: crate::jobs::Job::BlueMage,
                    id: *id,
                    level: 1,
                    rank: 1,
                    value: self.blue_trait_tiers().value(*id),
                    second: 0,
                };
                jobs.max(trait_book::given(&blue, m))
            })
            .sum()
    }
}
