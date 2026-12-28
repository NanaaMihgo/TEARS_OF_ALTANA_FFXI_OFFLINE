//! Ordinary job abilities, projected from host-owned eligibility and timers.
use super::martial_jobs::menu_command as martial_menu_command;
use super::*;
use world_core::job_abilities::{eligible, Ability};
use world_core::merits::{self, Group2};
use world_core::party_abilities as party;
use world_core::special_abilities as sp;
use world_core::thf_toolkit::Thf;
use world_core::{mnk_toolkit, support_abilities};
use world_core::{paladin, paladin_rewards};
/// Reserved menu ids for the THF toolkit abilities, beside the job abilities,
/// Steal and the special abilities.
const THF_MENU_BASE: u16 = 160;
const THF_ADOPT_ID: u16 = 240;
/// The JAB7 packs sit beside the THF toolkit: the support abilities, the MNK
/// hand-to-hand toolkit and the thirteen earned-merit rows of the main job.
const SUPPORT_MENU_BASE: u16 = 168;
const MNK_MENU_BASE: u16 = 176;
const SUPPORT_ADOPT_ID: u16 = 241;
const MNK_ADOPT_ID: u16 = 242;
const MERIT_MENU_BASE: u16 = 200;
const MERIT_RESPEC_ID: u16 = 250;
const GENERAL_STR_MERIT_ID: u16 = 251;
const GENERAL_MERIT_RESPEC_ID: u16 = 252;
const GENERAL_VIT_MERIT_ID: u16 = 253;
const GENERAL_DEX_MERIT_ID: u16 = 254;
const MERIT_WEAPON_SKILL_ADOPT_ID: u16 = 243;
const GENERAL_AGI_MERIT_ID: u16 = 244;
const GENERAL_INT_MERIT_ID: u16 = 245;
const GENERAL_MND_MERIT_ID: u16 = 246;
const GENERAL_CHR_MERIT_ID: u16 = 247;
const GROUP1_EVASION_MERIT_ID: u16 = 248;
const GROUP1_MERIT_RESPEC_ID: u16 = 249;
const GROUP1_HP_MERIT_ID: u16 = 255;
// Transient UI identity, outside the legacy adoption and admitted-job bands.
const GROUP1_MP_MERIT_ID: u16 = 8500;
const GROUP1_ENHANCING_MERIT_ID: u16 = 239;
const GROUP1_ENFEEBLING_MERIT_ID: u16 = 238;
const GROUP1_ELEMENTAL_MERIT_ID: u16 = 237;
const GROUP1_HEALING_MERIT_ID: u16 = 236;
const GROUP1_DIVINE_MERIT_ID: u16 = 235;
// These bands avoid the existing complete-magic merit rows184..194 and the
// party-transfer rows224..226. Host command ids are a separate namespace.
const PALADIN_MENU_BASE: u16 = 216;
const PALADIN_MERIT_BASE: u16 = 227;
const PALADIN_RESPEC_ID: u16 = 231;
const PALADIN_REPRISAL_LEARN_ID: u16 = 232;
const PALADIN_REPRISAL_CAST_ID: u16 = 233;
const PALADIN_REPRISAL_BUY_ID: u16 = 234;
fn paladin_menu_id(ability: paladin::Ability) -> u16 {
    PALADIN_MENU_BASE + ability as u16 - 1
}
fn paladin_menu(id: u16) -> Option<paladin::Ability> {
    id.checked_sub(PALADIN_MENU_BASE)
        .and_then(|index| paladin::Ability::EVERY.get(index as usize).copied())
}
fn paladin_merit_menu_id(row: paladin_rewards::Merit) -> u16 {
    PALADIN_MERIT_BASE + row as u16 - 1
}
fn paladin_merit_menu(id: u16) -> Option<paladin_rewards::Merit> {
    id.checked_sub(PALADIN_MERIT_BASE)
        .and_then(|index| paladin_rewards::Merit::EVERY.get(index as usize).copied())
}
/// The party-ability rows share reserved ids from 224 up, above the merit block
/// and below the adoption rows; Warcry is the first of them and the two THF
/// transfers follow it.
const WARCRY_MENU_ID: u16 = 224;
const ACCOMPLICE_MENU_ID: u16 = 225;
const COLLABORATOR_MENU_ID: u16 = 226;
/// The transfer rows open the ordinary `;` panel on that ability, so the real
/// member chooser and the existing `Command::UsePartyAbility` do the transfer.
pub(super) fn party_transfer_menu(id: u16) -> Option<party::Ability> {
    match id {
        ACCOMPLICE_MENU_ID => Some(party::Ability::Accomplice),
        COLLABORATOR_MENU_ID => Some(party::Ability::Collaborator),
        _ => None,
    }
}
fn support_menu_id(a: support_abilities::Ability) -> u16 {
    SUPPORT_MENU_BASE
        + support_abilities::Ability::EVERY
            .iter()
            .position(|x| *x == a)
            .expect("support ability") as u16
}
fn support_menu(id: u16) -> Option<support_abilities::Ability> {
    id.checked_sub(SUPPORT_MENU_BASE).and_then(|n| {
        support_abilities::Ability::EVERY
            .get(usize::from(n))
            .copied()
    })
}
fn mnk_menu_id(a: mnk_toolkit::Ability) -> u16 {
    MNK_MENU_BASE + a as u16 - 1
}
fn mnk_menu(id: u16) -> Option<mnk_toolkit::Ability> {
    id.checked_sub(MNK_MENU_BASE)
        .and_then(|n| mnk_toolkit::Ability::EVERY.get(usize::from(n)).copied())
}
fn merit_menu_id(row: Group2) -> u16 {
    if row as u16 <= 16 {
        MERIT_MENU_BASE + row as u16 - 1
    } else {
        184 + row as u16 - 17
    }
}
fn merit_menu(id: u16) -> Option<Group2> {
    let row = if (200..=215).contains(&id) {
        id - 199
    } else if (184..=194).contains(&id) {
        id - 184 + 17
    } else {
        return None;
    };
    u8::try_from(row)
        .ok()
        .and_then(|row| Group2::decode(row).ok())
}
fn thf_menu_id(t: Thf) -> u16 {
    THF_MENU_BASE + t.ability_index().expect("THF ability") as u16
}
fn thf_menu(id: u16) -> Option<Thf> {
    id.checked_sub(THF_MENU_BASE)
        .and_then(|n| Thf::ABILITY.get(usize::from(n)).copied())
}
fn special_menu(id: u16) -> Option<sp::Ability> {
    id.checked_sub(128)
        .and_then(|n| u8::try_from(n).ok())
        .and_then(|n| sp::Ability::decode(n).ok())
}
fn special_menu_id(a: sp::Ability) -> u16 {
    u16::from(a.menu_id())
}
fn base_menu(id: u16) -> Result<Ability, String> {
    Ability::decode(u8::try_from(id).map_err(|_| "Unknown ability menu id".to_owned())?)
}
impl PlayState {
    /// Native battle menus show earned main/support actions. The complete
    /// service catalogue remains available in the ordinary Abilities panel.
    pub(super) fn field_battle_ability_visible(&self, id: u16) -> bool {
        if let Some(command) = super::admitted_jobs::menu_command(id) {
            return matches!(
                command,
                Command::UseNinjaStance(_)
                    | Command::UseMijinGakure
                    | Command::UseBlueAbility(_)
                    | Command::PhantomRoll(_)
                    | Command::DoubleUp
                    | Command::QuickDraw(_)
                    | Command::RandomDeal
                    | Command::SnakeEye
                    | Command::Fold
                    | Command::WildCard
                    | Command::UseWaltz(_)
                    | Command::UseSamba(_)
                    | Command::UseStep(_)
                    | Command::UseFlourish(_)
                    | Command::UseTrance
                    | Command::UseChocoboJig
                    | Command::UseArts(_)
                    | Command::UseStratagem(_)
                    | Command::UseScholarAbility(_)
                    | Command::UseTabulaRasa
                    | Command::UsePartyAbility { .. }
                    | Command::Post75Ability(_)
                    | Command::JobKit(_)
                    | Command::ExpansionJob(
                        world_core::expansion_runtime::Intent::Ability(_)
                            | world_core::expansion_runtime::Intent::Rune(_)
                    )
            );
        }
        if paladin_merit_menu(id).is_some() {
            return false;
        }
        if let Some(command) = martial_menu_command(id) {
            return matches!(
                command,
                Command::UseDarkKnightAbility(_)
                    | Command::UseRangerAbility(_)
                    | Command::UseSamuraiAbility(_)
                    | Command::SelectSamuraiAlly(_)
            );
        }
        if let Some(command) = self.bard_command(id) {
            return matches!(command, Command::UseBardAbility(_));
        }
        if let Some(command) = super::summoner::menu_command(id) {
            return matches!(command, Command::UseSummonerAbility(_));
        }
        if let Some(command) = super::beastmaster::menu_command(id) {
            return matches!(
                command,
                Command::UseBeastmasterAbility(_)
                    | Command::UseBeastmasterReady(_)
                    | Command::ScanBeastmaster
            );
        }
        if let Some(command) = super::dragoon::menu_command(id) {
            return matches!(command, Command::UseDragoonAbility(_));
        }
        if let Some(command) = self
            .puppetmaster_command(id)
            .or_else(|| super::puppetmaster::menu_command(id))
        {
            return matches!(
                command,
                Command::UsePuppetmasterAbility(_) | Command::PuppetmasterStringing(_)
            );
        }
        if let Ok(a) = base_menu(id) {
            return eligible(self.career, a);
        }
        if let Some(a) = special_menu(id) {
            return self.career.main() == Some(a.job());
        }
        if let Some(a) = thf_menu(id) {
            return world_core::thf_toolkit::earned(self.career, a);
        }
        if let Some(a) = support_menu(id) {
            return world_core::support_abilities::earned(self.career, a);
        }
        if let Some(a) = mnk_menu(id) {
            return world_core::mnk_toolkit::earned_ability(self.career, a);
        }
        if let Some(row) = merit_menu(id) {
            return self.merits.allocated(row) && row.is_ability();
        }
        if id == u16::from(world_core::steal::MENU_ID) {
            return world_core::steal::eligible(self.career, !self.stars.inside());
        }
        if id == WARCRY_MENU_ID {
            return super::admitted_jobs::earned_party_ability(self.career, party::Ability::Warcry);
        }
        if let Some(a) = party_transfer_menu(id) {
            return super::admitted_jobs::earned_party_ability(self.career, a);
        }
        true
    }
    pub(super) fn field_pet_ability_visible(&self, id: u16) -> bool {
        if self.pet_menu_command(id).is_some() {
            return true;
        }
        if let Some(command) = super::beastmaster::menu_command(id) {
            return matches!(
                command,
                Command::UseBeastmasterAbility(_)
                    | Command::UseBeastmasterReady(_)
                    | Command::ScanBeastmaster
            );
        }
        if let Some(command) = super::dragoon::menu_command(id) {
            return matches!(command, Command::UseDragoonAbility(_));
        }
        if let Some(command) = super::summoner::menu_command(id) {
            return matches!(
                command,
                Command::SummonAvatar(_)
                    | Command::UseBloodPact(_)
                    | Command::UseSummonerAbility(_)
            );
        }
        if let Some(command) = self
            .puppetmaster_command(id)
            .or_else(|| super::puppetmaster::menu_command(id))
        {
            return matches!(
                command,
                Command::UsePuppetmasterAbility(_) | Command::PuppetmasterStringing(_)
            );
        }
        false
    }
    fn paladin_rows_available(&self) -> bool {
        self.career.main() == Some(world_core::jobs::Job::Paladin)
            || self.career.support().selected() == Some(world_core::jobs::Job::Paladin)
    }
    fn paladin_main(&self) -> bool {
        self.career.main() == Some(world_core::jobs::Job::Paladin)
    }
    fn paladin_ability_rows(&self) -> Vec<ui::game::AbilityChoice> {
        if !self.paladin_rows_available() {
            return Vec::new();
        }
        paladin::Ability::EVERY.into_iter().map(|ability| {
            let d = ability.definition();
            ui::game::AbilityChoice {
                id: paladin_menu_id(ability), label: ability.label().into(),
                blocker: if self.online() { self.paladin_ability_blocker(ability).map(str::to_owned) } else { Some("Connection unavailable".into()) },
                cancel_blocker: Some("No cancellable effect".into()),
                details: vec![
                    format!("PLD {} | authored offline policy", d.level),
                    format!("Duration {}s | Recast {}s before merit reductions", d.duration / 60, d.recast / 60),
                    format!("Active {}s | Ready in {}s", self.paladin.remaining(ability).div_ceil(60), self.paladin.recast(ability).div_ceil(60)),
                    match ability {
                        paladin::Ability::HolyCircle => "Improves physical attacks against modeled undead",
                        paladin::Ability::ShieldBash => "Requires a shield and a hostile target; deals damage and interrupts",
                        paladin::Ability::Sentinel => "Reduces physical damage and enmity loss with Guardian merits",
                        paladin::Ability::Cover => "Protects the host-selected nearby ally; no ally means refusal",
                        paladin::Ability::Rampart => "Reduces magic damage; Iron Will improves interruption resistance",
                        paladin::Ability::Invincible => "Physical immunity; pays the shared two-hour timer",
                        paladin::Ability::Fealty => "Requires an earned Fealty merit; resists modeled statuses",
                        paladin::Ability::Chivalry => "Requires an earned Chivalry merit; spends TP to recover MP",
                    }.into(),
                ],
            }
        }).collect()
    }
    fn paladin_reward_rows(&self) -> Vec<ui::game::AbilityChoice> {
        if !self.paladin_main() {
            return Vec::new();
        }
        let mut rows: Vec<_> = paladin_rewards::Merit::EVERY
            .into_iter()
            .map(|row| ui::game::AbilityChoice {
                id: paladin_merit_menu_id(row),
                label: format!(
                    "PLD merit {}: {}/5",
                    row.label(),
                    self.paladin_rewards.rank(row)
                ),
                blocker: if self.online() {
                    self.paladin_merit_blocker(row).map(str::to_owned)
                } else {
                    Some("Connection unavailable".into())
                },
                cancel_blocker: Some("No cancellable effect".into()),
                details: vec![
                    "Group-2 | authored offline policy".into(),
                    format!(
                        "Allocated {}/10 | available {}",
                        self.paladin_rewards.spent(),
                        self.merits.points()
                    ),
                    "Enter spends one earned point at the home job station (PLD75)".into(),
                ],
            })
            .collect();
        if self.paladin_rewards.spent() > 0 {
            rows.push(ui::game::AbilityChoice {
                id: PALADIN_RESPEC_ID,
                label: "Respec Paladin merits".into(),
                blocker: if self.online() {
                    self.paladin_merit_respec_blocker().map(str::to_owned)
                } else {
                    Some("Connection unavailable".into())
                },
                cancel_blocker: Some("No cancellable effect".into()),
                details: vec![
                    format!(
                        "Refunds {} Paladin allocations",
                        self.paladin_rewards.spent()
                    ),
                    "Use the checked home job station".into(),
                ],
            });
        }
        rows.push(ui::game::AbilityChoice {
            id: PALADIN_REPRISAL_BUY_ID,
            label: "Buy Reprisal scroll".into(),
            blocker: if self.online() {
                self.paladin_reprisal_buy_blocker().map(str::to_owned)
            } else {
                Some("Connection unavailable".into())
            },
            cancel_blocker: Some("No cancellable effect".into()),
            details: vec![
                "Endracion in Southern San d'Oria | 12,000 gil".into(),
                "Source-bound scroll 4715; authored offline supplier and price".into(),
            ],
        });
        rows.push(ui::game::AbilityChoice {
            id: PALADIN_REPRISAL_LEARN_ID,
            label: "Learn Reprisal".into(),
            blocker: if self.online() {
                self.paladin_reprisal_learn_blocker().map(str::to_owned)
            } else {
                Some("Connection unavailable".into())
            },
            cancel_blocker: Some("No cancellable effect".into()),
            details: vec![
                "PLD61 | consumes one owned scroll".into(),
                "Shield reflection uses authored offline effect policy".into(),
            ],
        });
        rows.push(ui::game::AbilityChoice {
            id: PALADIN_REPRISAL_CAST_ID,
            label: "Cast Reprisal".into(),
            blocker: if self.online() {
                self.paladin_reprisal_blocker().map(str::to_owned)
            } else {
                Some("Connection unavailable".into())
            },
            cancel_blocker: Some("No cancellable effect".into()),
            details: vec![
                format!(
                    "PLD61 | {} MP | {}s cast",
                    paladin::REPRISAL_MP,
                    paladin::REPRISAL_CAST / 60
                ),
                format!(
                    "Active {}s | Ready in {}s",
                    self.paladin.reprisal_remaining().div_ceil(60),
                    self.effective_master_recast(
                        world_core::bard_tempo::Channel::Reprisal,
                        self.paladin.reprisal_recast(),
                    )
                    .div_ceil(60)
                ),
                "Reflects part of a successful shield block; authored effect".into(),
            ],
        });
        rows
    }
    /// The THF toolkit is adopted in ordinary play from K -> Abilities.
    fn thf_adopt_available(&self) -> bool {
        !self.thf.enabled() && self.career.main() == Some(world_core::jobs::Job::Thief)
    }
    fn support_adopt_available(&self) -> bool {
        !self.support_abilities.enabled()
    }
    fn mnk_adopt_available(&self) -> bool {
        !self.mnk_toolkit.enabled() && self.career.main() == Some(world_core::jobs::Job::Monk)
    }
    fn merit_weapon_skill_adopt_available(&self) -> bool {
        !self.merit_weapon_skills.adopted()
    }
    /// The thirteen group-2 merit rows of the current main job, plus the one
    /// respec row. Nothing here grants a point.
    fn merit_rows_available(&self) -> bool {
        self.career.main().is_some()
    }
    fn merit_respec_available(&self) -> bool {
        self.career
            .main()
            .is_some_and(|job| self.merits.spent_for(job) > 0)
    }
    pub(super) fn open_abilities(&mut self) {
        self.career_choice = None;
        self.skills_open = false;
        self.ability_choice = Some(
            Ability::EVERY
                .into_iter()
                .find(|a| eligible(self.career, *a))
                .map(|a| a as u16)
                .unwrap_or_else(|| {
                    if self.steal.enabled()
                        && world_core::steal::eligible(self.career, !self.stars.inside())
                    {
                        u16::from(world_core::steal::MENU_ID)
                    } else if self.special.enabled() {
                        sp::Ability::ALL
                            .into_iter()
                            .find(|a| self.career.main() == Some(a.job()))
                            .map_or(Ability::Berserk as u16, special_menu_id)
                    } else {
                        Ability::Berserk as u16
                    }
                }),
        );
        self.notice = None;
        if let Some(row) = self.admitted_job_rows().first() {
            self.ability_choice = Some(row.id);
        }
        if self.beastmaster_rows_available() {
            self.ability_choice = Some(410);
        }
        if self.dragoon_rows_available() {
            self.ability_choice = Some(480);
        }
        // Acquisition rows can be visible to other eligible jobs. Keep their
        // ordinary ability selected unless PUP is actually main or support.
        let pup_career = self.career.main() == Some(world_core::jobs::Job::Puppetmaster)
            || self.career.support().selected() == Some(world_core::jobs::Job::Puppetmaster);
        if let Some(row) = self.puppetmaster_rows().first().filter(|_| pup_career) {
            self.ability_choice = Some(row.id);
        }
        if self.summoner_rows_available() {
            self.ability_choice = Some(1000);
        }
        if self.dark_knight_rows_available() {
            self.ability_choice = Some(300);
        }
        if self.paladin_rows_available() {
            self.ability_choice = Some(
                paladin::Ability::EVERY
                    .into_iter()
                    .find(|ability| self.paladin_ability_blocker(*ability).is_none())
                    .map_or(PALADIN_MENU_BASE, paladin_menu_id),
            );
        }
    }
    /// The two THF transfer rows of the party block. The gate, shared clock and
    /// transfer are painted from the engine, and the blocker comes from the
    /// host with the ally the panel would preselect.
    fn party_transfer_row(&self, id: u16, ability: party::Ability) -> ui::game::AbilityChoice {
        let member = self
            .party_ability_friend
            .or_else(|| self.party_ability_default_friend());
        ui::game::AbilityChoice {
            id,
            label: ability.name().into(),
            blocker: if self.online() {
                self.party_ability_blocker(ability, member)
                    .map(str::to_owned)
            } else {
                Some("Connection unavailable".into())
            },
            cancel_blocker: Some("Transfer has no cancellable effect".into()),
            details: vec![
                format!(
                    "THF {} | Main only; support caps at 37",
                    ability.required_level()
                ),
                format!(
                    "Takes {}% of the ally's CE/VE across current enemies; overflow lost",
                    if ability == party::Ability::Accomplice {
                        50
                    } else {
                        25
                    }
                ),
                format!("Recast {}s | Shared THF timer", ability.recast() / 60),
                format!(
                    "Default ally: {} | Enter opens the party panel",
                    member.map_or("Choose a recruited ally", world_core::party_battle::label)
                ),
                format!(
                    "Ready in {}s",
                    self.party_abilities.cooldown(ability).div_ceil(60)
                ),
            ],
        }
    }
    pub(super) fn abilities_modal(&self) -> ui::game::Modal {
        self.abilities_modal_for(self.ability_choice.unwrap())
    }
    /// The panel with `selected` as its cursor (re826: the Modern hotbar
    /// reads each row's readiness without opening the panel).
    pub(in crate::play) fn abilities_modal_for(&self, selected: u16) -> ui::game::Modal {
        ui::game::Modal::Abilities {
            selected,
            rows: Ability::EVERY
                .into_iter()
                .map(|a| {
                    let d = a.definition();
                    ui::game::AbilityChoice {
                        id: a as u16,
                        label: d.label.into(),
                        blocker: if self.online() {
                            self.job_ability_blocker(a).map(str::to_owned)
                        } else {
                            Some("Connection unavailable".into())
                        },
                        cancel_blocker: if self.online() {
                            self.cancel_job_ability_blocker(a).map(str::to_owned)
                        } else {
                            Some("Connection unavailable".into())
                        },
                        details: if a == Ability::Convert {
                            vec![
                                format!("{} {} | Main or earned support", d.job.label(), d.level),
                                format!("Instant | Recast {}s", d.recast / 60),
                                "Exchange current HP and MP; maxima stay fixed".into(),
                                "Each result is capped; excess points are lost".into(),
                                "At zero MP: no exchange; recast is spent".into(),
                                format!(
                                    "Ready in {}s",
                                    self.tactical.abilities.recast(0, a).div_ceil(60)
                                ),
                            ]
                        } else if a == Ability::DivineSeal {
                            vec![
                                "WHM 15 | Main or earned support".into(),
                                "Duration 60s | Recast 600s".into(),
                                "Next Cure or Curaga restores double HP".into(),
                                "Scope: Cure/Curaga only; historical cure-stat formulas, other status spells and the merit recast reduction stay out".into(),
                                "WHM main 50: Divine Veil expands status recovery".into(),
                                format!("Active {}s | Ready in {}s", self.tactical.abilities.remaining(0, a).div_ceil(60), self.tactical.abilities.recast(0, a).div_ceil(60)),
                                self.tactical.abilities.sealed_spell(0).map_or_else(|| "Eligible attempts spend the seal, including interruption/paralysis".into(), |s| format!("Committed to {}", s.definition().label)),
                            ]
                        } else if a == Ability::Boost {
                            vec![
                                "MNK 5 | Main or earned support".into(),
                                format!("Duration {}s | Recast {}s", d.duration / 60, d.recast / 60),
                                format!("Stored punches: {} of {}", self.tactical.abilities.charges(0), d.charges),
                                "Chi Blast spends every stored punch; full charges refuse a new Boost".into(),
                                format!("Active {}s | Ready in {}s", self.tactical.abilities.remaining(0, a).div_ceil(60), self.tactical.abilities.recast(0, a).div_ceil(60)),
                                "Charge capacity and accuracy bonus are authored approximations".into(),
                            ]
                        } else if a == Ability::ChiBlast {
                            vec![
                                "MNK 41 | Main job only at this campaign cap".into(),
                                format!("Instant | Recast {}s", d.recast / 60),
                                format!("Spends {} stored punch(es)", self.tactical.abilities.charges(0)),
                                "Needs a hostile target within the approximate reach".into(),
                                format!("Ready in {}s", self.tactical.abilities.recast(0, a).div_ceil(60)),
                                "MND-scaled direct damage; coefficient is an authored approximation".into(),
                            ]
                        } else if a == Ability::Counterstance {
                            vec![
                                "MNK 45 | Main job only at this campaign cap".into(),
                                format!("Duration {}s | Recast {}s", d.duration / 60, d.recast / 60),
                                format!("Defense {:+}% while the counter window holds", d.defense),
                                "Cancellable; cancelling keeps the recast".into(),
                                format!("Active {}s | Ready in {}s", self.tactical.abilities.remaining(0, a).div_ceil(60), self.tactical.abilities.recast(0, a).div_ceil(60)),
                                "Counter chance and defense penalty are authored approximations".into(),
                            ]
                        } else if d.instant {
                            let vit = self
                                .player_attributes()
                                .get(world_core::attributes::Attribute::Vitality);
                            vec![
                                format!("{} {} | Main or support", d.job.label(), d.level),
                                format!("Instant | Recast {}s", d.recast / 60),
                                "Restores HP to yourself; removes Poison and Blind".into(),
                                "Silence and Paralysis remain".into(),
                                if self.party_battle.attributes.enabled() {
                                    format!("Heal basis: VIT {vit} x2 = {} HP before the cap", vit * 2)
                                } else {
                                    format!(
                                        "Heal basis: cap/4 = {} HP (attribute pack not adopted)",
                                        self.resource_caps().hp / 4
                                    )
                                },
                                format!(
                                    "Ready in {}s",
                                    self.tactical.abilities.recast(0, a).div_ceil(60)
                                ),
                            ]
                        } else {
                            vec![
                                format!("{} {} | Main or support", d.job.label(), d.level),
                                format!(
                                    "Duration {}s | Recast {}s",
                                    d.duration / 60,
                                    d.recast / 60
                                ),
                                format!("Attack {:+}% | Defense {:+}%", d.attack, d.defense),
                                format!("Accuracy {:+} | Evasion {:+}", d.accuracy, d.evasion),
                                format!(
                                    "Active {}s | Ready in {}s",
                                    self.tactical.abilities.remaining(0, a).div_ceil(60),
                                    self.tactical.abilities.recast(0, a).div_ceil(60)
                                ),
                                "Physical damage model approximate".into(),
                            ]
                        },
                    }
                })
                .chain(std::iter::once(ui::game::AbilityChoice {
                    id: u16::from(world_core::steal::MENU_ID),
                    label: "Steal".into(),
                    blocker: if self.online() {
                        self.steal_blocker().map(str::to_owned)
                    } else {
                        Some("Connection unavailable".into())
                    },
                    cancel_blocker: Some("Steal has no cancellable effect".into()),
                    details: vec![
                        "THF 5 | Main or support".into(),
                        "Steal a real item; no damage".into(),
                        "Recast 300s | Range 4.4m".into(),
                        format!("Ready in {}s", self.steal.recast(0).div_ceil(60)),
                        "Current sources: Platinum / trial Maat".into(),
                        "A successful theft needs inventory space".into(),
                    ],
                }))
                .chain(std::iter::once(ui::game::AbilityChoice {
                    id: WARCRY_MENU_ID,
                    label: "Warcry".into(),
                    blocker: if self.online() {
                        self.party_ability_blocker(party::Ability::Warcry, None)
                            .map(str::to_owned)
                    } else {
                        Some("Connection unavailable".into())
                    },
                    cancel_blocker: Some("Warcry has no cancellable effect".into()),
                    details: vec![
                        "WAR 35 | Main or earned support".into(),
                        format!(
                            "Duration 30s | Recast {}s",
                            party::Ability::Warcry.recast() / 60
                        ),
                        "Raises nearby party attack for 30s; keeps stronger effects".into(),
                        format!(
                            "Active {}s | Cast WAR level {}",
                            self.party_abilities.remaining(0).div_ceil(60),
                            party::effective_warrior_level(self.career)
                        ),
                        format!(
                            "Ready in {}s",
                            self.party_abilities
                                .cooldown(party::Ability::Warcry)
                                .div_ceil(60)
                        ),
                        "Range/LOS and the strength curve are authored approximations".into(),
                    ],
                }))
                .chain(std::iter::once(self.party_transfer_row(
                    ACCOMPLICE_MENU_ID,
                    party::Ability::Accomplice,
                )))
                .chain(std::iter::once(self.party_transfer_row(
                    COLLABORATOR_MENU_ID,
                    party::Ability::Collaborator,
                )))
                .chain(
                    sp::Ability::ALL
                        .into_iter()
                        .filter(|_| self.special.enabled())
                        .map(|a| ui::game::AbilityChoice {
                            id: special_menu_id(a),
                            label: a.label().into(),
                            blocker: if self.online() {
                                self.special_ability_blocker(a).map(str::to_owned)
                            } else {
                                Some("Connection unavailable".into())
                            },
                            cancel_blocker: Some("Special ability; recast is retained".into()),
                            details: {
                                let mut details = vec![
                                    format!("{} 1 | Main job only", a.job().label()),
                                    format!("Duration {}s | Recast 2 hours", a.duration() / 60),
                                    match a {
                                        sp::Ability::MightyStrikes => "Critical melee attacks",
                                        sp::Ability::HundredFists => "Greatly speeds up melee attacks",
                                        sp::Ability::Benediction => {
                                            "Restore nearby party HP and remove ailments"
                                        }
                                        sp::Ability::Manafont => {
                                            "No spell MP cost; resist melee interruption"
                                        }
                                        sp::Ability::Chainspell => "Rapid spells; normal MP cost",
                                        sp::Ability::PerfectDodge => "Evade normal melee attacks",
                                    }
                                    .into(),
                                    format!(
                                        "Active {}s | Ready in {}s",
                                        if self.special.actor(0).active() == Some(a) {
                                            self.special.actor(0).remaining().div_ceil(60)
                                        } else {
                                            0
                                        },
                                        self.special.actor(0).recast().div_ceil(60)
                                    ),
                                ];
                                if a == sp::Ability::Chainspell {
                                    details.push("Next paid cast completes at casting_ticks-1; MP is paid, prior recasts are kept, 180-tick aftercast".into());
                                }
                                details
                            }
                        }),
                )
                .chain(
                    Thf::ABILITY
                        .into_iter()
                        .filter(|_| self.thf.enabled())
                        .map(|t| ui::game::AbilityChoice {
                            id: thf_menu_id(t),
                            label: t.label().into(),
                            blocker: if self.online() {
                                self.thf_ability_blocker(t).map(str::to_owned)
                            } else {
                                Some("Connection unavailable".into())
                            },
                            cancel_blocker: Some(
                                "No cancellable effect; acting breaks Hide".into(),
                            ),
                            details: {
                                let e = world_core::thf_toolkit::entry(t);
                                let mut v = vec![
                                    format!(
                                        "THF {} | {}",
                                        e.level,
                                        if e.level > 37 { "Main only" } else { "Main or support" }
                                    ),
                                    format!(
                                        "Recast {}s | Ready in {}s",
                                        e.recast / 60,
                                        self.thf.recast(t).div_ceil(60)
                                    ),
                                ];
                                match t {
                                    Thf::SneakAttack => v.push(
                                        "Must be behind the target; doubles the next strike"
                                            .into(),
                                    ),
                                    Thf::TrickAttack => v.push(
                                        "Must be behind the target; adds the positional strike"
                                            .into(),
                                    ),
                                    Thf::Mug => v.push(
                                        "Paid extraction plus a strike (nine in ten land); never a free item".into(),
                                    ),
                                    Thf::Hide => v.push(if self.thf.hidden() {
                                        "Already hidden".into()
                                    } else {
                                        "Hidden; acting breaks it".into()
                                    }),
                                    Thf::Flee => {
                                        v.push("Raises movement stride while it holds".into())
                                    }
                                    _ => {}
                                }
                                v
                            },
                        }),
                )
                .chain(
                    support_abilities::Ability::EVERY
                        .into_iter()
                        .filter(|_| self.support_abilities.enabled())
                        .map(|a| ui::game::AbilityChoice {
                            id: support_menu_id(a),
                            label: a.label().into(),
                            blocker: if self.online() {
                                self.support_ability_blocker(a).map(str::to_owned)
                            } else {
                                Some("Connection unavailable".into())
                            },
                            cancel_blocker: Some("No cancellable effect".into()),
                            details: {
                                let e = support_abilities::entry(a);
                                vec![
                                    format!(
                                        "{} {} | {}",
                                        a.job().label(),
                                        e.level,
                                        if e.level <= 37 {
                                            "Main or earned support"
                                        } else {
                                            "Main job only"
                                        }
                                    ),
                                    format!(
                                        "Duration {}s | Recast {}s",
                                        e.duration / 60,
                                        e.recast / 60
                                    ),
                                    match a {
                                        support_abilities::Ability::Retaliation => {
                                            "Answers every received melee hit; one stance".into()
                                        }
                                        support_abilities::Ability::AfflatusSolace => format!(
                                            "Healing stance | stored charges {}/{}",
                                            self.support_abilities.solace_charges(),
                                            support_abilities::SOLACE_CHARGE_MAX
                                        ),
                                        support_abilities::Ability::AfflatusMisery => format!(
                                            "Strike stance | spends {}/{} stored charges",
                                            self.support_abilities.solace_charges(),
                                            support_abilities::SOLACE_CHARGE_MAX
                                        ),
                                        support_abilities::Ability::ElementalSeal => {
                                            "Next offensive cast is unresisted; one seal".into()
                                        }
                                        support_abilities::Ability::Composure => {
                                            "Halves the enfeebling resistance tier".into()
                                        }
                                    },
                                    format!(
                                        "Ready in {}s",
                                        self.support_abilities.recast(a).div_ceil(60)
                                    ),
                                ]
                            },
                        }),
                )
                .chain(self.support_adopt_available().then(|| ui::game::AbilityChoice {
                    id: SUPPORT_ADOPT_ID,
                    label: "Adopt support abilities".into(),
                    blocker: if self.online() {
                        self.support_ability_adoption_blocker().map(str::to_owned)
                    } else {
                        Some("Connection unavailable".into())
                    },
                    cancel_blocker: Some("No cancellable effect".into()),
                    details: vec![
                        "Retaliation, Solace/Misery, Elemental Seal".into(),
                        "and Composure as one earned pack".into(),
                        "Explicit adoption at the home job station".into(),
                    ],
                }))
                .chain(
                    mnk_toolkit::Ability::EVERY
                        .into_iter()
                        .filter(|_| self.mnk_toolkit.enabled())
                        .map(|a| ui::game::AbilityChoice {
                            id: mnk_menu_id(a),
                            label: a.label().into(),
                            blocker: if self.online() {
                                self.mnk_ability_blocker(a).map(str::to_owned)
                            } else {
                                Some("Connection unavailable".into())
                            },
                            cancel_blocker: Some("No cancellable effect; toggle Footwork".into()),
                            details: {
                                let e = mnk_toolkit::ability(a);
                                vec![
                                    format!("MNK {} | Main job only", e.level),
                                    format!("Duration {}s | Recast {}s", e.duration / 60, e.recast / 60),
                                    format!(
                                        "Hand-to-hand interval {:+} ticks while it holds",
                                        world_core::mnk_toolkit::FOOTWORK_DELAY_TICKS
                                    ),
                                    format!(
                                        "Kick chance {:+}% while it holds",
                                        world_core::mnk_toolkit::FOOTWORK_KICK_PERCENT
                                    ),
                                    format!("Ready in {}s", self.mnk_toolkit.recast().div_ceil(60)),
                                ]
                            },
                        }),
                )
                .chain(self.mnk_adopt_available().then(|| ui::game::AbilityChoice {
                    id: MNK_ADOPT_ID,
                    label: "Adopt MNK toolkit".into(),
                    blocker: if self.online() {
                        self.mnk_toolkit_adoption_blocker().map(str::to_owned)
                    } else {
                        Some("Connection unavailable".into())
                    },
                    cancel_blocker: Some("No cancellable effect".into()),
                    details: vec![
                        "Enables the Footwork stance over the".into(),
                        "kick and delay rows".into(),
                        "Explicit adoption at the home job station".into(),
                    ],
                }))
                .chain(
                    self.merit_rows_available()
                        .then(|| {
                            Group2::EVERY
                                .into_iter()
                                .filter(|row| Some(row.job()) == self.career.main())
                        })
                        .into_iter()
                        .flatten()
                        .map(|row| {
                            let allocated = self.merits.allocated(row);
                            ui::game::AbilityChoice {
                                id: merit_menu_id(row),
                                label: format!(
                                    "{}: {}",
                                    if allocated { "Merit" } else { "Spend merit" },
                                    row.label()
                                ),
                                blocker: if self.online() {
                                    if allocated {
                                        self.merit_ability_blocker(row).map(str::to_owned)
                                    } else {
                                        self.merit_spend_blocker(row).map(str::to_owned)
                                    }
                                } else {
                                    Some("Connection unavailable".into())
                                },
                                cancel_blocker: Some("No cancellable effect".into()),
                                details: {
                                    let e = merits::entry(row);
                                    let summary = merits::summary(self.career, self.merits);
                                    vec![
                                        format!(
                                            "{} group 2 | {} | cost {} point",
                                            row.job().label(),
                                            if row.is_ability() { "ability" } else { "trait" },
                                            e.cost
                                        ),
                                        format!(
                                            "Earned {} | spent {} | available {}",
                                            summary.earned, summary.spent, self.merits.points()
                                        ),
                                        format!(
                                            "Active {}s | Recast {}s at rank 1",
                                            e.duration / 60,
                                            e.recast / 60
                                        ),
                                        if allocated {
                                            "Allocated; Enter uses its action"
                                        } else {
                                            "Enter spends one point on this row"
                                        }
                                        .to_string(),
                                    ]
                                },
                            }
                        }),
                )
                .chain(
                    self.merit_weapon_skill_adopt_available()
                        .then(|| ui::game::AbilityChoice {
                            id: MERIT_WEAPON_SKILL_ADOPT_ID,
                            label: "Adopt merit weapon skills".into(),
                            blocker: if self.online() {
                                self.merit_weapon_skill_adoption_blocker().map(str::to_owned)
                            } else {
                                Some("Connection unavailable".into())
                            },
                            cancel_blocker: Some("No cancellable effect".into()),
                            details: vec![
                                "One earned merit per row at the home station".into(),
                                "Six main-job rows on the shared weapon-skill path".into(),
                                "Explicit adoption; it grants no point or row".into(),
                            ],
                        }),
                )
                .chain(
                    self.merit_respec_available()
                        .then(|| ui::game::AbilityChoice {
                            id: MERIT_RESPEC_ID,
                            label: "Respec merits".into(),
                            blocker: if self.online() {
                                self.merit_respec_blocker().map(str::to_owned)
                            } else {
                                Some("Connection unavailable".into())
                            },
                            cancel_blocker: Some("No cancellable effect".into()),
                            details: {
                                let summary = merits::summary(self.career, self.merits);
                                vec![
                                    format!(
                                        "Refunds this main job's allocations ({})",
                                        summary.spent
                                    ),
                                    format!(
                                        "Earned {} | available {} | respecs {}",
                                        summary.earned, self.merits.points(), self.merits.respecs()
                                    ),
                                    "Other jobs keep their allocations".into(),
                                ]
                            },
                        }),
                )
                .chain(self.merit_rows_available().then(|| {
                    let spent = self.general_merits.strength();
                    let full = spent >= merits::GENERAL_ATTRIBUTE_CAP;
                    ui::game::AbilityChoice {
                        id: GENERAL_STR_MERIT_ID,
                        label: format!("General STR merit: {spent}/{}", merits::GENERAL_ATTRIBUTE_CAP),
                        blocker: if self.online() {
                            if full { Some("General STR merit category is full".into()) }
                            else { self.general_merit_spend_blocker().map(str::to_owned) }
                        } else { Some("Connection unavailable".into()) },
                        cancel_blocker: Some("No cancellable effect".into()),
                        details: vec![
                            "General attribute category | authored offline policy".into(),
                            format!("Allocated {} | STR bonus +{}", spent, self.general_merits.strength_bonus()),
                            format!("Earned {} | available {}", self.merits.earned(), self.merits.points()),
                            if full { "Category at its authored cap".into() }
                            else { "Enter spends one earned point at the home job station".into() },
                        ],
                    }
                }))
                .chain(self.merit_rows_available().then(|| {
                    let spent = self.general_merits.vitality();
                    let full = spent >= merits::GENERAL_VITALITY_CAP;
                    ui::game::AbilityChoice {
                        id: GENERAL_VIT_MERIT_ID,
                        label: format!("General VIT merit: {spent}/{}", merits::GENERAL_VITALITY_CAP),
                        blocker: if self.online() {
                            if full { Some("General VIT merit category is full".into()) }
                            else { self.general_vitality_merit_spend_blocker().map(str::to_owned) }
                        } else { Some("Connection unavailable".into()) },
                        cancel_blocker: Some("No cancellable effect".into()),
                        details: vec![
                            "General attribute category | authored offline policy".into(),
                            format!("Allocated {} | VIT bonus +{} | Chakra +{} HP", spent,
                                self.general_merits.vitality_bonus(),
                                self.general_merits.vitality_bonus().saturating_mul(2)),
                            format!("Earned {} | available {}", self.merits.earned(), self.merits.points()),
                            if full { "Category at its authored cap".into() }
                            else { "Enter spends one earned point at the home job station".into() },
                        ],
                    }
                }))
                .chain(self.merit_rows_available().then(|| {
                    let spent = self.general_merits.dexterity();
                    let full = spent >= merits::GENERAL_DEXTERITY_CAP;
                    ui::game::AbilityChoice {
                        id: GENERAL_DEX_MERIT_ID,
                        label: format!("General DEX merit: {spent}/{}", merits::GENERAL_DEXTERITY_CAP),
                        blocker: if self.online() {
                            if full { Some("General DEX merit category is full".into()) }
                            else { self.general_dexterity_merit_spend_blocker().map(str::to_owned) }
                        } else { Some("Connection unavailable".into()) },
                        cancel_blocker: Some("No cancellable effect".into()),
                        details: vec![
                            "General attribute category | authored offline policy".into(),
                            format!("Allocated {} | DEX bonus +{} | melee accuracy uses DEX", spent,
                                self.general_merits.dexterity_bonus()),
                            format!("Earned {} | available {}", self.merits.earned(), self.merits.points()),
                            if full { "Category at its authored cap".into() }
                            else { "Enter spends one earned point at the home job station".into() },
                        ],
                    }
                }))
                .chain(self.merit_rows_available().then(|| {
                    let spent = self.general_merits.agility();
                    let full = spent >= merits::GENERAL_ATTRIBUTE_EXTENSION_CAP;
                    ui::game::AbilityChoice {
                        id: GENERAL_AGI_MERIT_ID,
                        label: format!("General AGI merit: {spent}/{}", merits::GENERAL_ATTRIBUTE_EXTENSION_CAP),
                        blocker: if self.online() { if full { Some("General AGI merit category is full".into()) } else { self.general_agility_merit_spend_blocker().map(str::to_owned) } } else { Some("Connection unavailable".into()) },
                        cancel_blocker: Some("No cancellable effect".into()),
                        details: vec!["General attribute category | authored offline policy".into(), format!("Allocated {spent} | AGI bonus +{} | melee evasion and ranged accuracy use AGI", self.general_merits.agility_bonus()), format!("Earned {} | available {}", self.merits.earned(), self.merits.points()), if full { "Category at its authored cap".into() } else { "Enter spends one earned point at the home job station".into() }],
                    }
                }))
                .chain(self.merit_rows_available().then(|| {
                    let spent = self.general_merits.intelligence();
                    let full = spent >= merits::GENERAL_ATTRIBUTE_EXTENSION_CAP;
                    ui::game::AbilityChoice {
                        id: GENERAL_INT_MERIT_ID,
                        label: format!("General INT merit: {spent}/{}", merits::GENERAL_ATTRIBUTE_EXTENSION_CAP),
                        blocker: if self.online() { if full { Some("General INT merit category is full".into()) } else { self.general_intelligence_merit_spend_blocker().map(str::to_owned) } } else { Some("Connection unavailable".into()) },
                        cancel_blocker: Some("No cancellable effect".into()),
                        details: vec!["General attribute category | authored offline policy".into(), format!("Allocated {spent} | INT bonus +{} | +1% magic attack per 8 INT merit ranks", self.general_merits.intelligence_bonus()), format!("Earned {} | available {}", self.merits.earned(), self.merits.points()), if full { "Category at its authored cap".into() } else { "Enter spends one earned point at the home job station".into() }],
                    }
                }))
                .chain(self.merit_rows_available().then(|| {
                    let spent = self.general_merits.mind();
                    let full = spent >= merits::GENERAL_ATTRIBUTE_EXTENSION_CAP;
                    ui::game::AbilityChoice {
                        id: GENERAL_MND_MERIT_ID,
                        label: format!("General MND merit: {spent}/{}", merits::GENERAL_ATTRIBUTE_EXTENSION_CAP),
                        blocker: if self.online() { if full { Some("General MND merit category is full".into()) } else { self.general_mind_merit_spend_blocker().map(str::to_owned) } } else { Some("Connection unavailable".into()) },
                        cancel_blocker: Some("No cancellable effect".into()),
                        details: vec!["General attribute category | authored offline policy".into(), format!("Allocated {spent} | MND bonus +{} | Stoneskin and Chi Blast use MND", self.general_merits.mind_bonus()), format!("Earned {} | available {}", self.merits.earned(), self.merits.points()), if full { "Category at its authored cap".into() } else { "Enter spends one earned point at the home job station".into() }],
                    }
                }))
                .chain(self.merit_rows_available().then(|| {
                    let spent = self.general_merits.charisma();
                    let full = spent >= merits::GENERAL_ATTRIBUTE_EXTENSION_CAP;
                    ui::game::AbilityChoice {
                        id: GENERAL_CHR_MERIT_ID,
                        label: format!("General CHR merit: {spent}/{}", merits::GENERAL_ATTRIBUTE_EXTENSION_CAP),
                        blocker: if self.online() { if full { Some("General CHR merit category is full".into()) } else { self.general_charisma_merit_spend_blocker().map(str::to_owned) } } else { Some("Connection unavailable".into()) },
                        cancel_blocker: Some("No cancellable effect".into()),
                        details: vec!["General attribute category | authored offline policy".into(), format!("Allocated {spent} | CHR bonus +{} | Dancing Edge uses CHR", self.general_merits.charisma_bonus()), format!("Earned {} | available {}", self.merits.earned(), self.merits.points()), if full { "Category at its authored cap".into() } else { "Enter spends one earned point at the home job station".into() }],
                    }
                }))
                .chain(self.merit_rows_available().then(|| {
                    let spent = self.group1_merits.evasion();
                    let full = spent >= merits::GROUP1_EVASION_CAP;
                    ui::game::AbilityChoice {
                        id: GROUP1_EVASION_MERIT_ID,
                        label: format!("Group-1 Evasion merit: {spent}/{}", merits::GROUP1_EVASION_CAP),
                        blocker: if self.online() {
                            if full { Some("Group-1 Evasion merit category is full".into()) }
                            else { self.group1_evasion_merit_spend_blocker().map(str::to_owned) }
                        } else { Some("Connection unavailable".into()) },
                        cancel_blocker: Some("No cancellable effect".into()),
                        details: vec![
                            "Group-1 Combat Skills category | authored offline policy".into(),
                            format!("Allocated {spent} | Evasion skill bonus +{}", self.group1_merits.evasion_bonus()),
                            format!("Earned {} | available {}", self.merits.earned(), self.merits.points()),
                            if full { "Category at its authored cap".into() }
                            else { "Enter spends one earned point at the home job station (main job level 75)".into() },
                        ],
                    }
                }))
                .chain(self.merit_rows_available().then(|| {
                    let spent = self.group1_merits.hp();
                    let full = spent >= merits::GROUP1_HP_CAP;
                    ui::game::AbilityChoice {
                        id: GROUP1_HP_MERIT_ID,
                        label: format!("Group-1 HP merit: {spent}/{}", merits::GROUP1_HP_CAP),
                        blocker: if self.online() {
                            if full { Some("Group-1 HP merit category is full".into()) }
                            else { self.group1_hp_merit_spend_blocker().map(str::to_owned) }
                        } else { Some("Connection unavailable".into()) },
                        cancel_blocker: Some("No cancellable effect".into()),
                        details: vec![
                            "Group-1 HP/MP category | authored offline policy".into(),
                            format!("Allocated {spent} | maximum HP bonus +{}", self.group1_merits.hp_bonus()),
                            format!("Current HP cap {} | earned {} | available {}", self.resource_caps().hp, self.merits.earned(), self.merits.points()),
                            if full { "Category at its authored cap".into() }
                            else { "Enter spends one earned point at the home job station (main job level 75)".into() },
                        ],
                    }
                }))
                .chain(self.merit_rows_available().then(|| {
                    let spent = self.group1_merits.mp();
                    let full = spent >= merits::GROUP1_MP_CAP;
                    ui::game::AbilityChoice {
                        id: GROUP1_MP_MERIT_ID,
                        label: format!("Group-1 MP merit: {spent}/{}", merits::GROUP1_MP_CAP),
                        blocker: if self.online() {
                            if full { Some("Group-1 MP merit category is full".into()) }
                            else { self.group1_mp_merit_spend_blocker().map(str::to_owned) }
                        } else { Some("Connection unavailable".into()) },
                        cancel_blocker: Some("No cancellable effect".into()),
                        details: vec![
                            "Group-1 HP/MP category | authored offline policy".into(),
                            format!("Allocated {spent} | maximum MP bonus +{}", self.group1_merits.mp_bonus()),
                            format!("Current MP cap {} | earned {} | available {}", self.resource_caps().mp, self.merits.earned(), self.merits.points()),
                            if full { "Category at its authored cap".into() }
                            else { "Enter spends one earned point at the home job station (main job level 75)".into() },
                        ],
                    }
                }))
                .chain(self.merit_rows_available().then(|| {
                    let spent = self.group1_merits.enhancing();
                    let full = spent >= merits::GROUP1_ENHANCING_CAP;
                    ui::game::AbilityChoice {
                        id: GROUP1_ENHANCING_MERIT_ID,
                        label: format!("Group-1 Enhancing Magic merit: {spent}/{}", merits::GROUP1_ENHANCING_CAP),
                        blocker: if self.online() {
                            if full { Some("Group-1 Enhancing Magic merit category is full".into()) }
                            else { self.group1_enhancing_merit_spend_blocker().map(str::to_owned) }
                        } else { Some("Connection unavailable".into()) },
                        cancel_blocker: Some("No cancellable effect".into()),
                        details: vec![
                            "Group-1 Magic Skills category | authored offline policy".into(),
                            format!("Allocated {spent} | player Stoneskin Enhancing skill bonus +{}", self.group1_merits.enhancing_skill_bonus()),
                            format!("Earned {} | available {}", self.merits.earned(), self.merits.points()),
                            if full { "Category at its authored cap".into() }
                            else { "Enter spends one earned point at the home job station (main job level 75)".into() },
                        ],
                    }
                }))
                .chain(self.merit_rows_available().then(|| {
                    let spent = self.group1_merits.enfeebling();
                    let full = spent >= merits::GROUP1_ENFEEBLING_CAP;
                    ui::game::AbilityChoice {
                        id: GROUP1_ENFEEBLING_MERIT_ID,
                        label: format!("Group-1 Enfeebling Magic merit: {spent}/{}", merits::GROUP1_ENFEEBLING_CAP),
                        blocker: if self.online() {
                            if full { Some("Group-1 Enfeebling Magic merit category is full".into()) }
                            else { self.group1_enfeebling_merit_spend_blocker().map(str::to_owned) }
                        } else { Some("Connection unavailable".into()) },
                        cancel_blocker: Some("No cancellable effect".into()),
                        details: vec![
                            "Group-1 Magic Skills category | authored offline policy".into(),
                            format!("Allocated {spent} | player enfeebling spell resist chance +{}%", self.group1_merits.enfeebling_resist_bonus()),
                            format!("Earned {} | available {}", self.merits.earned(), self.merits.points()),
                            if full { "Category at its authored cap".into() }
                            else { "Enter spends one earned point at the home job station (main job level 75)".into() },
                        ],
                    }
                }))
                .chain(self.merit_rows_available().then(|| {
                    let spent = self.group1_merits.elemental();
                    let full = spent >= merits::GROUP1_ELEMENTAL_CAP;
                    ui::game::AbilityChoice {
                        id: GROUP1_ELEMENTAL_MERIT_ID,
                        label: format!("Group-1 Elemental Magic merit: {spent}/{}", merits::GROUP1_ELEMENTAL_CAP),
                        blocker: if self.online() {
                            if full { Some("Group-1 Elemental Magic merit category is full".into()) }
                            else { self.group1_elemental_merit_spend_blocker().map(str::to_owned) }
                        } else { Some("Connection unavailable".into()) },
                        cancel_blocker: Some("No cancellable effect".into()),
                        details: vec![
                            "Group-1 Magic Skills category | authored offline policy".into(),
                            format!("Allocated {spent} | player elemental magic attack bonus +{}%", self.group1_merits.elemental_magic_atk_bonus()),
                            format!("Earned {} | available {}", self.merits.earned(), self.merits.points()),
                            if full { "Category at its authored cap".into() }
                            else { "Enter spends one earned point at the home job station (main job level 75)".into() },
                        ],
                    }
                }))
                .chain(self.merit_rows_available().then(|| {
                    let spent = self.group1_merits.healing();
                    let full = spent >= merits::GROUP1_HEALING_CAP;
                    ui::game::AbilityChoice {
                        id: GROUP1_HEALING_MERIT_ID,
                        label: format!("Group-1 Healing Magic merit: {spent}/{}", merits::GROUP1_HEALING_CAP),
                        blocker: if self.online() {
                            if full { Some("Group-1 Healing Magic merit category is full".into()) }
                            else { self.group1_healing_merit_spend_blocker().map(str::to_owned) }
                        } else { Some("Connection unavailable".into()) },
                        cancel_blocker: Some("No cancellable effect".into()),
                        details: vec![
                            "Group-1 Magic Skills category | authored offline policy".into(),
                            format!("Allocated {spent} | direct player healing potency +{}%", self.group1_merits.healing_potency_bonus()),
                            format!("Earned {} | available {}", self.merits.earned(), self.merits.points()),
                            if full { "Category at its authored cap".into() }
                            else { "Enter spends one earned point at the home job station (main job level 75)".into() },
                        ],
                    }
                }))
                .chain(self.merit_rows_available().then(|| {
                    let spent = self.group1_merits.divine();
                    let full = spent >= merits::GROUP1_DIVINE_CAP;
                    ui::game::AbilityChoice {
                        id: GROUP1_DIVINE_MERIT_ID,
                        label: format!("Group-1 Divine Magic merit: {spent}/{}", merits::GROUP1_DIVINE_CAP),
                        blocker: if self.online() {
                            if full { Some("Group-1 Divine Magic merit category is full".into()) }
                            else { self.group1_divine_merit_spend_blocker().map(str::to_owned) }
                        } else { Some("Connection unavailable".into()) },
                        cancel_blocker: Some("No cancellable effect".into()),
                        details: vec![
                            "Group-1 Magic Skills category | authored offline policy".into(),
                            format!("Allocated {spent} | player Banish/Holy magic attack bonus +{}%", self.group1_merits.divine_magic_atk_bonus()),
                            format!("Earned {} | available {}", self.merits.earned(), self.merits.points()),
                            if full { "Category at its authored cap".into() }
                            else { "Enter spends one earned point at the home job station (main job level 75)".into() },
                        ],
                    }
                }))
                .chain(self.group1_merits.used().then(|| ui::game::AbilityChoice {
                    id: GROUP1_MERIT_RESPEC_ID,
                    label: "Respec Group-1 merits".into(),
                    blocker: if self.online() {
                        self.group1_merit_respec_blocker().map(str::to_owned)
                    } else { Some("Connection unavailable".into()) },
                    cancel_blocker: Some("No cancellable effect".into()),
                    details: vec![
                        format!("Refunds {} Group-1 allocations", self.group1_merits.spent()),
                        "Respec at the checked home job station".into(),
                    ],
                }))
                .chain((self.general_merits.spent() > 0).then(|| ui::game::AbilityChoice {
                    id: GENERAL_MERIT_RESPEC_ID,
                    label: "Respec general merits".into(),
                    blocker: if self.online() {
                        self.general_merit_respec_blocker().map(str::to_owned)
                    } else { Some("Connection unavailable".into()) },
                    cancel_blocker: Some("No cancellable effect".into()),
                    details: vec![
                        format!("Refunds {} general attribute allocations", self.general_merits.spent()),
                        "Respec at the checked home job station".into(),
                    ],
                }))
                .chain(self.thf_adopt_available().then(|| ui::game::AbilityChoice {
                    id: THF_ADOPT_ID,
                    label: "Adopt THF toolkit".into(),
                    blocker: if self.online() {
                        self.thf_adoption_blocker().map(str::to_owned)
                    } else {
                        Some("Connection unavailable".into())
                    },
                    cancel_blocker: Some("No cancellable effect".into()),
                    details: vec![
                        "Enables Sneak/Trick/Mug/Hide/Flee".into(),
                        "and the Assassin/Ambush/Radar traits".into(),
                        "Explicit adoption at the home job station".into(),
                    ],
                }))
                .chain(self.paladin_ability_rows())
                .chain(self.paladin_reward_rows())
                .chain(self.dark_knight_ability_rows())
                .chain(self.dark_knight_reward_rows())
                .chain(self.ranger_ability_rows())
                .chain(self.ranger_reward_rows())
                .chain(self.samurai_ability_rows())
                .chain(self.samurai_reward_rows())
                .chain(self.samurai_ally_rows())
                .chain(self.pet_ability_rows())
                .chain(self.beastmaster_rows())
                .chain(self.dragoon_rows())
                .chain(self.summoner_rows())
                .chain(self.puppetmaster_rows())
                .chain(self.bard_rows())
                .chain(self.admitted_job_rows())
                .collect(),
        }
    }
    pub(super) fn abilities_key(&mut self, key: KeyCode) -> KeyAction {
        let selected = self.ability_choice.unwrap();
        match key {
            KeyCode::Semicolon => self.open_party_abilities(),
            KeyCode::KeyM => self.open_maat_trials(),
            // re794: the merit menu.
            KeyCode::KeyN => self.open_merits(),
            // re799: the job point menu.
            KeyCode::KeyO => self.open_job_points(),
            KeyCode::Escape => self.ability_choice = None,
            KeyCode::KeyK => {
                self.ability_choice = None;
                self.career_choice = Some(0);
            }
            KeyCode::ArrowUp | KeyCode::ArrowDown => {
                let choices = Ability::EVERY
                    .into_iter()
                    .map(|a| a as u16)
                    .chain([
                        u16::from(world_core::steal::MENU_ID),
                        WARCRY_MENU_ID,
                        ACCOMPLICE_MENU_ID,
                        COLLABORATOR_MENU_ID,
                    ])
                    .chain(
                        sp::Ability::ALL
                            .into_iter()
                            .filter(|_| self.special.enabled())
                            .map(special_menu_id),
                    )
                    .chain(
                        Thf::ABILITY
                            .into_iter()
                            .filter(|_| self.thf.enabled())
                            .map(thf_menu_id),
                    )
                    .chain(
                        support_abilities::Ability::EVERY
                            .into_iter()
                            .filter(|_| self.support_abilities.enabled())
                            .map(support_menu_id),
                    )
                    .chain(self.support_adopt_available().then_some(SUPPORT_ADOPT_ID))
                    .chain(
                        mnk_toolkit::Ability::EVERY
                            .into_iter()
                            .filter(|_| self.mnk_toolkit.enabled())
                            .map(mnk_menu_id),
                    )
                    .chain(self.mnk_adopt_available().then_some(MNK_ADOPT_ID))
                    .chain(
                        self.merit_weapon_skill_adopt_available()
                            .then_some(MERIT_WEAPON_SKILL_ADOPT_ID),
                    )
                    .chain(
                        Group2::EVERY
                            .into_iter()
                            .filter(|row| {
                                self.merit_rows_available() && Some(row.job()) == self.career.main()
                            })
                            .map(merit_menu_id),
                    )
                    .chain(self.merit_respec_available().then_some(MERIT_RESPEC_ID))
                    .chain(self.merit_rows_available().then_some(GENERAL_STR_MERIT_ID))
                    .chain(self.merit_rows_available().then_some(GENERAL_VIT_MERIT_ID))
                    .chain(self.merit_rows_available().then_some(GENERAL_DEX_MERIT_ID))
                    .chain(self.merit_rows_available().then_some(GENERAL_AGI_MERIT_ID))
                    .chain(self.merit_rows_available().then_some(GENERAL_INT_MERIT_ID))
                    .chain(self.merit_rows_available().then_some(GENERAL_MND_MERIT_ID))
                    .chain(self.merit_rows_available().then_some(GENERAL_CHR_MERIT_ID))
                    .chain(
                        self.merit_rows_available()
                            .then_some(GROUP1_EVASION_MERIT_ID),
                    )
                    .chain(self.merit_rows_available().then_some(GROUP1_HP_MERIT_ID))
                    .chain(self.merit_rows_available().then_some(GROUP1_MP_MERIT_ID))
                    .chain(
                        self.merit_rows_available()
                            .then_some(GROUP1_ENHANCING_MERIT_ID),
                    )
                    .chain(
                        self.merit_rows_available()
                            .then_some(GROUP1_ENFEEBLING_MERIT_ID),
                    )
                    .chain(
                        self.merit_rows_available()
                            .then_some(GROUP1_ELEMENTAL_MERIT_ID),
                    )
                    .chain(
                        self.merit_rows_available()
                            .then_some(GROUP1_HEALING_MERIT_ID),
                    )
                    .chain(
                        self.merit_rows_available()
                            .then_some(GROUP1_DIVINE_MERIT_ID),
                    )
                    .chain(self.group1_merits.used().then_some(GROUP1_MERIT_RESPEC_ID))
                    .chain((self.general_merits.spent() > 0).then_some(GENERAL_MERIT_RESPEC_ID))
                    .chain(self.thf_adopt_available().then_some(THF_ADOPT_ID))
                    .chain(self.paladin_ability_rows().into_iter().map(|row| row.id))
                    .chain(self.paladin_reward_rows().into_iter().map(|row| row.id))
                    .chain(
                        self.dark_knight_ability_rows()
                            .into_iter()
                            .map(|row| row.id),
                    )
                    .chain(self.dark_knight_reward_rows().into_iter().map(|row| row.id))
                    .chain(self.ranger_ability_rows().into_iter().map(|row| row.id))
                    .chain(self.ranger_reward_rows().into_iter().map(|row| row.id))
                    .chain(self.samurai_ability_rows().into_iter().map(|row| row.id))
                    .chain(self.samurai_reward_rows().into_iter().map(|row| row.id))
                    .chain(self.samurai_ally_rows().into_iter().map(|row| row.id))
                    .chain(self.pet_ability_rows().into_iter().map(|row| row.id))
                    .chain(self.beastmaster_rows().into_iter().map(|row| row.id))
                    .chain(self.dragoon_rows().into_iter().map(|row| row.id))
                    .chain(self.summoner_rows().into_iter().map(|row| row.id))
                    .chain(self.puppetmaster_rows().into_iter().map(|row| row.id))
                    .chain(self.bard_rows().into_iter().map(|row| row.id))
                    .chain(self.admitted_job_rows().into_iter().map(|row| row.id))
                    .collect::<Vec<_>>();
                let i = choices.iter().position(|id| *id == selected).unwrap_or(0);
                self.ability_choice = Some(
                    choices[if key == KeyCode::ArrowUp {
                        i.saturating_sub(1)
                    } else {
                        (i + 1).min(choices.len() - 1)
                    }],
                );
            }
            KeyCode::PageUp | KeyCode::PageDown => {
                if let ui::game::Modal::Abilities { rows, .. } = self.abilities_modal() {
                    let i = rows.iter().position(|r| r.id == selected).unwrap_or(0);
                    let next = if key == KeyCode::PageUp {
                        i.saturating_sub(6)
                    } else {
                        (i + 6).min(rows.len() - 1)
                    };
                    self.ability_choice = Some(rows[next].id);
                }
            }
            KeyCode::Enter => {
                if let Some(command) = super::admitted_jobs::menu_command(selected) {
                    self.command(command);
                } else if let Some(command) = self
                    .puppetmaster_command(selected)
                    .or_else(|| super::puppetmaster::menu_command(selected))
                {
                    self.command(command);
                } else if let Some(command) = super::summoner::menu_command(selected) {
                    self.command(command);
                } else if let Some(command) = self.bard_command(selected) {
                    self.command(command);
                } else if let Some(command) = super::dragoon::menu_command(selected) {
                    self.command(command);
                } else if let Some(command) = super::beastmaster::menu_command(selected) {
                    self.command(command);
                } else if let Some(command) = self.pet_menu_command(selected) {
                    self.command(command);
                } else if let Some(command) = martial_menu_command(selected) {
                    self.command(command);
                } else if let Some(ability) = paladin_menu(selected) {
                    self.command(Command::UsePaladinAbility(ability));
                } else if let Some(row) = paladin_merit_menu(selected) {
                    self.command(Command::SpendPaladinMerit(row));
                } else if selected == PALADIN_RESPEC_ID {
                    self.command(Command::RespecPaladinMerits);
                } else if selected == PALADIN_REPRISAL_BUY_ID {
                    self.command(Command::BuyPaladinReprisal);
                } else if selected == PALADIN_REPRISAL_LEARN_ID {
                    self.command(Command::LearnPaladinReprisal);
                } else if selected == PALADIN_REPRISAL_CAST_ID {
                    self.command(Command::CastPaladinReprisal);
                } else if selected == THF_ADOPT_ID {
                    self.command(Command::AdoptThf);
                } else if selected == SUPPORT_ADOPT_ID {
                    self.command(Command::AdoptSupportAbilities);
                } else if selected == MNK_ADOPT_ID {
                    self.command(Command::AdoptMnkToolkit);
                } else if selected == MERIT_WEAPON_SKILL_ADOPT_ID {
                    self.command(Command::AdoptMeritWeaponSkills);
                } else if selected == MERIT_RESPEC_ID {
                    self.command(Command::RespecMerits);
                } else if selected == GENERAL_STR_MERIT_ID {
                    self.command(Command::SpendGeneralStrengthMerit);
                } else if selected == GENERAL_VIT_MERIT_ID {
                    self.command(Command::SpendGeneralVitalityMerit);
                } else if selected == GENERAL_DEX_MERIT_ID {
                    self.command(Command::SpendGeneralDexterityMerit);
                } else if selected == GENERAL_AGI_MERIT_ID {
                    self.command(Command::SpendGeneralAgilityMerit);
                } else if selected == GENERAL_INT_MERIT_ID {
                    self.command(Command::SpendGeneralIntelligenceMerit);
                } else if selected == GENERAL_MND_MERIT_ID {
                    self.command(Command::SpendGeneralMindMerit);
                } else if selected == GENERAL_CHR_MERIT_ID {
                    self.command(Command::SpendGeneralCharismaMerit);
                } else if selected == GROUP1_EVASION_MERIT_ID {
                    self.command(Command::SpendGroup1EvasionMerit);
                } else if selected == GROUP1_HP_MERIT_ID {
                    self.command(Command::SpendGroup1HpMerit);
                } else if selected == GROUP1_MP_MERIT_ID {
                    self.command(Command::SpendGroup1MpMerit);
                } else if selected == GROUP1_ENHANCING_MERIT_ID {
                    self.command(Command::SpendGroup1EnhancingMerit);
                } else if selected == GROUP1_ENFEEBLING_MERIT_ID {
                    self.command(Command::SpendGroup1EnfeeblingMerit);
                } else if selected == GROUP1_ELEMENTAL_MERIT_ID {
                    self.command(Command::SpendGroup1ElementalMerit);
                } else if selected == GROUP1_HEALING_MERIT_ID {
                    self.command(Command::SpendGroup1HealingMerit);
                } else if selected == GROUP1_DIVINE_MERIT_ID {
                    self.command(Command::SpendGroup1DivineMerit);
                } else if selected == GROUP1_MERIT_RESPEC_ID {
                    self.command(Command::RespecGroup1Merits);
                } else if selected == GENERAL_MERIT_RESPEC_ID {
                    self.command(Command::RespecGeneralMerits);
                } else if let Some(row) = merit_menu(selected) {
                    if self.merits.allocated(row) {
                        self.command(Command::UseMeritAbility(row));
                    } else {
                        self.command(Command::SpendMerit(row));
                    }
                } else if let Some(a) = support_menu(selected) {
                    self.command(Command::UseSupportAbility(a));
                } else if let Some(a) = mnk_menu(selected) {
                    self.command(Command::UseMnkToolkitAbility(a));
                } else if selected == u16::from(world_core::steal::MENU_ID) {
                    self.command(Command::Steal);
                } else if selected == WARCRY_MENU_ID {
                    self.command(Command::UsePartyAbility {
                        ability: party::Ability::Warcry,
                        member: None,
                    });
                } else if let Some(ability) = party_transfer_menu(selected) {
                    self.open_party_abilities_with(ability);
                } else if let Ok(a) = base_menu(selected) {
                    self.command(Command::UseJobAbility(a));
                } else if let Some(a) = special_menu(selected) {
                    self.command(Command::UseSpecial(a));
                } else if let Some(t) = thf_menu(selected) {
                    self.command(Command::UseThfAbility(t));
                }
            }
            KeyCode::Delete => {
                if let Ok(a) = base_menu(selected) {
                    self.command(Command::CancelJobAbility(a));
                }
            }
            KeyCode::KeyP => self.toggle_pause(),
            _ => {}
        }
        KeyAction::Handled
    }
    pub(super) fn abilities_hit(&mut self, shown: &ui::game::Modal, hit: ui::game::Hit) -> bool {
        use ui::game::{Hit, Modal};
        let Modal::Abilities { selected, rows } = shown else {
            return false;
        };
        if self.ability_choice != Some(*selected) {
            return false;
        }
        match hit {
            Hit::PartyAbilitiesOpen => {
                self.open_party_abilities();
                true
            }
            Hit::MaatTrialsOpen => {
                self.open_maat_trials();
                true
            }
            Hit::AbilitiesPage(forward) => {
                let i = rows.iter().position(|r| r.id == *selected).unwrap_or(0);
                let first = i / 6 * 6;
                let next = if forward {
                    (first + 6).min(rows.len().saturating_sub(1))
                } else {
                    first.saturating_sub(6)
                };
                self.ability_choice = Some(rows[next].id);
                true
            }
            Hit::ChooseAbility(id) if rows.iter().any(|r| r.id == id) => {
                if id != u16::from(world_core::steal::MENU_ID)
                    && ![
                        THF_ADOPT_ID,
                        SUPPORT_ADOPT_ID,
                        MNK_ADOPT_ID,
                        MERIT_WEAPON_SKILL_ADOPT_ID,
                        MERIT_RESPEC_ID,
                        GENERAL_STR_MERIT_ID,
                        GENERAL_VIT_MERIT_ID,
                        GENERAL_DEX_MERIT_ID,
                        GENERAL_AGI_MERIT_ID,
                        GENERAL_INT_MERIT_ID,
                        GENERAL_MND_MERIT_ID,
                        GENERAL_CHR_MERIT_ID,
                        GROUP1_EVASION_MERIT_ID,
                        GROUP1_HP_MERIT_ID,
                        GROUP1_MP_MERIT_ID,
                        GROUP1_ENHANCING_MERIT_ID,
                        GROUP1_ENFEEBLING_MERIT_ID,
                        GROUP1_ELEMENTAL_MERIT_ID,
                        GROUP1_HEALING_MERIT_ID,
                        GROUP1_DIVINE_MERIT_ID,
                        GROUP1_MERIT_RESPEC_ID,
                        GENERAL_MERIT_RESPEC_ID,
                        WARCRY_MENU_ID,
                        ACCOMPLICE_MENU_ID,
                        COLLABORATOR_MENU_ID,
                        PALADIN_RESPEC_ID,
                        PALADIN_REPRISAL_BUY_ID,
                        PALADIN_REPRISAL_LEARN_ID,
                        PALADIN_REPRISAL_CAST_ID,
                    ]
                    .contains(&id)
                    && base_menu(id).is_err()
                    && special_menu(id).is_none()
                    && thf_menu(id).is_none()
                    && support_menu(id).is_none()
                    && mnk_menu(id).is_none()
                    && merit_menu(id).is_none()
                    && paladin_menu(id).is_none()
                    && paladin_merit_menu(id).is_none()
                    && martial_menu_command(id).is_none()
                    && self.pet_menu_command(id).is_none()
                    && super::beastmaster::menu_command(id).is_none()
                    && super::dragoon::menu_command(id).is_none()
                    && super::summoner::menu_command(id).is_none()
                    && self.bard_command(id).is_none()
                    && super::admitted_jobs::menu_command(id).is_none()
                    && self
                        .puppetmaster_command(id)
                        .or_else(|| super::puppetmaster::menu_command(id))
                        .is_none()
                {
                    return false;
                }
                self.ability_choice = Some(id);
                true
            }
            Hit::UseAbility(id)
                if id == *selected && rows.iter().any(|r| r.id == id && r.blocker.is_none()) =>
            {
                if let Some(command) = super::admitted_jobs::menu_command(id) {
                    self.command(command)
                } else if let Some(command) = self
                    .puppetmaster_command(id)
                    .or_else(|| super::puppetmaster::menu_command(id))
                {
                    self.command(command)
                } else if let Some(command) = super::summoner::menu_command(id) {
                    self.command(command)
                } else if let Some(command) = self.bard_command(id) {
                    self.command(command)
                } else if let Some(command) = super::dragoon::menu_command(id) {
                    self.command(command)
                } else if let Some(command) = super::beastmaster::menu_command(id) {
                    self.command(command)
                } else if let Some(command) = self.pet_menu_command(id) {
                    self.command(command)
                } else if let Some(command) = martial_menu_command(id) {
                    self.command(command)
                } else if let Some(ability) = paladin_menu(id) {
                    self.command(Command::UsePaladinAbility(ability))
                } else if let Some(row) = paladin_merit_menu(id) {
                    self.command(Command::SpendPaladinMerit(row))
                } else if id == PALADIN_RESPEC_ID {
                    self.command(Command::RespecPaladinMerits)
                } else if id == PALADIN_REPRISAL_BUY_ID {
                    self.command(Command::BuyPaladinReprisal)
                } else if id == PALADIN_REPRISAL_LEARN_ID {
                    self.command(Command::LearnPaladinReprisal)
                } else if id == PALADIN_REPRISAL_CAST_ID {
                    self.command(Command::CastPaladinReprisal)
                } else if id == THF_ADOPT_ID {
                    self.command(Command::AdoptThf)
                } else if id == SUPPORT_ADOPT_ID {
                    self.command(Command::AdoptSupportAbilities)
                } else if id == MNK_ADOPT_ID {
                    self.command(Command::AdoptMnkToolkit)
                } else if id == MERIT_WEAPON_SKILL_ADOPT_ID {
                    self.command(Command::AdoptMeritWeaponSkills)
                } else if id == MERIT_RESPEC_ID {
                    self.command(Command::RespecMerits)
                } else if id == GENERAL_STR_MERIT_ID {
                    self.command(Command::SpendGeneralStrengthMerit)
                } else if id == GENERAL_VIT_MERIT_ID {
                    self.command(Command::SpendGeneralVitalityMerit)
                } else if id == GENERAL_DEX_MERIT_ID {
                    self.command(Command::SpendGeneralDexterityMerit)
                } else if id == GENERAL_AGI_MERIT_ID {
                    self.command(Command::SpendGeneralAgilityMerit)
                } else if id == GENERAL_INT_MERIT_ID {
                    self.command(Command::SpendGeneralIntelligenceMerit)
                } else if id == GENERAL_MND_MERIT_ID {
                    self.command(Command::SpendGeneralMindMerit)
                } else if id == GENERAL_CHR_MERIT_ID {
                    self.command(Command::SpendGeneralCharismaMerit)
                } else if id == GROUP1_EVASION_MERIT_ID {
                    self.command(Command::SpendGroup1EvasionMerit)
                } else if id == GROUP1_HP_MERIT_ID {
                    self.command(Command::SpendGroup1HpMerit)
                } else if id == GROUP1_MP_MERIT_ID {
                    self.command(Command::SpendGroup1MpMerit)
                } else if id == GROUP1_ENHANCING_MERIT_ID {
                    self.command(Command::SpendGroup1EnhancingMerit)
                } else if id == GROUP1_ENFEEBLING_MERIT_ID {
                    self.command(Command::SpendGroup1EnfeeblingMerit)
                } else if id == GROUP1_ELEMENTAL_MERIT_ID {
                    self.command(Command::SpendGroup1ElementalMerit)
                } else if id == GROUP1_HEALING_MERIT_ID {
                    self.command(Command::SpendGroup1HealingMerit)
                } else if id == GROUP1_DIVINE_MERIT_ID {
                    self.command(Command::SpendGroup1DivineMerit)
                } else if id == GROUP1_MERIT_RESPEC_ID {
                    self.command(Command::RespecGroup1Merits)
                } else if id == GENERAL_MERIT_RESPEC_ID {
                    self.command(Command::RespecGeneralMerits)
                } else if let Some(row) = merit_menu(id) {
                    if self.merits.allocated(row) {
                        self.command(Command::UseMeritAbility(row))
                    } else {
                        self.command(Command::SpendMerit(row))
                    }
                } else if let Some(a) = support_menu(id) {
                    self.command(Command::UseSupportAbility(a))
                } else if let Some(a) = mnk_menu(id) {
                    self.command(Command::UseMnkToolkitAbility(a))
                } else if id == u16::from(world_core::steal::MENU_ID) {
                    self.command(Command::Steal)
                } else if id == WARCRY_MENU_ID {
                    self.command(Command::UsePartyAbility {
                        ability: party::Ability::Warcry,
                        member: None,
                    })
                } else if let Some(ability) = party_transfer_menu(id) {
                    self.open_party_abilities_with(ability);
                    true
                } else if let Some(a) = special_menu(id) {
                    self.command(Command::UseSpecial(a))
                } else if let Some(t) = thf_menu(id) {
                    self.command(Command::UseThfAbility(t))
                } else {
                    self.command(Command::UseJobAbility(base_menu(id).unwrap()))
                }
            }
            Hit::CancelAbility(id)
                if id == *selected
                    && rows
                        .iter()
                        .any(|r| r.id == id && r.cancel_blocker.is_none()) =>
            {
                if let Ok(a) = base_menu(id) {
                    self.command(Command::CancelJobAbility(a))
                } else {
                    false
                }
            }
            Hit::AbilitiesClose => {
                self.abilities_key(KeyCode::KeyK);
                true
            }
            _ => false,
        }
    }
}
