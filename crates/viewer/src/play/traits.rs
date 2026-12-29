//! Ordinary job-trait display. Eligibility and effects stay host-owned; this only
//! projects the earned tiers, gates and reasons for the active job. Two packs
//! exist beside the Paladin toolkit: the frozen WAR/MNK base and the
//! WHM/BLM/RDM/THF extension.
use super::*;
use world_core::job_traits::{self, Effect, Trait};
use world_core::job_traits_extra::{self, ExtraTrait};

impl PlayState {
    /// Whether the active job belongs to the extension pack. A job only ever
    /// belongs to one pack, so the page and its adoption action are unambiguous.
    pub(super) fn trait_pack_extra(&self) -> bool {
        self.career.main().is_some_and(|job| {
            ExtraTrait::EVERY
                .into_iter()
                .any(|t| t.jobs().contains(&job))
        })
    }
    pub(super) fn trait_pack_enabled(&self) -> bool {
        if matches!(
            self.career.main(),
            Some(
                world_core::jobs::Job::Paladin
                    | world_core::jobs::Job::DarkKnight
                    | world_core::jobs::Job::Ranger
                    | world_core::jobs::Job::Samurai
                    | world_core::jobs::Job::Summoner
            )
        ) {
            true
        } else if self.trait_pack_extra() {
            self.party_battle.traits_extra.enabled()
        } else {
            self.party_battle.traits.enabled()
        }
    }
    pub(super) fn trait_pack_blocker(&self) -> Option<&'static str> {
        if self.career.main() == Some(world_core::jobs::Job::Summoner) {
            Some("Summoner traits follow earned job levels; no adoption required")
        } else if self.career.main() == Some(world_core::jobs::Job::Samurai) {
            Some("Samurai traits follow earned job levels; no adoption required")
        } else if self.career.main() == Some(world_core::jobs::Job::Ranger) {
            Some("Ranger traits follow earned job levels; no adoption required")
        } else if self.career.main() == Some(world_core::jobs::Job::DarkKnight) {
            Some("Dark Knight traits follow earned job levels; no adoption required")
        } else if self.career.main() == Some(world_core::jobs::Job::Paladin) {
            Some("Paladin traits follow earned job levels; no adoption required")
        } else if self.trait_pack_extra() {
            self.job_trait_extra_adoption_blocker()
        } else {
            self.job_trait_adoption_blocker()
        }
    }

    /// One row per trait family that belongs to the active main job, in table
    /// order: tier, gate, active/inactive state and why it is unavailable.
    pub(super) fn trait_rows(&self) -> Vec<String> {
        let Some(job) = self.career.main() else {
            return vec!["Select a main job".into()];
        };
        if job == world_core::jobs::Job::Summoner {
            let level = world_core::summoner::native_level(self.career);
            return vec![
                format!(
                    "Max MP Boost  SMN10/30/50/70  +{}% maximum MP",
                    world_core::summoner::max_mp_percent(level)
                ),
                format!(
                    "Clear Mind  SMN15/30/45/60/70/91  rank {}: {} MP first, more each time resting",
                    self.clear_mind_rank(),
                    world_core::health::rest_mp(1, self.clear_mind_rank())
                ),
                format!(
                    "Auto Refresh  SMN25  {} MP per3seconds",
                    world_core::summoner::auto_refresh(level)
                ),
                format!(
                    "Summoning skill {} / {}  Earned by paid completed summons and pacts",
                    self.summoner.summoning_skill(),
                    world_core::summoner::skill_cap(level)
                ),
                "Trait magnitudes and skill progression are authored offline policy".into(),
            ];
        }
        if job == world_core::jobs::Job::Paladin {
            return paladin_trait_rows(self.career);
        }
        if job == world_core::jobs::Job::Ranger {
            use world_core::ranger as rng;
            let targets = self.ranger_scan_targets();
            let mut rows = vec![
                format!(
                    "Accuracy Bonus  RNG 10/30/50/70  +{} ranged accuracy",
                    rng::accuracy_bonus(self.career)
                ),
                format!(
                    "Rapid Shot  RNG 1/15/30/45/60/75  {}% faster-aim chance",
                    rng::rapid_shot(self.career)
                ),
                format!(
                    "Resist Poison  RNG 5/25/50/75  {}% duration reduction",
                    rng::resist_poison(self.career)
                ),
                format!(
                    "Wide Scan  RNG 1/20/40/60  {}m | {} living loaded enemies",
                    rng::wide_scan_radius(self.career),
                    targets.len()
                ),
            ];
            rows.extend(targets.into_iter().take(6).filter_map(|(id, distance)| {
                self.npcs
                    .iter()
                    .find(|npc| npc.id == id)
                    .map(|npc| format!("Wide Scan: {}  {}m", npc.name, distance))
            }));
            rows
        } else {
            self.non_ranger_trait_rows(job)
        }
    }

    fn non_ranger_trait_rows(&self, job: world_core::jobs::Job) -> Vec<String> {
        if job == world_core::jobs::Job::Samurai {
            return vec![
                format!(
                    "Store TP  SAM  +{}% actual landed-hit TP",
                    world_core::samurai::store_tp(self.career)
                ),
                format!(
                    "Zanshin  SAM  {}% follow-up chance after a melee miss",
                    world_core::samurai::zanshin(self.career)
                ),
                format!(
                    "Demon Killer  SAM  {}% modeled demon intimidation",
                    world_core::samurai::demon_killer(self.career)
                ),
                format!(
                    "Resist Blind  SAM  {}% duration reduction",
                    world_core::samurai::blind_resistance(self.career)
                ),
            ];
        }
        if job == world_core::jobs::Job::DarkKnight {
            use world_core::dark_knight as dk;
            return vec![
                format!(
                    "Attack Bonus  DRK 10/30/50/70  +{} attack; strongest main/support family once",
                    dk::attack_bonus(self.career)
                ),
                format!(
                    "Resist Paralyze  DRK 20/40/60/75  {}% duration reduction",
                    dk::paralysis_resistance(self.career)
                ),
                format!(
                    "Arcana Killer  DRK 25  {}% modeled arcana intimidation",
                    dk::arcana_killer(self.career)
                ),
            ];
        }
        let level = world_core::melee_skills::career_level(self.career);
        let mut rows = Vec::new();
        let base_adopted = self.party_battle.traits.enabled();
        for t in Trait::EVERY {
            if !t.jobs().contains(&job) {
                continue;
            }
            match job_traits::earned(self.career, t) {
                Some(tier) => {
                    let effect = effect_text(tier.effect);
                    rows.push(if base_adopted {
                        format!(
                            "{}  rank {}  {} {}  active {}",
                            t.label(),
                            tier.rank,
                            job.label(),
                            tier.level,
                            effect
                        )
                    } else {
                        format!(
                            "{}  rank {}  {} {}  inactive: adopt the trait pack",
                            t.label(),
                            tier.rank,
                            job.label(),
                            tier.level
                        )
                    });
                }
                None => {
                    let next = job_traits::tables()
                        .iter()
                        .filter(|x| x.trait_ == t && x.job == job && x.level > level)
                        .min_by_key(|x| x.level);
                    rows.push(match next {
                        Some(n) => format!(
                            "{}  next rank {} at {} {}  locked: reach level {}",
                            t.label(),
                            n.rank,
                            job.label(),
                            n.level,
                            n.level
                        ),
                        None => format!("{}  no tier for {}", t.label(), job.label()),
                    });
                }
            }
        }
        let extra_adopted = self.party_battle.traits_extra.enabled();
        for t in ExtraTrait::EVERY {
            if !t.jobs().contains(&job) {
                continue;
            }
            match job_traits_extra::earned(self.career, t) {
                Some(tier) => {
                    let effect = extra_effect_text(tier.effect);
                    rows.push(if extra_adopted {
                        format!(
                            "{}  rank {}  {} {}  active {}",
                            t.label(),
                            tier.rank,
                            job.label(),
                            tier.level,
                            effect
                        )
                    } else {
                        format!(
                            "{}  rank {}  {} {}  inactive: adopt the trait pack",
                            t.label(),
                            tier.rank,
                            job.label(),
                            tier.level
                        )
                    });
                }
                None => {
                    let next = job_traits_extra::tables()
                        .iter()
                        .filter(|x| x.trait_ == t && x.job == job && x.level > level)
                        .min_by_key(|x| x.level);
                    rows.push(match next {
                        Some(n) => format!(
                            "{}  next rank {} at {} {}  locked: reach level {}",
                            t.label(),
                            n.rank,
                            job.label(),
                            n.level,
                            n.level
                        ),
                        None => format!("{}  no tier for {}", t.label(), job.label()),
                    });
                }
            }
        }
        if job == world_core::jobs::Job::Thief {
            let adopted = self.thf.enabled();
            for t in world_core::thf_toolkit::Thf::EVERY {
                if t.is_ability() {
                    continue;
                }
                let e = world_core::thf_toolkit::entry(t);
                let earned = world_core::thf_toolkit::earned(self.career, t);
                rows.push(match (earned, adopted) {
                    (true, true) => format!("{}  THF {}  active", t.label(), e.level),
                    (true, false) => {
                        format!(
                            "{}  THF {}  inactive: adopt the THF toolkit",
                            t.label(),
                            e.level
                        )
                    }
                    (false, _) => format!(
                        "{}  THF {}  locked: reach level {}",
                        t.label(),
                        e.level,
                        e.level
                    ),
                });
            }
        }
        if job == world_core::jobs::Job::Monk {
            let adopted = self.mnk_toolkit.enabled();
            let level = world_core::melee_skills::career_level(self.career);
            for tier in world_core::mnk_toolkit::tiers()
                .iter()
                .filter(|x| x.job == job)
            {
                let earned = level >= tier.level;
                let effect = mnk_effect_text(tier.effect);
                rows.push(match (earned, adopted) {
                    (true, true) => format!(
                        "{}  rank {}  {} {}  active {}",
                        tier.trait_.label(),
                        tier.rank,
                        job.label(),
                        tier.level,
                        effect
                    ),
                    (true, false) => format!(
                        "{}  rank {}  {} {}  inactive: adopt the MNK toolkit",
                        tier.trait_.label(),
                        tier.rank,
                        job.label(),
                        tier.level
                    ),
                    (false, _) => format!(
                        "{}  rank {}  {} {}  locked: reach level {}",
                        tier.trait_.label(),
                        tier.rank,
                        job.label(),
                        tier.level,
                        tier.level
                    ),
                });
            }
        }
        if job == world_core::jobs::Job::WhiteMage {
            let adopted = self.tactical.abilities.enabled();
            let detail = "Divine Seal + an implemented recovery spell expands the four implemented status cures to a 10 m LOS party area; other historical status spells are absent";
            rows.push(
                match (world_core::job_abilities::divine_veil(self.career), adopted) {
                    (true, true) => format!("Divine Veil  WHM 50  active  {detail}"),
                    (true, false) => format!(
                        "Divine Veil  WHM 50  inactive: adopt the job ability pack  {detail}"
                    ),
                    (false, _) => "Divine Veil  WHM 50  locked: reach level 50".into(),
                },
            );
        }
        if rows.is_empty() {
            rows.push(format!("{} has no trait rows in this batch", job.label()));
        }
        rows
    }

    /// Details column for the trait page: state, limits and what stays deferred.
    pub(super) fn trait_details(&self) -> Vec<String> {
        let level = world_core::melee_skills::career_level(self.career);
        if self.career.main() == Some(world_core::jobs::Job::Samurai) {
            return vec![
                format!("Samurai toolkit | earned main level {level}"),
                "Traits use earned main/support tiers; no adoption or resource grant".into(),
                "Numerical effects are authored offline approximations".into(),
                "Hasso and Seigan require a legal two-handed main weapon".into(),
                "Meditate pays its recast before restoring TP over time".into(),
                "Use F12 for earned Great Katana progression and the checked station quest".into(),
            ];
        }
        if self.career.main() == Some(world_core::jobs::Job::DarkKnight) {
            return vec![
                format!("Dark Knight toolkit | earned main level {level}"),
                "Traits use earned main/support tiers; no grant or adoption".into(),
                "Levels and magnitudes are authored offline policy".into(),
                "Souleater pays HP on landed physical hits".into(),
                "Blood Weapon heals from actual normal melee damage".into(),
                "Use K / Abilities for actions and earned merits".into(),
                "Use Career / Magic for purchased dark spells".into(),
            ];
        }
        if self.career.main() == Some(world_core::jobs::Job::Paladin) {
            use world_core::paladin::Ability;
            return vec![
                format!("Paladin toolkit | earned main level {level}"),
                "Traits become active at their own earned levels".into(),
                "Levels and magnitudes are authored offline policy".into(),
                format!(
                    "Sentinel {}s | Rampart {}s | Fealty {}s",
                    self.paladin.remaining(Ability::Sentinel).div_ceil(60),
                    self.paladin.remaining(Ability::Rampart).div_ceil(60),
                    self.paladin.remaining(Ability::Fealty).div_ceil(60)
                ),
                format!(
                    "Iron Will rank {} | Guardian rank {}",
                    self.paladin_rewards
                        .rank(world_core::paladin_rewards::Merit::IronWill),
                    self.paladin_rewards
                        .rank(world_core::paladin_rewards::Merit::Guardian)
                ),
                "Use K / Abilities for actions and earned merits".into(),
            ];
        }
        let pack = if self.trait_pack_extra() {
            "Trait pack (WHM/BLM/RDM/THF)"
        } else {
            "Trait pack (WAR/MNK)"
        };
        vec![
            format!("Main level {level}"),
            if self.trait_pack_enabled() {
                format!("{pack}: adopted")
            } else {
                format!(
                    "{pack}: {}",
                    self.trait_pack_blocker()
                        .unwrap_or("ready at your home job station")
                )
            },
            "Magnitudes are authored approximations".into(),
            "Steal is engine: the general stolen item is the".into(),
            "target's authored area-loot material under a real".into(),
            "owned item identity, never a retail steal table.".into(),
            "Gear/merit/level steal odds remain outstanding.".into(),
        ]
    }

    pub(super) fn trait_summary(&self) -> String {
        let job = self.career.main().map_or("none", |j| j.label());
        if self.career.main() == Some(world_core::jobs::Job::Samurai) {
            return "Samurai traits follow earned levels: Store TP increases actual hit TP, Zanshin follows a melee miss, Demon Killer intimidates modeled demons, and Resist Blind shortens that status. Magnitudes are authored offline approximations; no adoption or resource grant is needed.".into();
        }
        if self.career.main() == Some(world_core::jobs::Job::Paladin) {
            return "Paladin traits follow earned levels: Defense Bonus, Resist Sleep, Undead Killer, Shield Mastery, Auto Refresh and Magic Defense. Shield Mastery needs a successful block; Auto Refresh pulses only while alive. Levels and effects are authored offline policy.".into();
        }
        if self.trait_pack_enabled() {
            if self.trait_pack_extra() {
                format!(
                    "WHM/BLM/RDM/THF ordinary traits adopted for {job}. Magic attack/defence, rest and AutoRegen recovery, cast cost/time, evasion, gil, loot and extra hits apply on the ordinary paths; Petrify and Gravity are real statuses and their resistance traits shorten them. Every magnitude is an authored approximation."
                )
            } else {
                format!(
                    "WAR/MNK ordinary traits adopted for {job}. Attack/defense percent, max HP, double attack, subtle blow, counter and virus resistance apply on the ordinary combat paths; every magnitude is an authored approximation."
                )
            }
        } else {
            format!(
                "Job traits for {job} are not adopted yet. {}",
                self.trait_pack_blocker()
                    .unwrap_or("Adopt at your home job station")
            )
        }
    }
}

