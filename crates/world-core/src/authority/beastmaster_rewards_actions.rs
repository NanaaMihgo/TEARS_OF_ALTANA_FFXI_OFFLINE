//! Ordinary host-owned Beastmaster reward and merit actions.
use super::*;
use crate::{
    artifact_chains::{Live, Piece, Route},
    beastmaster_gear,
    beastmaster_rewards::Merit,
};

impl State {
    pub fn beastmaster_merit_blocker(&self, row: Merit) -> Option<&'static str> {
        self.merit_station_blocker().or_else(|| {
            if self.career.main() != Some(crate::jobs::Job::Beastmaster)
                || crate::melee_skills::career_level(self.career) < crate::merits::LEVEL
            {
                Some("Beastmaster merits require an earned level75 main Beastmaster")
            } else if self.beastmaster_rewards.rank(row) >= 5
                || self.beastmaster_rewards.spent_group(row.group()) >= 10
            {
                Some("Beastmaster merit category is full")
            } else if self.merits.points() == 0 {
                Some("Not enough merit points")
            } else {
                None
            }
        })
    }
    pub fn beastmaster_merit_respec_blocker(&self) -> Option<&'static str> {
        self.merit_station_blocker().or_else(|| {
            if self.career.main() != Some(crate::jobs::Job::Beastmaster)
                || crate::melee_skills::career_level(self.career) < crate::merits::LEVEL
            {
                Some("Beastmaster merits require an earned level75 main Beastmaster")
            } else if self.beastmaster_rewards.spent() == 0 {
                Some("No Beastmaster merit allocation to refund")
            } else {
                None
            }
        })
    }
    pub fn beastmaster_artifact_blocker(&self, piece: Piece) -> Option<&'static str> {
        self.beastmaster_artifact_blocker_for_round(piece, self.practice)
    }
    pub(super) fn beastmaster_artifact_blocker_for_round(
        &self,
        piece: Piece,
        round: Option<crate::practice::Round>,
    ) -> Option<&'static str> {
        beastmaster_gear::blocker(self.career, self.inventory, self.beastmaster_rewards, piece)
            .or_else(|| {
                (self.storage.count(beastmaster_gear::step(piece).item) > 0)
                    .then_some("This Beastmaster artifact is already stored")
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
                    return Some("Visit the authored Beastmaster artifact source");
                };
                match self.beastmaster_artifact_evidence_for_round(
                    area,
                    beastmaster_gear::step(piece),
                    round,
                ) {
                    Ok(live) => beastmaster_gear::live_blocker(beastmaster_gear::step(piece), live),
                    Err(reason) => Some(reason),
                }
            })
    }
    pub fn beastmaster_artifact_evidence<'a>(
        &self,
        area: &'a crate::area::Definition,
        step: &beastmaster_gear::Step,
    ) -> Result<Live<'a>, &'static str> {
        self.beastmaster_artifact_evidence_for_round(area, step, self.practice)
    }
    pub(super) fn beastmaster_artifact_evidence_for_round<'a>(
        &self,
        area: &'a crate::area::Definition,
        step: &beastmaster_gear::Step,
        round: Option<crate::practice::Round>,
    ) -> Result<Live<'a>, &'static str> {
        if area.binding().area_ordinal != step.area {
            return Err("This piece is not earned in this area");
        }
        if step.route == Route::Encounter {
            return Ok(Live::Encounter {
                area,
                round: round.ok_or("Win the authored Beastmaster artifact encounter first")?,
            });
        }
        let actor = area
            .actor(step.actor)
            .ok_or("The authored Beastmaster artifact source is absent")?;
        if actor.home.distance_squared(self.player.position) > Self::ARTIFACT_REACH.powi(2)
            || self
                .collision
                .segment_hit(actor.home + Vec3::Y, self.player.position + Vec3::Y)
                .is_some()
        {
            return Err("Approach the authored Beastmaster artifact source");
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
pub(super) fn claim_beastmaster_artifacts(
    state: &mut State,
    encounters_only: bool,
) -> Result<bool, String> {
    let round = state.practice;
    claim_beastmaster_artifacts_for_round(state, encounters_only, round)
}
pub(super) fn claim_beastmaster_artifacts_for_round(
    state: &mut State,
    encounters_only: bool,
    round: Option<crate::practice::Round>,
) -> Result<bool, String> {
    if state.career.main() != Some(crate::jobs::Job::Beastmaster) {
        return Ok(false);
    }
    for piece in Piece::EVERY {
        if (!encounters_only || beastmaster_gear::step(piece).route == Route::Encounter)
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
        .beastmaster_artifact_blocker_for_round(piece, round)
        .is_some()
    {
        return Ok(false);
    }
    let Some(area) = state.area.clone() else {
        return Ok(false);
    };
    let row = beastmaster_gear::step(piece);
    let Ok(live) = state.beastmaster_artifact_evidence_for_round(&area, row, round) else {
        return Ok(false);
    };
    let mut next = state.clone();
    let earned = beastmaster_gear::claim(
        next.career,
        &mut next.inventory,
        &mut next.beastmaster_rewards,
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
    pub(super) fn claim_beastmaster_artifact(&mut self, piece: Piece) -> Result<bool, String> {
        if self.movement != Vec2::ZERO {
            return Ok(false);
        }
        claim_one(&mut self.state, piece)
    }

    pub(super) fn claim_live_beastmaster_artifact(&mut self) -> Result<bool, String> {
        if self.movement != Vec2::ZERO {
            return Ok(false);
        }
        claim_beastmaster_artifacts(&mut self.state, false)
    }
    pub(super) fn spend_beastmaster_merit(&mut self, row: Merit) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.beastmaster_merit_blocker(row).is_some() {
            return Ok(false);
        }
        let mut pool = self.state.merits;
        let mut rewards = self.state.beastmaster_rewards;
        let accepted = rewards.spend(self.state.career, &mut pool, row)?;
        self.state.merits = pool;
        self.state.beastmaster_rewards = rewards;
        Ok(accepted)
    }
    pub(super) fn respec_beastmaster_merits(&mut self) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.beastmaster_merit_respec_blocker().is_some() {
            return Ok(false);
        }
        let mut next = self.state.clone();
        let refunded = next
            .beastmaster_rewards
            .respec(next.career, &mut next.merits)?;
        if refunded == 0 {
            return Ok(false);
        }
        if next.pets.player().kind() == Some(crate::pets::Kind::Jug) {
            pet_actions::release_player(&mut next)?;
        }
        next.pets.player_mut().cancel_action();
        next.beastmaster.clear_payment();
        next.beastmaster.reconcile(
            next.career,
            next.health.hp > 0,
            next.beastmaster_rewards.merits(),
            next.pets.player(),
        );
        self.state = next;
        Ok(refunded > 0)
    }
}
impl State {
    pub fn beastmaster_supply_blocker(&self, item: crate::inventory::Item) -> Option<&'static str> {
        let Some(supply) = beastmaster_gear::supply(item) else {
            return Some("Unknown pet supply");
        };
        if !crate::campaign::nation_play(self.career.campaign()) || self.career.main().is_none() {
            return Some("Pet supplies require an ordinary campaign career");
        }
        if !self.inventory.expanded() {
            return Some("Expand the campaign inventory before buying pet supplies");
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
                || a.binding().area_ordinal != beastmaster_gear::SUPPLIER_AREA
                || a.actor(beastmaster_gear::SUPPLIER).is_none_or(|a| {
                    a.role != crate::area::Role::Interactable || a.name != "Valeriano"
                })
        }) || !self.npcs.iter().any(|n| {
            n.id == beastmaster_gear::SUPPLIER
                && n.position.distance_squared(self.player.position) <= 2.5 * 2.5
                && self
                    .collision
                    .segment_hit(n.position + Vec3::Y, self.player.position + Vec3::Y)
                    .is_none()
        }) {
            return Some("Speak with Valeriano in Southern San d'Oria");
        }
        if !self.wallet.enabled() || self.wallet.gil() < supply.price {
            return Some("Not enough gil for this pet supply");
        }
        let mut bag = self.inventory;
        if !bag.add(item, 1) {
            return Some("Make space in your bag or pet supply stack");
        }
        None
    }
}
impl Authority {
    pub(super) fn buy_beastmaster_supply(
        &mut self,
        item: crate::inventory::Item,
    ) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.beastmaster_supply_blocker(item).is_some() {
            return Ok(false);
        }
        let supply = beastmaster_gear::supply(item).expect("validated source-bound supply");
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
    pub fn beastmaster_quested_axe_blocker(&self) -> Option<&'static str> {
        self.merit_station_blocker().or_else(|| {
            if self.career.main() != Some(crate::jobs::Job::Beastmaster)
                || crate::melee_skills::career_level(self.career) < 75
            {
                Some("Quested Axe study requires an earned level75 main Beastmaster")
            } else if !self.weapon_skills_available || !self.weapon_skills.enabled() {
                Some("Adopt weapon skills at your home job station first")
            } else if self.beastmaster_rewards.quested_weapon_skill() {
                Some("Quested Axe study is already complete")
            } else if self
                .tactical
                .skills
                .effective(self.career, crate::melee_skills::Skill::Axe)
                < 250
            {
                Some("Earn Axe skill250 before this study")
            } else if !self.wallet.enabled() || self.wallet.gil() < 12000 {
                Some("Quested Axe study costs12000 gil")
            } else {
                None
            }
        })
    }
}
impl Authority {
    pub(super) fn learn_beastmaster_quested_axe(&mut self) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.beastmaster_quested_axe_blocker().is_some() {
            return Ok(false);
        }
        let mut next = self.state.clone();
        if !next.wallet.debit(12000)
            || !next.beastmaster_rewards.learn_quested_weapon_skill(
                next.career,
                next.tactical
                    .skills
                    .effective(next.career, crate::melee_skills::Skill::Axe),
            )?
        {
            return Ok(false);
        }
        // One paid station study satisfies both the job receipt and the shared
        // quested weapon-skill gate, including a receipt earned on another job.
        next.weapon_skill_unlocks
            .learn(crate::weapon_skills::Id::QuestedAxe);
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent("Completed earned Beastmaster Axe study."),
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
        campaign::Campaign,
        inventory::{Item, Stack},
        jobs::{Career, Job},
        journey::Journey,
    };
    fn host(piece: Piece, level: u8) -> Authority {
        let row = beastmaster_gear::step(piece);
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|entry| entry.area == row.area)
            .unwrap()
            .scene;
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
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
        let mut h = Authority::new_area(
            CollisionWorld::new([
                [[-160., 0., -160.], [160., 0., 160.], [160., 0., -160.]],
                [[-160., 0., -160.], [-160., 0., 160.], [160., 0., 160.]],
            ]),
            Vec2::ZERO,
            scene,
            area,
        )
        .unwrap();
        let mut career =
            Career::start_campaign_encounters(Job::Beastmaster, Campaign::SanDoria).unwrap();
        career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(15)
                    .unwrap(),
                crate::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        for unlock in [
            Career::unlock_first_limit_break,
            Career::unlock_mountains,
            Career::unlock_crests,
            Career::unlock_clouds,
            Career::unlock_stars,
        ] {
            unlock(&mut career).unwrap();
        }
        career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(level)
                    .unwrap()
                    .saturating_sub(career.xp_of(Job::Beastmaster)),
                crate::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        h.state.career = career;
        h.state.health.hp = crate::resources::caps(career).hp;
        h.state
            .inventory
            .enable_loadout(career, Journey::Available)
            .unwrap();
        h
    }
    fn send(h: &mut Authority, command: Command) -> bool {
        h.request(Request {
            sequence: h.next_sequence(),
            command,
        })
        .unwrap()
    }

    #[test]
    fn paid_axe_study_learns_shared_receipt_and_continues_without_a_second_fee() {
        use crate::{melee_skills::Skill, weapon_skills::Id};
        // Retain the actual earned physical/Stars predecessors of the native
        // BST fixture, and place its peaceful checkpoint at the real station.
        let mut h = super::super::beastmaster_tests::fixture();
        let home = host(Piece::Weapon, 75);
        h.state.area = home.state.area.clone();
        h.state.collision = home.state.collision.clone();
        h.state.player.position = Vec3::from(crate::campaign::INITIAL_HOME);
        h.state.practice = None;
        h.state.selected_target = None;
        h.state.auto_attack = None;
        h.state.battle_group = Default::default();
        h.state.enmity = Default::default();
        h.state.battle_magic = Default::default();
        h.state.skillchains = Default::default();
        h.state.party_battle.arrive();
        let area = h.state.area.as_ref().unwrap();
        h.state.area_combat = crate::area_combat::Population::new(area);
        h.state.area_motion =
            crate::area_motion::Motion::from_population(area, &h.state.area_combat, None);
        if h.state.steal.enabled() {
            h.state.steal_claims = crate::steal::Claims::new(area);
        }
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
                .effective(h.state.career, Skill::Axe)
                >= 250
            {
                break;
            }
            h.state
                .tactical
                .skills
                .train(h.state.career, Skill::Axe, 75);
        }
        assert!(
            h.state
                .tactical
                .skills
                .effective(h.state.career, Skill::Axe)
                >= 250
        );
        if !h.state.weapon_skills.enabled() {
            assert!(send(&mut h, Command::AdoptWeaponSkills));
        }
        // Earn the native job axe at its actual source; the unrelated terminal
        // Wave B catalog is not part of this station-study fixture.
        h.state.player.position = Vec3::ZERO;
        assert_eq!(h.state.beastmaster_artifact_blocker(Piece::Weapon), None);
        assert!(send(
            &mut h,
            Command::ClaimBeastmasterArtifact(Piece::Weapon)
        ));
        assert_eq!(h.state.equipment_blocker(Some(Item::BarbaroiAxe)), None);
        assert!(send(
            &mut h,
            Command::EquipSlot {
                slot: crate::loadout::Slot::Main,
                item: Some(Item::BarbaroiAxe),
            }
        ));
        h.state.player.position = Vec3::from(crate::campaign::INITIAL_HOME);
        h.state.wallet = h.state.wallet.prepare();
        assert!(h.state.wallet.credit(12000));
        assert_eq!(h.state.beastmaster_quested_axe_blocker(), None);
        assert!(crate::weapon_skill_unlocks::unlock_blocker(
            h.state.weapon_skill_unlocks,
            Id::QuestedAxe
        )
        .is_some());
        let unstudied = h.checkpoint();
        assert!(send(&mut h, Command::LearnBeastmasterQuestedAxe));
        assert!(h.state.beastmaster_rewards.quested_weapon_skill());
        assert!(h.state.weapon_skill_unlocks.learned(Id::QuestedAxe));
        assert_eq!(h.state.wallet.gil(), 0);
        assert_eq!(
            crate::weapon_skill_unlocks::unlock_blocker(
                h.state.weapon_skill_unlocks,
                Id::QuestedAxe
            ),
            None
        );
        assert_eq!(
            crate::weapon_skills::eligibility(
                Id::QuestedAxe,
                h.state.career,
                h.state.inventory,
                h.state.tactical.skills
            ),
            None
        );
        let mut paid = h.checkpoint();
        crate::melee_skills::project_studies(&mut paid);
        h.restore(paid.clone()).unwrap();
        assert_eq!(
            h.checkpoint(),
            paid,
            "Continue keeps both actual receipts and paid gil"
        );
        assert!(!send(&mut h, Command::LearnBeastmasterQuestedAxe));
        assert!(!send(&mut h, Command::LearnWeaponSkill(Id::QuestedAxe)));
        assert_eq!(h.checkpoint(), paid, "neither station route charges twice");
        h.restore(unstudied.clone()).unwrap();
        assert!(h.state.weapon_skill_unlocks.learn(Id::QuestedAxe));
        assert!(
            send(&mut h, Command::LearnWeaponSkill(Id::QuestedAxe)),
            "a generic receipt from another job still permits the one BST study"
        );
        assert!(h.state.beastmaster_rewards.quested_weapon_skill());
        assert_eq!(h.state.wallet.gil(), 0);
        assert_eq!(h.state.weapon_skill_unlocks, paid.weapon_skill_unlocks);
        let prior_receipt_paid = h.checkpoint();
        assert!(!send(&mut h, Command::LearnBeastmasterQuestedAxe));
        assert_eq!(h.checkpoint(), prior_receipt_paid);
    }

    #[test]
    fn actual_artifact_interaction_and_typed_claim_keep_source_role_range_and_once_only_checks() {
        let mut h = host(Piece::Weapon, 60);
        assert!(send(&mut h, Command::Interact));
        assert!(h.state.beastmaster_rewards.claimed(Piece::Weapon));
        assert_eq!(h.state.inventory.count(Item::BarbaroiAxe), 1);
        let paid = h.checkpoint();
        assert!(!send(
            &mut h,
            Command::ClaimBeastmasterArtifact(Piece::Weapon)
        ));
        assert_eq!(h.checkpoint(), paid);
        assert!(!send(
            &mut h,
            Command::ClaimBeastmasterArtifact(Piece::Head)
        ));
        assert_eq!(h.checkpoint(), paid);
        let mut distant = host(Piece::Weapon, 60);
        distant.state.player.position = Vec3::new(20., 0., 0.);
        let before = distant.checkpoint();
        assert!(!send(
            &mut distant,
            Command::ClaimBeastmasterArtifact(Piece::Weapon)
        ));
        assert_eq!(distant.checkpoint(), before);
    }
    #[test]
    fn actual_coffer_requires_key_and_keeps_failure_atomic_before_paying_one() {
        let mut h = host(Piece::Head, 60);
        assert!(h.state.beastmaster_rewards.claim(Piece::Weapon));
        let before = h.checkpoint();
        assert!(!send(
            &mut h,
            Command::ClaimBeastmasterArtifact(Piece::Head)
        ));
        assert_eq!(h.checkpoint(), before);
        assert!(h.state.inventory.add(Item::PalboroughChestKey, 1));
        assert!(send(&mut h, Command::Interact));
        assert_eq!(h.state.inventory.count(Item::PalboroughChestKey), 0);
        assert_eq!(h.state.inventory.count(Item::BeastHelm), 1);
        let paid = h.checkpoint();
        assert!(!send(
            &mut h,
            Command::ClaimBeastmasterArtifact(Piece::Head)
        ));
        assert_eq!(h.checkpoint(), paid);
    }
    fn supplier() -> Authority {
        let mut h = host(Piece::Weapon, 75);
        let old = h.state.area.clone().unwrap();
        let mut actors = old.actors().to_vec();
        actors.push(Actor {
            id: beastmaster_gear::SUPPLIER,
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
            id: beastmaster_gear::SUPPLIER,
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
    fn supply_purchase_stacks_and_refuses_unknown_no_money_full_stack_and_absent_source_atomically()
    {
        let mut h = supplier();
        let price = beastmaster_gear::supply(Item::FishOilBroth).unwrap().price;
        for n in 1..=12 {
            let gil = h.state.wallet.gil();
            assert!(send(
                &mut h,
                Command::BuyBeastmasterSupply(Item::FishOilBroth)
            ));
            assert_eq!(h.state.wallet.gil(), gil - price);
            assert_eq!(h.state.inventory.count(Item::FishOilBroth), n);
        }
        assert!(h.state.inventory.add(Item::FishOilBroth, 87));
        let paid = h.checkpoint();
        assert!(!send(
            &mut h,
            Command::BuyBeastmasterSupply(Item::FishOilBroth)
        ));
        assert_eq!(h.checkpoint(), paid);
        assert!(!send(
            &mut h,
            Command::BuyBeastmasterSupply(Item::TrainingSalve)
        ));
        assert_eq!(h.checkpoint(), paid);
        let mut poor = supplier();
        poor.state.wallet = Default::default();
        let before = poor.checkpoint();
        assert!(!send(
            &mut poor,
            Command::BuyBeastmasterSupply(Item::CarrotBroth)
        ));
        assert_eq!(poor.checkpoint(), before);
        let mut absent = host(Piece::Weapon, 75);
        absent.state.wallet = absent.state.wallet.prepare();
        assert!(absent.state.wallet.credit(100000));
        let before = absent.checkpoint();
        assert!(!send(
            &mut absent,
            Command::BuyBeastmasterSupply(Item::CarrotBroth)
        ));
        assert_eq!(absent.checkpoint(), before);
        let mut full = supplier();
        let owned: Vec<_> = (4668..=4689)
            .chain(4694..=4700)
            .chain(std::iter::once(4704))
            .map(|id| Item::decode(id).unwrap())
            .collect();
        assert_eq!(owned.len(), crate::inventory::CAPACITY);
        for (stack, item) in full.state.inventory.stacks.iter_mut().zip(owned) {
            *stack = Stack {
                item: Some(item),
                count: 1,
            };
        }
        full.state.inventory.validate(Journey::Available).unwrap();
        let before = full.checkpoint();
        assert!(!send(
            &mut full,
            Command::BuyBeastmasterSupply(Item::CarrotBroth)
        ));
        assert_eq!(full.checkpoint(), before);
    }
    #[test]
    fn both_merit_groups_spend_shared_earned_points_at_station_and_respec_preserves_af_paid_clocks()
    {
        let mut h = host(Piece::Weapon, 75);
        assert!(send(
            &mut h,
            Command::ClaimBeastmasterArtifact(Piece::Weapon)
        ));
        h.state.player.position = crate::campaign::INITIAL_HOME.into();
        assert_eq!(
            h.state.merits.earn(20 * crate::merits::POINTS_PER_EXCESS),
            20
        );
        // A retained paid Call Beast clock after retirement; acquisition and
        // actual last-dose payment are exercised by the native UI integration.
        assert!(h
            .state
            .beastmaster
            .begin(
                h.state.career,
                crate::beastmaster::Ability::CallBeast,
                crate::beastmaster::UseContext {
                    ready: true,
                    scene: h.state.area.as_ref().unwrap().binding().scene,
                    jug: Some(crate::beastmaster::JugId::FishOilBroth),
                    ..Default::default()
                },
                Default::default()
            )
            .is_some());
        assert!(
            h.state
                .beastmaster
                .recast(crate::beastmaster::Ability::CallBeast)
                > 0
        );
        let old = h.state.beastmaster;
        let pets = h.state.pets;
        for _ in 0..5 {
            assert!(send(
                &mut h,
                Command::SpendBeastmasterMerit(Merit::RewardRecast)
            ));
        }
        for _ in 0..5 {
            assert!(send(
                &mut h,
                Command::SpendBeastmasterMerit(Merit::CallBeastRecast)
            ));
        }
        assert!(send(
            &mut h,
            Command::SpendBeastmasterMerit(Merit::FeralHowl)
        ));
        assert_eq!(h.state.beastmaster_rewards.spent_group(1), 10);
        assert_eq!(h.state.beastmaster_rewards.spent_group(2), 1);
        assert_eq!(h.state.merits.points(), 9);
        for _ in 0..5 {
            assert!(send(
                &mut h,
                Command::SpendBeastmasterMerit(Merit::BeastAffinity)
            ));
        }
        let area = h.state.area.clone().unwrap();
        assert!(h
            .state
            .pets
            .player_mut()
            .admit(
                crate::pets::Admission::called(
                    crate::pets::Owner::Player,
                    crate::beastmaster::JugId::CarrotBroth.definition().profile,
                    45,
                    area.binding().scene,
                    area.identity()
                )
                .unwrap()
            )
            .unwrap());
        assert!(h.state.pets.player_mut().place(
            area.binding().scene,
            area.identity(),
            h.state.player.position + Vec3::X,
            0.
        ));
        assert!(h
            .state
            .beastmaster
            .bind_pet(
                h.state.pets.player(),
                Some(crate::beastmaster::JugId::CarrotBroth)
            )
            .unwrap());
        let generation = h.state.pets.player().generation();
        let before = h.checkpoint();
        assert!(!send(
            &mut h,
            Command::SpendBeastmasterMerit(Merit::KillerEffects)
        ));
        assert_eq!(h.checkpoint(), before);
        assert!(send(&mut h, Command::RespecBeastmasterMerits));
        assert_eq!(h.state.merits.points(), 20);
        assert!(h.state.beastmaster_rewards.claimed(Piece::Weapon));
        assert_eq!(h.state.inventory.count(Item::BarbaroiAxe), 1);
        for ability in crate::beastmaster::Ability::EVERY {
            assert_eq!(h.state.beastmaster.recast(ability), old.recast(ability));
        }
        assert!(!h.state.pets.player().present());
        assert_eq!(h.state.pets.player().generation(), generation);
        assert_eq!(h.state.pets.hostile(), pets.hostile());
    }
}
