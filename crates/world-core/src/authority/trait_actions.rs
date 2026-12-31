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
    /// What the traits add to a modifier.
    pub(super) fn trait_bonus(&self, m: Mod) -> i32 {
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
                jobs.max(self.blue_trait_tiers().value(*id).into())
            })
            .sum()
    }
}