/// Rows bind the validated source's level thresholds to the same derived values
/// used by combat; presentation cannot invent an active tier or adoption state.
fn paladin_trait_rows(career: world_core::jobs::Career) -> Vec<String> {
    use world_core::paladin;
    let level = world_core::melee_skills::career_level(career);
    paladin::SOURCE
        .lines()
        .filter_map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            if fields.first() != Some(&"trait") {
                return None;
            }
            let thresholds: Vec<_> = fields
                .iter()
                .skip(2)
                .map_while(|field| field.parse::<u8>().ok())
                .collect();
            let (label, effect) = match fields.get(1).copied()? {
                "defensebonus" => (
                    "Defense Bonus",
                    format!("+{}% defense", paladin::defense_bonus(career)),
                ),
                "resistsleep" => (
                    "Resist Sleep",
                    format!(
                        "{}% modeled sleep resistance",
                        paladin::sleep_resistance(career)
                    ),
                ),
                "undeadkiller" => (
                    "Undead Killer",
                    format!(
                        "{}% modeled undead intimidation",
                        paladin::undead_killer(career)
                    ),
                ),
                "shieldmastery" => (
                    "Shield Mastery",
                    format!(
                        "+{} TP per successful shield block",
                        paladin::shield_mastery_tp(career)
                    ),
                ),
                "autorefresh" => (
                    "Auto Refresh",
                    format!("+{} MP every 3s while alive", paladin::auto_refresh(career)),
                ),
                "magicdefense" => (
                    "Magic Defense",
                    format!(
                        "{}% incoming magic reduction",
                        paladin::magic_defense(career)
                    ),
                ),
                _ => return None,
            };
            let rank = thresholds
                .iter()
                .filter(|threshold| level >= **threshold)
                .count();
            Some(if rank == 0 {
                format!(
                    "{label}  PLD {}  locked: reach level {}",
                    thresholds[0], thresholds[0]
                )
            } else {
                let next = thresholds
                    .iter()
                    .find(|threshold| **threshold > level)
                    .map_or(String::new(), |threshold| {
                        format!(" | next tier PLD {threshold}")
                    });
                format!("{label}  rank {rank}  active  {effect}{next}")
            })
        })
        .collect()
}

