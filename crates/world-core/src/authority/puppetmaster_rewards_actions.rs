//! Ordinary paid, source-bound PUP acquisition and artifact quest transactions.
use super::*;
use crate::{
    artifact_chains::Piece,
    inventory::Item,
    jobs::Job,
    puppetmaster_gear::{self as gear, SupplyKind},
    puppetmaster_rewards::{Component, Merit},
};

impl State {
    fn puppetmaster_reward_busy(&self) -> Option<&'static str> {
        self.lifecycle_blocker(true).or_else(|| {
            (self.moving
                || self.paused
                || self.practice.is_some_and(|r| r.active())
                || self.battle_group.active()
                || self.magic.casting.is_some()
                || self.real_magic.cast().is_some()
                || self.dark_magic.cast().is_some()
                || self.projectile.busy()
                || self.item_use.busy())
            .then_some("Stop what you are doing first")
        })
    }
    fn puppetmaster_main_blocker(&self) -> Option<&'static str> {
        if !crate::campaign::nation_play(self.career.campaign())
            || self.career.main() != Some(Job::Puppetmaster)
        {
            Some("Use your campaign main Puppetmaster")
        } else if !self.inventory.expanded() || !self.career.equipment_enabled() {
            Some("Starts by itself once you are out of combat")
        } else {
            None
        }
    }
    pub(super) fn puppetmaster_source_blocker(&self, actor: u32) -> Option<&'static str> {
        if self.packs_anywhere {
            return None;
        }
        let expected = if actor == gear::STATION {
            "Endracion"
        } else {
            "Valeriano"
        };
        let Some(area) = self.area.as_deref() else {
            return Some("Visit the authored Puppetmaster source");
        };
        if area.binding().area_ordinal != 230
            || area.binding().scene != crate::campaign::SOUTHERN_SAN_DORIA
            || crate::landscapes::validate(area).is_err()
        {
            return Some("Visit Southern San d'Oria's authored Puppetmaster source");
        }
        let Some(source) = area.actor(actor) else {
            return Some("The authored Puppetmaster source is absent");
        };
        if source.role != crate::area::Role::Interactable || source.name != expected {
            return Some("This is not the authored Puppetmaster source");
        }
        if area.standing(source).distance_squared(self.player.position) > 2.5 * 2.5
            || self
                .collision
                .segment_hit(
                    area.standing(source) + Vec3::Y,
                    self.player.position + Vec3::Y,
                )
                .is_some()
        {
            return Some("Approach the source within range and sight");
        }
        None
    }
    pub fn puppetmaster_component_blocker(&self, c: Component) -> Option<&'static str> {
        if self.puppetmaster_rewards.owns(c) {
            return Some("This assembly component is already earned");
        }
        if c == Component::Starter {
            if !crate::campaign::nation_play(self.career.campaign())
                || self.career.main().is_none()
                || crate::melee_skills::career_level(self.career) < 30
            {
                return Some("Earn level 30 on an existing main job before starter access");
            }
            if !self.inventory.expanded() || !self.career.equipment_enabled() {
                return Some("Starts by itself once you are out of combat");
            }
            let animator = Item::decode(17859).expect("native Animator");
            if self.inventory.count(animator) > 0 || self.storage.count(animator) > 0 {
                return Some("An unreceipted Animator cannot establish starter ownership");
            }
            let mut bag = self.inventory;
            if !bag.add(animator, 1) {
                return Some("Make room for the earned starter Animator");
            }
        } else {
            if let Some(reason) = self.puppetmaster_main_blocker() {
                return Some(reason);
            }
            if !self.puppetmaster_rewards.starter_earned() {
                return Some("Earn the starter Harlequin assembly first");
            }
            if crate::melee_skills::career_level(self.career) < c.level() {
                return Some("Main Puppetmaster level is below this component");
            }
            if c as u8 >= 5 && self.puppetmaster_rewards.owned_frames() != 15 {
                return Some("Earn all three standard frame kits before specialized heads");
            }
        }
        self.puppetmaster_reward_busy()
            .or_else(|| self.puppetmaster_source_blocker(gear::component_actor(c)))
            .or_else(|| {
                (!self.wallet.enabled() || self.wallet.gil() < c.price())
                    .then_some("Not enough gil for this authored component fee")
            })
    }
    pub fn puppetmaster_supply_blocker(&self, item: Item) -> Option<&'static str> {
        let Some(s) = gear::supply(item) else {
            return Some("Unknown Puppetmaster supply");
        };
        if let Some(reason) = self.puppetmaster_main_blocker() {
            return Some(reason);
        }
        if !self.puppetmaster_rewards.starter_earned() {
            return Some("Earn the starter assembly before buying supplies");
        }
        if crate::melee_skills::career_level(self.career) < s.level {
            return Some("Main Puppetmaster level is below this supply");
        }
        if s.kind == SupplyKind::Attachment
            && self.puppetmaster_rewards.learned_attachment(item as u16)
        {
            return Some("This attachment is already learned");
        }
        if item as u32 == 17857 && !self.puppetmaster_rewards.three_artifact_quests_complete() {
            return Some("Complete all three artifact quests before Animator+1");
        }
        // Animator +1 stays a single reward.
        if self.inventory.count(item) >= crate::inventory::stack_limit(item)
            || item as u32 == 17857 && self.inventory.count(item) + self.storage.count(item) > 0
        {
            return Some("This supply is already owned to its limit");
        }
        self.puppetmaster_reward_busy()
            .or_else(|| self.puppetmaster_source_blocker(gear::SUPPLIER))
            .or_else(|| {
                if !self.wallet.enabled() || self.wallet.gil() < s.price {
                    Some("Not enough gil for this Puppetmaster supply")
                } else {
                    let mut bag = self.inventory;
                    (!bag.add(item, 1)).then_some("Make room for the Puppetmaster supply")
                }
            })
    }
    pub fn puppetmaster_attachment_blocker(&self, item: Item) -> Option<&'static str> {
        if gear::attachment_index(item as u16).is_none() {
            return Some("This is not a supported native attachment item");
        }
        if let Some(reason) = self.puppetmaster_main_blocker() {
            return Some(reason);
        }
        if !self.puppetmaster_rewards.starter_earned() {
            return Some("Earn the starter assembly before registering attachments");
        }
        if self.puppetmaster_rewards.learned_attachment(item as u16) {
            return Some("This attachment is already learned");
        }
        if self.inventory.count(item) == 0 {
            return Some("Carry the actual attachment item to register it");
        }
        self.puppetmaster_reward_busy()
            .or_else(|| self.puppetmaster_source_blocker(gear::SUPPLIER))
    }
    pub fn puppetmaster_artifact_blocker(&self, p: Piece) -> Option<&'static str> {
        if let Some(reason) = self.puppetmaster_main_blocker() {
            return Some(reason);
        }
        if !self.puppetmaster_rewards.starter_earned() {
            return Some("Earn the starter assembly before artifact quests");
        }
        let row = gear::step(p);
        if self.puppetmaster_rewards.claimed(p) {
            return Some("This Puppetmaster artifact is already earned");
        }
        if crate::melee_skills::career_level(self.career) < row.quest_level {
            return Some("Main Puppetmaster level is below this artifact quest");
        }
        if let Some(reason) = self.puppetmaster_reward_busy() {
            return Some(reason);
        }
        let quest = matches!(p, Piece::Weapon | Piece::Legs | Piece::Head);
        if quest {
            if let Some(reason) = self.puppetmaster_source_blocker(gear::STATION) {
                return Some(reason);
            }
            let previous = match p {
                Piece::Legs => Some(Piece::Weapon),
                Piece::Head => Some(Piece::Legs),
                _ => None,
            };
            if previous.is_some_and(|prev| self.puppetmaster_rewards.quest_stage(prev) != 3) {
                return Some("Return and complete the previous artifact quest first");
            }
            if self.puppetmaster_rewards.quest_stage(p) == 1 {
                return Some("Defeat this accepted quest's named source, then return");
            }
            if self.puppetmaster_rewards.quest_stage(p) == 0 {
                return None;
            }
        } else {
            if self.puppetmaster_rewards.quest_stage(Piece::Head) == 0 {
                return Some("Accept Puppetmaster Blues before commissioning armor");
            }
            if let Some(reason) = self.puppetmaster_source_blocker(gear::SUPPLIER) {
                return Some(reason);
            }
            if !self.wallet.enabled() || self.wallet.gil() < row.price {
                return Some("Not enough gil for this authored armor commission");
            }
        }
        if self.inventory.count(row.item) > 0 || self.storage.count(row.item) > 0 {
            return Some("This artifact is already owned in bag or storage");
        }
        let mut bag = self.inventory;
        (!bag.add(row.item, 1)).then_some("Make room for the earned Puppetmaster artifact")
    }
    pub fn puppetmaster_merit_blocker(&self, m: Merit) -> Option<&'static str> {
        self.puppetmaster_reward_busy()
            .or_else(|| self.merit_station_blocker())
            .or_else(|| {
                if self.career.main() != Some(Job::Puppetmaster)
                    || crate::melee_skills::career_level(self.career) < 75
                    || !self.puppetmaster_rewards.starter_earned()
                {
                    Some("Puppetmaster merits require earned main PUP 75 and starter ownership")
                } else if self.puppetmaster_rewards.rank(m) >= 5
                    || self.puppetmaster_rewards.spent_group(m.group()) >= 10
                {
                    Some("This Puppetmaster merit category is full")
                } else if self.merits.points() == 0 {
                    Some("Not enough earned merit points")
                } else {
                    None
                }
            })
    }
    pub fn puppetmaster_merit_respec_blocker(&self) -> Option<&'static str> {
        self.puppetmaster_reward_busy()
            .or_else(|| self.merit_station_blocker())
            .or_else(|| {
                if self.career.main() != Some(Job::Puppetmaster)
                    || crate::melee_skills::career_level(self.career) < 75
                {
                    Some("Respec requires earned main PUP 75")
                } else {
                    (self.puppetmaster_rewards.spent() == 0)
                        .then_some("No Puppetmaster merits to refund")
                }
            })
    }
    pub fn puppetmaster_quested_fists_blocker(&self) -> Option<&'static str> {
        self.puppetmaster_reward_busy()
            .or_else(|| self.merit_station_blocker())
            .or_else(|| {
                if self.career.main() != Some(Job::Puppetmaster)
                    || crate::melee_skills::career_level(self.career) < 75
                    || !self.puppetmaster_rewards.starter_earned()
                {
                    Some("Quested Fists requires earned main PUP 75")
                } else if !self.weapon_skills_available || !self.weapon_skills.enabled() {
                    Some("Starts by itself once you are out of combat")
                } else if self.puppetmaster_rewards.quested_weapon_skill() {
                    Some("Quested Fists study is already complete")
                } else if self
                    .tactical
                    .skills
                    .effective(self.career, crate::melee_skills::Skill::HandToHand)
                    < 250
                {
                    Some("Earn Hand-to-Hand 250 before this study")
                } else {
                    (!self.wallet.enabled() || self.wallet.gil() < 12000)
                        .then_some("Quested Fists study costs 12000 gil")
                }
            })
    }
}
impl Authority {
    pub(super) fn acquire_puppetmaster_component(&mut self, c: Component) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.puppetmaster_component_blocker(c).is_some() {
            return Ok(false);
        }
        gear::validate_runtime()?;
        let mut next = self.state.clone();
        if !next.wallet.debit(c.price())
            || !next.puppetmaster_rewards.acquire_component(c)?
            || c == Component::Starter && !next.inventory.add(Item::decode(17859)?, 1)
        {
            return Ok(false);
        }
        if c == Component::Starter {
            next.puppetmaster_effects.adopt();
            next.puppetmaster_triggers.adopt();
            next.puppetmaster_feedback.adopt();
            next.puppetmaster_circuits.adopt();
            next.puppetmaster_damage.adopt();
            if next.tactical.skills.enabled()
                && next.real_magic.control_enabled()
                && next.afflictions.enabled()
            {
                next.puppetmaster_toolkit.adopt();
            }
        }
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(
                "Earned a paid automaton component at its authored source.",
            ),
        );
        self.state = next;
        Ok(true)
    }
    pub(super) fn buy_puppetmaster_supply(&mut self, item: Item) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.puppetmaster_supply_blocker(item).is_some() {
            return Ok(false);
        }
        let s = gear::supply(item).expect("validated PUP supply");
        let mut next = self.state.clone();
        if !next.wallet.debit(s.price) || !next.inventory.add(item, 1) {
            return Ok(false);
        }
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent("Purchased a Puppetmaster supply from Valeriano."),
        );
        self.state = next;
        Ok(true)
    }
    pub(super) fn learn_puppetmaster_attachment(&mut self, item: Item) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.puppetmaster_attachment_blocker(item).is_some()
        {
            return Ok(false);
        }
        let mut next = self.state.clone();
        if !next.inventory.remove(item, 1)
            || !next.puppetmaster_rewards.learn_attachment(item as u16)?
        {
            return Ok(false);
        }
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(
                "Consumed and registered the actual attachment item.",
            ),
        );
        self.state = next;
        Ok(true)
    }
    pub(super) fn claim_puppetmaster_artifact(&mut self, p: Piece) -> Result<bool, String> {
        if self.movement != Vec2::ZERO {
            return Ok(false);
        }
        claim_one(&mut self.state, p)
    }
    pub(super) fn claim_live_puppetmaster_artifact(&mut self) -> Result<bool, String> {
        if self.movement != Vec2::ZERO {
            return Ok(false);
        }
        for p in [
            Piece::Weapon,
            Piece::Legs,
            Piece::Head,
            Piece::Feet,
            Piece::Hands,
            Piece::Body,
        ] {
            if claim_one(&mut self.state, p)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
    pub(super) fn spend_puppetmaster_merit(&mut self, m: Merit) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.puppetmaster_merit_blocker(m).is_some() {
            return Ok(false);
        }
        let mut next = self.state.clone();
        if !next
            .puppetmaster_rewards
            .spend(next.career, &mut next.merits, m)?
        {
            return Ok(false);
        }
        self.state = next;
        Ok(true)
    }
    pub(super) fn respec_puppetmaster_merits(&mut self) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.puppetmaster_merit_respec_blocker().is_some() {
            return Ok(false);
        }
        let mut next = self.state.clone();
        if next
            .puppetmaster_rewards
            .respec(next.career, &mut next.merits)?
            == 0
        {
            return Ok(false);
        }
        self.state = next;
        Ok(true)
    }
    pub(super) fn learn_puppetmaster_quested_fists(&mut self) -> Result<bool, String> {
        if self.movement != Vec2::ZERO || self.state.puppetmaster_quested_fists_blocker().is_some()
        {
            return Ok(false);
        }
        let mut next = self.state.clone();
        if !next.wallet.debit(12000)
            || !next.puppetmaster_rewards.learn_quested_weapon_skill(
                next.career,
                next.tactical
                    .skills
                    .effective(next.career, crate::melee_skills::Skill::HandToHand),
            )?
        {
            return Ok(false);
        }
        next.weapon_skill_unlocks
            .learn(crate::weapon_skills::Id::QuestedHandToHand);
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(
                "Completed earned Puppetmaster Quested Fists study.",
            ),
        );
        self.state = next;
        Ok(true)
    }
}
fn claim_one(state: &mut State, p: Piece) -> Result<bool, String> {
    if state.puppetmaster_artifact_blocker(p).is_some() {
        return Ok(false);
    }
    gear::validate_runtime()?;
    let mut next = state.clone();
    if matches!(p, Piece::Weapon | Piece::Legs | Piece::Head)
        && next.puppetmaster_rewards.quest_stage(p) == 0
    {
        if !next
            .puppetmaster_rewards
            .start_quest(p, next.clock.ticks())?
        {
            return Ok(false);
        }
        next.battle.push(next.clock.ticks(),crate::battle::Kind::LimitBreakEvent("Accepted an authored Puppetmaster artifact quest; win its named encounter and return."));
    } else {
        let row = gear::step(p);
        if row.price > 0 && !next.wallet.debit(row.price)
            || !next.inventory.add(row.item, 1)
            || !next.puppetmaster_rewards.claim(p)?
        {
            return Ok(false);
        }
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::AreaEquipmentClaimed {
                giver: if row.price > 0 {
                    gear::SUPPLIER
                } else {
                    gear::STATION
                },
                item: row.item,
            },
        );
    }
    *state = next;
    Ok(true)
}
/// Called once by the ordinary actual victory transition. A completed round
/// observed later by an interaction cannot manufacture a quest proof.
pub(super) fn record_puppetmaster_victory(state: &mut State, actor: u32) -> Result<bool, String> {
    let round = state.practice;
    record_puppetmaster_victory_for_round(state, actor, round)
}
pub(super) fn record_puppetmaster_victory_for_round(
    state: &mut State,
    actor: u32,
    round: Option<crate::practice::Round>,
) -> Result<bool, String> {
    if state.career.main() != Some(Job::Puppetmaster)
        || !crate::campaign::nation_play(state.career.campaign())
        || state.stars.inside()
        || state.health.hp == 0
        || round.is_none_or(|r| {
            r.opponent != crate::practice::Opponent::Area(actor)
                || r.outcome != crate::practice::Outcome::Won
                || r.enemy_hp != 0
        })
    {
        return Ok(false);
    }
    let Some(area) = state.area.as_deref() else {
        return Ok(false);
    };
    if crate::landscapes::validate(area).is_err()
        || area
            .actor(actor)
            .is_none_or(|a| a.role != crate::area::Role::Hostile)
    {
        return Ok(false);
    }
    let mut book = state.puppetmaster_rewards;
    if !book.record_victory(area.binding().area_ordinal, actor, state.clock.ticks())? {
        return Ok(false);
    }
    state.puppetmaster_rewards = book;
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::LimitBreakEvent(
            "Recorded an actual Puppetmaster quest victory; return to Endracion.",
        ),
    );
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area::{Actor, Binding, Definition, Role};
    use std::sync::Arc;
    fn install(h: &mut Authority, ordinal: u16, actor: u32, name: &str, role: Role) {
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|r| r.area == ordinal)
            .unwrap()
            .scene;
        let area = Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: ordinal,
                    entity_slot: 21,
                    entity_source: 31,
                    area_source: 41,
                },
                vec![Actor {
                    id: actor,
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
        h.state.collision = Arc::new(CollisionWorld::new([
            [[-160., 0., -160.], [160., 0., 160.], [160., 0., -160.]],
            [[-160., 0., -160.], [-160., 0., 160.], [160., 0., 160.]],
        ]));
        h.state.player.position = Vec3::ZERO;
        h.state.practice = None;
        h.state.battle_group = Default::default();
        h.state.selected_target = None;
        h.state.auto_attack = None;
        h.state.area_combat = crate::area_combat::Population::new(&area);
        h.state.area_motion =
            crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
        h.state.area = Some(area);
    }
    fn fund(h: &mut Authority, amount: u32) {
        let mut bytes = h.state.wallet.prepare().encode();
        bytes[16..20].copy_from_slice(&amount.to_le_bytes());
        h.state.wallet = crate::currency::Wallet::decode(&bytes).unwrap();
    }
    #[test]
    fn puppetmaster_paid_starter_requires_existing_thirty_real_source_and_gil() {
        let mut h = super::super::summoner_tests::at_level(30);
        install(&mut h, 230, gear::STATION, "Endracion", Role::Interactable);
        fund(&mut h, 999);
        let before = h.checkpoint();
        assert!(!h
            .acquire_puppetmaster_component(Component::Starter)
            .unwrap());
        assert_eq!(h.checkpoint(), before);
        fund(&mut h, 10000);
        h.state.player.position = Vec3::new(20., 0., 0.);
        let before = h.checkpoint();
        assert!(!h
            .acquire_puppetmaster_component(Component::Starter)
            .unwrap());
        assert_eq!(h.checkpoint(), before);
        h.state.player.position = Vec3::ZERO;
        assert_eq!(
            h.state.puppetmaster_component_blocker(Component::Starter),
            None
        );
        assert!(h
            .acquire_puppetmaster_component(Component::Starter)
            .unwrap());
        assert_eq!(h.state.wallet.gil(), 9000);
        assert_eq!(h.state.inventory.count(Item::decode(17859).unwrap()), 1);
        assert!(h.state.puppetmaster_rewards.starter_earned());
        assert_eq!(h.state.puppetmaster_rewards.owned_heads(), 1);
        assert_eq!(h.state.puppetmaster_rewards.owned_frames(), 1);
        let paid = h.checkpoint();
        assert!(!h
            .acquire_puppetmaster_component(Component::Starter)
            .unwrap());
        assert_eq!(h.checkpoint(), paid);
        let mut low = super::super::summoner_tests::at_level(29);
        install(
            &mut low,
            230,
            gear::STATION,
            "Endracion",
            Role::Interactable,
        );
        fund(&mut low, 10000);
        assert!(!low
            .acquire_puppetmaster_component(Component::Starter)
            .unwrap());
        assert!(!low.state.puppetmaster_rewards.starter_earned());
    }
    #[test]
    fn puppetmaster_actual_supply_purchase_consumes_registration_once_and_preserves_paid_receipts()
    {
        let mut h = super::super::puppetmaster_actions::fixture(50);
        install(&mut h, 230, gear::SUPPLIER, "Valeriano", Role::Interactable);
        fund(&mut h, 100000);
        let strobe = Item::decode(2238).unwrap();
        assert_eq!(h.state.puppetmaster_supply_blocker(strobe), None);
        assert!(h.buy_puppetmaster_supply(strobe).unwrap());
        assert_eq!(h.state.wallet.gil(), 99000);
        assert_eq!(h.state.inventory.count(strobe), 1);
        // A full stack takes no more.
        assert!(h.state.inventory.add(strobe, 98));
        let paid = h.checkpoint();
        assert!(!h.buy_puppetmaster_supply(strobe).unwrap());
        assert_eq!(h.checkpoint(), paid);
        assert!(h.state.inventory.remove(strobe, 98));
        assert!(h.learn_puppetmaster_attachment(strobe).unwrap());
        assert_eq!(h.state.inventory.count(strobe), 0);
        assert!(h.state.puppetmaster_rewards.learned_attachment(2238));
        assert_eq!(h.state.puppetmaster.equipped(), [0; 12]);
        let registered = h.checkpoint();
        assert!(!h.learn_puppetmaster_attachment(strobe).unwrap());
        assert!(!h.buy_puppetmaster_supply(strobe).unwrap());
        assert_eq!(h.checkpoint(), registered);
        assert!(h
            .acquire_puppetmaster_component(Component::ValoredgeKit)
            .unwrap());
        assert_eq!(h.state.wallet.gil(), 96000);
        assert_eq!(h.state.puppetmaster_rewards.owned_frames(), 3);
        let paid = h.checkpoint();
        assert!(!h
            .acquire_puppetmaster_component(Component::ValoredgeKit)
            .unwrap());
        assert_eq!(h.checkpoint(), paid);
        assert_eq!(
            crate::puppetmaster_rewards::Book::decode(&h.state.puppetmaster_rewards.encode())
                .unwrap(),
            h.state.puppetmaster_rewards
        );
    }
    fn won(h: &mut Authority, ordinal: u16, actor: u32, role: Role) {
        install(h, ordinal, actor, "Demon Knight", role);
        h.state.clock.tick();
        let mut round = crate::practice::Round::for_opponent(
            crate::practice::Opponent::Area(actor),
            h.state.health.hp,
        );
        round.enemy_hp = 0;
        round.finish(crate::practice::Outcome::Won);
        h.state.practice = Some(round);
    }
    #[test]
    fn puppetmaster_artifact_acceptance_cannot_reuse_preacceptance_wrong_area_or_pet_death() {
        let mut h = super::super::puppetmaster_actions::fixture(50);
        won(&mut h, 162, 0x010a2007, Role::Hostile);
        assert!(!record_puppetmaster_victory(&mut h.state, 0x010a2007).unwrap());
        install(&mut h, 230, gear::STATION, "Endracion", Role::Interactable);
        assert!(h.claim_puppetmaster_artifact(Piece::Weapon).unwrap());
        assert_eq!(h.state.puppetmaster_rewards.quest_stage(Piece::Weapon), 1);
        assert_eq!(h.state.inventory.count(Item::decode(17858).unwrap()), 0);
        let accepted = h.checkpoint();
        assert!(!h.claim_puppetmaster_artifact(Piece::Weapon).unwrap());
        assert_eq!(h.checkpoint(), accepted);
        won(&mut h, 195, 0x010a2007, Role::Hostile);
        assert!(!record_puppetmaster_victory(&mut h.state, 0x010a2007).unwrap());
        won(&mut h, 162, 0x010a2007, Role::Interactable);
        assert!(!record_puppetmaster_victory(&mut h.state, 0x010a2007).unwrap());
        won(&mut h, 162, 0x010a20bf, Role::Hostile);
        assert!(!record_puppetmaster_victory(&mut h.state, 0x010a20bf).unwrap());
        won(&mut h, 162, 0x010a2007, Role::Hostile);
        h.state.practice.as_mut().unwrap().enemy_hp = 1;
        assert!(!record_puppetmaster_victory(&mut h.state, 0x010a2007).unwrap());
        h.state.practice.as_mut().unwrap().enemy_hp = 0;
        assert!(record_puppetmaster_victory(&mut h.state, 0x010a2007).unwrap());
        assert_eq!(h.state.puppetmaster_rewards.quest_stage(Piece::Weapon), 2);
        assert_eq!(h.state.inventory.count(Item::decode(17858).unwrap()), 0);
        assert!(!record_puppetmaster_victory(&mut h.state, 0x010a2007).unwrap());
        install(&mut h, 230, gear::STATION, "Endracion", Role::Interactable);
        assert!(h.claim_puppetmaster_artifact(Piece::Weapon).unwrap());
        assert_eq!(h.state.inventory.count(Item::decode(17858).unwrap()), 1);
        assert_eq!(h.state.puppetmaster_rewards.quest_stage(Piece::Weapon), 3);
        assert!(!h.claim_puppetmaster_artifact(Piece::Head).unwrap());
        assert!(!h.claim_puppetmaster_artifact(Piece::Body).unwrap());
        assert!(!h
            .state
            .puppetmaster_rewards
            .three_artifact_quests_complete());
        assert!(h.claim_puppetmaster_artifact(Piece::Legs).unwrap());
        let claimed = h.checkpoint();
        assert!(!h.claim_puppetmaster_artifact(Piece::Weapon).unwrap());
        assert_eq!(h.checkpoint(), claimed);
    }
    #[test]
    fn puppetmaster_merit_spending_respec_is_atomic_shared_pool_and_keeps_acquisition() {
        let mut h = super::super::puppetmaster_actions::fixture(75);
        h.state.merits.earn(20 * crate::merits::POINTS_PER_EXCESS);
        let c = h.state.career;
        let mut b = h.state.puppetmaster_rewards;
        let mut pool = h.state.merits;
        for m in [
            Merit::MeleeSkill,
            Merit::RangedSkill,
            Merit::FineTuning,
            Merit::Optimization,
        ] {
            for _ in 0..5 {
                assert!(b.spend(c, &mut pool, m).unwrap());
            }
        }
        assert_eq!(
            (b.spent_group(1), b.spent_group(2), pool.points()),
            (10, 10, 0)
        );
        let paid = (b, pool);
        assert!(b.spend(c, &mut pool, Merit::MagicSkill).is_err());
        assert_eq!((b, pool), paid);
        assert_eq!(b.respec(c, &mut pool).unwrap(), 20);
        assert_eq!(pool.points(), 20);
        assert!(b.starter_earned());
        assert_eq!(b.spent(), 0);
    }
}
