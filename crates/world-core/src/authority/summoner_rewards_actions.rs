//! Ordinary host-owned Summoner reward and merit actions.
use super::*;
use crate::{
    artifact_chains::{Live, Piece, Route},
    practice::Opponent,
    summoner_gear,
    summoner_rewards::Merit,
};

impl State {
    pub fn summoner_merit_blocker(&self, row: Merit) -> Option<&'static str> {
        self.summoner_reward_busy()
            .or_else(|| self.merit_station_blocker())
            .or_else(|| {
                if self.career.main() != Some(crate::jobs::Job::Summoner)
                    || crate::melee_skills::career_level(self.career) < crate::merits::LEVEL
                {
                    Some("Summoner merits require an earned level75 main Summoner")
                } else if self.summoner_rewards.rank(row) >= 5
                    || self.summoner_rewards.spent_group(row.group()) >= 10
                {
                    Some("Summoner merit category is full")
                } else if self.merits.points() == 0 {
                    Some("Not enough merit points")
                } else {
                    None
                }
            })
    }
    pub fn summoner_merit_respec_blocker(&self) -> Option<&'static str> {
        self.summoner_reward_busy()
            .or_else(|| self.merit_station_blocker())
            .or_else(|| {
                if self.career.main() != Some(crate::jobs::Job::Summoner)
                    || crate::melee_skills::career_level(self.career) < crate::merits::LEVEL
                {
                    Some("Summoner merits require an earned level75 main Summoner")
                } else if self.summoner_rewards.spent() == 0 {
                    Some("No Summoner merit allocation to refund")
                } else {
                    None
                }
            })
    }
    pub fn summoner_artifact_blocker(&self, piece: Piece) -> Option<&'static str> {
        self.summoner_artifact_blocker_for_round(piece, self.practice)
    }
    pub(super) fn summoner_artifact_blocker_for_round(
        &self,
        piece: Piece,
        round: Option<crate::practice::Round>,
    ) -> Option<&'static str> {
        summoner_gear::blocker(self.career, self.inventory, self.summoner_rewards, piece)
            .or_else(|| self.summoner_reward_busy())
            .or_else(|| {
                (self.storage.count(summoner_gear::step(piece).item) > 0)
                    .then_some("This Summoner artifact is already stored")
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
                    return Some("Visit the Summoner artifact location");
                };
                match self.summoner_artifact_evidence_for_round(
                    area,
                    summoner_gear::step(piece),
                    round,
                ) {
                    Ok(live) => summoner_gear::live_blocker(summoner_gear::step(piece), live),
                    Err(reason) => Some(reason),
                }
            })
    }
    pub fn summoner_artifact_evidence<'a>(
        &self,
        area: &'a crate::area::Definition,
        step: &summoner_gear::Step,
    ) -> Result<Live<'a>, &'static str> {
        self.summoner_artifact_evidence_for_round(area, step, self.practice)
    }
    pub(super) fn summoner_artifact_evidence_for_round<'a>(
        &self,
        area: &'a crate::area::Definition,
        step: &summoner_gear::Step,
        round: Option<crate::practice::Round>,
    ) -> Result<Live<'a>, &'static str> {
        if area.binding().area_ordinal != step.area {
            return Err("This piece is not earned in this area");
        }
        if step.route == Route::Encounter {
            return Ok(Live::Encounter {
                area,
                round: round.ok_or("Win the authored Summoner artifact encounter first")?,
            });
        }
        let actor = area
            .actor(step.actor)
            .ok_or("The Summoner artifact location is absent")?;
        if actor.home.distance_squared(self.player.position) > Self::ARTIFACT_REACH.powi(2)
            || self
                .collision
                .segment_hit(actor.home + Vec3::Y, self.player.position + Vec3::Y)
                .is_some()
        {
            return Err("Approach the Summoner artifact location");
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
pub(super) fn claim_summoner_artifacts(
    state: &mut State,
    encounters_only: bool,
) -> Result<bool, String> {
    let round = state.practice;
    claim_summoner_artifacts_for_round(state, encounters_only, round)
}
pub(super) fn claim_summoner_artifacts_for_round(
    state: &mut State,
    encounters_only: bool,
    round: Option<crate::practice::Round>,
) -> Result<bool, String> {
    if state.career.main() != Some(crate::jobs::Job::Summoner) {
        return Ok(false);
    }
    for piece in Piece::EVERY {
        if (!encounters_only || summoner_gear::step(piece).route == Route::Encounter)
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
        .summoner_artifact_blocker_for_round(piece, round)
        .is_some()
    {
        return Ok(false);
    }
    let Some(area) = state.area.clone() else {
        return Ok(false);
    };
    let row = summoner_gear::step(piece);
    let Ok(live) = state.summoner_artifact_evidence_for_round(&area, row, round) else {
        return Ok(false);
    };
    let mut next = state.clone();
    let earned = summoner_gear::claim(
        next.career,
        &mut next.inventory,
        &mut next.summoner_rewards,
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
    pub(super) fn claim_summoner_artifact(&mut self, piece: Piece) -> Result<bool, String> {
        if self.movement != Vec2::ZERO {
            return Ok(false);
        }
        claim_one(&mut self.state, piece)
    }

    pub(super) fn claim_live_summoner_artifact(&mut self) -> Result<bool, String> {
        if self.movement != Vec2::ZERO {
            return Ok(false);
        }
        claim_summoner_artifacts(&mut self.state, false)
    }
    pub(super) fn spend_summoner_merit(&mut self, row: Merit) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.summoner_merit_blocker(row).is_some() {
            return Ok(false);
        }
        let mut pool = self.state.merits;
        let mut rewards = self.state.summoner_rewards;
        let accepted = rewards.spend(self.state.career, &mut pool, row)?;
        self.state.merits = pool;
        self.state.summoner_rewards = rewards;
        Ok(accepted)
    }
    pub(super) fn respec_summoner_merits(&mut self) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.summoner_merit_respec_blocker().is_some() {
            return Ok(false);
        }
        let mut next = self.state.clone();
        let refunded = next
            .summoner_rewards
            .respec(next.career, &mut next.merits)?;
        if refunded == 0 {
            return Ok(false);
        }
        summoner_actions::reconcile_respec(&mut next)?;
        self.state = next;
        Ok(refunded > 0)
    }
}
impl State {
    pub fn summoner_quested_staff_blocker(&self) -> Option<&'static str> {
        self.summoner_reward_busy()
            .or_else(|| self.merit_station_blocker())
            .or_else(|| {
                if self.career.main() != Some(crate::jobs::Job::Summoner)
                    || crate::melee_skills::career_level(self.career) < 75
                {
                    Some("Quested Staff study requires an earned level75 main Summoner")
                } else if !self.weapon_skills_available || !self.weapon_skills.enabled() {
                    Some("Adopt weapon skills at your home job station first")
                } else if self.summoner_rewards.quested_weapon_skill() {
                    Some("Quested Staff study is already complete")
                } else if self
                    .tactical
                    .skills
                    .effective(self.career, crate::melee_skills::Skill::Staff)
                    < 230
                {
                    Some("Earn Staff skill230 before this study")
                } else if !self.wallet.enabled() || self.wallet.gil() < 12000 {
                    Some("Quested Staff study costs12000 gil")
                } else {
                    None
                }
            })
    }
}
impl Authority {
    pub(super) fn learn_summoner_quested_staff(&mut self) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.summoner_quested_staff_blocker().is_some() {
            return Ok(false);
        }
        let mut next = self.state.clone();
        if !next.wallet.debit(12000)
            || !next.summoner_rewards.learn_quested_weapon_skill(
                next.career,
                next.tactical
                    .skills
                    .effective(next.career, crate::melee_skills::Skill::Staff),
            )?
        {
            return Ok(false);
        }
        // One paid station study satisfies both the job receipt and the shared
        // quested weapon-skill gate, including a receipt earned on another job.
        next.weapon_skill_unlocks
            .learn(crate::weapon_skills::Id::QuestedStaff);
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent("Completed earned Summoner Staff study."),
        );
        self.state = next;
        Ok(true)
    }
}

