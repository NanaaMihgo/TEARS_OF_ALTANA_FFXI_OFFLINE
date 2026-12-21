//! Ordinary host-owned Dragoon reward and merit actions.
use super::*;
use crate::{
    artifact_chains::{Live, Piece, Route},
    dragoon_gear,
    dragoon_rewards::Merit,
};

impl State {
    pub fn dragoon_merit_blocker(&self, row: Merit) -> Option<&'static str> {
        self.merit_station_blocker().or_else(|| {
            if self.career.main() != Some(crate::jobs::Job::Dragoon)
                || crate::melee_skills::career_level(self.career) < crate::merits::LEVEL
            {
                Some("Dragoon merits require an earned level75 main Dragoon")
            } else if self.dragoon_rewards.rank(row) >= 5
                || self.dragoon_rewards.spent_group(row.group()) >= 10
            {
                Some("Dragoon merit category is full")
            } else if self.merits.points() == 0 {
                Some("Not enough merit points")
            } else {
                None
            }
        })
    }
    pub fn dragoon_merit_respec_blocker(&self) -> Option<&'static str> {
        self.merit_station_blocker().or_else(|| {
            if self.career.main() != Some(crate::jobs::Job::Dragoon)
                || crate::melee_skills::career_level(self.career) < crate::merits::LEVEL
            {
                Some("Dragoon merits require an earned level75 main Dragoon")
            } else if self.dragoon_rewards.spent() == 0 {
                Some("No Dragoon merit allocation to refund")
            } else {
                None
            }
        })
    }
    pub fn dragoon_artifact_blocker(&self, piece: Piece) -> Option<&'static str> {
        self.dragoon_artifact_blocker_for_round(piece, self.practice)
    }
    pub(super) fn dragoon_artifact_blocker_for_round(
        &self,
        piece: Piece,
        round: Option<crate::practice::Round>,
    ) -> Option<&'static str> {
        dragoon_gear::blocker(self.career, self.inventory, self.dragoon_rewards, piece)
            .or_else(|| {
                (self.storage.count(dragoon_gear::step(piece).item) > 0)
                    .then_some("This Dragoon artifact is already stored")
            })
            .or_else(|| self.lifecycle_with_round(true, false, round))
            .or_else(|| {
                (self.moving
                    || self.magic.casting.is_some()
                    || self.real_magic.cast().is_some()
                    || self.dark_magic.cast().is_some()
                    || self.item_use.busy()
                    || self.projectile.busy())
                .then_some("Stop what you are doing first")
            })
            .or_else(|| {
                round
                    .is_some_and(|round| round.active())
                    .then_some("Finish the encounter first")
            })
            .or_else(|| {
                let Some(area) = self.area.as_deref() else {
                    return Some("Visit the Dragoon artifact location");
                };
                match self.dragoon_artifact_evidence_for_round(
                    area,
                    dragoon_gear::step(piece),
                    round,
                ) {
                    Ok(live) => dragoon_gear::live_blocker(dragoon_gear::step(piece), live),
                    Err(reason) => Some(reason),
                }
            })
    }
    pub fn dragoon_artifact_evidence<'a>(
        &self,
        area: &'a crate::area::Definition,
        step: &dragoon_gear::Step,
    ) -> Result<Live<'a>, &'static str> {
        self.dragoon_artifact_evidence_for_round(area, step, self.practice)
    }
    pub(super) fn dragoon_artifact_evidence_for_round<'a>(
        &self,
        area: &'a crate::area::Definition,
        step: &dragoon_gear::Step,
        round: Option<crate::practice::Round>,
    ) -> Result<Live<'a>, &'static str> {
        if area.binding().area_ordinal != step.area {
            return Err("This piece is not earned in this area");
        }
        if step.route == Route::Encounter {
            return Ok(Live::Encounter {
                area,
                round: round.ok_or("Win the authored Dragoon artifact encounter first")?,
            });
        }
        let actor = area
            .actor(step.actor)
            .ok_or("The Dragoon artifact location is absent")?;
        if actor.home.distance_squared(self.player.position) > Self::ARTIFACT_REACH.powi(2)
            || self
                .collision
                .segment_hit(actor.home + Vec3::Y, self.player.position + Vec3::Y)
                .is_some()
        {
            return Err("Approach the Dragoon artifact location");
        }
        Ok(if step.route == Route::Coffer {
            Live::Coffer {
                area,
                actor: actor.id,
            }
        } else {
            Live::Quest {
                area,
                actor: actor.id,
            }
        })
    }
}

