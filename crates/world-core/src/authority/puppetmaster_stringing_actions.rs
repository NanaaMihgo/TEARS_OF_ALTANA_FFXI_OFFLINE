//! Source-bound earned offline Stringing commission and inspection.
//! Native Nyzul/Zalsuhm acquisition remains a separate expansion chain.
use super::*;
use crate::{
    inventory::Item,
    jobs::Job,
    puppetmaster_stringing::{self as stringing, Action, Stage},
};

fn quiet_source(s: &State) -> Option<&'static str> {
    if s.stars.inside()
        || s.stars.in_trial()
        || s.career.solo_trial()
        || s.puppetmaster_trial.progress.inside()
        || s.puppetmaster_instance.active()
        || s.puppetmaster_trial_request.is_some()
        || s.castle_zvahl_challenge.phase() == crate::castle_zvahl_challenge::Phase::Active
    {
        return Some("Finish the current trial or checked journey first");
    }
    if s.pets.player().present() || s.pets.hostile().present() {
        return Some("Dismiss active pets before Stringing source business");
    }
    if s.battle_group.active() || s.auto_attack.is_some() || s.shop.is_some() {
        return Some("Finish the encounter or close supplies first");
    }
    if s.projectile.busy()
        || s.ranged_weapon_skill.pending().is_some()
        || s.ranger.channel().is_some()
        || s.summoner.summon().is_some()
        || s.summoner.payment().is_some()
        || s.puppetmaster.player.pending.is_some()
        || s.puppetmaster.hostile.pending.is_some()
        || s.puppetmaster_feedback.player.pending.is_some()
        || s.puppetmaster_feedback.hostile.pending.is_some()
        || s.puppetmaster_feedback.player.channel.is_some()
        || s.puppetmaster_feedback.hostile.channel.is_some()
        || s.puppetmaster_circuits.player.pending.is_some()
        || s.puppetmaster_circuits.hostile.pending.is_some()
        || s.puppetmaster_toolkit.player.pending.is_some()
        || s.puppetmaster_toolkit.hostile.pending.is_some()
        || s.puppetmaster_trial.boss.owner_pending().is_some()
        || s.puppetmaster_trial.boss.pet_pending().is_some()
        || s.practice.is_some_and(|r| r.player_swing.is_some())
        || crate::party::Member::ALL
            .into_iter()
            .any(|m| s.party_battle.casting_pose(m).is_some())
    {
        return Some("Finish all paid actions before Stringing source business");
    }
    s.lifecycle_blocker(true)
        .or_else(|| s.player_action_blocked().then_some("Cannot act now"))
        .or_else(|| s.puppetmaster_source_blocker(stringing::STATION_ACTOR))
}

impl State {
    pub fn puppetmaster_stringing_blocker(&self, action: Action) -> Option<&'static str> {
        if !self.puppetmaster_stringing_available {
            return Some("The complete Stringing commission content is unavailable");
        }
        if !crate::campaign::nation_play(self.career.campaign())
            || !self.puppetmaster_toolkit.adopted()
            || !self.puppetmaster_rewards.starter_earned()
        {
            return Some("Use your earned campaign starter and adopted Puppetmaster toolkit");
        }
        if let Some(reason) = quiet_source(self) {
            return Some(reason);
        }
        if stringing::validate_context(
            self.puppetmaster_stringing,
            self.career,
            self.inventory,
            self.puppetmaster_rewards,
            self.puppetmaster_trial,
            self.puppetmaster_toolkit,
        )
        .is_err()
            || stringing::validate_holdings(
                self.puppetmaster_stringing,
                self.inventory,
                self.storage,
            )
            .is_err()
        {
            return Some("Stringing history or Inferno Claws ownership is inconsistent");
        }
        if action == Action::Adopt {
            return self
                .puppetmaster_stringing
                .adopted()
                .then_some("Independent Stringing study already adopted");
        }
        if !self.puppetmaster_stringing.adopted() {
            return Some("Adopt independent Stringing study at Endracion first");
        }
        if self.career.main() != Some(Job::Puppetmaster)
            || crate::melee_skills::career_level(self.career) < stringing::MIN_LEVEL
            || !self.puppetmaster_rewards.three_artifact_quests_complete()
            || !self.puppetmaster_trial.progress.completed()
        {
            return Some(
                "Earn main PUP75, three artifact quests and the reported independent trial",
            );
        }
        if !self.inventory.expanded() || !self.career.equipment_enabled() {
            return Some("Adopt expanded campaign equipment first");
        }
        match action {
            Action::Adopt => unreachable!("adoption handled before commission prerequisites"),
            Action::Commission => {
                if self.inventory.count(Item::InfernoClaws) > 0
                    || self.storage.count(Item::InfernoClaws) > 0
                {
                    return Some("An Inferno Claws is already owned; no duplicate commission");
                }
                if self.puppetmaster_stringing.issue_serial() == u32::MAX {
                    return Some("Inferno Claws commission history is exhausted");
                }
                if !self.wallet.enabled() || self.wallet.gil() < stringing::COMMISSION_GIL {
                    return Some("Inferno Claws commission or recovery costs15000 gil");
                }
                let mut bag = self.inventory;
                (!bag.add(Item::InfernoClaws, 1))
                    .then_some("Make room for the commissioned Inferno Claws")
            }
            Action::Report => {
                if self.puppetmaster_stringing.permanent() {
                    return Some("Permanent Stringing Pummel is already learned");
                }
                if self.puppetmaster_stringing.stage() != Stage::Ready {
                    return Some("Earn250 actual Inferno Claws weapon-skill study points first");
                }
                if self.inventory.count(Item::InfernoClaws) != 1
                    || self.storage.count(Item::InfernoClaws) != 0
                {
                    return Some("Carry the single owned Inferno Claws for Endracion's inspection");
                }
                None
            }
        }
    }
}

impl Authority {
    pub(super) fn use_puppetmaster_stringing(&mut self, action: Action) -> Result<bool, String> {
        if self.movement != Vec2::ZERO
            || self.state.puppetmaster_stringing_blocker(action).is_some()
        {
            return Ok(false);
        }
        let mut next = self.state.clone();
        let message = match action {
            Action::Adopt => {
                if !next.puppetmaster_stringing.adopt() {
                    return Ok(false);
                }
                "Adopted independent Stringing study at Endracion; no weapon or points granted."
            }
            Action::Commission => {
                let recovery = next.puppetmaster_stringing.issued();
                if !next.wallet.debit(stringing::COMMISSION_GIL)
                    || !next.inventory.add(Item::InfernoClaws, 1)
                    || !next.puppetmaster_stringing.issue()?
                {
                    return Ok(false);
                }
                if recovery {
                    "Paid15000 gil to recover one Inferno Claws; unfinished study resets, learned permission remains."
                } else {
                    "Paid15000 gil for one Inferno Claws through Endracion's authored commission."
                }
            }
            Action::Report => {
                if !next.puppetmaster_stringing.report() {
                    return Ok(false);
                }
                "Endracion inspected the earned study: permanent Stringing Pummel learned; Inferno Claws retained."
            }
        };
        stringing::validate_context(
            next.puppetmaster_stringing,
            next.career,
            next.inventory,
            next.puppetmaster_rewards,
            next.puppetmaster_trial,
            next.puppetmaster_toolkit,
        )?;
        stringing::validate_holdings(next.puppetmaster_stringing, next.inventory, next.storage)?;
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(message),
        );
        self.state = next;
        Ok(true)
    }
}