fn contract_summon(item: crate::inventory::Item) -> Option<crate::summoner::Summon> {
    let id = item as u32;
    (4896..=4903).contains(&id).then(|| {
        crate::summoner::Summon::decode((id - 4896) as u8).expect("bounded native spirit pact")
    })
}
impl State {
    fn summoner_reward_busy(&self) -> Option<&'static str> {
        self.lifecycle_blocker(true).or_else(|| {
            (self.moving
                || self.paused
                || self.practice.is_some_and(|r| r.active())
                || self.battle_group.active()
                || self.magic.casting.is_some()
                || self.real_magic.cast().is_some()
                || self.dark_magic.cast().is_some()
                || self.projectile.busy()
                || self.item_use.busy()
                || self.summoner.summon().is_some()
                || self.summoner.payment().is_some())
            .then_some("Stop what you are doing first")
        })
    }
    pub fn summoner_supply_blocker(&self, item: crate::inventory::Item) -> Option<&'static str> {
        let Some(supply) = summoner_gear::supply(item) else {
            return Some("Unknown spirit pact");
        };
        let summon = contract_summon(item).expect("validated spirit supply");
        if !summoner_gear::allowed_supply(self.career, item) {
            return Some("Spirit pacts require your campaign main Summoner");
        }
        if self.summoner_rewards.learned(summon) {
            return Some("This spirit is already learned");
        }
        if self.inventory.count(item) > 0 || self.storage.count(item) > 0 {
            return Some("This single-use spirit pact is already owned");
        }
        if !self.inventory.expanded() {
            return Some("Expand the campaign inventory before buying a pact");
        }
        if let Some(reason) = self.summoner_reward_busy() {
            return Some(reason);
        }
        if self.area.as_ref().is_none_or(|a| {
            a.binding().scene != crate::campaign::SOUTHERN_SAN_DORIA
                || a.binding().area_ordinal != summoner_gear::SUPPLIER_AREA
                || a.actor(summoner_gear::SUPPLIER).is_none_or(|a| {
                    a.role != crate::area::Role::Interactable || a.name != "Valeriano"
                })
        }) || !self.npcs.iter().any(|n| {
            n.id == summoner_gear::SUPPLIER
                && n.position.distance_squared(self.player.position) <= 2.5 * 2.5
                && self
                    .collision
                    .segment_hit(n.position + Vec3::Y, self.player.position + Vec3::Y)
                    .is_none()
        }) {
            return Some("Speak with Valeriano in Southern San d'Oria");
        }
        if !self.wallet.enabled() || self.wallet.gil() < supply.price {
            return Some("Not enough gil for this spirit pact");
        }
        let mut bag = self.inventory;
        if !bag.add(item, 1) {
            return Some("Make space in your bag for the spirit pact");
        }
        None
    }
    pub fn summoner_contract_blocker(&self, item: crate::inventory::Item) -> Option<&'static str> {
        let Some(summon) = contract_summon(item) else {
            return Some("This is not a native spirit pact");
        };
        if !crate::campaign::nation_play(self.career.campaign())
            || self.career.main() != Some(crate::jobs::Job::Summoner)
        {
            return Some("Learn spirit pacts on your campaign main Summoner");
        }
        if self.summoner_rewards.learned(summon) {
            return Some("This spirit is already learned");
        }
        if self.inventory.count(item) == 0 {
            return Some("Carry the actual spirit pact in your bag");
        }
        self.summoner_reward_busy()
    }
    fn summoner_acquisition_evidence<'a>(
        &self,
        area: &'a crate::area::Definition,
        row: &summoner_gear::Acquisition,
    ) -> Result<Live<'a>, &'static str> {
        if area.binding().area_ordinal != row.area {
            return Err("Visit the summon reward's source area");
        }
        if !row.ruby {
            return Ok(Live::Encounter {
                area,
                round: self
                    .practice
                    .ok_or("Win the summon reward's field encounter first")?,
            });
        }
        let actor = area
            .actor(row.actor)
            .ok_or("The summon reward's quest source is absent")?;
        if actor.home.distance_squared(self.player.position) > Self::ARTIFACT_REACH.powi(2)
            || self
                .collision
                .segment_hit(actor.home + Vec3::Y, self.player.position + Vec3::Y)
                .is_some()
        {
            return Err("Approach Endracion with Carbuncle's Ruby");
        }
        Ok(Live::Quest {
            area,
            actor: actor.id,
        })
    }
    pub fn summoner_acquisition_blocker(
        &self,
        summon: crate::summoner::Summon,
    ) -> Option<&'static str> {
        if let Some(reason) = summoner_gear::acquisition_blocker(
            self.career,
            self.inventory,
            self.summoner_rewards,
            summon,
        )
        .or_else(|| self.summoner_reward_busy())
        {
            return Some(reason);
        }
        let row = summoner_gear::acquisition(summon).expect("known nonspirit reward");
        if !self.wallet.enabled() || self.wallet.gil() < row.price {
            return Some("Not enough gil for this earned summon reward");
        }
        let Some(area) = self.area.as_deref() else {
            return Some("Visit the summon reward's source area");
        };
        match self.summoner_acquisition_evidence(area, row) {
            Ok(live) => summoner_gear::acquisition_live_blocker(row, live),
            Err(reason) => Some(reason),
        }
    }
}
impl Authority {
    pub(super) fn buy_spirit_pact(&mut self, item: crate::inventory::Item) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.summoner_supply_blocker(item).is_some() {
            return Ok(false);
        }
        let supply = summoner_gear::supply(item).expect("validated supply");
        let mut next = self.state.clone();
        if !next.wallet.debit(supply.price) || !next.inventory.add(item, 1) {
            return Ok(false);
        }
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(
                "Purchased a single-use spirit pact from Valeriano.",
            ),
        );
        self.state = next;
        Ok(true)
    }
    pub(super) fn learn_spirit_pact(
        &mut self,
        item: crate::inventory::Item,
    ) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.summoner_contract_blocker(item).is_some() {
            return Ok(false);
        }
        let summon = contract_summon(item).expect("bounded pact");
        let mut next = self.state.clone();
        if !next.inventory.remove(item, 1) || !next.summoner_rewards.learn(summon) {
            return Ok(false);
        }
        next.summoner_rewards.validate()?;
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(
                "Consumed the actual spirit pact and learned its summon.",
            ),
        );
        self.state = next;
        Ok(true)
    }
    pub(super) fn acquire_summon(
        &mut self,
        summon: crate::summoner::Summon,
    ) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.summoner_acquisition_blocker(summon).is_some()
        {
            return Ok(false);
        }
        let row = summoner_gear::acquisition(summon).expect("source-bound reward");
        let mut next = self.state.clone();
        if !next.wallet.debit(row.price)
            || row.ruby
                && !next
                    .inventory
                    .remove(crate::inventory::Item::CarbuncleRuby, 1)
            || !next.summoner_rewards.learn(summon)
        {
            return Ok(false);
        }
        next.summoner_rewards.validate()?;
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(
                "Earned a summon from its actual source and paid its pact fee.",
            ),
        );
        self.state = next;
        Ok(true)
    }
}
/// The caller supplies the ordinary saved victory nonce; this adds no RNG stream
/// and cannot award from a pet death or a stale/nonvictorious native source.
pub(super) fn award_summoner_ruby(
    state: &mut State,
    actor: u32,
    roll: u64,
) -> Result<bool, String> {
    let round = state.practice;
    award_summoner_ruby_for_round(state, actor, roll, round)
}
pub(super) fn award_summoner_ruby_for_round(
    state: &mut State,
    actor: u32,
    roll: u64,
    round: Option<crate::practice::Round>,
) -> Result<bool, String> {
    use crate::inventory::Item;
    if !crate::campaign::nation_play(state.career.campaign())
        || actor != summoner_gear::RUBY_ACTOR
        || !state.session_rules.one_in(roll, 5)
        || state.stars.inside()
        || state.area.as_ref().is_none_or(|a| {
            a.binding().area_ordinal != summoner_gear::RUBY_AREA
                || a.actor(actor)
                    .is_none_or(|a| a.role != crate::area::Role::Hostile)
        })
        || round.is_none_or(|r| {
            r.opponent != Opponent::Area(actor)
                || r.outcome != crate::practice::Outcome::Won
                || r.enemy_hp != 0
        })
        || state
            .summoner_rewards
            .learned(crate::summoner::Summon::Carbuncle)
        || state.inventory.count(Item::CarbuncleRuby) > 0
        || state.storage.count(Item::CarbuncleRuby) > 0
    {
        return Ok(false);
    }
    summoner_gear::validate_acquisitions()?;
    let mut bag = state.inventory;
    if !bag.add(Item::CarbuncleRuby, 1) {
        return Ok(false);
    }
    state.inventory = bag;
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::LimitBreakEvent(
            "Found Carbuncle's Ruby on the authored Blade Bat route.",
        ),
    );
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        area::{Actor, Binding, Definition, Role},
        inventory::Item,
        summoner::Summon,
    };
    fn send(h: &mut Authority, command: Command) -> bool {
        super::super::summoner_tests::send(h, command)
    }
    fn install(h: &mut Authority, ordinal: u16, id: u32, name: &str, role: Role) {
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|row| row.area == ordinal)
            .unwrap()
            .scene;
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: ordinal,
                    entity_slot: 21,
                    entity_source: 31,
                    area_source: 41,
                },
                vec![Actor {
                    id,
                    source_row: 1,
                    name: name.into(),
                    home: Vec3::new(0., 0., 2.),
                    radius: 0.3,
                    height: 1.8,
                    role,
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
        h.state.pets.arrive();
        h.state.pet_effects.arrive(h.state.pets);
        h.state.summoner.arrive();
        h.state.summoner_wards.arrive();
        h.state.area_combat = crate::area_combat::Population::new(&area);
        h.state.area_motion =
            crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
        if h.state.steal.enabled() {
            h.state.steal_claims = crate::steal::Claims::new(&area);
        }
        // Ordinary target selection reads this projection for hostile actors too;
        // the source-bound area's role still decides whether they can be engaged.
        h.state.npcs = vec![crate::interaction::Npc {
            id,
            name: name.into(),
            position: Vec3::new(0., 0., 2.),
            pages: Vec::new(),
        }];
        h.state.area = Some(area);
    }
    fn supplier() -> Authority {
        let mut h = super::super::summoner_tests::fixture();
        install(
            &mut h,
            230,
            summoner_gear::SUPPLIER,
            "Valeriano",
            Role::Interactable,
        );
        h.state.wallet = h.state.wallet.prepare();
        assert!(h.state.wallet.credit(100000));
        h
    }
    #[test]
    fn summoner_all_eight_actual_contract_transactions_pay_consume_continue_and_refuse_duplicates()
    {
        let mut h = supplier();
        let start = h.state.wallet.gil();
        let mut price = 0;
        for (i, s) in summoner_gear::supplies().iter().enumerate() {
            let summon = Summon::decode(i as u8).unwrap();
            let before = h.checkpoint();
            assert!(!send(&mut h, Command::LearnSpiritPact(s.item)));
            assert_eq!(h.checkpoint(), before);
            assert_eq!(h.state.summoner_supply_blocker(s.item), None);
            assert!(send(&mut h, Command::BuySpiritPact(s.item)));
            price += s.price;
            assert_eq!(h.state.inventory.count(s.item), 1);
            let bought = h.checkpoint();
            assert!(!send(&mut h, Command::BuySpiritPact(s.item)));
            assert_eq!(h.checkpoint(), bought);
            assert!(send(&mut h, Command::LearnSpiritPact(s.item)));
            assert_eq!(h.state.inventory.count(s.item), 0);
            assert!(h.state.summoner_rewards.learned(summon));
            let paid = h.checkpoint();
            assert!(!send(&mut h, Command::LearnSpiritPact(s.item)));
            assert!(!send(&mut h, Command::BuySpiritPact(s.item)));
            assert_eq!(h.checkpoint(), paid);
        }
        assert_eq!(h.state.wallet.gil(), start - price);
        let mut paid = h.checkpoint();
        crate::melee_skills::project_studies(&mut paid);
        h.restore(paid.clone()).unwrap();
        assert_eq!(h.checkpoint(), paid);
        for s in Summon::ALL.into_iter().filter(|s| s.spirit()) {
            assert!(h.state.summoner_rewards.learned(s));
        }
        assert!(!h.state.summoner_rewards.learned(Summon::Carbuncle));
        let before = h.checkpoint();
        assert!(!send(&mut h, Command::LearnSpiritPact(Item::Antidote)));
        assert_eq!(h.checkpoint(), before);
    }
    #[test]
    fn summoner_actual_ruby_victory_and_trade_have_no_free_duplicate_or_wrong_source_claim() {
        let mut h = super::super::summoner_tests::fixture();
        install(
            &mut h,
            summoner_gear::RUBY_AREA,
            summoner_gear::RUBY_ACTOR,
            "Blade Bat",
            Role::Hostile,
        );
        let before = h.checkpoint();
        assert!(!award_summoner_ruby(&mut h.state, summoner_gear::RUBY_ACTOR, 0).unwrap());
        assert_eq!(h.checkpoint(), before);
        assert_eq!(
            h.state
                .target_selection_blocker(Some(summoner_gear::RUBY_ACTOR)),
            None
        );
        assert!(send(
            &mut h,
            Command::SelectTarget(Some(summoner_gear::RUBY_ACTOR))
        ));
        assert!(send(&mut h, Command::Engage));
        for _ in 0..4800 {
            h.advance(1. / 60.).unwrap();
            if h.state
                .practice
                .is_some_and(|r| r.outcome == crate::practice::Outcome::Won)
            {
                break;
            }
        }
        assert!(h
            .state
            .practice
            .is_some_and(|r| r.outcome == crate::practice::Outcome::Won && r.enemy_hp == 0));
        h.state.inventory.remove(Item::CarbuncleRuby, 1);
        let before = h.checkpoint();
        assert!(!award_summoner_ruby(&mut h.state, summoner_gear::RUBY_ACTOR, 1).unwrap());
        assert_eq!(h.checkpoint(), before);
        assert!(award_summoner_ruby(&mut h.state, summoner_gear::RUBY_ACTOR, 0).unwrap());
        let won = h.checkpoint();
        assert!(!award_summoner_ruby(&mut h.state, summoner_gear::RUBY_ACTOR, 0).unwrap());
        assert_eq!(h.checkpoint(), won);
        install(&mut h, 230, 0x010e6061, "Endracion", Role::Interactable);
        h.state.wallet = h.state.wallet.prepare();
        assert!(h.state.wallet.credit(1000));
        let gil = h.state.wallet.gil();
        assert_eq!(
            h.state.summoner_acquisition_blocker(Summon::Carbuncle),
            None
        );
        assert!(send(&mut h, Command::AcquireSummon(Summon::Carbuncle)));
        assert_eq!(h.state.wallet.gil(), gil - 1000);
        assert_eq!(h.state.inventory.count(Item::CarbuncleRuby), 0);
        assert!(h.state.summoner_rewards.learned(Summon::Carbuncle));
        let mut paid = h.checkpoint();
        crate::melee_skills::project_studies(&mut paid);
        h.restore(paid.clone()).unwrap();
        assert!(!send(&mut h, Command::AcquireSummon(Summon::Carbuncle)));
        assert_eq!(h.checkpoint(), paid);
    }
    #[test]
    fn summoner_earned_merit_transactions_pay_refund_only_their_twenty_ranks() {
        let mut h = supplier();
        h.state.player.position = Vec3::from(crate::campaign::INITIAL_HOME);
        h.state.merits = Default::default();
        h.state.merits.earn(200000);
        for row in [
            Merit::PhysicalAccuracy,
            Merit::MagicAccuracy,
            Merit::MeteorStrike,
            Merit::HeavenlyStrike,
        ] {
            for _ in 0..5 {
                assert_eq!(h.state.summoner_merit_blocker(row), None);
                assert!(send(&mut h, Command::SpendSummonerMerit(row)));
            }
        }
        assert_eq!(
            (
                h.state.summoner_rewards.spent_group(1),
                h.state.summoner_rewards.spent_group(2),
                h.state.merits.points()
            ),
            (10, 10, 0)
        );
        let before = h.checkpoint();
        assert!(!send(&mut h, Command::SpendSummonerMerit(Merit::GrandFall)));
        assert_eq!(h.checkpoint(), before);
        assert!(send(&mut h, Command::RespecSummonerMerits));
        assert_eq!(
            (h.state.summoner_rewards.spent(), h.state.merits.points()),
            (0, 20)
        );
        let paid = h.checkpoint();
        assert!(!send(&mut h, Command::RespecSummonerMerits));
        assert_eq!(h.checkpoint(), paid);
    }
    #[test]
    fn summoner_actual_artifact_and_quested_staff_study_are_paid_once_and_continue() {
        use crate::{melee_skills::Skill, weapon_skills::Id};
        let mut h = supplier();
        install(&mut h, 230, 0x010e6061, "Endracion", Role::Interactable);
        let before = h.checkpoint();
        assert!(!send(&mut h, Command::ClaimSummonerArtifact(Piece::Head)));
        assert_eq!(h.checkpoint(), before);
        assert_eq!(h.state.summoner_artifact_blocker(Piece::Weapon), None);
        assert!(send(&mut h, Command::ClaimSummonerArtifact(Piece::Weapon)));
        assert_eq!(h.state.inventory.count(Item::KukulcanStaff), 1);
        assert!(h.state.summoner_rewards.claimed(Piece::Weapon));
        let claimed = h.checkpoint();
        assert!(!send(&mut h, Command::ClaimSummonerArtifact(Piece::Weapon)));
        assert_eq!(h.checkpoint(), claimed);
        assert!(send(
            &mut h,
            Command::EquipSlot {
                slot: crate::loadout::Slot::Main,
                item: Some(Item::KukulcanStaff)
            }
        ));
        h.state.player.position = Vec3::from(crate::campaign::INITIAL_HOME);
        h.state
            .tactical
            .skills
            .adopt_extension(h.state.career, true)
            .unwrap();
        for _ in 0..30000 {
            if h.state
                .tactical
                .skills
                .effective(h.state.career, Skill::Staff)
                >= 230
            {
                break;
            }
            h.state
                .tactical
                .skills
                .train(h.state.career, Skill::Staff, 75);
        }
        assert!(
            h.state
                .tactical
                .skills
                .effective(h.state.career, Skill::Staff)
                >= 230
        );
        if !h.state.weapon_skills.enabled() {
            assert!(send(&mut h, Command::AdoptWeaponSkills));
        }
        assert_eq!(h.state.summoner_quested_staff_blocker(), None);
        let gil = h.state.wallet.gil();
        assert!(send(&mut h, Command::LearnSummonerQuestedStaff));
        assert_eq!(h.state.wallet.gil(), gil - 12000);
        assert!(h.state.summoner_rewards.quested_weapon_skill());
        assert!(h.state.weapon_skill_unlocks.learned(Id::QuestedStaff));
        let mut paid = h.checkpoint();
        crate::melee_skills::project_studies(&mut paid);
        h.restore(paid.clone()).unwrap();
        assert!(!send(&mut h, Command::LearnSummonerQuestedStaff));
        assert!(!send(&mut h, Command::LearnWeaponSkill(Id::QuestedStaff)));
        assert_eq!(h.checkpoint(), paid);
    }
    #[test]
    fn summoner_actual_primal_source_victory_fee_continue_and_wrong_source_are_atomic() {
        use crate::{jobs::Job, melee_skills::Skill};
        let mut h = supplier();
        install(&mut h, 230, 0x010e6061, "Endracion", Role::Interactable);
        // Carry a Ruby from the independently tested ordinary drop route, then
        // perform the real prerequisite trade rather than setting a learned bit.
        assert!(h.state.inventory.add(Item::CarbuncleRuby, 1));
        assert!(send(&mut h, Command::AcquireSummon(Summon::Carbuncle)));
        // The shared ranged baseline deliberately has no melee weapon or skill.
        // Earn the real AF staff at this source and represent a trained level75
        // Summoner before asking normal physical combat to defeat the Zu.
        assert!(send(&mut h, Command::ClaimSummonerArtifact(Piece::Weapon)));
        assert!(send(
            &mut h,
            Command::EquipSlot {
                slot: crate::loadout::Slot::Main,
                item: Some(Item::KukulcanStaff)
            }
        ));
        h.state
            .tactical
            .skills
            .adopt_extension(h.state.career, true)
            .unwrap();
        for skill in [Skill::Staff, Skill::Evasion] {
            let cap = crate::melee_skills::cap(Job::Summoner, 75, skill);
            assert!(cap > 0);
            for _ in 0..30000 {
                if h.state.tactical.skills.effective(h.state.career, skill) == cap {
                    break;
                }
                h.state.tactical.skills.train(h.state.career, skill, 75);
            }
            assert_eq!(
                h.state.tactical.skills.effective(h.state.career, skill),
                cap
            );
        }
        let row = *summoner_gear::acquisition(Summon::Garuda).unwrap();
        install(&mut h, row.area, row.actor, row.label, Role::Hostile);
        let before = h.checkpoint();
        assert!(!send(&mut h, Command::AcquireSummon(Summon::Garuda)));
        assert_eq!(h.checkpoint(), before);
        assert_eq!(h.state.target_selection_blocker(Some(row.actor)), None);
        assert!(send(&mut h, Command::SelectTarget(Some(row.actor))));
        assert!(send(&mut h, Command::Engage));
        let engaged = h.checkpoint();
        assert!(!send(&mut h, Command::AcquireSummon(Summon::Garuda)));
        assert_eq!(h.checkpoint(), engaged);
        for _ in 0..4800 {
            h.advance(1. / 60.).unwrap();
            if h.state
                .practice
                .is_some_and(|r| r.outcome == crate::practice::Outcome::Won)
            {
                break;
            }
        }
        assert!(
            h.state
                .practice
                .is_some_and(|r| r.opponent == Opponent::Area(row.actor)
                    && r.outcome == crate::practice::Outcome::Won
                    && r.enemy_hp == 0),
            "source combat did not complete: player HP {}, round {:?}, auto attack {:?}",
            h.state.health.hp,
            h.state.practice,
            h.state.auto_attack
        );
        let won = h.checkpoint();
        assert!(!send(&mut h, Command::AcquireSummon(Summon::Ifrit)));
        assert_eq!(h.checkpoint(), won);
        let gil = h.state.wallet.gil();
        assert_eq!(h.state.summoner_acquisition_blocker(Summon::Garuda), None);
        assert!(send(&mut h, Command::AcquireSummon(Summon::Garuda)));
        assert_eq!(h.state.wallet.gil(), gil - row.price);
        assert!(h.state.summoner_rewards.learned(Summon::Garuda));
        assert!(!h.state.summoner_rewards.learned(Summon::Ifrit));
        let mut paid = h.checkpoint();
        crate::melee_skills::project_studies(&mut paid);
        h.restore(paid.clone()).unwrap();
        assert!(!send(&mut h, Command::AcquireSummon(Summon::Garuda)));
        assert!(!send(&mut h, Command::AcquireSummon(Summon::Ifrit)));
        assert_eq!(h.checkpoint(), paid);
    }
}
