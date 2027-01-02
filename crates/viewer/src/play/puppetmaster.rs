//! PUP panel reads actual host ownership, paid sources, assembly and clocks.
use super::*;
use world_core::{
    artifact_chains::Piece,
    inventory::Item,
    jobs::Job,
    puppetmaster::{self as pup, Ability, Frame, Head},
    puppetmaster_gear::{self as gear, SupplyKind},
    puppetmaster_rewards::{Component, Merit},
};

pub(super) fn menu_command(id: u16) -> Option<Command> {
    if let Some(command) = super::puppetmaster_gear_effects::menu_command(id) {
        return Some(command);
    }
    if let Some(command) = super::puppetmaster_auxiliary::menu_command(id) {
        return Some(command);
    }
    if let Some(command) = super::puppetmaster_stringing::menu_command(id) {
        return Some(command);
    }
    if (1200..1216).contains(&id) {
        return Ability::decode((id - 1199) as u8)
            .ok()
            .map(Command::UsePuppetmasterAbility);
    }
    if (1220..1244).contains(&id) {
        let n = id - 1220;
        return Some(Command::ConfigurePuppetmaster {
            head: Head::decode((n % 6) as u8).ok()?,
            frame: Frame::decode((n / 6) as u8).ok()?,
        });
    }
    if (1244..1250).contains(&id) {
        return Component::decode((id - 1243) as u8)
            .ok()
            .map(Command::AcquirePuppetmasterComponent);
    }
    if (1250..1309).contains(&id) {
        return gear::supplies()
            .get(usize::from(id - 1250))
            .map(|s| Command::BuyPuppetmasterSupply(s.item));
    }
    if (1310..1364).contains(&id) {
        return Some(Command::LearnPuppetmasterAttachment(
            Item::decode(u32::from(
                *gear::ATTACHMENT_IDS.get(usize::from(id - 1310))?,
            ))
            .ok()?,
        ));
    }
    if (1364..1370).contains(&id) {
        return Piece::EVERY
            .get(usize::from(id - 1364))
            .copied()
            .map(Command::ClaimPuppetmasterArtifact);
    }
    if (1370..1379).contains(&id) {
        return Merit::decode((id - 1369) as u8)
            .ok()
            .map(Command::SpendPuppetmasterMerit);
    }
    if id == 1379 {
        return Some(Command::RespecPuppetmasterMerits);
    }
    if id == 1380 {
        return Some(Command::LearnPuppetmasterQuestedFists);
    }
    if id == 1494 {
        return Some(Command::AdoptPuppetmasterMechanics);
    }
    if id == 1495 {
        return Some(Command::AdoptPuppetmasterTriggers);
    }
    if id == 1496 {
        return Some(Command::AdoptPuppetmasterFeedback);
    }
    if id == 1497 {
        return Some(Command::AdoptPuppetmasterCircuits);
    }
    if (1503..=1507).contains(&id) {
        return world_core::puppetmaster_trial_travel::Action::decode((id - 1502) as u8)
            .ok()
            .map(Command::PuppetmasterTrialTravel);
    }
    if (1500..=1502).contains(&id) {
        return world_core::puppetmaster_trial_witness::Action::decode((id - 1499) as u8)
            .ok()
            .map(Command::PuppetmasterTrialSource);
    }
    if id == 1499 {
        return Some(Command::AdoptPuppetmasterToolkit);
    }
    if id == 1498 {
        return Some(Command::AdoptPuppetmasterDamage);
    }
    if (1420..1432).contains(&id) {
        return Some(Command::EquipPuppetmasterAttachment {
            slot: (id - 1420) as u8,
            attachment: 0,
        });
    }
    None
}
fn place(area: u16) -> &'static str {
    match area {
        162 => "Castle Zvahl Keep",
        195 => "The Eldieme Necropolis",
        _ => "Southern San d'Oria",
    }
}
fn quest_label(p: Piece) -> &'static str {
    match p {
        Piece::Weapon => "The Wayward Automaton",
        Piece::Legs => "Operation Teatime",
        Piece::Head => "Puppetmaster Blues",
        _ => "Armor commission",
    }
}
fn row(
    id: u16,
    label: String,
    blocker: Option<String>,
    details: Vec<String>,
) -> ui::game::AbilityChoice {
    ui::game::AbilityChoice {
        id,
        label,
        blocker,
        cancel_blocker: Some("Paid costs and earned receipts remain".into()),
        details,
    }
}
fn replicator_status(effects: world_core::puppetmaster_effects::Field) -> Option<String> {
    effects.adopted().then(|| {
        let actor = effects.player;
        format!(
            "Replicator shadows {} | Duration {}s | Recast {}s (paid clocks)",
            actor.shadows,
            actor.shadow_duration.div_ceil(60),
            actor.replicator_clock.div_ceil(60)
        )
    })
}
fn triggered_status(
    effects: world_core::puppetmaster_effects::Field,
    triggers: world_core::puppetmaster_triggers::Field,
) -> Option<[String; 2]> {
    triggers.adopted().then(|| {
        let actor = triggers.player;
        [
            format!(
                "Blink images {} | Duration {}s | Paid recast {}s",
                effects.player.shadows,
                effects.player.shadow_duration.div_ceil(60),
                actor.replicator_recast.div_ceil(60)
            ),
            format!(
                "Blaze Spikes power {} | Duration {}s | Paid recast {}s",
                actor.spikes_power,
                actor.spikes_duration.div_ceil(60),
                actor.spikes_recast.div_ceil(60)
            ),
        ]
    })
}
fn feedback_status(field: world_core::puppetmaster_feedback::Field) -> Option<[String; 3]> {
    field.adopted().then(|| {
        let actor = field.player;
        let decision = format!(
            "Decision {}s | Observed attack {}s defense {}s",
            actor.decision_clock.div_ceil(60),
            actor.attack_observed / 60,
            actor.defense_observed / 60
        );
        let paid = if let Some(receipt) = actor.pending {
            format!(
                "Paid {} | TP spent {}",
                world_core::puppetmaster_feedback_catalog::ws(receipt.action)
                    .map_or("weapon skill", |row| row.name),
                receipt.tp
            )
        } else if let Some(channel) = actor.channel {
            match channel.action {
                world_core::puppetmaster_effects::REPLICATOR => "Paid Replicator".into(),
                world_core::puppetmaster_triggers::REACTIVE_SHIELD => "Paid Reactive Shield".into(),
                action => pup::Action::decode(action)
                    .map_or_else(|| "Paid action".into(), |a| format!("Paid {a:?}")),
            }
        } else {
            "Paid action none".into()
        };
        let window = actor.attack_key.and_then(|key| field.find(key));
        let shared = if let Some(cell) = window {
            format!(
                "Close {}s (age {}s) | Burst {} {}s",
                cell.close_remaining.div_ceil(60),
                cell.close_age / 60,
                cell.burst.map_or("none", |c| c.label()),
                cell.burst_remaining.div_ceil(60)
            )
        } else {
            "Shared target window none".into()
        };
        [decision, paid, shared]
    })
}
fn circuits_status(field: world_core::puppetmaster_circuits::Field) -> Option<[String; 4]> {
    field.adopted().then(|| {
        use world_core::puppetmaster_circuits::{Clock, ReceiptKind};
        let actor = field.player;
        let seconds = |clock: Clock| actor.clocks[clock.index()].div_ceil(60);
        let (remaining, due) = actor
            .pulse
            .map_or((0, 0), |p| (p.remaining(), p.next_due().div_ceil(60)));
        let paid = actor.pending.map_or_else(
            || "Paid action none".into(),
            |r| match r.kind {
                ReceiptKind::Spell => format!(
                    "Paid {:?} MP {} / quoted {}",
                    pup::Action::decode(r.action).unwrap(),
                    r.paid_mp,
                    r.quoted_mp
                ),
                ReceiptKind::Timed => format!(
                    "Paid {} | HP spent {}",
                    world_core::puppetmaster_circuits_catalog::timed(r.action)
                        .map_or("action", |a| a.name),
                    r.paid_hp
                ),
            },
        );
        [
            format!(
                "Provoke {}s | Flash {}s | Stoneskin {}s",
                seconds(Clock::Strobe),
                seconds(Clock::Flash),
                seconds(Clock::Shield)
            ),
            format!(
                "Shield Bash {}s | Eraser {}s | Economizer {}s",
                seconds(Clock::Bash),
                seconds(Clock::Erase),
                seconds(Clock::Economizer)
            ),
            format!(
                "Converter {}s | MP left {} | Pulse in {}s",
                seconds(Clock::Converter),
                remaining,
                due
            ),
            paid,
        ]
    })
}
fn damage_status(
    field: world_core::puppetmaster_damage::Field,
    config: pup::State,
) -> Option<[String; 3]> {
    field.adopted().then(|| {
        use world_core::{
            puppetmaster_damage::steam_percent, puppetmaster_damage_catalog as catalog,
        };
        let actor = field.player;
        let water = config.player.stacks(5) as u8;
        let dark = config.player.stacks(7) as u8;
        let thunder = config.player.stacks(4) as u8;
        let optic = if config.attachment(2353) { 2 } else { 1 };
        let steam = actor.steam;
        let cut = if config.attachment(2414) && config.player.overload == 0 {
            steam.map_or(0, |memory| {
                steam_percent(steam, memory.family, water, optic)
            })
        } else {
            0
        };
        let (penalty, evasion) = if config.attachment(2329) {
            (
                catalog::smoke_penalty(dark),
                catalog::smoke_evasion(dark, optic),
            )
        } else {
            (0, 0)
        };
        let chance = if config.attachment(2255) {
            catalog::volt_chance(thunder)
        } else {
            0
        };
        [
            format!(
                "Steam {} {}/3 | Next matching cut {}%",
                steam.map_or("none", |m| m.family.label()),
                steam.map_or(0, |m| m.count),
                cut
            ),
            format!("Smoke accuracy -{penalty}% | Physical evasion +{evasion}"),
            format!("Volt Gun proc {chance}% | Positive ordinary melee"),
        ]
    })
}
impl PlayState {
    pub(super) fn puppetmaster_rows_available(&self) -> bool {
        self.career.main() == Some(Job::Puppetmaster)
            || self.career.support().selected() == Some(Job::Puppetmaster)
            || self.puppetmaster_rewards.starter_earned()
            || world_core::job_access::enabled(Job::Puppetmaster)
                && !self.puppetmaster_rewards.starter_earned()
                && world_core::melee_skills::career_level(self.career) >= 30
    }
    /// New attachments enter the first empty slot. Each occupied slot has its
    /// own remove action, making all twelve positions reachable without a new
    /// saved UI field or command namespace expansion.
    pub(super) fn puppetmaster_command(&self, id: u16) -> Option<Command> {
        if !(1440..1494).contains(&id) {
            return None;
        }
        let attachment = *gear::ATTACHMENT_IDS.get(usize::from(id - 1440))?;
        let slot = self.puppetmaster.equipped().iter().position(|n| *n == 0)? as u8;
        Some(Command::EquipPuppetmasterAttachment { slot, attachment })
    }
    /// The Puppetmaster's actions. The automaton's rules start by themselves
    /// (`Authority::with_automatic_packs`), so their start commands are not
    /// listed.
    pub(super) fn puppetmaster_rows(&self) -> Vec<ui::game::AbilityChoice> {
        let mut rows = self.puppetmaster_catalogue();
        rows.retain(|r| !r.label.starts_with("Adopt "));
        rows
    }
    fn puppetmaster_catalogue(&self) -> Vec<ui::game::AbilityChoice> {
        if !self.puppetmaster_rows_available() {
            return Vec::new();
        }
        let online = |reason: Option<&'static str>| {
            if self.online() {
                reason.map(str::to_owned)
            } else {
                Some("Connection unavailable".into())
            }
        };
        let mut rows = Vec::new();
        rows.extend(self.puppetmaster_stringing_rows());
        rows.extend(self.puppetmaster_auxiliary_rows());
        rows.extend(self.puppetmaster_gear_effects_rows());
        if self.puppetmaster_rewards.starter_earned() {
            rows.push(row(
                1494,
                "Adopt attachment mechanics".into(),
                online(self.puppetmaster_mechanics_blocker()),
                vec![
                    format!(
                        "Endracion | {}",
                        if self.puppetmaster_effects.adopted() {
                            "Already adopted"
                        } else {
                            "Explicit adoption for an earned starter"
                        }
                    ),
                    "Dismiss pets and finish combat and paid actions before adopting".into(),
                    "Preserves resources, skills, ownership and paid clocks".into(),
                    "Authored attachment mechanics; new PUP entry requires complete selected catalog"
                        .into(),
                ],
            ));
            rows.push(row(
                1495,
                "Adopt triggered attachments".into(),
                online(self.puppetmaster_triggers_blocker()),
                vec![
                    format!(
                        "Endracion | {}",
                        if self.puppetmaster_triggers.adopted() {
                            "Triggered policy already adopted"
                        } else {
                            "Requires prior attachment mechanics adoption"
                        }
                    ),
                    "Dismiss pets and finish combat and paid actions before adopting".into(),
                    "Preserves resources, skills, ownership, RNG and paid clocks".into(),
                    "Low-HP Blink consumes Wind; Fire triggers finite Blaze Spikes".into(),
                    "Authored preJune2010 policy; new PUP entry requires complete selected catalog"
                        .into(),
                ],
            ));
            let mut details = vec![
                format!(
                    "Endracion | {}",
                    if self.puppetmaster_feedback.adopted() {
                        "Decision and feedback policy adopted"
                    } else {
                        "Requires prior triggered attachment policy"
                    }
                ),
                "Dismiss pets and finish combat, movement and paid actions before adopting".into(),
                "Preserves resources, skills, ownership, RNG and paid clocks; PUP remains gated"
                    .into(),
            ];
            if let Some(status) = feedback_status(self.puppetmaster_feedback) {
                details.extend(status);
            } else {
                details.push(
                    "Autonomous decisions, target observations, real hits and shared skillchains"
                        .into(),
                );
            }
            rows.push(row(
                1496,
                "Adopt automaton decisions".into(),
                online(self.puppetmaster_feedback_blocker()),
                details,
            ));
            let mut details = vec![
                format!(
                    "Endracion | {}",
                    if self.puppetmaster_circuits.adopted() {
                        "Timed circuits adopted"
                    } else {
                        "Requires prior decisions and feedback"
                    }
                ),
                "Preserves resources, skills, ownership and paid clocks; PUP remains gated".into(),
            ];
            if let Some(status) = circuits_status(self.puppetmaster_circuits) {
                details.extend(status);
            } else {
                details.extend([
                    "Dismiss pets and finish combat, movement and paid actions".into(),
                    "Independent timed actions, finite conversion and conserved spell payments"
                        .into(),
                ]);
            }
            rows.push(row(
                1497,
                "Adopt timed attachment circuits".into(),
                online(self.puppetmaster_circuits_blocker()),
                details,
            ));
            let mut details = vec![
                format!(
                    "Endracion | {}",
                    if self.puppetmaster_damage.adopted() {
                        "Adaptive damage policy adopted"
                    } else {
                        "Requires prior timed attachment circuits"
                    }
                ),
                "Preserves resources, skills, ownership and paid clocks; PUP remains gated".into(),
            ];
            if let Some(status) = damage_status(self.puppetmaster_damage, self.puppetmaster) {
                details.extend(status);
            } else {
                details.extend([
                    "Dismiss pets and finish combat, movement and paid actions".into(),
                    "Successive damage resistance, accuracy tradeoff and Lightning procs".into(),
                ]);
            }
            rows.push(row(
                1498,
                "Adopt adaptive damage policy".into(),
                online(self.puppetmaster_damage_blocker()),
                details,
            ));
        }
        if self.puppetmaster_rewards.starter_earned() {
            let actor = self.puppetmaster_toolkit.player;
            let paid = actor.pending.map_or_else(
                || "No paid spell".into(),
                |r| format!("{} | MP paid {}", r.spell.label(), r.paid_mp),
            );
            rows.push(row(
                1499,
                "Adopt repertoire".into(),
                online(self.puppetmaster_toolkit_blocker()),
                vec![
                    "Endracion | Requires adaptive damage policy".into(),
                    "Head, earned magic skill and MP choose eligible spells".into(),
                    format!(
                        "Casting recovery {}s | INT bonus {}",
                        actor.cadence.div_ceil(60),
                        actor.int_bonus()
                    ),
                    paid,
                    "PUP remains gated pending trial, equipment and release checks".into(),
                ],
            ));
        }
        if self.puppetmaster_trial_source_available || self.puppetmaster_witness.adopted() {
            use world_core::{
                puppetmaster_trial::acquisition::Stage,
                puppetmaster_trial_witness::{Action, Phase},
            };
            let status = match self.puppetmaster_trial.proof.stage() {
                Stage::Idle => "No testimony proof accepted",
                Stage::Accepted if self.puppetmaster_witness.phase() == Phase::Captured => {
                    "Source battle in progress"
                }
                Stage::Accepted => "Defeat the Demon Knight in Castle Zvahl Keep",
                Stage::Ready => "Victory recorded; return to Endracion",
                Stage::Issued => "Testimony issued; keep it for your solo trial",
                Stage::Spent => "Testimony spent",
            };
            for (id, action, label) in [
                (1500, Action::Adopt, "Adopt testimony source"),
                (1501, Action::AcceptProof, "Accept testimony proof"),
                (1502, Action::ClaimProof, "Claim testimony"),
            ] {
                rows.push(row(
                    id,
                    label.into(),
                    online(self.puppetmaster_trial_source_blocker(action)),
                    vec![
                        "Endracion | PUP 66 + 3 AF quests".into(),
                        status.into(),
                        "Accept, earn a new Demon Knight victory, then return to claim".into(),
                        "One earned testimony; a lost item requires a fresh proof".into(),
                        if self.puppetmaster_trial_runtime_available {
                            "Independent trial entry spends one carried testimony".into()
                        } else {
                            "Testimony chain only; solo trial requires its complete catalog".into()
                        },
                    ],
                ));
            }
        }
        if self.puppetmaster_trial_runtime_available || self.puppetmaster_trial_runtime.adopted() {
            use world_core::{
                puppetmaster_trial::progress::{Phase, Reason},
                puppetmaster_trial_travel::Action,
            };
            let progress = self.puppetmaster_trial.progress;
            let status = match progress.phase() {
                Phase::Idle if progress.completed() => {
                    "Earned cap 75 reported; paid replays award no duplicate cap".into()
                }
                Phase::Idle => "Bring an earned testimony to Endracion".into(),
                Phase::Invited => "Invitation held; request entry at Endracion".into(),
                Phase::Preparing | Phase::Engaged => format!(
                    "Solo attempt{} | {}s remain",
                    progress.attempts(),
                    world_core::puppetmaster_trial::progress::DEADLINE
                        .saturating_sub(progress.elapsed())
                        .div_ceil(60)
                ),
                Phase::Won if progress.inside() => {
                    "Mentor concedes; leave and report to Endracion".into()
                }
                Phase::Won => "Returned victorious; report to Endracion".into(),
                Phase::Lost if progress.reason() == Reason::Defeat => {
                    "Defeated; leave the trial to return without a free revive".into()
                }
                Phase::Lost if progress.inside() => {
                    "Attempt ended; leave the room before a fresh proof".into()
                }
                Phase::Lost => "Returned; a retry requires a fresh earned testimony".into(),
            };
            for (id, action, label) in [
                (1503, Action::AdoptRuntime, "Adopt independent trial"),
                (1504, Action::Invite, "Accept trial invitation"),
                (1505, Action::Enter, "Enter solo trial"),
                (1506, Action::Exit, "Leave / withdraw trial"),
                (1507, Action::Report, "Report trial victory"),
            ] {
                rows.push(row(
                    id,
                    label.into(),
                    online(self.puppetmaster_trial_travel_blocker(action)),
                    vec![
                        "Endracion | PUP 66 + 3 AF quests".into(),
                        status.clone(),
                        "One testimony paid only after checked room admission".into(),
                        "Solo; ten minutes; defeat, withdrawal and retry retain costs".into(),
                        "Authored Horlais mentor; native Aht Urhgan route remains separate".into(),
                    ],
                ));
            }
        }
        for c in Component::ALL {
            rows.push(row(1243+c as u16,format!("Earn {}",c.label()),online(self.puppetmaster_component_blocker(c)),vec![format!("{} | {} gil | {}",if c==Component::Starter{"Endracion"}else{"Valeriano"},c.price(),if self.puppetmaster_rewards.owns(c){"Earned"}else{"Not owned"}),if c==Component::Starter{"Earned existing main 30 required; includes owned Harlequin Head/Frame and an actual Animator".into()}else{format!("Main PUP{} | Paid persistent component ownership",c.level())},"Bounded authored route; full Aht Urhgan access remains separate".into()]));
        }
        if self.career.main() != Some(Job::Puppetmaster)
            && self.career.support().selected() != Some(Job::Puppetmaster)
        {
            return rows;
        }
        let pet = self.pets.player();
        let caps = self.puppetmaster_pet_caps(pet);
        let status = format!(
            "{} / {} | Pet HP {}/{} MP {}/{} TP {}",
            self.puppetmaster.head().label(),
            self.puppetmaster.frame().label(),
            pet.hp(),
            caps.hp,
            pet.mp(),
            caps.mp,
            pet.tp()
        );
        let maneuvers = self
            .puppetmaster
            .player
            .maneuvers
            .into_iter()
            .filter(|m| m.remaining > 0)
            .map(|m| {
                format!(
                    "{}:{}s",
                    ["Fire", "Ice", "Wind", "Earth", "Thunder", "Water", "Light", "Dark"]
                        [usize::from(m.element)],
                    m.remaining.div_ceil(60)
                )
            })
            .collect::<Vec<_>>()
            .join(" ");
        let burden = format!(
            "Burden {:?} | Overload {}s | {}",
            self.puppetmaster.player.burdens,
            self.puppetmaster.player.overload.div_ceil(60),
            maneuvers
        );
        for a in Ability::ALL {
            let mut details = vec![format!("Level {} | Ready in {}s",a.level(),self.puppetmaster.recast(a).div_ceil(60)),status.clone(),burden.clone(),match a{Ability::Repair=>"Spend one equipped Ammo oil; regen pulses only".into(),Ability::Overdrive=>"Enhance the automaton for 60s".into(),Ability::Activate=>"Requires earned assembly and an equipped eligible animator".into(),Ability::Deactivate=>"Full-health deactivation resets Activate; paid clocks persist".into(),_=>"Maneuvers steer autonomous actions; spells and weapon skills are selected by the automaton".into()}];
            if let Some(status) = feedback_status(self.puppetmaster_feedback) {
                details[3] = status[0].clone();
            }
            if let Some(triggered) =
                triggered_status(self.puppetmaster_effects, self.puppetmaster_triggers)
            {
                details.extend(triggered);
            } else if let Some(replicator) = replicator_status(self.puppetmaster_effects) {
                details.push(replicator);
            }
            rows.push(row(
                1199 + a as u16,
                a.label().into(),
                online(self.puppetmaster_ability_blocker(a)),
                details,
            ));
        }
        let active = pet.kind().is_some();
        for f in Frame::ALL {
            for h in Head::ALL {
                let mut candidate = self.puppetmaster;
                let blocker = if active {
                    Some("Deactivate before changing the assembly")
                } else if self.puppetmaster_rewards.owned_heads() & h.bit() == 0
                    || self.puppetmaster_rewards.owned_frames() & f.bit() == 0
                {
                    Some("Earn this head and frame first")
                } else if candidate
                    .configure(
                        h,
                        f,
                        self.puppetmaster_rewards.owned_heads(),
                        self.puppetmaster_rewards.owned_frames(),
                        false,
                    )
                    .is_err()
                {
                    Some("Remove incompatible or overcapacity attachments first")
                } else if self.puppetmaster.head() == h && self.puppetmaster.frame() == f {
                    Some("This assembly is already configured")
                } else {
                    None
                };
                rows.push(row(
                    1220 + f as u16 * 6 + h as u16,
                    format!("Assembly {} / {}", h.label(), f.label()),
                    online(blocker),
                    vec![
                        format!("Element capacities {:?}", pup::capacities(h, f)),
                        "Changes actual behavior, skills and resources; requires owned components"
                            .into(),
                        "Authored numerical matrices; inactive customization only".into(),
                    ],
                ));
            }
        }
        for (slot, id) in self.puppetmaster.equipped().into_iter().enumerate() {
            if id != 0 {
                rows.push(row(
                    1420 + slot as u16,
                    format!(
                        "Remove slot{} {}",
                        slot + 1,
                        pup::attachment(id).map_or("attachment", |a| a.label)
                    ),
                    online(active.then_some("Deactivate before customizing attachments")),
                    vec![
                        "Remove the attachment from this configuration; learned ownership remains"
                            .into(),
                    ],
                ));
            }
        }
        let slot = self.puppetmaster.equipped().iter().position(|id| *id == 0);
        for (i, a) in pup::attachments().iter().enumerate() {
            if !self.puppetmaster_rewards.learned_attachment(a.id) {
                continue;
            }
            let mut candidate = self.puppetmaster;
            let blocker = if active {
                Some("Deactivate before customizing attachments")
            } else if slot.is_none() {
                Some("All twelve slots are full; remove an attachment first")
            } else if self.puppetmaster.attachment(a.id) {
                Some("This attachment is already installed")
            } else if candidate
                .equip_attachment(
                    slot.unwrap() as u8,
                    a.id,
                    self.puppetmaster_rewards.owned_attachments(),
                    false,
                )
                .is_err()
            {
                Some("Attachment is incompatible or exceeds elemental capacity")
            } else {
                None
            };
            rows.push(row(
                1440 + i as u16,
                format!("Install {}", a.label),
                online(blocker),
                vec![
                    format!(
                        "First empty slot{} | Element{} capacity{}",
                        slot.map_or(0, |n| n + 1),
                        a.element,
                        a.capacity
                    ),
                    if a.proven {
                        "Presence established before the era cutoff".into()
                    } else {
                        "Retained candidate; exact era provenance remains unresolved".into()
                    },
                    "No duplicate attachments; learned ownership is retained".into(),
                ],
            ));
        }
        if self.career.main() != Some(Job::Puppetmaster) {
            return rows;
        }
        for (i, s) in gear::supplies().iter().enumerate() {
            rows.push(row(
                1250 + i as u16,
                format!("Buy {}", s.item.label()),
                online(self.puppetmaster_supply_blocker(s.item)),
                vec![
                    format!(
                        "Valeriano | {} gil each | Lv{} | Bag{}",
                        s.price,
                        s.level,
                        self.inventory.count(s.item)
                    ),
                    match s.kind {
                        SupplyKind::Oil => {
                            "Equip Ammo; one can consumed per Repair; no projectile damage".into()
                        }
                        SupplyKind::Animator => {
                            "Equip Range; nonprojectile controller; no ranged attack damage".into()
                        }
                        SupplyKind::Attachment => {
                            "Single-use registration item; purchase then register at Valeriano"
                                .into()
                        }
                    },
                    "Paid authored supplier; no resale".into(),
                ],
            ));
        }
        for (i, id) in gear::ATTACHMENT_IDS.into_iter().enumerate() {
            let item = Item::decode(u32::from(id)).expect("PUP attachment item");
            if self.inventory.count(item) > 0 {
                rows.push(row(1310+i as u16,format!("Register {}",item.label()),online(self.puppetmaster_attachment_blocker(item)),vec!["Valeriano consumes one actual attachment item and records permanent ownership".into(),"Registering ownership does not automatically equip an attachment".into()]));
            }
        }
        for p in Piece::EVERY {
            let s = gear::step(p);
            let stage = self.puppetmaster_rewards.quest_stage(p);
            rows.push(row(
                1363 + p as u16,
                format!(
                    "{} {}",
                    if stage == 0 && s.price == 0 {
                        "Accept"
                    } else if stage == 2 {
                        "Return"
                    } else {
                        "Earn"
                    },
                    if s.price == 0 {
                        quest_label(p)
                    } else {
                        s.item.label()
                    }
                ),
                online(self.puppetmaster_artifact_blocker(p)),
                vec![
                    format!(
                        "{} | Equip Lv{} | {}",
                        s.item.label(),
                        s.level,
                        if self.puppetmaster_rewards.claimed(p) {
                            "Earned"
                        } else {
                            "Unclaimed"
                        }
                    ),
                    if s.price == 0 {
                        format!(
                            "Accept at Endracion PUP{}; defeat {} in {}; return to Endracion",
                            s.quest_level,
                            s.source,
                            place(s.area)
                        )
                    } else {
                        format!(
                            "Valeriano | {} gil | Requires Puppetmaster Blues accepted",
                            s.price
                        )
                    },
                    format!(
                        "Quest stage{}: 0unaccepted / 1accepted / 2victory / 3returned",
                        stage
                    ),
                    "Authored surrogate sources; no coffer or full ToAU acquisition claim".into(),
                ],
            ));
        }
        for m in Merit::ALL {
            rows.push(row(
                1369 + m as u16,
                format!("{} {}/5", m.label(), self.puppetmaster_rewards.rank(m)),
                online(self.puppetmaster_merit_blocker(m)),
                vec![
                    format!(
                        "Main 75 | Group {} {}/10 | Unspent {}",
                        m.group(),
                        self.puppetmaster_rewards.spent_group(m.group()),
                        self.merits.points()
                    ),
                    "Spend one earned merit point at the home station".into(),
                ],
            ));
        }
        rows.push(row(
            1379,
            "Respec Puppetmaster merits".into(),
            online(self.puppetmaster_merit_respec_blocker()),
            vec![
                "Refund this job's spent points; ownership, receipts and paid recasts remain"
                    .into(),
            ],
        ));
        rows.push(row(
            1380,
            "Learn Quested Fists".into(),
            online(self.puppetmaster_quested_fists_blocker()),
            vec![
                "Main PUP 75 | Hand-to-Hand 250 | Home station | 12000 gil".into(),
                "Authored study unlock; paid once".into(),
            ],
        ));
        rows
    }
    pub(super) fn puppetmaster_artifact_line(&self) -> Option<String> {
        let s = gear::next(self.puppetmaster_rewards)?;
        Some(format!(
            "PUP artifact {} | {}",
            s.item.label(),
            self.puppetmaster_artifact_blocker(s.piece)
                .unwrap_or("Choose its quest or commission action")
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn puppetmaster_damage_status_reads_memory_and_actual_equipped_maneuvers_without_rolls() {
        use world_core::{
            pets::Owner,
            puppetmaster_damage::{Actor, Field, SteamFamily, SteamMemory},
        };
        let mut field = Field::default();
        let mut config = pup::State::default();
        assert_eq!(damage_status(field, config), None);
        for (slot, id) in [2414, 2329, 2255, 2353].into_iter().enumerate() {
            assert!(config
                .equip_attachment(slot as u8, id, u64::MAX, false)
                .unwrap());
        }
        config.player.maneuvers = [5, 7, 4].map(|element| pup::Maneuver {
            element,
            remaining: 60,
        });
        field.adopt();
        field.player = Actor {
            owner: Some(Owner::Player),
            generation: 1,
            scene: 11,
            population: 22,
            assembly: config.assembly(),
            steam: Some(SteamMemory {
                family: SteamFamily::Blunt,
                count: 2,
            }),
            ..Actor::default()
        };
        let before = field;
        assert_eq!(
            damage_status(field, config).unwrap(),
            [
                "Steam Blunt 2/3 | Next matching cut 33%",
                "Smoke accuracy -5% | Physical evasion +10",
                "Volt Gun proc 20% | Positive ordinary melee",
            ]
            .map(str::to_owned)
        );
        assert_eq!(field, before);
        config.player.overload = 1;
        assert!(damage_status(field, config).unwrap()[0].contains("cut 0%"));
        field.arrive();
        config.player.maneuvers = [pup::Maneuver::default(); 3];
        let status = damage_status(field, config).unwrap();
        assert!(status[0].contains("Steam none 0/3"));
        assert!(status[1].contains("accuracy -0% | Physical evasion +0"));
        assert!(status[2].contains("proc 10%"));
    }
    #[test]
    fn puppetmaster_circuits_status_shows_captured_budget_and_actual_paid_mp() {
        use world_core::{
            pets::{Owner, Target},
            puppetmaster_circuits::{self as pct, Actor, Field, Pulse, Receipt, ReceiptKind},
            puppetmaster_feedback::Key,
        };
        let mut f = Field::default();
        assert_eq!(circuits_status(f), None);
        f.adopt();
        f.scene = 11;
        f.population = 22;
        let q = pct::quote_spell(pup::Action::Fire, true, true, true, 1, 2, 2).unwrap();
        let p = q.pay(1).unwrap();
        f.player = Actor {
            owner: Some(Owner::Player),
            generation: 3,
            scene: 11,
            population: 22,
            assembly: 33,
            rng: p.rng_after,
            clocks: [61, 121, 181, 10800, 10800, 3600, 9000],
            pulse: Some(Pulse {
                paid_hp: 503,
                total: 503,
                completed: 3,
                until_next: 1,
            }),
            pending: Some(Receipt {
                kind: ReceiptKind::Spell,
                action: pup::Action::Fire as u16,
                target: Target::Enemy(5),
                key: Some(Key {
                    target: Target::Enemy(5),
                    epoch: 1,
                }),
                generation: 3,
                scene: 11,
                population: 22,
                assembly: 33,
                fire: 0,
                ice: q.ice,
                earth: 0,
                light: 0,
                dark: q.dark,
                optic: q.optic,
                base_mp: q.base_mp,
                quoted_mp: q.quoted_mp,
                paid_mp: p.paid_mp,
                paid_hp: 0,
                rng_before: p.rng_before,
                rng_after: p.rng_after,
                roll: p.roll,
                saving: p.saving,
                conserver: q.conserver,
                channeler: q.channeler,
                ice_maker: q.ice_maker,
            }),
        };
        f.validate().unwrap();
        let status = circuits_status(f).unwrap();
        assert_eq!(status[0], "Provoke 2s | Flash 3s | Stoneskin 4s");
        assert_eq!(status[2], "Converter 180s | MP left 353 | Pulse in 1s");
        assert_eq!(
            status[3],
            format!("Paid Fire MP {} / quoted {}", p.paid_mp, q.quoted_mp)
        );
        f.player.pending = None;
        f.player.pulse = None;
        let status = circuits_status(f).unwrap();
        assert!(status[2].contains("MP left 0"));
        assert_eq!(status[3], "Paid action none");
    }
    #[test]
    fn puppetmaster_feedback_status_reads_actual_paid_tp_and_target_window() {
        use world_core::{
            pets::Target,
            puppetmaster_feedback::{Actor, Cell, Field, Receipt},
            skillchains::Chain,
        };
        let mut field = Field::default();
        assert_eq!(feedback_status(field), None);
        field.adopt();
        field.scene = 11;
        field.population = 22;
        let key = field.allocate(Target::Enemy(5)).unwrap();
        let source = field
            .allocate(Target::Friendly(world_core::pets::Recipient::Player))
            .unwrap();
        *field.find_mut(key).unwrap() = Cell {
            key: Some(key),
            previous: Some(world_core::puppetmaster_feedback::WsToken::Chain(
                Chain::Fusion,
            )),
            properties: world_core::puppetmaster_feedback::Properties::one(Chain::Fusion),
            source: Some(source),
            steps: 2,
            close_age: 181,
            close_remaining: 419,
            burst: Some(Chain::Fusion),
            burst_remaining: 121,
            ..Cell::default()
        };
        field.player = Actor {
            generation: 1,
            scene: 11,
            population: 22,
            assembly: 33,
            decision_clock: 61,
            attack_key: Some(key),
            defense_key: Some(source),
            attack_observed: 359,
            defense_observed: 121,
            pending: Some(Receipt {
                action: 468,
                key,
                generation: 1,
                scene: 11,
                population: 22,
                assembly: 33,
                mp: 0,
                tp: 2177,
                fire: 2,
                optic: 1,
            }),
            ..Actor::default()
        };
        field.validate().unwrap();
        assert_eq!(
            feedback_status(field).unwrap(),
            [
                "Decision 2s | Observed attack 5s defense 2s",
                "Paid Bone Crusher | TP spent 2177",
                "Close 7s (age 3s) | Burst Fusion 3s"
            ]
        );
        field.player.pending = None;
        field.player.attack_key = None;
        let status = feedback_status(field).unwrap();
        assert_eq!(status[1], "Paid action none");
        assert_eq!(status[2], "Shared target window none");
    }
    #[test]
    fn puppetmaster_triggered_status_uses_actual_blink_and_independent_spikes_clocks() {
        let mut effects = world_core::puppetmaster_effects::Field::default();
        effects.adopt();
        effects.player.shadows = 2;
        effects.player.shadow_duration = 61;
        effects.player.replicator_clock = 600;
        let mut triggers = world_core::puppetmaster_triggers::Field::default();
        assert_eq!(triggered_status(effects, triggers), None);
        assert_eq!(
            replicator_status(effects).as_deref(),
            Some("Replicator shadows 2 | Duration 2s | Recast 10s (paid clocks)")
        );
        triggers.adopt();
        triggers.player.replicator_recast = 121;
        triggers.player.spikes_power = 20;
        triggers.player.spikes_duration = 60;
        triggers.player.spikes_recast = 181;
        assert_eq!(
            triggered_status(effects, triggers),
            Some([
                "Blink images 2 | Duration 2s | Paid recast 3s".into(),
                "Blaze Spikes power 20 | Duration 1s | Paid recast 4s".into(),
            ])
        );
        effects.player.shadows = 0;
        effects.player.shadow_duration = 0;
        triggers.player.spikes_power = 0;
        triggers.player.spikes_duration = 0;
        assert_eq!(
            triggered_status(effects, triggers),
            Some([
                "Blink images 0 | Duration 0s | Paid recast 3s".into(),
                "Blaze Spikes power 0 | Duration 0s | Paid recast 4s".into(),
            ])
        );
    }
    #[test]
    fn puppetmaster_replicator_status_shows_finite_shadows_and_retained_paid_clocks() {
        let mut effects = world_core::puppetmaster_effects::Field::default();
        assert_eq!(replicator_status(effects), None);
        effects.adopt();
        effects.player = world_core::puppetmaster_effects::Actor {
            generation: 1,
            assembly: 1,
            shadows: 3,
            shadow_duration: 61,
            replicator_clock: 121,
            ..Default::default()
        };
        assert_eq!(
            replicator_status(effects).as_deref(),
            Some("Replicator shadows 3 | Duration 2s | Recast 3s (paid clocks)")
        );
        effects.player.tick();
        assert_eq!(
            replicator_status(effects).as_deref(),
            Some("Replicator shadows 3 | Duration 1s | Recast 2s (paid clocks)")
        );
        effects.player.shadow_duration = 1;
        effects.player.tick();
        assert_eq!(
            replicator_status(effects).as_deref(),
            Some("Replicator shadows 0 | Duration 0s | Recast 2s (paid clocks)")
        );
    }
    #[test]
    fn the_automatons_rules_never_show_as_rows_to_start() {
        let mut mesh = MeshData::new();
        for triangle in [
            [[-50., 0., -50.], [50., 0., 50.], [50., 0., -50.]],
            [[-50., 0., -50.], [-50., 0., 50.], [50., 0., 50.]],
        ] {
            mesh.push_triangle(triangle[0], triangle[1], triangle[2], [0., 1., 0.], [1.; 3]);
        }
        let mut play = PlayState::new(&mesh).unwrap();
        assert!(!play.puppetmaster_rows().iter().any(|row| row.id == 1494));
        let mut snapshot = play.snapshot(42);
        assert!(snapshot
            .puppetmaster_rewards
            .acquire_component(Component::Starter)
            .unwrap());
        play.restore(snapshot.clone(), 42).unwrap();
        assert_ne!(play.career.main(), Some(Job::Puppetmaster));
        assert!(play.puppetmaster_rows_available());
        assert!(play
            .puppetmaster_rows()
            .iter()
            .all(|row| !(1494..=1499).contains(&row.id)));
        let rows = play.puppetmaster_catalogue();
        assert_eq!(
            rows.iter()
                .find(|row| row.id == 1495)
                .unwrap()
                .blocker
                .as_deref(),
            Some("Starts by itself once you are out of combat")
        );
        let adoption = rows.iter().find(|row| row.id == 1494).unwrap();
        assert_eq!(
            adoption.blocker.as_deref(),
            play.puppetmaster_mechanics_blocker()
        );
        assert!(adoption
            .details
            .iter()
            .any(|line| line.contains("Endracion")));
        assert!(adoption
            .details
            .iter()
            .any(|line| line.contains("Preserves resources")));
        let mut adopted = play.snapshot(42);
        assert!(adopted.puppetmaster_effects.adopt());
        play.restore(adopted.clone(), 42).unwrap();
        let rows = play.puppetmaster_catalogue();
        let adoption = rows.iter().find(|row| row.id == 1494).unwrap();
        assert_eq!(
            adoption.blocker.as_deref(),
            Some("Puppetmaster attachment mechanics already adopted")
        );
        assert!(adoption
            .details
            .iter()
            .any(|line| line.contains("Already adopted")));
        let mut snapshot = play.snapshot(42);
        assert!(snapshot.puppetmaster_triggers.adopt());
        play.restore(snapshot.clone(), 42).unwrap();
        let rows = play.puppetmaster_catalogue();
        let triggers = rows.iter().find(|row| row.id == 1495).unwrap();
        assert_eq!(
            triggers.blocker.as_deref(),
            Some("Triggered Puppetmaster attachment policy already adopted")
        );
        assert!(triggers.details.iter().any(|line| line.contains("RNG")));
        let feedback = rows.iter().find(|row| row.id == 1496).unwrap();
        assert_eq!(
            feedback.blocker.as_deref(),
            play.puppetmaster_feedback_blocker()
        );
        let mut snapshot = play.snapshot(42);
        assert!(snapshot.puppetmaster_feedback.adopt());
        play.restore(snapshot.clone(), 42).unwrap();
        let rows = play.puppetmaster_catalogue();
        let feedback = rows.iter().find(|row| row.id == 1496).unwrap();
        assert_eq!(
            feedback.blocker.as_deref(),
            Some("Puppetmaster decision and feedback policy already adopted")
        );
        assert!(feedback
            .details
            .iter()
            .any(|line| line.contains("Paid action none")));
        let circuits = rows.iter().find(|row| row.id == 1497).unwrap();
        assert_eq!(
            circuits.blocker.as_deref(),
            play.puppetmaster_circuits_blocker()
        );
        let mut snapshot = play.snapshot(42);
        assert!(snapshot.puppetmaster_circuits.adopt());
        play.restore(snapshot.clone(), 42).unwrap();
        let rows = play.puppetmaster_catalogue();
        let circuits = rows.iter().find(|row| row.id == 1497).unwrap();
        assert_eq!(
            circuits.blocker.as_deref(),
            Some("Puppetmaster timed attachment circuits already adopted")
        );
        assert!(circuits
            .details
            .iter()
            .any(|line| line.contains("MP left 0")));
        let damage = rows.iter().find(|row| row.id == 1498).unwrap();
        assert_eq!(
            damage.blocker.as_deref(),
            play.puppetmaster_damage_blocker()
        );
        let mut snapshot = play.snapshot(42);
        assert!(snapshot.puppetmaster_damage.adopt());
        play.restore(snapshot.clone(), 42).unwrap();
        let rows = play.puppetmaster_catalogue();
        let damage = rows.iter().find(|row| row.id == 1498).unwrap();
        assert_eq!(
            damage.blocker.as_deref(),
            Some("Puppetmaster adaptive damage policy already adopted")
        );
        assert!(damage
            .details
            .iter()
            .any(|line| line.contains("Steam none 0/3")));
    }
    #[test]
    fn puppetmaster_menu_command_ranges_are_disjoint_and_all_twelve_slots_remove() {
        let mut ids = std::collections::BTreeSet::new();
        for id in (1200..1216)
            .chain(1220..1309)
            .chain(1310..1381)
            .chain(1420..1432)
            .chain([1494, 1495, 1496, 1497, 1498, 1499])
        {
            assert!(ids.insert(id));
            assert!(menu_command(id).is_some(), "missing{id}");
            assert!(super::super::summoner::menu_command(id).is_none());
            assert!(super::super::dragoon::menu_command(id).is_none());
            assert!(super::super::beastmaster::menu_command(id).is_none());
        }
        for slot in 0..12 {
            assert_eq!(
                menu_command(1420 + slot),
                Some(Command::EquipPuppetmasterAttachment {
                    slot: slot as u8,
                    attachment: 0
                })
            );
        }
        assert_eq!(
            menu_command(1494),
            Some(Command::AdoptPuppetmasterMechanics)
        );
        assert_eq!(menu_command(1495), Some(Command::AdoptPuppetmasterTriggers));
        assert_eq!(menu_command(1496), Some(Command::AdoptPuppetmasterFeedback));
        assert_eq!(menu_command(1497), Some(Command::AdoptPuppetmasterCircuits));
        assert_eq!(menu_command(1498), Some(Command::AdoptPuppetmasterDamage));
        assert_eq!(menu_command(1499), Some(Command::AdoptPuppetmasterToolkit));
        for (id, action) in [
            (1500, world_core::puppetmaster_trial_witness::Action::Adopt),
            (
                1501,
                world_core::puppetmaster_trial_witness::Action::AcceptProof,
            ),
            (
                1502,
                world_core::puppetmaster_trial_witness::Action::ClaimProof,
            ),
        ] {
            let command = Command::PuppetmasterTrialSource(action);
            assert_eq!(menu_command(id), Some(command));
            let request = world_core::authority::Request {
                sequence: 1,
                command,
            };
            assert_eq!(
                world_core::authority::Request::decode(&request.encode().unwrap())
                    .unwrap()
                    .command,
                command
            );
        }

        for (id, action) in [
            (
                1503,
                world_core::puppetmaster_trial_travel::Action::AdoptRuntime,
            ),
            (1504, world_core::puppetmaster_trial_travel::Action::Invite),
            (1505, world_core::puppetmaster_trial_travel::Action::Enter),
            (1506, world_core::puppetmaster_trial_travel::Action::Exit),
            (1507, world_core::puppetmaster_trial_travel::Action::Report),
        ] {
            let command = Command::PuppetmasterTrialTravel(action);
            assert_eq!(menu_command(id), Some(command));
            let request = world_core::authority::Request {
                sequence: 1,
                command,
            };
            assert_eq!(
                world_core::authority::Request::decode(&request.encode().unwrap())
                    .unwrap()
                    .command,
                command
            );
        }
        for (id, action) in [
            (1510, world_core::puppetmaster_stringing::Action::Adopt),
            (1511, world_core::puppetmaster_stringing::Action::Commission),
            (1512, world_core::puppetmaster_stringing::Action::Report),
        ] {
            let command = Command::PuppetmasterStringing(action);
            assert_eq!(menu_command(id), Some(command));
            let request = world_core::authority::Request {
                sequence: 1,
                command,
            };
            let bytes = request.encode().unwrap();
            assert_eq!(bytes[9], 195);
            assert_eq!(bytes[20], action as u8);
            assert_eq!(
                world_core::authority::Request::decode(&bytes).unwrap(),
                request
            );
        }
        for id in [1199, 1216, 1219, 1309, 1381, 1419, 1432, 1508, 1509, 1513] {
            assert!(menu_command(id).is_none());
        }
        assert_eq!(
            menu_command(1515),
            Some(Command::AdoptPuppetmasterAuxiliary)
        );
        let request = world_core::authority::Request {
            sequence: 1,
            command: Command::AdoptPuppetmasterAuxiliary,
        };
        let bytes = request.encode().unwrap();
        assert_eq!(bytes[9], 196);
        assert!(bytes[20..].iter().all(|byte| *byte == 0));
        assert_eq!(
            world_core::authority::Request::decode(&bytes).unwrap(),
            request
        );
    }
}