fn effect_text(effect: Effect) -> String {
    match effect {
        Effect::Percent(p) => format!("+{p}%"),
        Effect::Chance(c) => format!("{c}% chance"),
    }
}

fn extra_effect_text(effect: job_traits_extra::Effect) -> String {
    use job_traits_extra::Effect as E;
    match effect {
        E::Percent(p) => format!("+{p}%"),
        E::Chance(c) => format!("{c}% chance"),
        E::Value(v) => format!("{v} per pulse"),
    }
}

fn mnk_effect_text(effect: world_core::mnk_toolkit::Effect) -> String {
    use world_core::mnk_toolkit::Effect as E;
    match effect {
        E::Chance(c) => format!("{c}% chance"),
        E::Delay(d) => format!("{d} tick delay"),
    }
}

#[cfg(test)]
mod paladin_tests {
    use super::*;
    #[test]
    fn paladin_trait_rows_project_earned_thresholds_and_shared_effect_values() {
        let mut career = world_core::jobs::Career::start_campaign_encounters(
            world_core::jobs::Job::Paladin,
            world_core::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let locked = paladin_trait_rows(career);
        assert_eq!(locked.len(), 6);
        assert!(locked.iter().all(|row| row.contains("locked: reach level")));
        career
            .award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(50)
                    .unwrap(),
                world_core::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        let active = paladin_trait_rows(career);
        assert!(active.iter().any(|row| row
            .contains("Defense Bonus  rank 3  active  +15% defense")
            && row.contains("next tier PLD 70")));
        assert!(active
            .iter()
            .any(|row| row.contains("Shield Mastery  rank 2  active  +20 TP")));
        assert!(active
            .iter()
            .any(|row| row.contains("Auto Refresh  rank 1  active  +1 MP every 3s")));
        assert!(active
            .iter()
            .any(|row| row.contains("Magic Defense  rank 2  active  10%")));
        assert!(active.iter().all(|row| !row.contains("adopt")));
    }
}