/// Called by both ordinary interaction and the actual won-round reward path.
/// Publishing the candidate state keeps reward/item/key changes atomic.
pub(super) fn claim_dragoon_artifacts(
    state: &mut State,
    encounters_only: bool,
) -> Result<bool, String> {
    let round = state.practice;
    claim_dragoon_artifacts_for_round(state, encounters_only, round)
}
pub(super) fn claim_dragoon_artifacts_for_round(
    state: &mut State,
    encounters_only: bool,
    round: Option<crate::practice::Round>,
) -> Result<bool, String> {
    if state.career.main() != Some(crate::jobs::Job::Dragoon) {
        return Ok(false);
    }
    for piece in Piece::EVERY {
        if (!encounters_only || dragoon_gear::step(piece).route == Route::Encounter)
            && claim_one_for_round(state, piece, round)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}
fn claim_one(state: &mut State, piece: Piece) -> Result<bool, String> {
    let round = state.practice;
    claim_one_for_round(state, piece, round)
}
fn claim_one_for_round(
    state: &mut State,
    piece: Piece,
    round: Option<crate::practice::Round>,
) -> Result<bool, String> {
    if state
        .dragoon_artifact_blocker_for_round(piece, round)
        .is_some()
    {
        return Ok(false);
    }
    let Some(area) = state.area.clone() else {
        return Ok(false);
    };
    let row = dragoon_gear::step(piece);
    let Ok(live) = state.dragoon_artifact_evidence_for_round(&area, row, round) else {
        return Ok(false);
    };
    let mut next = state.clone();
    let earned = dragoon_gear::claim(
        next.career,
        &mut next.inventory,
        &mut next.dragoon_rewards,
        piece,
        live,
    )?;
    if let Some(item) = earned {
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::AreaEquipmentClaimed {
                giver: row.actor,
                item,
            },
        );
        *state = next;
        return Ok(true);
    }
    Ok(false)
}

impl Authority {
    pub(super) fn claim_dragoon_artifact(&mut self, piece: Piece) -> Result<bool, String> {
        if self.movement != Vec2::ZERO {
            return Ok(false);
        }
        claim_one(&mut self.state, piece)
    }

    pub(super) fn claim_live_dragoon_artifact(&mut self) -> Result<bool, String> {
        if self.movement != Vec2::ZERO {
            return Ok(false);
        }
        claim_dragoon_artifacts(&mut self.state, false)
    }
    pub(super) fn spend_dragoon_merit(&mut self, row: Merit) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.dragoon_merit_blocker(row).is_some() {
            return Ok(false);
        }
        let mut pool = self.state.merits;
        let mut rewards = self.state.dragoon_rewards;
        let accepted = rewards.spend(self.state.career, &mut pool, row)?;
        self.state.merits = pool;
        self.state.dragoon_rewards = rewards;
        Ok(accepted)
    }
    pub(super) fn respec_dragoon_merits(&mut self) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.dragoon_merit_respec_blocker().is_some() {
            return Ok(false);
        }
        let mut next = self.state.clone();
        let refunded = next.dragoon_rewards.respec(next.career, &mut next.merits)?;
        if refunded == 0 {
            return Ok(false);
        }
        dragoon_actions::reconcile_respec(&mut next)?;
        self.state = next;
        Ok(refunded > 0)
    }
}
impl State {
    pub fn dragoon_supply_blocker(&self, item: crate::inventory::Item) -> Option<&'static str> {
        let Some(supply) = dragoon_gear::supply(item) else {
            return Some("Unknown Dragoon supply");
        };
        if !crate::campaign::nation_play(self.career.campaign()) || self.career.main().is_none() {
            return Some("Dragoon supplies require a campaign character");
        }
        if !dragoon_gear::allowed_supply(self.career, item) {
            return Some("Angon requires level75 main Dragoon");
        }
        if !self.inventory.expanded() {
            return Some("Expand the campaign inventory before buying Angon");
        }

