//! Explicit offline withdrawal policy, not a recovered native battle rule.
//! Intent does not end the attempt: the host commits this candidate with its
//! typed return. No timer rewrite, victory, refill, refund or codec extension.
use super::*;

impl State {
    pub fn holla_retreat_blocker(&self) -> Option<&'static str> {
        let spire = crate::promathia_zones::SPIRE_ZONES[0];
        if !self.cop_available
            || !self.cop_spires
            || self.area.as_ref().is_none_or(|a| {
                a.binding().scene != spire.scene || a.binding().area_ordinal != spire.area
            })
            || self.cop.completed() != crate::promathia_zones::MOTHERCRYSTALS
            || self.cop_battlefields.active_index() != Some(0)
            || self.cop_battlefields.won(0)
        {
            return Some("No active Holla attempt in this world");
        }
        if self.health.hp == 0 {
            return Some("Use the ordinary defeated return");
        }
        if self.player.motion.airborne() {
            return Some("Land before withdrawing");
        }
        if self.puppetmaster_instance.active()
            || self.stars.inside()
            || self.battle_group.active()
            || self.ambient.has_rounds()
        {
            return Some("Another encounter owns this session");
        }
        if self.conversation.is_open() || self.shop.is_some() || self.emote.is_some() {
            return Some("Close dialogue, shop or emote first");
        }
        // These channels have their own paid travel/ownership transactions.
        if self.item_use.busy()
            || self.kazham.busy()
            || self.projectile.aiming()
            || self.real_magic.spell_travel().is_some()
        {
            return Some("Finish or cancel the pending item, shot or travel action");
        }
        if self.player_action_blocked()
            || self.summoner.summon().is_some()
            || self.dragoon.super_jumping()
            || self.projectile_equipment_blocker().is_some()
            || self
                .bard_runtime
                .pending(crate::bard_music::Source::Player)
                .is_some()
            || self.paladin.reprisal_cast_ticks() > 0
            || self.dark_magic.cast().is_some()
            || self.medicine.locked(0)
            || crate::party::Member::ALL
                .into_iter()
                .any(|m| self.medicine.busy(m as u8))
        {
            return Some("Finish or cancel the current owned action before withdrawing");
        }
        None
    }
}
impl Authority {
    pub fn holla_retreat_notice(&mut self) {
        self.state.battle.push(
            self.state.clock.ticks(),
            crate::battle::Kind::HollaRetreated,
        );
    }
    /// Trusted staged departure only. The caller must prove its exact live
    /// host permit and publish this record only with a validated return.
    pub fn holla_retreat_checkpoint(&self) -> Result<Checkpoint, String> {
        if let Some(reason) = self.state.holla_retreat_blocker() {
            return Err(reason.into());
        }
        let mut staged = self.clone();
        if staged
            .state
            .cop_battlefields
            .resolve(crate::battlefield::Outcome::Lost)
            != Some(0)
        {
            return Err("Holla attempt changed before withdrawal".into());
        }
        cop_actions::stop_opponent_fight(&mut staged.state, 0);
        // Cancel even when no primary round exists (e.g. a spell before Engage).
        staged.state.auto_attack = None;
        staged.state.party_battle.cancel_actions();
        staged.state.magic.interrupt();
        staged.state.real_magic.interrupt();
        staged.state.summoner.cancel_summon();
        staged.state.dark_knight.clear_sealed_cast();
        staged.state.brace.cancel();
        staged.state.health.resting = None;
        let mut next = staged.pet_departure_checkpoint()?;
        retire_ambient_checkpoint(&mut next)?;
        next.practice = None;
        next.poison.reconcile(None);
        next.projectile.cancel();
        next.ranged_weapon_skill.clear();
        next.enmity.clear();
        next.weapon_skill_effects.clear();
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn holla_retreat_intent_is_canonical_and_keeps_scene_receipt_tag() {
        for resume in [false, true] {
            let r = Request {
                sequence: 17,
                command: Command::RequestHollaRetreat { epoch: 99, resume },
            };
            let mut b = r.encode().unwrap();
            assert_eq!(b[9], 254);
            assert_eq!(Request::decode(&b).unwrap(), r);
            b[28] = 2;
            assert!(Request::decode(&b).is_err());
            b = r.encode().unwrap();
            b[29] = 1;
            assert!(Request::decode(&b).is_err());
        }
        assert_eq!(
            Request {
                sequence: 0,
                command: Command::MissionSceneResult {
                    receipt: 1,
                    played: true
                }
            }
            .encode()
            .unwrap()[9],
            253
        );
    }
}
