//! Ordinary earned weapon-skill controls; every use is revalidated by the host.
use super::*;
use ui::game::{Hit, Modal, WeaponSkillChoice};
use world_core::weapon_skills::{self, Id};

fn skill_value(raw: u16) -> String {
    format!("{}.{}", raw / 10, raw % 10)
}
/// re784: the retail weapon skills (LandSandBoat's level-75 era) the main or
/// support job may use, in id order; with no such row, every retail row. The
/// old authored 420xx rows are retired from the list (a save may still name
/// one; the host keeps accepting it).
fn catalogue(play: &PlayState) -> Vec<Id> {
    use world_core::retail_weapon_skills as retail;
    let main = play.career.main();
    let support = play.career.support().selected();
    let ids: Vec<Id> = retail::EVERY
        .into_iter()
        .filter(|id| {
            let r = retail::row(*id).expect("retail row");
            main.is_some_and(|j| r.permits(j))
                || (!r.main_only && support.is_some_and(|j| r.permits(j)))
                || (main == Some(world_core::jobs::Job::Puppetmaster)
                    && (world_core::puppetmaster_auxiliary::requires_policy(*id)
                        || world_core::puppetmaster_toolkit_master::native_row(*id).is_some()))
        })
        .collect();
    if ids.is_empty() {
        retail::EVERY.to_vec()
    } else {
        ids
    }
}
fn percent_list(wsc: [u16; 7]) -> String {
    let parts: Vec<String> = world_core::attributes::Attribute::ALL
        .into_iter()
        .zip(wsc)
        .filter(|(_, v)| *v > 0)
        .map(|(a, v)| format!("{} {}%", a.label(), v / 10))
        .collect();
    if parts.is_empty() {
        "no stat modifier".into()
    } else {
        parts.join(", ")
    }
}
fn tiers(values: [u16; 3], scale: u16) -> String {
    let f = |v: u16| {
        let (v, scale) = (u32::from(v), u32::from(scale));
        let whole = v / scale;
        let frac = (v % scale) * 100 / scale;
        if frac == 0 {
            format!("{whole}")
        } else {
            format!("{whole}.{frac:02}")
        }
    };
    format!("{}/{}/{}", f(values[0]), f(values[1]), f(values[2]))
}
fn unlock_row(id: Id) -> Option<&'static world_core::weapon_skill_unlocks::Row> {
    world_core::weapon_skill_unlocks::EVERY
        .contains(&id)
        .then(|| world_core::weapon_skill_unlocks::row(id))
}
fn merit_row(id: Id) -> Option<&'static world_core::merit_weapon_skills::Row> {
    world_core::merit_weapon_skills::EVERY
        .contains(&id)
        .then(|| world_core::merit_weapon_skills::row(id))
}
/// The ten cap-tier rows are derived too: earned by family combat skill alone,
/// with no fee, station step or learned bit.
fn master_row(id: Id) -> Option<&'static world_core::master_weapon_skills::Row> {
    world_core::master_weapon_skills::EVERY
        .contains(&id)
        .then(|| world_core::master_weapon_skills::row(id))
}
/// The four legacy commands are derived rows: always available for their family,
/// owned by no book, and executed by the action bar's own command.
fn legacy_row(id: Id) -> Option<&'static world_core::legacy_weapon_skills::Entry> {
    world_core::legacy_weapon_skills::entry(id)
}
fn behavior(id: Id) -> (&'static str, &'static str) {
    match id.id() {
        5 => (
            "5 hits | Damage varies with TP",
            "MNK main or earned support",
        ),
        23 => ("5 hits | Accuracy varies with TP", "THF main only"),
        48 => (
            "1 hit | Damage varies with TP",
            "WAR main or earned support",
        ),
        64 => (
            "2 hits | Damage varies with TP",
            "WAR main or earned support",
        ),
        80 => (
            "1 hit | May lower target evasion by 40",
            "WAR main or earned support",
        ),
        96 => (
            "1 hit | Damage varies with TP",
            "WAR/BLM main or earned support",
        ),
        112 => (
            "2 hits | Damage varies with TP",
            "WAR main or earned support",
        ),
        166 => (
            "1 hit | Critical if hit; TP affects accuracy",
            "Eligible club jobs; main or support",
        ),
        _ => unreachable!("closed weapon-skill ID"),
    }
}
impl PlayState {
    /// re784: one retail row's F8 line: its hits and kind, its skill, its fTP
    /// and stat modifiers, its skillchain properties, its gate and its added
    /// effect, all from LandSandBoat's table.
    fn retail_weapon_skill_choice(
        &self,
        id: Id,
        r: &world_core::retail_weapon_skills::Row,
    ) -> WeaponSkillChoice {
        use world_core::retail_weapon_skills::{Gate, Kind};
        let family = r.family;
        let effective = self.tactical.skills.effective(self.career, family);
        let kind = match r.kind {
            Kind::Physical => format!(
                "{} hit{}",
                r.definition.hits,
                if r.definition.hits == 1 { "" } else { "s" }
            ),
            Kind::Ranged => "1 ranged hit; spends 1 ammo".into(),
            Kind::Magical => format!(
                "{} elemental; never misses",
                r.element.map_or("Light", |e| e.label())
            ),
            Kind::Special => match id {
                Id::SpiritsWithin => "Damage from current HP".into(),
                Id::PupStarlight => "Restores the user's MP".into(),
                Id::PupMoonlight => "Restores the party's MP".into(),
                _ => "Absorbs the target's MP".into(),
            },
        };
        let mut varies = vec![format!("fTP {}", tiers(r.definition.ftp, 1000))];
        if let Some(c) = r.critical {
            varies.push(format!("crit {}%", tiers(c.map(|v| v / 10), 1)));
        }
        if r.definition.accuracy != [0; 3] {
            varies.push(format!(
                "acc {:+}/{:+}/{:+}%",
                r.definition.accuracy[0], r.definition.accuracy[1], r.definition.accuracy[2]
            ));
        }
        if let Some(a) = r.attack {
            varies.push(format!("attack x{}", tiers(a, 1000)));
        }
        let chains: Vec<&str> = r.chains.iter().map(|c| c.label()).collect();
        let gate = match r.gate {
            Gate::Skill => {
                let jobs: Vec<String> = r
                    .jobs()
                    .map(|j| world_core::retail_weapon_skills::job_code(j).to_ascii_uppercase())
                    .collect();
                format!(
                    "{}{}",
                    if r.main_only {
                        "Main job only: "
                    } else {
                        "Main or support: "
                    },
                    jobs.join("/")
                )
            }
            Gate::Quest => {
                format!(
                "Quest \"{}\": earned home-station step ({} gil, main job at the level cap) | {}",
                world_core::retail_weapon_skills::quest_name(id).unwrap_or("-"),
                world_core::weapon_skill_unlocks::FEE,
                if self.retail_weapon_skill_quest_learned(id) { "done" } else { "not done" }
            )
            }
            Gate::Relic => {
                "Relic weapon skill: needs its relic weapon (none in this engine)".into()
            }
            Gate::Mythic => {
                let vigil = world_core::weapon_points::for_ws(id.id());
                format!(
                        "Mythic weapon skill: Unlocking a Myth (Zalsuhm, Lower Jeuno), or its Vigil weapon worn with {} weapon skill points | {}",
                        vigil.map_or(0, |r| r.wsp),
                        if self.mythic_open(id) { "open" } else { "not open" }
                    )
            }
            Gate::Merit => {
                "Merit weapon skill: main job, opens at its skill (merit cost deferred)".into()
            }
        };
        let effect = r.added.map_or_else(
            || {
                if r.radius > 0 {
                    format!(
                        "Area: {} yalms around the target (primary only here)",
                        r.radius
                    )
                } else {
                    "No added effect".into()
                }
            },
            |a| {
                format!(
                    "Added effect: {}{}",
                    a.status.label(),
                    if a.status.spell().is_some() {
                        ""
                    } else {
                        " (not applied: no enemy status of that kind)"
                    }
                )
            },
        );
        let mut details = vec![
            format!("{} | {}", family.label(), kind),
            format!(
                "Skill {} / {} required | Earned {}",
                effective,
                r.level,
                skill_value(self.tactical.skills.raw(family))
            ),
            format!(
                "TP {} / 3000 | {}",
                self.tactical.amount(),
                varies.join(" | ")
            ),
            format!(
                "{} | Skillchain: {}",
                percent_list(r.definition.wsc),
                if chains.is_empty() {
                    "none".into()
                } else {
                    chains.join(", ")
                }
            ),
            gate,
            effect,
        ];
        if r.kind == Kind::Ranged {
            let shot = self.projectile.pending().map(|p| p.shot).or_else(|| {
                world_core::ranged_gear::shot(
                    self.inventory.equipped(world_core::loadout::Slot::Range),
                    self.inventory.equipped(world_core::loadout::Slot::Ammo),
                    self.career,
                )
                .ok()
            });
            details.push(shot.map_or_else(
                || "Spends all TP + 1 ammo | Equip compatible Range and Ammo".into(),
                |shot| {
                    format!(
                        "Spends all TP + 1 ammo | Aim {}t | Aftershot {}t | Recovery {}t",
                        world_core::ranged_combat::aim_ticks(shot),
                        world_core::ranged_combat::RETURN_TICKS,
                        world_core::ranged_combat::RECOVERY
                    )
                },
            ));
        }
        WeaponSkillChoice {
            id: id.id(),
            label: r.name.into(),
            blocker: if self.online() {
                self.weapon_skill_row_blocker(id).map(str::to_owned)
            } else {
                Some("Connection unavailable".into())
            },
            details,
        }
    }
    /// One authored unlock row is either a station step (quested or merit, not
    /// yet earned) or an ordinary catalog row the use gates already decide.
    fn weapon_skill_row_blocker(&self, id: Id) -> Option<&'static str> {
        if self.weapon_skill_row_uses_station(id) {
            return self.weapon_skill_learn_blocker(id);
        }
        self.weapon_skill_blocker(id)
    }
    /// The row's own action: an unearned quested or merit row runs its station
    /// step, every other row is the ordinary use.
    fn weapon_skill_row_uses_station(&self, id: Id) -> bool {
        if let Some(r) = self.retail_weapon_skill(id) {
            return r.gate == world_core::retail_weapon_skills::Gate::Quest
                && !self.retail_weapon_skill_quest_learned(id);
        }
        if id == Id::QuestedStaff && self.career.main() == Some(world_core::jobs::Job::Summoner) {
            return !self.summoner_rewards.quested_weapon_skill();
        }
        if id == Id::QuestedPolearm && self.career.main() == Some(world_core::jobs::Job::Dragoon) {
            return !self.dragoon_rewards.quested_weapon_skill();
        }
        if id == Id::QuestedAxe && self.career.main() == Some(world_core::jobs::Job::Beastmaster) {
            return !self.beastmaster_rewards.quested_weapon_skill();
        }
        if id == Id::GreatKatanaQuested {
            return !self.samurai_rewards.quested_weapon_skill();
        }
        if merit_row(id).is_some() {
            return !self.merit_weapon_skill_book.learned(id);
        }
        unlock_row(id).is_some_and(|row| {
            row.kind == world_core::weapon_skill_unlocks::Kind::Quested
                && !self.weapon_skill_unlocks.learned(id)
        })
    }
    pub(super) fn open_weapon_skills(&mut self) {
        self.inventory_open = false;
        self.career_choice = None;
        self.skills_open = false;
        self.ability_choice = None;
        let family = world_core::melee_skills::weapon(self.inventory);
        let list = catalogue(self);
        // re784: the equipped family's first listed row, else the first row.
        self.weapon_skill_choice = Some(
            weapon_skills::first_for_family(family)
                .filter(|id| list.contains(id))
                .or_else(|| list.iter().copied().find(|id| id.family() == family))
                .unwrap_or(list[0]),
        );
        self.notice = None;
    }
    pub(super) fn weapon_skills_modal(&self) -> Modal {
        self.weapon_skills_modal_for(self.weapon_skill_choice.expect("open weapon-skill panel"))
    }
    /// The panel's rows with `selected` as its cursor (re826: the Modern
    /// hotbar reads each row's readiness without opening the panel).
    pub(in crate::play) fn weapon_skills_modal_for(
        &self,
        selected: world_core::weapon_skills::Id,
    ) -> Modal {
        let rows = catalogue(self)
            .into_iter()
            .map(|id| {
                let pup = self.career.main() == Some(world_core::jobs::Job::Puppetmaster);
                if pup {
                    if let Some(row) = self.puppetmaster_auxiliary_weapon_skill_row(id) { return row; }
                }
                if let Some(r) = self.retail_weapon_skill(id) {
                    return self.retail_weapon_skill_choice(id, r);
                }
                let family = id.family();
                let effective = self.tactical.skills.effective(self.career, family);
                if world_core::ranged_weapon_skills::is_ranged(id) {
                    let shot = self.projectile.pending().map(|p|p.shot).or_else(||world_core::ranged_gear::shot(self.inventory.equipped(world_core::loadout::Slot::Range),self.inventory.equipped(world_core::loadout::Slot::Ammo),self.career).ok());
                    return WeaponSkillChoice {
                        id:id.id(),label:id.name().into(),
                        blocker:if self.online(){self.weapon_skill_blocker(id).map(str::to_owned)}else{Some("Connection unavailable".into())},
                        details:vec![
                            format!("{} | authored ranged WS; 1 hit",family.label()),
                            format!("Skill {} / {} required | Earned {}",effective,id.required_skill(),skill_value(self.tactical.skills.raw(family))),
                            format!("TP {} / 3000 | Min 1000; spends all TP + 1 ammo",self.tactical.amount()),
                            shot.map_or_else(||"Equip compatible Range and Ammo".into(),|shot|format!("Aim {}t | Aftershot {}t | Recovery {}t",world_core::ranged_combat::aim_ticks(shot),world_core::ranged_combat::RETURN_TICKS,world_core::ranged_combat::RECOVERY)),
                            "Native main or earned support; no station step or learned bit".into(),
                            "Move/Esc cancels aiming; spent TP and ammo stay spent".into(),
                        ],
                    };
                }
                if world_core::samurai_weapon_skills::index(id).is_some() {
                    let quested = id == Id::GreatKatanaQuested;
                    let d = world_core::samurai_weapon_skills::definition(id);
                    return WeaponSkillChoice {
                        id: id.id(), label: id.name().into(),
                        blocker: if self.online() { self.weapon_skill_row_blocker(id).map(str::to_owned) }
                            else { Some("Connection unavailable".into()) },
                        details: vec![
                            format!("Great Katana | {} hits | Damage varies with TP", d.hits),
                            format!("Skill {} required | Earned {}", id.required_skill(), skill_value(self.tactical.skills.raw(family))),
                            format!("TP {} / 3000 | Ordinary use pays TP at admission", self.tactical.amount()),
                            if quested { format!("Main Samurai 75 | Home station quest costs {} gil | {}", world_core::samurai_weapon_skills::QUEST_FEE, if self.samurai_rewards.quested_weapon_skill() { "learned" } else { "not learned" }) }
                                else { "Derived from actual earned skill; no fee or learned bit".into() },
                            "Authored offline progression and chains; no retail Tachi chart is asserted".into(),
                        ],
                    };
                }
                if let Some(native)=world_core::puppetmaster_toolkit_master::native_row(id) {
                    let definition=world_core::weapon_skills::definition(id);
                    return WeaponSkillChoice {id:id.id(),label:native.name.into(),blocker:if self.online(){self.weapon_skill_blocker(id).map(str::to_owned)}else{Some("Connection unavailable".into())},details:vec![
                        format!("{} hits | Hand-to-hand skill {}",definition.hits,native.skill),
                        self.puppetmaster_gear_effects_ws_help(id).join(" | "),
                        if id==Id::PupStringingPummel {"Main Puppetmaster75 | Independent Stringing study"}else{"Puppetmaster main or earned support | Full toolkit policy"}.into(),
                        match native.effect {Some(world_core::puppetmaster_toolkit_master::MasterEffect::Stun)=>"Landed hits can stun the actual target",Some(world_core::puppetmaster_toolkit_master::MasterEffect::Area)=>"Hits nearby enemies with independent defenses",None=>"Actual weapon, attributes and earned TP determine damage"}.into(),
                        if id==Id::PupStringingPummel {
                            match self.puppetmaster_stringing.stage() {
                                world_core::puppetmaster_stringing::Stage::Absent | world_core::puppetmaster_stringing::Stage::Idle => "Commission Inferno Claws and study at Endracion".into(),
                                world_core::puppetmaster_stringing::Stage::Studying => format!("Study {}/250 | Actual paid Inferno Claws WS and player chains",self.puppetmaster_stringing.points()),
                                world_core::puppetmaster_stringing::Stage::Ready => "Temporary use: equip the owned Inferno Claws; return for inspection".into(),
                                world_core::puppetmaster_stringing::Stage::Learned => "Permanently learned | MainPUP75 with legal H2H".into(),
                            }
                        }else{"Authored combat coefficients; earlier progress preserved".into()},
                    ]};
                }
                if world_core::blade_skills::ws_index(id).is_some() {
                    return WeaponSkillChoice {
                        id:id.id(),label:id.name().into(),
                        blocker:if self.online(){self.weapon_skill_blocker(id).map(str::to_owned)}else{Some("Connection unavailable".into())},
                        details:vec![
                            format!("{} | authored blade-family WS",family.label()),
                            format!("Skill {} / {} required | Earned {}",effective,id.required_skill(),skill_value(self.tactical.skills.raw(family))),
                            format!("TP {} / 3000 | Min 1000; uses all current TP",self.tactical.amount()),
                            "Adopt blade skills at home; train through eligible melee hits".into(),
                            "Derived row: no station step, fee or learned bit".into(),
                            "Job, equipped family and earned skill govern use".into(),
                        ],
                    };
                }
                if let Some(row) = unlock_row(id) {
                    let beastmaster_axe = id == Id::QuestedAxe
                        && self.career.main() == Some(world_core::jobs::Job::Beastmaster);
                    let dragoon_polearm = id == Id::QuestedPolearm
                        && self.career.main() == Some(world_core::jobs::Job::Dragoon);
                    let summoner_staff=id==Id::QuestedStaff && self.career.main()==Some(world_core::jobs::Job::Summoner);
                    let learned = self.weapon_skill_unlocks.learned(id)
                        && (!summoner_staff || self.summoner_rewards.quested_weapon_skill())
                        && (!beastmaster_axe || self.beastmaster_rewards.quested_weapon_skill())
                        && (!dragoon_polearm || self.dragoon_rewards.quested_weapon_skill());
                    return WeaponSkillChoice {
                        id: id.id(),
                        label: id.name().into(),
                        blocker: if self.online() {
                            self.weapon_skill_row_blocker(id).map(str::to_owned)
                        } else {
                            Some("Connection unavailable".into())
                        },
                        details: vec![
                            format!(
                                "{} | {}",
                                family.label(),
                                if learned {
                                    "quested, awakened"
                                } else if row.kind
                                    == world_core::weapon_skill_unlocks::Kind::Quested
                                {
                                    "quested, not awakened"
                                } else {
                                    "ordinary second tier"
                                }
                            ),
                            format!(
                                "Skill {} required | Earned {}",
                                if beastmaster_axe { 250 } else { row.threshold },
                                skill_value(self.tactical.skills.raw(family))
                            ),
                            if row.fee > 0 {
                                format!("Home job station step costs {} gil", row.fee)
                            } else {
                                "No station step: earned by combat skill".into()
                            },
                            format!("Gil {} owned", self.wallet.gil()),
                            "Authored placeholder row; no retail name, quest or NPC is asserted"
                                .into(),
                            format!(
                                "Usable {}",
                                if learned
                                    || row.kind == world_core::weapon_skill_unlocks::Kind::Ordinary
                                {
                                    "with the required skill and TP"
                                } else {
                                    "after the station step"
                                }
                            ),
                        ],
                    };
                }
                if let Some(row) = merit_row(id) {
                    let learned = self.merit_weapon_skill_book.learned(id);
                    let summary = world_core::merits::summary(self.career, self.merits);
                    return WeaponSkillChoice {
                        id: id.id(),
                        label: id.name().into(),
                        blocker: if self.online() {
                            self.weapon_skill_row_blocker(id).map(str::to_owned)
                        } else {
                            Some("Connection unavailable".into())
                        },
                        details: vec![
                            format!(
                                "{} | merit weapon skill, main job only",
                                family.label()
                            ),
                            format!(
                                "{} | {} of {} merit rows learned",
                                if learned { "learned" } else { "unlearned" },
                                self.merit_weapon_skill_book.learned_count(),
                                world_core::merit_weapon_skills::ROWS
                            ),
                            format!(
                                "Earned {} | spent {} | available {} merit points",
                                summary.earned, summary.spent, summary.available
                            ),
                            format!(
                                "{} at level {} | TP {} minimum; uses all current TP",
                                row.job.label(),
                                world_core::merit_weapon_skills::LEVEL,
                                world_core::merit_weapon_skills::TP
                            ),
                            if learned {
                                "Learned: Enter uses the shared weapon-skill path".into()
                            } else {
                                format!(
                                    "Enter spends {} earned merit at the home job station",
                                    world_core::merit_weapon_skills::COST
                                )
                            },
                            "Authored placeholder row; no retail name, merit chart or ordinal is asserted"
                                .into(),
                        ],
                    };
                }
                if let Some(row) = legacy_row(id) {
                    return WeaponSkillChoice {
                        id: id.id(),
                        label: row.label.into(),
                        blocker: if self.online() {
                            self.action_blocker(row.action).map(str::to_owned)
                        } else {
                            Some("Connection unavailable".into())
                        },
                        details: vec![
                            format!("{} | {} hits", family.label(), row.hits),
                            format!(
                                "Skill {} / {} + job required | Earned {}",
                                id.required_skill(),
                                family.label(),
                                skill_value(self.tactical.skills.raw(family))
                            ),
                            format!(
                                "TP {} / 3000 | Min 1000; uses all current TP",
                                self.tactical.amount()
                            ),
                            "Legacy command row: slot 5 runs this same action-bar command".into(),
                            "Derived row: no learned bit and no station step".into(),
                        ],
                    };
                }
                if let Some(row) = master_row(id) {
                    return WeaponSkillChoice {
                        id: id.id(),
                        label: id.name().into(),
                        blocker: if self.online() {
                            self.weapon_skill_blocker(id).map(str::to_owned)
                        } else {
                            Some("Connection unavailable".into())
                        },
                        details: vec![
                            format!("{} | cap-tier mastery", family.label()),
                            format!(
                                "Skill {} required | Earned {}",
                                row.threshold,
                                skill_value(self.tactical.skills.raw(family))
                            ),
                            format!(
                                "TP {} / 3000 | Min 1000; uses all current TP",
                                self.tactical.amount()
                            ),
                            "Earned by combat skill alone: no station step, fee or learned bit"
                                .into(),
                            "Authored placeholder row; no retail name, quest or NPC is asserted"
                                .into(),
                            "Damage coefficients are authored approximations; no additional effect"
                                .into(),
                        ],
                    };
                }
                let (effect, jobs) = behavior(id);
                WeaponSkillChoice {
                    id: id.id(),
                    label: id.name().into(),
                    blocker: if self.online() {
                        self.weapon_skill_blocker(id).map(str::to_owned)
                    } else {
                        Some("Connection unavailable".into())
                    },
                    details: vec![
                        format!("{} | {}", family.label(),if id==Id::RagingFists && self.puppetmaster_toolkit.adopted(){"MNK or PUP main or earned support"}else{jobs}),
                        format!(
                            "Skill {} / {} required | Earned {}",
                            effective,
                            id.required_skill(),
                            skill_value(self.tactical.skills.raw(family))
                        ),
                        format!(
                            "TP {} / 3000 | Min 1000; uses all current TP",
                            self.tactical.amount()
                        ),
                        effect.into(),
                        if id.id() == 80 {
                            "Full effect 180–300s with TP; resistance may shorten or prevent it"
                                .into()
                        } else {
                            "Weapon DMG, stats, target defense and hit rolls determine damage"
                                .into()
                        },
                        "Damage coefficients are authored approximations; no skillchains or bursts"
                            .into(),
                    ],
                }
            })
            .collect();
        Modal::WeaponSkills {
            selected: selected.id(),
            rows,
            summary: if self.weapon_skills.enabled() {
                format!(
                    "Equipped: {} | Ranged: {}. F12/Esc close; arrows choose, PgUp/PgDn page.",
                    world_core::melee_skills::weapon(self.inventory).label(),
                    self.projectile.phase().label()
                )
            } else {
                self.weapon_skill_adoption_blocker().map_or("Adopt WS rules at home; no skills, TP, items or HP/MP are granted.".into(),|reason|format!("WS rules not adopted: {reason}. Adoption grants no skills, TP, items or HP/MP."))
            },
            adoption_blocker: if self.online() {
                self.weapon_skill_adoption_blocker().map(str::to_owned)
            } else {
                Some("Connection unavailable".into())
            },
        }
    }
    fn use_selected_weapon_skill(&mut self) -> bool {
        let Some(id) = self.weapon_skill_choice else {
            return false;
        };
        if self.weapon_skill_row_uses_station(id) {
            let reason = self.weapon_skill_row_blocker(id).map(str::to_owned);
            let accepted = reason.is_none() && self.command(Command::LearnWeaponSkill(id));
            self.set_notice(Some(if accepted {
                if merit_row(id).is_some() {
                    format!("{} learned; one earned merit spent.", id.name())
                } else {
                    format!("{} awakened at the home job station.", id.name())
                }
            } else {
                format!(
                    "{}: {}",
                    id.name(),
                    reason
                        .as_deref()
                        .unwrap_or("Station step rejected; stop moving and try again")
                )
            }));
            return accepted;
        }
        if let Some(row) = legacy_row(id) {
            let reason = self.action_blocker(row.action).map(str::to_owned);
            let accepted = reason.is_none() && self.command(row.action.command());
            // A used weapon skill has its battle lines; only a refusal is
            // said.
            self.set_notice((!accepted).then(|| {
                format!(
                    "{}: {}",
                    row.label,
                    reason
                        .as_deref()
                        .unwrap_or("Use rejected; stop moving and try again")
                )
            }));
            if accepted {
                self.weapon_skill_choice = None;
            }
            return accepted;
        }
        let reason = self.weapon_skill_blocker(id).map(str::to_owned);
        let accepted = reason.is_none() && self.command(Command::UseWeaponSkill(id));
        self.set_notice(if !accepted {
            Some(format!(
                "{}: {}",
                id.name(),
                reason
                    .as_deref()
                    .unwrap_or("Use rejected; stop moving and try again")
            ))
        } else if world_core::ranged_weapon_skills::is_ranged(id) {
            Some(format!(
                "{} aiming. TP and one ammo spent; moving cancels without refund.",
                id.name()
            ))
        } else {
            None
        });
        if accepted {
            self.weapon_skill_choice = None;
        }
        accepted
    }
    pub(super) fn weapon_skills_key(&mut self, key: KeyCode) -> KeyAction {
        let selected = self.weapon_skill_choice.expect("open weapon-skill panel");
        let index = catalogue(self)
            .iter()
            .position(|id| *id == selected)
            .unwrap();
        match key {
            KeyCode::Escape | KeyCode::F12 => self.weapon_skill_choice = None,
            KeyCode::F8 => {
                self.weapon_skill_choice = None;
                self.skills_open = true;
                self.skills_page = 0;
            }
            KeyCode::KeyK => {
                self.weapon_skill_choice = None;
                self.career_choice = Some(0);
            }
            KeyCode::KeyC => self.open_skillchains(),
            KeyCode::ArrowUp | KeyCode::ArrowDown | KeyCode::PageUp | KeyCode::PageDown => {
                let step = if matches!(key, KeyCode::PageUp | KeyCode::PageDown) {
                    6
                } else {
                    1
                };
                let next = if matches!(key, KeyCode::ArrowUp | KeyCode::PageUp) {
                    index.saturating_sub(step)
                } else {
                    (index + step).min(catalogue(self).len() - 1)
                };
                self.weapon_skill_choice = Some(catalogue(self)[next]);
            }
            KeyCode::Enter => {
                self.use_selected_weapon_skill();
            }
            KeyCode::KeyP => self.toggle_pause(),
            _ => {}
        }
        KeyAction::Handled
    }
    pub(super) fn weapon_skills_hit(&mut self, shown: &Modal, hit: Hit) -> bool {
        let Modal::WeaponSkills {
            selected,
            rows,
            adoption_blocker,
            ..
        } = shown
        else {
            return false;
        };
        if self.weapon_skill_choice.map(Id::id) != Some(*selected) {
            return false;
        }
        let index = rows.iter().position(|r| r.id == *selected).unwrap_or(0);
        let first = index / 6 * 6;
        match hit {
            Hit::ChooseWeaponSkill(id)
                if rows.iter().skip(first).take(6).any(|row| row.id == id) =>
            {
                let Ok(id) = Id::from_id(id) else {
                    return false;
                };
                self.weapon_skill_choice = Some(id);
                true
            }
            Hit::UseWeaponSkill(id)
                if id == *selected && rows.iter().any(|r| r.id == id && r.blocker.is_none()) =>
            {
                self.use_selected_weapon_skill()
            }
            Hit::WeaponSkillsPage(forward)
                if if forward {
                    first + 6 < rows.len()
                } else {
                    first > 0
                } =>
            {
                self.weapon_skills_key(if forward {
                    KeyCode::PageDown
                } else {
                    KeyCode::PageUp
                });
                true
            }
            Hit::SkillchainsOpen => {
                self.open_skillchains();
                true
            }
            Hit::WeaponSkillsClose => {
                self.weapon_skill_choice = None;
                true
            }
            Hit::AdoptWeaponSkills if adoption_blocker.is_none() => {
                let accepted = self.command(Command::AdoptWeaponSkills);
                self.set_notice(Some(if accepted {
                    "Weapon-skill rules adopted. Earned skill and equipment still govern each action.".into()
                } else {
                    self.weapon_skill_adoption_blocker()
                        .unwrap_or("Weapon-skill adoption rejected")
                        .into()
                }));
                accepted
            }
            _ => false,
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use world_core::{
        area::{Actor, Binding, Definition, Role},
        campaign::Campaign,
        inventory::Item,
        jobs::{Career, Job},
        melee_skills::{self, Skill},
    };
    pub(in crate::play) const TARGET: u32 = 0x01064006;
    fn career(job: Job) -> Career {
        let initial = Career::start_campaign_encounters(job, Campaign::SanDoria).unwrap();
        let mut saved = initial
            .encode(world_core::job_content::rules_for(initial).unwrap())
            .unwrap();
        // Synthetic earned-cap fixture through the public strict save codec;
        // production limit-break transitions remain authority-private.
        let rules = world_core::campaign::level_sixty_five_rules().unwrap();
        saved[8..16].copy_from_slice(&rules.identity().to_le_bytes());
        let mut career = Career::decode(&saved, rules).unwrap();
        career
            .award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(65)
                    .unwrap(),
                rules,
            )
            .unwrap();
        assert_eq!(career.progress(job, rules).unwrap().level, 65);
        career
    }
    fn completed_limit_breaks(career: Career) -> world_core::limit_break::Progress {
        use world_core::limit_break as lb;
        // Completed predecessor fixture from limit_break/clouds.rs: first
        // quest, three mountain pieces and all three crests/crimson orb.
        // At cap65 Clouds and Stars correctly remain unused.
        let mut saved = [0; lb::RECORD_SIZE];
        saved[..8].copy_from_slice(b"FFXILIMT");
        saved[8..12].copy_from_slice(&3u32.to_le_bytes());
        saved[12..16].copy_from_slice(&lb::QUEST_ID.to_le_bytes());
        saved[16..24].copy_from_slice(
            &(lb::identity() ^ lb::mountains::identity() ^ lb::crests::identity()).to_le_bytes(),
        );
        saved[24] = 2;
        saved[25] = 30;
        saved[26] = 190;
        saved[27] = 15;
        saved[28] = 128;
        let progress = lb::Progress::decode(&saved, career).unwrap();
        assert_eq!(progress.encode(), saved);
        progress
    }
    pub(in crate::play) fn fixture(
        job: Job,
        item: Option<Item>,
        family: Skill,
        raw: u16,
        adopted: bool,
        home: bool,
    ) -> (PlayState, u64) {
        let (scene, ordinal, slot, spawn) = if home {
            (
                world_host::home_point::SOUTHERN_SAN_DORIA,
                230,
                6950,
                Vec3::from(world_core::campaign::INITIAL_HOME),
            )
        } else {
            (42, 100, 6820, Vec3::ZERO)
        };
        let area = Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: ordinal,
                    entity_slot: slot,
                    entity_source: 91,
                    area_source: 92,
                },
                if home {
                    vec![]
                } else {
                    vec![Actor {
                        id: TARGET,
                        source_row: 1,
                        name: "Young Wild Rabbit".into(),
                        home: spawn + Vec3::Z * 2.,
                        radius: 0.3,
                        height: 1.8,
                        role: Role::Hostile,
                    }]
                },
                spawn,
            )
            .unwrap(),
        );
        let authority = Authority::new_area(
            CollisionWorld::new([
                [
                    [spawn.x - 30., 0., spawn.z - 30.],
                    [spawn.x + 30., 0., spawn.z + 30.],
                    [spawn.x + 30., 0., spawn.z - 30.],
                ],
                [
                    [spawn.x - 30., 0., spawn.z - 30.],
                    [spawn.x - 30., 0., spawn.z + 30.],
                    [spawn.x + 30., 0., spawn.z + 30.],
                ],
            ]),
            Vec2::new(spawn.x, spawn.z),
            scene,
            area,
        )
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_additional_content(true)
        .unwrap()
        .with_attribute_content(true)
        .unwrap()
        .with_physical_content(true)
        .unwrap()
        .with_progression_gear_content(true)
        .unwrap()
        .with_combat_family_content(true)
        .unwrap()
        .with_defense_content(true)
        .unwrap()
        .with_ranged_content(true)
        .unwrap()
        .with_weapon_skill_content(true)
        .unwrap();
        let mut play = PlayState::from_client(Client::diagnostic(authority).unwrap(), None);
        let mut cp = play.snapshot(scene);
        cp.career = career(job);
        cp.limit_break = completed_limit_breaks(cp.career);
        cp.health.hp = 17;
        {
            let cp = cp.data_mut();
            cp.magic
                .clamp_to_cap(world_core::resources::caps(cp.career).mp)
        };
        {
            let cp = cp.data_mut();
            cp.inventory.enable_loadout(cp.career, cp.journey)
        }
        .unwrap();
        if let Some(item) = item {
            assert!(cp.inventory.add(item, 1));
            assert!({
                let cp = cp.data_mut();

                cp.inventory.equip(Some(item), cp.career)
            });
        }
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt(cp.career)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt_party(cp.career)
        }
        .unwrap();
        cp.party_battle.adopt_tiered_magic().unwrap();
        {
            let cp = cp.data_mut();
            cp.party_battle
                .attributes
                .adopt(cp.career, cp.inventory, true)
        }
        .unwrap();
        cp.tactical = world_core::tactical::Tactical::start(cp.career).unwrap();
        {
            let cp = cp.data_mut();

            cp.tactical.adopt_melee(cp.career, [0; 4])
        }
        .unwrap();
        // Match the normal Host initializer's numeric skills -> support ->
        // job abilities -> control ordering before adopting status/MEL1 rules.
        {
            let cp = cp.data_mut();

            cp.real_magic.adopt_support(cp.career)
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.tactical.abilities.adopt(cp.career, true)
        }
        .unwrap();
        {
            let cp = cp.data_mut();
            cp.real_magic
                .adopt_control(cp.career, cp.tactical.abilities.enabled())
        }
        .unwrap();
        {
            let cp = cp.data_mut();

            cp.afflictions.adopt(cp.career, true)
        }
        .unwrap();
        if !Skill::EXTENDED.contains(&family) && raw > 0 {
            let mut bytes = cp.tactical.skills.encode();
            bytes[24..26].copy_from_slice(&1u16.to_le_bytes());
            bytes[32..34].copy_from_slice(&(family as u16).to_le_bytes());
            bytes[34..36].copy_from_slice(&raw.to_le_bytes());
            cp.tactical.skills = melee_skills::State::decode(&bytes, cp.career).unwrap();
        }
        {
            let cp = cp.data_mut();
            cp.tactical.skills.adopt_extension(cp.career, true)
        }
        .unwrap();
        if Skill::EXTENDED.contains(&family) && raw > 0 {
            let mut bytes = cp.tactical.skills.encode_extension();
            bytes[16..18].copy_from_slice(&1u16.to_le_bytes());
            bytes[32..34].copy_from_slice(&(family as u16).to_le_bytes());
            bytes[34..36].copy_from_slice(&raw.to_le_bytes());
            {
                let cp = cp.data_mut();
                cp.tactical.skills.restore_extension(&bytes, cp.career)
            }
            .unwrap();
        }
        cp.sword_study = world_core::sword_study::Study::from_skill_projection(
            cp.tactical.skills.raw(Skill::Sword) / 10,
        );
        cp.staff_study = world_core::staff_study::Study::from_skill_projection(
            cp.tactical.skills.raw(Skill::Staff) / 10,
        );
        cp.dagger_study = world_core::dagger_study::Study::from_skill_projection(
            cp.tactical.skills.raw(Skill::Dagger) / 10,
        );
        cp.hand_study = world_core::hand_study::Study::from_skill_projection(
            cp.tactical.skills.raw(Skill::HandToHand) / 10,
        );
        {
            let cp = cp.data_mut();
            cp.party_battle.physical.adopt(
                cp.career,
                cp.party_battle.attributes,
                cp.tactical.skills,
                true,
            )
        }
        .unwrap();
        if adopted {
            {
                let cp = cp.data_mut();
                cp.weapon_skills.adopt(
                    cp.career,
                    cp.party_battle.physical,
                    cp.tactical.skills,
                    true,
                )
            }
            .unwrap();
        }
        for _ in 0..40 {
            cp.tactical.normal_impact(true, 1, 240);
        }
        play.restore(cp.clone(), scene).unwrap();
        play.debug_tools = false;
        (play, scene)
    }
    pub(in crate::play) fn engage(play: &mut PlayState) {
        assert!(play.command(Command::SelectTarget(Some(TARGET))));
        assert!(play.command(Command::Engage));
    }
    /// A monster in a fight is drawn as the host turns it (to whoever tops
    /// its enmity), not always toward the player.
    #[test]
    fn a_fighting_monster_is_drawn_facing_where_the_host_turned_it() {
        let (mut play, scene) = fixture(Job::Monk, None, Skill::HandToHand, 1250, true, false);
        engage(&mut play);
        play.update(Vec2::ZERO, 1. / 60.);
        let mut cp = play.snapshot(scene);
        let pose = cp.area_motion.pose(TARGET).unwrap();
        assert_eq!(pose.phase, world_core::area_motion::Phase::Engaged);
        // The player at its side; it has not turned.
        cp.position = (pose.position + Vec3::X * 1.5).into();
        play.restore(cp, scene).unwrap();
        let pose = play.area_motion.pose(TARGET).unwrap();
        let npc = play.npcs.iter().find(|n| n.id == TARGET).unwrap().clone();
        let faces = crate::play::npc_model(&play, &npc).transform_vector3(Vec3::Z);
        let host = Vec3::new(pose.heading.sin(), 0., pose.heading.cos());
        assert!(host.dot(Vec3::X) < 0.5, "the fixture turned it already");
        assert!(faces.dot(host) > 0.99, "{faces} {host}");
    }
    /// Opt-in rendering of the ordinary menu, using synthetic source fixtures.
    /// This is UI evidence only: no terrain, owned DATs, profiles or retail claim.
    #[test]
    fn ws1_ui_proof_export() {
        let Some(output) = std::env::var_os("FFXI_WS1_PROOF_OUTPUT") else {
            return;
        };
        let workspace = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap();
        let output = asset_cache::proof_output::Output::create(
            std::path::Path::new(&output),
            &workspace.join("target"),
            &workspace.join(".git"),
        )
        .expect("exclusive absolute output below workspace target");
        let gpu = renderer::Headless::new().expect("requested UI proof needs a GPU adapter");
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut world = renderer::mesh::MeshRenderer::new(&gpu.device, format);
        let mut overlay = renderer::overlay::OverlayRenderer::new(&gpu.device, format);
        let mut notes = String::from(
            "WS1 ordinary SceneHud menu; native headless GPU overlay composite.\n\
             Synthetic earned-skill/TP fixtures, actual UI/font/hit controls; empty background.\n\
             No owned assets, real world, profile, retail coefficient or human review claim.\n",
        );
        for usable in [false, true] {
            for page in 0..2 {
                let (job, item, family, raw, native) = if page == 0 {
                    (Job::Monk, None, Skill::HandToHand, 1250, 5)
                } else {
                    (Job::WhiteMage, Some(Item::OnionRod), Skill::Club, 1750, 166)
                };
                let (mut play, _) = fixture(
                    job,
                    item,
                    family,
                    if usable { raw } else { raw - 1 },
                    true,
                    false,
                );
                engage(&mut play);
                play.key(KeyCode::F12, false);
                assert_eq!(play.weapon_skill_choice.unwrap().id(), native);
                assert_eq!(
                    play.weapon_skill_blocker(Id::from_id(native).unwrap())
                        .is_none(),
                    usable
                );
                let mut hud = crate::load_hud().unwrap();
                for size in [(640, 480), (1280, 720)] {
                    let canvas = hud
                        .update_game(play.game_ui_model("WS1 UI proof"), size, 1.)
                        .expect("fresh proof canvas");
                    overlay
                        .upload(
                            &gpu.device,
                            &gpu.queue,
                            (canvas.width, canvas.height),
                            &canvas.pixels,
                        )
                        .unwrap();
                    let visible = hud.visible_lines().join("\n");
                    assert!(visible.contains(Id::from_id(native).unwrap().name()));
                    assert_eq!(
                        hud.modal_hit_center(Hit::UseWeaponSkill(native)).is_some(),
                        usable
                    );
                    let frame = world.render_offscreen_with_overlays(
                        &gpu.device,
                        &gpu.queue,
                        (glam::Mat4::IDENTITY, Vec3::ZERO),
                        size,
                        &mut [],
                        &[&overlay],
                    );
                    assert!(frame.non_background_count() > 1000);
                    let state = if usable { "usable" } else { "locked" };
                    let name = format!("ws1-page{page}-{state}-{}x{}", size.0, size.1);
                    output
                        .write(&format!("{name}.png"), &frame.png_bytes())
                        .unwrap();
                    output
                        .write(&format!("{name}.txt"), visible.as_bytes())
                        .unwrap();
                    notes.push_str(&format!("{name}.png selected={native} usable={usable}\n"));
                }
            }
        }
        output.write("proof.txt", notes.as_bytes()).unwrap();
    }
    #[test]
    fn ws1_panel_paints_pages_native_ids_blockers_and_rejects_stale_resize_hits() {
        let (mut play, scene) = fixture(Job::Monk, None, Skill::HandToHand, 1249, true, false);
        play.key(KeyCode::F12, false);
        let first = play.game_modal().unwrap();
        let Modal::WeaponSkills { rows, .. } = &first else {
            panic!("WS panel missing");
        };
        // re784: the Monk's retail rows, in id order (Combo first).
        let monk = world_core::retail_weapon_skills::rows()
            .iter()
            .filter(|r| r.permits(Job::Monk))
            .count();
        assert_eq!(rows.len(), monk);
        assert_eq!(rows[0].id, 1);
        let raging = rows.iter().find(|r| r.id == 5).unwrap();
        assert!(raging
            .details
            .join(" ")
            .contains("Skill 124 / 125 required"));
        assert!(raging.blocker.is_some());
        let before = play.snapshot(scene);
        assert!(!play.modal_input(&first, Hit::UseWeaponSkill(5)));
        assert!(
            !play.modal_input(&first, Hit::ChooseWeaponSkill(166)),
            "off-page hit"
        );
        assert!(!play.modal_input(&first, Hit::UseWeaponSkill(u16::MAX)));
        let mut hud = crate::load_hud().unwrap();
        for size in [(1280, 720), (720, 480)] {
            hud.update_game(play.game_ui_model("WS1"), size, 1.)
                .unwrap();
            let text = hud.visible_lines().join(" ");
            for name in [
                "Combo",
                "Shoulder Tackle",
                "One Inch Punch",
                "Backhand Blow",
                "Raging Fists",
                "Spinning Attack",
            ] {
                assert!(text.contains(name), "{name} clipped at {size:?}: {text}");
            }
            assert!(hud.modal_hit_center(Hit::UseWeaponSkill(5)).is_none());
            let next = hud.modal_hit_center(Hit::WeaponSkillsPage(true)).unwrap();
            assert_eq!(
                hud.modal_hit(next, size, 1.),
                Some((first.clone(), Hit::WeaponSkillsPage(true)))
            );
            assert!(hud.modal_hit(next, (size.0 + 1, size.1), 1.).is_none());
        }
        assert!(play.modal_input(&first, Hit::WeaponSkillsPage(true)));
        assert!(!play.modal_input(&first, Hit::WeaponSkillsPage(true)));
        let second = play.game_modal().unwrap();
        hud.update_game(play.game_ui_model("WS1"), (720, 480), 1.)
            .unwrap();
        let text = hud.visible_lines().join(" ");
        assert!(text.contains("Howling Fist") && text.contains("Dragon Kick"));
        assert!(play.modal_input(&second, Hit::ChooseWeaponSkill(8)));
        assert_eq!(play.weapon_skill_choice.unwrap().id(), 8);
        assert_eq!(play.snapshot(scene), before);
        play.key(KeyCode::F8, false);
        assert!(matches!(
            play.game_modal(),
            Some(Modal::Skills { page: 0, .. })
        ));
        play.key(KeyCode::KeyW, false);
        assert!(matches!(
            play.game_modal(),
            Some(Modal::WeaponSkills { .. })
        ));
    }
    #[test]
    fn ws1_home_adoption_button_uses_authority_and_grants_nothing() {
        let (mut play, scene) = fixture(
            Job::Warrior,
            Some(Item::BronzeAxe),
            Skill::Axe,
            0,
            false,
            true,
        );
        play.key(KeyCode::F12, false);
        let ready = play.game_modal().unwrap();
        assert!(matches!(
            &ready,
            Modal::WeaponSkills {
                adoption_blocker: None,
                ..
            }
        ));
        let before = play.snapshot(scene);
        assert!(play.modal_input(&ready, Hit::AdoptWeaponSkills));
        assert!(!play.modal_input(&ready, Hit::AdoptWeaponSkills));
        let mut after = play.snapshot(scene);
        assert!(after.weapon_skills.enabled());
        after.weapon_skills = before.weapon_skills;
        assert_eq!(after, before);
    }
    #[test]
    fn ws1_later_three_are_reachable_with_typed_menu_use_and_named_feedback() {
        for (native, job, item, family, raw) in [
            (5, Job::Monk, None, Skill::HandToHand, 1250),
            (23, Job::Thief, Some(Item::OnionDagger), Skill::Dagger, 2000),
            (166, Job::WhiteMage, Some(Item::OnionRod), Skill::Club, 1750),
        ] {
            let (mut play, scene) = fixture(job, item, family, raw, true, false);
            engage(&mut play);
            play.key(KeyCode::F12, false);
            let id = Id::from_id(native).unwrap();
            // re784: F12 selects the family's first retail row; choose this one.
            play.weapon_skill_choice = Some(id);
            assert_eq!(play.weapon_skill_blocker(id), None);
            let shown = play.game_modal().unwrap();
            let before = play.snapshot(scene);
            let mut hud = crate::load_hud().unwrap();
            hud.update_game(play.game_ui_model("WS1"), (720, 480), 1.)
                .unwrap();
            let point = hud
                .modal_hit_center(Hit::UseWeaponSkill(native))
                .expect("ready typed use control");
            let (painted, hit) = hud.modal_hit(point, (720, 480), 1.).unwrap();
            assert_eq!(painted, shown);
            assert!(play.modal_input(&painted, hit));
            assert!(!play.modal_input(&shown, Hit::UseWeaponSkill(native)));
            assert!(play.notice.as_deref().is_none_or(|n| n.contains(id.name())));
            assert_eq!(play.action_pose(), Some(0));
            assert!(play.tactical.amount() < before.tactical.amount());
            assert_eq!(play.inventory, before.inventory);
            assert_eq!(play.health, before.health);
            assert_eq!(play.magic, before.magic);
            assert!(play.battle.entries().iter().any(|e|matches!(e.kind,world_core::battle::Kind::Hit{source:world_core::battle::Source::WeaponSkill(actual),..}if actual==id)));
        }
    }
    #[test]
    fn ws1_equipment_or_job_change_invalidates_painted_use_without_payment() {
        let (mut play, scene) = fixture(Job::Monk, None, Skill::HandToHand, 1250, true, false);
        engage(&mut play);
        play.key(KeyCode::F12, false);
        let shown = play.game_modal().unwrap();
        let mut cp = play.snapshot(scene);
        cp.career = career(Job::Warrior);
        play.restore(cp.clone(), scene).unwrap();
        let before = play.snapshot(scene);
        assert!(!play.modal_input(&shown, Hit::UseWeaponSkill(5)));
        assert_eq!(play.snapshot(scene), before);
        assert!(play.weapon_skill_blocker(Id::from_id(5).unwrap()).is_some());
        let mut cp = before;
        assert!(cp.inventory.add(Item::BronzeAxe, 1));
        assert!({
            let cp = cp.data_mut();

            cp.inventory.equip(Some(Item::BronzeAxe), cp.career)
        });
        play.restore(cp.clone(), scene).unwrap();
        let before = play.snapshot(scene);
        assert!(!play.modal_input(&shown, Hit::UseWeaponSkill(5)));
        assert_eq!(play.snapshot(scene), before);
    }
    #[test]
    fn legacy_weapon_skill_rows_are_derived_f8_rows_on_the_action_bar_route() {
        // re784: the four legacy commands' retail rows (Combo 1, Wasp Sting
        // 16, Fast Blade 32, Heavy Swing 176) replace the derived 420xx rows on
        // the F8 page and run the ordinary weapon-skill path.
        let (mut play, scene) = fixture(
            Job::Warrior,
            Some(Item::OnionSword),
            Skill::Sword,
            50,
            true,
            false,
        );
        play.key(KeyCode::F12, false);
        let shown = play.game_modal().unwrap();
        let Modal::WeaponSkills { rows, .. } = &shown else {
            panic!("WS panel missing");
        };
        for legacy in world_core::legacy_weapon_skills::EVERY {
            assert!(!rows.iter().any(|r| r.id == legacy.id()));
        }
        for (native, family, hits) in [
            (1, Skill::HandToHand, 3),
            (16, Skill::Dagger, 1),
            (32, Skill::Sword, 2),
        ] {
            let row = rows
                .iter()
                .find(|row| row.id == native)
                .unwrap_or_else(|| panic!("{native} row missing"));
            let text = row.details.join(" ");
            assert!(text.contains(family.label()), "{text}");
            assert!(
                text.contains(&format!("{hits} hit{}", if hits == 1 { "" } else { "s" })),
                "{text}"
            );
            assert!(text.contains("/ 5 required"), "{text}");
        }
        engage(&mut play);
        play.key(KeyCode::F12, false);
        let fast_blade = Id::FastBlade;
        play.weapon_skill_choice = Some(fast_blade);
        let shown = play.game_modal().unwrap();
        let before = play.snapshot(scene);
        assert!(play.modal_input(&shown, Hit::UseWeaponSkill(32)));
        // A used weapon skill says nothing: its battle lines tell it.
        assert!(play.notice.is_none());
        assert!(play.tactical.amount() < before.tactical.amount());
        assert!(play.battle.entries().iter().any(|e| matches!(
            e.kind,
            world_core::battle::Kind::Hit {
                source: world_core::battle::Source::WeaponSkill(Id::FastBlade),
                ..
            }
        )));
    }
    #[test]
    fn ws1_five_first_family_key5_actions_keep_their_actual_names() {
        for (native, item, family) in [
            (48, Item::Claymore, Skill::GreatSword),
            (64, Item::BronzeAxe, Skill::Axe),
            (80, Item::ButterflyAxe, Skill::GreatAxe),
            (96, Item::BronzeZaghnal, Skill::Scythe),
            (112, Item::Harpoon, Skill::Polearm),
        ] {
            let (mut play, scene) = fixture(Job::Warrior, Some(item), family, 50, true, false);
            engage(&mut play);
            let id = Id::from_id(native).unwrap();
            assert_eq!(
                play.primary_weapon_skill(),
                world_core::authority::Action::WeaponSkill(id)
            );
            assert_eq!(
                crate::action_bar::key(play.primary_weapon_skill()),
                KeyCode::Digit5
            );
            let before = play.snapshot(scene);
            play.key(KeyCode::Digit5, false);
            assert!(play.notice.is_none());
            assert!(play.tactical.amount() < before.tactical.amount());
        }
    }
    #[test]
    fn wave_b_catalog_lists_ranged_and_blade_rows_without_learning_or_station_steps() {
        // re784: a Ranger's page lists the retail archery and marksmanship
        // rows; the authored ranged and blade rows are retired from it.
        let (mut play, _) = fixture(Job::Ranger, None, Skill::Sword, 0, true, false);
        play.open_weapon_skills();
        let Modal::WeaponSkills { rows, .. } = play.game_modal().unwrap() else {
            panic!("WS catalog missing")
        };
        for id in world_core::ranged_weapon_skills::EVERY
            .into_iter()
            .chain(world_core::blade_skills::WEAPON_SKILLS)
        {
            assert!(!rows.iter().any(|row| row.id == id.id()));
        }
        let mut seen = 0;
        for r in world_core::retail_weapon_skills::rows().iter().filter(|r| {
            r.permits(Job::Ranger)
                && matches!(r.family, Skill::Archery | Skill::Marksmanship)
                && r.gate == world_core::retail_weapon_skills::Gate::Skill
        }) {
            let row = rows.iter().find(|row| row.id == r.id.id()).unwrap();
            assert_eq!(row.label, r.name);
            assert!(!play.weapon_skill_row_uses_station(r.id));
            let text = row.details.join(" ");
            assert!(text.contains(r.family.label()), "{text}");
            assert!(text.contains(&format!("/ {} required", r.level)), "{text}");
            seen += 1;
        }
        assert_eq!(seen, 14); // re791: + Refulgent Arrow, Numbing Shot
        let detonator = rows
            .iter()
            .find(|row| row.id == Id::Detonator.id())
            .unwrap();
        assert!(play.weapon_skill_row_uses_station(Id::Detonator));
        assert!(detonator
            .details
            .join(" ")
            .contains("Shoot First, Ask Questions Later"));
    }
    #[test]
    fn wave_b_f8_blade_button_shows_both_families_and_uses_the_typed_authority_command() {
        let (mut play, scene) = fixture(Job::Warrior, None, Skill::Sword, 0, true, true);
        play.skills_open = true;
        play.skills_page = 1;
        let shown = play.game_modal().unwrap();
        let Modal::Skills {
            rows,
            blade_blocker: None,
            ..
        } = &shown
        else {
            panic!("blade adoption must be reachable at home")
        };
        assert_eq!(rows.len(), 7);
        assert!(rows[5].starts_with("Katana"));
        assert!(rows[6].starts_with("Great Katana"));
        let mut hud = crate::load_hud().unwrap();
        for size in [(640, 480), (1280, 720), (480, 360)] {
            hud.update_game(play.game_ui_model("Blade skills"), size, 1.)
                .unwrap();
            let text = hud.visible_lines().join(" ");
            assert!(text.contains("Katana"));
            assert!(text.contains("Great Katana"));
            assert!(hud.modal_hit_center(Hit::AdoptBladeSkills).is_some());
        }
        let before = play.snapshot(scene);
        assert!(play.modal_input(&shown, Hit::AdoptBladeSkills));
        assert!(play.tactical.skills.blades_enabled());
        assert!(
            !play.modal_input(&shown, Hit::AdoptBladeSkills),
            "stale adoption cannot repeat"
        );
        let after = play.snapshot(scene);
        assert_eq!(after.career, before.career);
        assert_eq!(after.inventory, before.inventory);
        assert_eq!(after.wallet, before.wallet);
        assert_eq!(after.health, before.health);
        assert_eq!(after.magic, before.magic);
        assert_eq!(
            after.tactical.skills.encode(),
            before.tactical.skills.encode()
        );
        assert_eq!(
            after.tactical.skills.encode_extension(),
            before.tactical.skills.encode_extension()
        );
        assert_eq!(after.tactical.skills.raw(Skill::Katana), 0);
        assert_eq!(after.tactical.skills.raw(Skill::GreatKatana), 0);
        assert!(world_core::job_access::enabled(Job::Ninja));
        assert!(world_core::job_access::enabled(Job::Samurai));
        assert!(world_core::job_access::enabled(Job::Bard));
    }
    #[test]
    fn wave_b_f12_ranged_use_hit_starts_paid_aim_and_rejects_a_stale_hit() {
        let (mut play, scene) = fixture(Job::Ranger, None, Skill::Sword, 0, true, false);
        let mut cp = play.snapshot(scene);
        {
            let cp = cp.data_mut();
            cp.tactical.skills.adopt_defense(cp.career, true)
        }
        .unwrap();
        {
            let cp = cp.data_mut();
            cp.tactical.skills.adopt_ranged(cp.career, true)
        }
        .unwrap();
        for _ in 0..16_384 {
            if {
                let cp = cp.data_mut();
                cp.tactical.skills.effective(cp.career, Skill::Archery)
            } >= 5
            {
                break;
            }
            {
                let cp = cp.data_mut();
                cp.tactical.skills.train(cp.career, Skill::Archery, 65)
            };
        }
        assert!(cp.inventory.add(Item::Shortbow, 1));
        assert!(cp.inventory.add(Item::StoneArrow, 1));
        assert!({
            let cp = cp.data_mut();
            cp.inventory.equip_slot(
                world_core::loadout::Slot::Range,
                Some(Item::Shortbow),
                cp.career,
            )
        });
        assert!({
            let cp = cp.data_mut();
            cp.inventory.equip_slot(
                world_core::loadout::Slot::Ammo,
                Some(Item::StoneArrow),
                cp.career,
            )
        });
        cp.position = Vec3::new(0., 0., -8.).to_array();
        play.restore(cp.clone(), scene).unwrap();
        engage(&mut play);
        play.open_weapon_skills();
        play.weapon_skill_choice = Some(Id::FlamingArrow);
        let shown = play.game_modal().unwrap();
        let Modal::WeaponSkills { rows, .. } = &shown else {
            panic!("WS panel missing")
        };
        let row = rows
            .iter()
            .find(|row| row.id == Id::FlamingArrow.id())
            .unwrap();
        assert_eq!(row.blocker, None, "{:?}", row.blocker);
        let text = row.details.join(" ");
        assert!(text.contains("all TP + 1 ammo"), "{text}");
        assert!(text.contains("Aim "));
        assert!(text.contains("Recovery 66t"));
        let mut hud = crate::load_hud().unwrap();
        hud.update_game(play.game_ui_model("Ranged WS"), (720, 480), 1.)
            .unwrap();
        let point = hud
            .modal_hit_center(Hit::UseWeaponSkill(Id::FlamingArrow.id()))
            .expect("ready typed ranged WS button");
        let (painted, hit) = hud.modal_hit(point, (720, 480), 1.).unwrap();
        let before = play.snapshot(scene);
        assert!(play.modal_input(&painted, hit));
        assert!(!play.modal_input(&painted, hit));
        assert_eq!(
            play.projectile.phase(),
            world_core::ranged_combat::Phase::Windup
        );
        assert_eq!(
            play.ranged_weapon_skill.pending(),
            Some((Id::FlamingArrow, before.tactical.amount()))
        );
        assert_eq!(play.tactical.amount(), 0);
        assert_eq!(play.inventory.count(Item::StoneArrow), 0);
        assert!(play.notice.as_deref().unwrap().contains("aiming"));
        assert!(!play.battle.entries().iter().any(|entry| matches!(
            entry.kind,
            world_core::battle::Kind::Hit {
                source: world_core::battle::Source::Ranged,
                ..
            }
        )));
    }
}