        if let Some(reason) = self.lifecycle_blocker(true) {
            return Some(reason);
        }
        if self.moving
            || self.practice.is_some_and(|r| r.active())
            || self.battle_group.active()
            || self.magic.casting.is_some()
            || self.real_magic.cast().is_some()
            || self.dark_magic.cast().is_some()
            || self.projectile.busy()
            || self.item_use.busy()
        {
            return Some("Stop what you are doing first");
        }
        if self.area.as_ref().is_none_or(|a| {
            a.binding().scene != crate::campaign::SOUTHERN_SAN_DORIA
                || a.binding().area_ordinal != dragoon_gear::SUPPLIER_AREA
                || a.actor(dragoon_gear::SUPPLIER).is_none_or(|a| {
                    a.role != crate::area::Role::Interactable || a.name != "Valeriano"
                })
        }) || !self.npcs.iter().any(|n| {
            n.id == dragoon_gear::SUPPLIER
                && n.position.distance_squared(self.player.position) <= 2.5 * 2.5
                && self
                    .collision
                    .segment_hit(n.position + Vec3::Y, self.player.position + Vec3::Y)
                    .is_none()
        }) {
            return Some("Speak with Valeriano in Southern San d'Oria");
        }
        if !self.wallet.enabled() || self.wallet.gil() < supply.price {
            return Some("Not enough gil for Angon");
        }
        let mut bag = self.inventory;
        if !bag.add(item, 1) {
            return Some("Make space in your bag or Angon stack");
        }
        None
    }
}
impl Authority {
    pub(super) fn buy_dragoon_supply(
        &mut self,
        item: crate::inventory::Item,
    ) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.dragoon_supply_blocker(item).is_some() {
            return Ok(false);
        }
        let supply = dragoon_gear::supply(item).expect("validated source-bound supply");
        let mut next = self.state.clone();
        if !next.wallet.debit(supply.price) || !next.inventory.add(item, 1) {
            return Ok(false);
        }
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent("Purchased one pet supply from Valeriano."),
        );
        self.state = next;
        Ok(true)
    }
}
impl State {
    pub fn dragoon_quested_polearm_blocker(&self) -> Option<&'static str> {
        self.merit_station_blocker().or_else(|| {
            if self.career.main() != Some(crate::jobs::Job::Dragoon)
                || crate::melee_skills::career_level(self.career) < 75
            {
                Some("Quested Polearm study requires an earned level75 main Dragoon")
            } else if !self.weapon_skills_available || !self.weapon_skills.enabled() {
                Some("Adopt weapon skills at your home job station first")
            } else if self.dragoon_rewards.quested_weapon_skill() {
                Some("Quested Polearm study is already complete")
            } else if self
                .tactical
                .skills
                .effective(self.career, crate::melee_skills::Skill::Polearm)
                < 240
            {
                Some("Earn Polearm skill240 before this study")
            } else if !self.wallet.enabled() || self.wallet.gil() < 12000 {
                Some("Quested Polearm study costs12000 gil")
            } else {
                None
            }
        })
    }
}
impl Authority {
    pub(super) fn learn_dragoon_quested_polearm(&mut self) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.dragoon_quested_polearm_blocker().is_some() {
            return Ok(false);
        }
        let mut next = self.state.clone();
        if !next.wallet.debit(12000)
            || !next.dragoon_rewards.learn_quested_weapon_skill(
                next.career,
                next.tactical
                    .skills
                    .effective(next.career, crate::melee_skills::Skill::Polearm),
            )?
        {
            return Ok(false);
        }
        // One paid station study satisfies both the job receipt and the shared
        // quested weapon-skill gate, including a receipt earned on another job.
        next.weapon_skill_unlocks
            .learn(crate::weapon_skills::Id::QuestedPolearm);
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent("Completed earned Dragoon Polearm study."),
        );
        self.state = next;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        area::{Actor, Binding, Definition},
        inventory::Item,
        jobs::Job,
    };
    fn send(h: &mut Authority, c: Command) -> bool {
        h.request(Request {
            sequence: h.next_sequence(),
            command: c,
        })
        .unwrap()
    }
    fn source(piece: Piece) -> Authority {
        let mut h = super::super::dragoon_tests::fixture();
        let row = dragoon_gear::step(piece);
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: crate::landscapes::VERIFIED
                        .iter()
                        .find(|l| l.area == row.area)
                        .unwrap()
                        .scene,
                    area_ordinal: row.area,
                    entity_slot: 21,
                    entity_source: 31,
                    area_source: 41,
                },
                vec![Actor {
                    id: row.actor,
                    source_row: 1,
                    name: row.source.clone(),
                    home: Vec3::new(0., 0., 2.),
                    radius: 0.3,
                    height: 1.8,
                    role: row.route.role(),
                }],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        h.state.collision = std::sync::Arc::new(CollisionWorld::new([
            [[-160., 0., -160.], [160., 0., 160.], [160., 0., -160.]],
            [[-160., 0., -160.], [-160., 0., 160.], [160., 0., 160.]],
        ]));
        h.state.player.position = Vec3::ZERO;
        h.state.practice = None;
        h.state.selected_target = None;
        h.state.auto_attack = None;
        h.state.battle_group = Default::default();
        h.state.enmity = Default::default();
        h.state.battle_magic = Default::default();
        h.state.skillchains = Default::default();
        h.state.party_battle.arrive();
        h.state.area_combat = crate::area_combat::Population::new(&area);
        h.state.area_motion =
            crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
        if h.state.steal.enabled() {
            h.state.steal_claims = crate::steal::Claims::new(&area);
        }
        h.state.npcs = if row.route.role() == crate::area::Role::Interactable {
            vec![crate::interaction::Npc {
                id: row.actor,
                name: row.source.clone(),
                position: Vec3::new(0., 0., 2.),
                pages: Vec::new(),
            }]
        } else {
            Vec::new()
        };
        h.state.area = Some(area);
        h
    }
    fn supplier() -> Authority {
        let mut h = source(Piece::Weapon);
        let old = h.state.area.clone().unwrap();
        let mut actors = old.actors().to_vec();
        actors.push(Actor {
            id: dragoon_gear::SUPPLIER,
            source_row: 128,
            name: "Valeriano".into(),
            home: Vec3::new(2., 0., 0.),
            radius: 0.3,
            height: 1.8,
            role: crate::area::Role::Interactable,
        });
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(old.binding(), actors, Vec3::ZERO).unwrap(),
        );
        h.state.npcs.push(crate::interaction::Npc {
            id: dragoon_gear::SUPPLIER,
            name: "Valeriano".into(),
            position: Vec3::new(2., 0., 0.),
            pages: Vec::new(),
        });
        h.state.area_combat = crate::area_combat::Population::new(&area);
        h.state.area_motion =
            crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
        h.state.area = Some(area);
        h.state.wallet = h.state.wallet.prepare();
        assert!(h.state.wallet.credit(100000));
        h
    }
    #[test]
    fn dragoon_actual_artifact_interaction_and_supplier_payment_refuse_wrong_source_and_duplicates()
    {
        let mut h = source(Piece::Weapon);
        assert_eq!(h.state.dragoon_artifact_blocker(Piece::Weapon), None);
        assert!(send(&mut h, Command::Interact));
        assert!(h.state.dragoon_rewards.claimed(Piece::Weapon));
        assert_eq!(h.state.inventory.count(Item::Peregrine), 1);
        let paid = h.checkpoint();
        assert!(!send(&mut h, Command::ClaimDragoonArtifact(Piece::Weapon)));
        assert_eq!(h.checkpoint(), paid);
        let mut h = supplier();
        let price = dragoon_gear::supply(Item::Angon).unwrap().price;
        for n in 1..=12 {
            let gil = h.state.wallet.gil();
            assert_eq!(h.state.dragoon_supply_blocker(Item::Angon), None);
            assert!(send(&mut h, Command::BuyDragoonSupply(Item::Angon)));
            assert_eq!(h.state.wallet.gil(), gil - price);
            assert_eq!(h.state.inventory.count(Item::Angon), n);
        }
        assert!(h.state.inventory.add(Item::Angon, 87));
        let paid = h.checkpoint();
        assert!(!send(&mut h, Command::BuyDragoonSupply(Item::Angon)));
        assert_eq!(h.checkpoint(), paid);
        let mut poor = supplier();
        poor.state.wallet = Default::default();
        let before = poor.checkpoint();
        assert!(!send(&mut poor, Command::BuyDragoonSupply(Item::Angon)));
        assert_eq!(poor.checkpoint(), before);
        let mut distant = supplier();
        distant.state.player.position = Vec3::new(20., 0., 0.);
        let before = distant.checkpoint();
        assert!(!send(&mut distant, Command::BuyDragoonSupply(Item::Angon)));
        assert_eq!(distant.checkpoint(), before);
        let mut wrong = source(Piece::Weapon);
        wrong.state.wallet = wrong.state.wallet.prepare();
        assert!(wrong.state.wallet.credit(1000));
        let before = wrong.checkpoint();
        assert!(!send(&mut wrong, Command::BuyDragoonSupply(Item::Angon)));
        assert_eq!(wrong.checkpoint(), before);
    }
    #[test]
    fn dragoon_quested_polearm_canonical_direct_and_generic_study_pay_once_and_continue() {
        use crate::{melee_skills::Skill, weapon_skills::Id};
        let mut h = source(Piece::Weapon);
        assert!(send(&mut h, Command::ClaimDragoonArtifact(Piece::Weapon)));
        assert_eq!(h.state.equipment_blocker(Some(Item::Peregrine)), None);
        assert!(send(
            &mut h,
            Command::EquipSlot {
                slot: crate::loadout::Slot::Main,
                item: Some(Item::Peregrine)
            }
        ));
        h.state.player.position = Vec3::from(crate::campaign::INITIAL_HOME);
        h.state.weapon_skills_available = true;
        h.state
            .tactical
            .skills
            .adopt_extension(h.state.career, true)
            .unwrap();
        for _ in 0..30000 {
            if h.state
                .tactical
                .skills
                .effective(h.state.career, Skill::Polearm)
                >= 240
            {
                break;
            }
            h.state
                .tactical
                .skills
                .train(h.state.career, Skill::Polearm, 75);
        }
        assert!(
            h.state
                .tactical
                .skills
                .effective(h.state.career, Skill::Polearm)
                >= 240
        );
        if !h.state.weapon_skills.enabled() {
            assert!(send(&mut h, Command::AdoptWeaponSkills));
        }
        h.state.wallet = h.state.wallet.prepare();
        assert!(h.state.wallet.credit(12000));
        assert_eq!(h.state.dragoon_quested_polearm_blocker(), None);
        let unstudied = h.checkpoint();
        assert!(send(&mut h, Command::LearnDragoonQuestedPolearm));
        assert_eq!(h.state.wallet.gil(), 0);
        assert!(h.state.dragoon_rewards.quested_weapon_skill());
        assert!(h.state.weapon_skill_unlocks.learned(Id::QuestedPolearm));
        assert_eq!(
            crate::weapon_skill_unlocks::unlock_blocker(
                h.state.weapon_skill_unlocks,
                Id::QuestedPolearm
            ),
            None
        );
        assert_eq!(
            crate::weapon_skills::eligibility(
                Id::QuestedPolearm,
                h.state.career,
                h.state.inventory,
                h.state.tactical.skills
            ),
            None
        );
        let mut paid = h.checkpoint();
        crate::melee_skills::project_studies(&mut paid);
        h.restore(paid.clone()).unwrap();
        assert_eq!(h.checkpoint(), paid);
        assert!(!send(&mut h, Command::LearnWeaponSkill(Id::QuestedPolearm)));
        assert!(!send(&mut h, Command::LearnDragoonQuestedPolearm));
        assert_eq!(h.checkpoint(), paid);
        h.restore(unstudied.clone()).unwrap();
        assert!(h.state.weapon_skill_unlocks.learn(Id::QuestedPolearm));
        assert!(send(&mut h, Command::LearnWeaponSkill(Id::QuestedPolearm)));
        assert_eq!(h.state.wallet.gil(), 0);
        assert!(h.state.dragoon_rewards.quested_weapon_skill());
    }
    #[test]
    fn dragoon_respec_refunds_actual_shared_merits_clears_deep_breathing_without_call_clock_refund()
    {
        let mut h = source(Piece::Weapon);
        h.state.player.position = Vec3::from(crate::campaign::INITIAL_HOME);
        assert_eq!(h.state.career.main(), Some(Job::Dragoon));
        assert_eq!(h.state.merits.earn(crate::merits::POINTS_PER_EXCESS * 2), 2);
        assert!(send(
            &mut h,
            Command::SpendDragoonMerit(Merit::DeepBreathing)
        ));
        assert!(send(&mut h, Command::SpendDragoonMerit(Merit::Empathy)));
        assert!(send(
            &mut h,
            Command::UseDragoonAbility(crate::dragoon::Ability::CallWyvern)
        ));
        super::super::dragoon_tests::step(&mut h, 2);
        assert!(send(
            &mut h,
            Command::UseDragoonAbility(crate::dragoon::Ability::DeepBreathing)
        ));
        assert!(h.state.dragoon.deep_breathing_remaining() > 0);
        let call = h.state.dragoon.recast(crate::dragoon::Ability::CallWyvern);
        let deep = h
            .state
            .dragoon
            .recast(crate::dragoon::Ability::DeepBreathing);
        let pet = h.state.pets.player();
        assert!(send(&mut h, Command::RespecDragoonMerits));
        assert_eq!(h.state.merits.points(), 2);
        assert_eq!(h.state.dragoon_rewards.spent(), 0);
        assert_eq!(h.state.dragoon.deep_breathing_remaining(), 0);
        assert_eq!(
            h.state.dragoon.recast(crate::dragoon::Ability::CallWyvern),
            call
        );
        assert_eq!(
            h.state
                .dragoon
                .recast(crate::dragoon::Ability::DeepBreathing),
            deep
        );
        assert_eq!(h.state.pets.player().hp(), pet.hp());
        assert_eq!(h.state.pets.player().generation(), pet.generation());
        let paid = h.checkpoint();
        assert!(!send(&mut h, Command::RespecDragoonMerits));
        assert_eq!(h.checkpoint(), paid);
    }
    #[test]
    fn dragoon_stored_artifact_and_obstructed_supplier_refuse_without_mutating_character() {
        let mut h = source(Piece::Weapon);
        assert!(h.state.inventory.add(Item::Peregrine, 1));
        assert!(h
            .state
            .storage
            .transfer(&mut h.state.inventory, Item::Peregrine, 1, 1, true));
        assert_eq!(
            h.state.dragoon_artifact_blocker(Piece::Weapon),
            Some("This Dragoon artifact is already stored")
        );
        let before = h.checkpoint();
        assert!(!send(&mut h, Command::ClaimDragoonArtifact(Piece::Weapon)));
        assert_eq!(h.checkpoint(), before);
        let mut h = supplier();
        h.state.collision = std::sync::Arc::new(CollisionWorld::new([
            [[1., -1., -5.], [1., 5., 5.], [1., 5., -5.]],
            [[1., -1., -5.], [1., -1., 5.], [1., 5., 5.]],
        ]));
        let before = h.checkpoint();
        assert!(!send(&mut h, Command::BuyDragoonSupply(Item::Angon)));
        assert_eq!(h.checkpoint(), before);
    }
}
