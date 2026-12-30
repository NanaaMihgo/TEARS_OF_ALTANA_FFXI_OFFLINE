//! Authority-owned Paladin actions. Commands carry intent; the loaded actors,
//! collision, inventory, wallet and career supply all costs and target evidence.
use super::*;
use crate::paladin::{Ability, UseContext};

pub const REPRISAL_PRICE: u32 = 12_000;
const ENDRACION: u32 = 0x010e6061;

impl State {
    fn paladin_has_shield(&self) -> bool {
        self.inventory
            .loadout
            .get(crate::loadout::Slot::Sub)
            .is_some_and(|i| self.inventory.count(i) > 0 && crate::shield_gear::kind(i).is_some())
    }
    /// Authored convenience: Cover chooses the nearest eligible companion.
    /// The real loaded ally must be living, active, within 2.5m and in sight.
    pub fn paladin_cover_member(&self) -> Option<crate::party::Member> {
        self.career
            .party()
            .members()
            .filter(|m| {
                let a = self.party_battle.actor(*m);
                a.hp > 0
                    && a.placed
                    && a.position.distance_squared(self.player.position) <= 2.5 * 2.5
                    && self
                        .collision
                        .segment_hit(a.position + Vec3::Y, self.player.position + Vec3::Y)
                        .is_none()
            })
            .min_by(|a, b| {
                let distance = |m| {
                    self.party_battle
                        .actor(m)
                        .position
                        .distance_squared(self.player.position)
                };
                distance(*a)
                    .total_cmp(&distance(*b))
                    .then_with(|| (*a as u8).cmp(&(*b as u8)))
            })
    }
    pub fn paladin_ability_blocker(&self, ability: Ability) -> Option<&'static str> {
        if !crate::paladin::eligible(self.career, ability, self.paladin_rewards.merits()) {
            return Some("Paladin job level or earned merit required");
        }
        if let Some(reason) = self.special_lifecycle_blocker() {
            return Some(reason);
        }
        if self.party_battle.traits_extra.petrified(0) {
            return Some("Petrified");
        }
        if self.projectile.busy() || self.item_use.busy() || self.paladin.reprisal_cast_ticks() > 0
        {
            return Some("Finish the current action first");
        }
        if self
            .afflictions
            .retry(0, crate::friendly_afflictions::Action::Ability)
            > 0
        {
            return Some("Recovering from paralysis");
        }
        if self.paladin.recast(ability) > 0 {
            return Some("Paladin ability cooldown");
        }
        match ability {
            Ability::Invincible if self.shared_special_recast() > 0 => {
                Some("Special ability cooldown")
            }
            Ability::ShieldBash => {
                if !self.paladin_has_shield() {
                    return Some("Equip a shield");
                }
                if self.selected_hostile_pet.is_some() {
                    return pet_actions::hostile_bash_blocker(self);
                }
                let Some(target) = self.attack_target() else {
                    return Some("Select a hostile target");
                };
                if let Some(reason) = self.encounter_target_blocker(target) {
                    return Some(reason);
                }
                let Some(npc) = self.npcs.iter().find(|n| n.id == target) else {
                    return Some("Select a hostile target");
                };
                if npc.position.distance_squared(self.player.position)
                    > crate::monster_size::melee_reach(target).powi(2)
                    || self
                        .collision
                        .segment_hit(npc.position + Vec3::Y, self.player.position + Vec3::Y)
                        .is_some()
                {
                    Some("Approach the enemy within shield reach and sight")
                } else {
                    None
                }
            }
            Ability::Cover if self.paladin_cover_member().is_none() => {
                Some("Approach a living active companion within 2.5m")
            }
            Ability::Chivalry
                if self.tactical.amount() < 10 || self.magic.mana >= self.resource_caps().mp =>
            {
                Some("Chivalry requires TP and missing MP")
            }
            _ => None,
        }
    }
    pub fn paladin_reprisal_buy_blocker(&self) -> Option<&'static str> {
        if let Some(reason) = self.lifecycle_blocker(true) {
            return Some(reason);
        }
        if self
            .area
            .as_ref()
            .is_none_or(|a| a.binding().scene != crate::campaign::SOUTHERN_SAN_DORIA)
            || !self.npcs.iter().any(|n| {
                n.id == ENDRACION
                    && n.position.distance_squared(self.player.position) <= 2.5 * 2.5
                    && self
                        .collision
                        .segment_hit(n.position + Vec3::Y, self.player.position + Vec3::Y)
                        .is_none()
            })
        {
            return Some("Speak with Endracion in Southern San d'Oria");
        }
        if !self.wallet.enabled() || self.wallet.gil() < REPRISAL_PRICE {
            return Some("Reprisal costs 12,000 gil");
        }
        if self.paladin.reprisal_learned()
            || self.inventory.count(crate::inventory::Item::ReprisalScroll) > 0
        {
            return Some("Reprisal is already learned or carried");
        }
        let mut bag = self.inventory;
        (!bag.add(crate::inventory::Item::ReprisalScroll, 1))
            .then_some("Make one space in your bag")
    }
    pub fn paladin_reprisal_learn_blocker(&self) -> Option<&'static str> {
        if let Some(reason) = self.lifecycle_blocker(false) {
            return Some(reason);
        }
        if self.paladin.reprisal_cast_ticks() > 0 {
            return Some("Finish casting first");
        }
        if self.inventory.count(crate::inventory::Item::ReprisalScroll) == 0 {
            return Some("Carry a Reprisal scroll");
        }
        let mut probe = self.paladin;
        (!probe.learn_reprisal(self.career))
            .then_some("Unlearned Reprisal requires Paladin level61")
    }
    pub fn paladin_reprisal_blocker(&self) -> Option<&'static str> {
        if let Some(reason) = self.standing_lifecycle_blocker() {
            return Some(reason);
        }
        if self.party_battle.traits_extra.petrified(0) {
            return Some("Petrified");
        }
        if self.afflictions.silenced(0) {
            return Some("Silenced");
        }
        if self.projectile.busy() || self.item_use.busy() {
            return Some("Finish the current action first");
        }
        if self
            .inventory
            .loadout
            .get(crate::loadout::Slot::Sub)
            .and_then(crate::shield_gear::kind)
            .is_none()
        {
            return Some("Equip a shield for Reprisal");
        }
        let mut probe = self.paladin;
        (!probe.begin_reprisal(self.career, self.magic.mana, true))
            .then_some("Learn Reprisal at Paladin61, recover its recast and carry 24MP")
    }
}

impl Authority {
    pub(super) fn use_paladin_ability(&mut self, ability: Ability) -> Result<bool, String> {
        if self.state.paladin_ability_blocker(ability).is_some() || self.movement != Vec2::ZERO {
            return Ok(false);
        }
        let mut staged = self.state.clone();
        let context = UseContext {
            ready: true,
            has_shield: staged.paladin_has_shield(),
            enemy: if ability == Ability::ShieldBash {
                staged
                    .selected_hostile_pet
                    .map(|(owner, _)| owner)
                    .or_else(|| staged.attack_target())
            } else {
                staged.attack_target()
            },
            ally: staged.paladin_cover_member().map(|m| m as u32),
            tp: staged.tactical.amount(),
            missing_mp: staged.resource_caps().mp.saturating_sub(staged.magic.mana),
            shared_special_recast: staged.shared_special_recast(),
        };
        let Some(out) = staged.paladin.begin(
            staged.career,
            ability,
            context,
            staged.paladin_rewards.merits(),
        ) else {
            return Ok(false);
        };
        if paralyzed_attempt(&mut staged, 0, crate::friendly_afflictions::Action::Ability) {
            // A paid but paralyzed activation retains its recast without an effect.
            staged.paladin.cancel_effect(ability);
            self.state = staged;
            return Ok(true);
        }
        use crate::gear_mods::{self, Mod};
        let longer = match ability {
            Ability::Cover => (staged.gear_ticks(Mod::CoverSeconds, gear_mods::LONGEST_COVER)
                + 60 * (staged.merit("cover_effect_length") + staged.job_rank("cover_duration")))
            .min(gear_mods::LONGEST_COVER),
            Ability::Rampart => staged.gear_ticks(Mod::RampartSeconds, gear_mods::LONGEST_RAMPART),
            _ => 0,
        };
        staged.paladin.lengthen(ability, longer);
        let bash = gear_mods::add(out.damage, staged.gear(Mod::ShieldBash).max(0));
        if out.tp_cost > 0 {
            staged.tactical.clear();
        }
        staged.magic.mana = staged
            .magic
            .mana
            .saturating_add(out.mp)
            .min(staged.resource_caps().mp);
        if ability == Ability::ShieldBash {
            if staged.selected_hostile_pet.is_some() {
                // The native book supplies its normal paid recast and potency.
                // Its temporary owner placeholder must never become an effect.
                staged.paladin.cancel_effect(ability);
                pet_actions::apply_hostile_bash(&mut staged, bash, out.stun_ticks)?;
            } else {
                let target = out.target.ok_or("Validated Shield Bash target missing")?;
                start_encounter_state(&mut staged, crate::practice::Opponent::Area(target))?;
                let base_damage = staged.opponent_physical(target, bash);
                let damage = staged
                    .practice
                    .as_mut()
                    .map_or(0, |r| r.apply_extra_damage(base_damage));
                enmity_action(&mut staged, target, 0);
                enmity_damage(&mut staged, target, 0, damage);
                hurt_control_target(&mut staged, target, damage > 0);
                staged.area_combat.resolve(staged.practice);
                award_victory(&mut staged)?;
            }
        } else {
            let lasting = if ability == Ability::Invincible {
                100 * staged.job_rank("invincible_effect")
            } else {
                0
            };
            for target in party_action_enemies(&staged) {
                enmity_action(&mut staged, target, 0);
                if lasting > 0 && staged.party_abilities.enabled() {
                    let scene = staged.area.as_ref().map_or(0, |a| a.binding().scene);
                    let population = staged.area.as_ref().map_or(0, |a| a.identity());
                    enmity_ops!(staged).claim(target, 0, lasting, 0, scene, population)?;
                }
            }
        }
        staged.battle.push(
            staged.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(match ability {
                Ability::HolyCircle => "Holy Circle strengthens attacks against undead.",
                Ability::ShieldBash => "Shield Bash strikes and stuns the enemy.",
                Ability::Sentinel => "Sentinel reduces incoming physical damage.",
                Ability::Cover => "Cover protects the nearest living companion.",
                Ability::Rampart => "Rampart raises defense and reduces incoming magic damage.",
                Ability::Invincible => {
                    "Invincible stops incoming physical damage for thirty seconds."
                }
                Ability::Fealty => "Fealty protects against modeled status ailments.",
                Ability::Chivalry => "Chivalry spends all current TP to restore MP.",
            }),
        );
        self.state = staged;
        Ok(true)
    }
    pub(super) fn buy_paladin_reprisal(&mut self) -> Result<bool, String> {
        if self.state.paladin_reprisal_buy_blocker().is_some() || self.movement != Vec2::ZERO {
            return Ok(false);
        }
        let mut staged = self.state.clone();
        if !staged.wallet.debit(REPRISAL_PRICE)
            || !staged
                .inventory
                .add(crate::inventory::Item::ReprisalScroll, 1)
        {
            return Ok(false);
        }
        staged.battle.push(
            staged.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(
                "Purchased Reprisal from Endracion for 12,000 gil.",
            ),
        );
        self.state = staged;
        Ok(true)
    }
    pub(super) fn learn_paladin_reprisal(&mut self) -> Result<bool, String> {
        if self.state.paladin_reprisal_learn_blocker().is_some() || self.movement != Vec2::ZERO {
            return Ok(false);
        }
        let mut staged = self.state.clone();
        if !staged.paladin.learn_reprisal(staged.career)
            || !staged
                .inventory
                .remove(crate::inventory::Item::ReprisalScroll, 1)
        {
            return Ok(false);
        }
        staged.battle.push(
            staged.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent("Learned Reprisal. The scroll is consumed."),
        );
        self.state = staged;
        Ok(true)
    }
    pub(super) fn cast_paladin_reprisal(&mut self) -> Result<bool, String> {
        if self.state.paladin_reprisal_blocker().is_some() || self.movement != Vec2::ZERO {
            return Ok(false);
        }
        let mut staged = self.state.clone();
        if !staged
            .paladin
            .begin_reprisal(staged.career, staged.magic.mana, true)
        {
            return Ok(false);
        }
        staged.magic.mana -= crate::paladin::REPRISAL_MP;
        bard_tempo_actions::paid_spell(
            &mut staged,
            crate::bard_tempo::Channel::Reprisal,
            crate::paladin::REPRISAL_RECAST,
            0,
        )?;
        staged.battle.push(
            staged.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent("Reprisal begins casting; 24 MP spent."),
        );
        self.state = staged;
        Ok(true)
    }
}

/// Called only for an incoming physical hit to a companion, before absorption.
/// Cover never redirects poison, magic, or arbitrary resource costs.
pub(super) fn cover_recipient(state: &State, member: crate::party::Member) -> bool {
    if state.health.hp == 0
        || state.paladin.cover_target() != Some(member as u32)
        || !state.career.party().is_active(member)
    {
        return false;
    }
    let ally = state.party_battle.actor(member);
    ally.hp > 0
        && ally.placed
        && ally.position.distance_squared(state.player.position) <= 2.5 * 2.5
        && state
            .collision
            .segment_hit(ally.position + Vec3::Y, state.player.position + Vec3::Y)
            .is_none()
}

pub(super) fn magic_damage(state: &State, actor: u8, damage: u16) -> u16 {
    if actor != 0 {
        return state.summoner_magic_received(actor, damage);
    }
    // re796: Elemental Sforzo, Fade/Odyllic Subterfuge and One for All.
    let damage = state.expansion_incoming_magic(0, damage);
    state.paladin.incoming_magic(state.magic_def_damage(damage))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::{
        inventory::Item,
        jobs::Job,
        loadout::Slot,
        practice::{Opponent, Round},
    };
    fn fixture(job: crate::jobs::Job) -> Authority {
        let previous = crate::steal::tests::authority_fixture();
        let area = previous.state().area.clone().unwrap();
        let mut h = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            area.binding().scene,
            area,
        )
        .unwrap()
        .with_character_storage()
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_royal_content(true)
        .unwrap()
        .with_stars_content(true)
        .unwrap()
        .with_steal_content(true)
        .unwrap()
        .with_special_content(true)
        .unwrap()
        .with_clouds_content(true)
        .unwrap()
        .with_attribute_content(true)
        .unwrap()
        .with_physical_content(true)
        .unwrap()
        .with_bard_content(true)
        .unwrap()
        .with_bard_tempo_content(true)
        .unwrap();
        let mut cp = previous.checkpoint();
        {
            let cp = cp.data_mut();
            cp.career
                .change_main(
                    job,
                    crate::jobs::ChangeContext {
                        at_job_change_location: true,
                        alive: true,
                        ..Default::default()
                    },
                    crate::job_content::rules_for(cp.career).unwrap(),
                )
                .unwrap();
        }
        {
            let cp = cp.data_mut();
            cp.career
                .award(
                    crate::campaign::progression()
                        .unwrap()
                        .threshold(35)
                        .unwrap(),
                    crate::job_content::rules_for(cp.career).unwrap(),
                )
                .unwrap();
        }
        {
            let cp = cp.data_mut();
            cp.health.hp = crate::resources::caps(cp.career).hp - 20;
        }
        {
            let cp = cp.data_mut();
            cp.magic.mana = crate::resources::caps(cp.career).mp.saturating_sub(11);
        }
        {
            let cp = cp.data_mut();
            cp.special.adopt(cp.career, true).unwrap();
        }
        h.restore(cp.clone()).unwrap();
        h
    }
    fn send(h: &mut Authority, command: Command) -> bool {
        h.receive(
            &Request {
                sequence: h.next_sequence(),
                command,
            }
            .encode()
            .unwrap(),
        )
        .unwrap()
    }
    fn advance(h: &mut Authority, ticks: u16) {
        for _ in 0..ticks {
            h.advance(1. / 60.).unwrap();
        }
    }
    pub(in crate::authority) fn reprisal_fixture() -> Authority {
        let mut h = fixture(Job::Paladin);
        h.state.career.unlock_first_limit_break().unwrap();
        h.state.career.unlock_mountains().unwrap();
        h.state.career.unlock_crests().unwrap();
        h.state.career.unlock_clouds().unwrap();
        // Use the same completed prerequisite states as the established Stars
        // authority fixture, through its public strict codec. This fixture
        // supplies cap70 prerequisites; the trial tests prove earning them.
        let mut limit = [0; crate::limit_break::RECORD_SIZE];
        limit[..8].copy_from_slice(b"FFXILIMT");
        limit[8..12].copy_from_slice(&4u32.to_le_bytes());
        limit[12..16]
            .copy_from_slice(&(crate::limit_break::QUEST_ID | (2 << 8) | (15 << 10)).to_le_bytes());
        let identity = crate::limit_break::identity()
            ^ crate::limit_break::mountains::identity()
            ^ crate::limit_break::crests::identity()
            ^ crate::limit_break::clouds::identity();
        limit[16..24].copy_from_slice(&identity.to_le_bytes());
        limit[24] = 2;
        limit[25] = 2 | (7 << 2);
        limit[26..32].copy_from_slice(&[2 | (7 << 2) | (5 << 5), 15, 0, 0, 0, 0]);
        h.state.limit_break = crate::limit_break::Progress::decode(&limit, h.state.career).unwrap();
        h.state.clouds_available = true;
        let target = crate::campaign::progression()
            .unwrap()
            .threshold(61)
            .unwrap();
        let current = h.state.career.xp_of(Job::Paladin);
        h.state
            .career
            .award(
                target - current,
                crate::job_content::rules_for(h.state.career).unwrap(),
            )
            .unwrap();
        h.state.magic.mana = h.state.resource_caps().mp;
        h.state.health.hp = h.state.resource_caps().hp;
        assert!(h.state.inventory.add(Item::LauanShield, 1));
        assert!(h
            .state
            .inventory
            .equip_slot(Slot::Sub, Some(Item::LauanShield), h.state.career));
        h.state.player.position = Vec3::new(-10., 0., 0.);
        h
    }
    fn learn_and_cast_reprisal(h: &mut Authority) {
        assert!(h.state.inventory.add(Item::ReprisalScroll, 1));
        assert_eq!(h.state.item_use_blocker(Item::ReprisalScroll), None);
        assert_eq!(
            item_use_command(Item::ReprisalScroll),
            Some(Command::LearnPaladinReprisal)
        );
        assert!(
            send(h, Command::LearnPaladinReprisal),
            "{:?}",
            h.state.paladin_reprisal_learn_blocker()
        );
        assert_eq!(h.state.inventory.count(Item::ReprisalScroll), 0);
        let mana = h.state.magic.mana;
        assert!(
            send(h, Command::CastPaladinReprisal),
            "{:?}",
            h.state.paladin_reprisal_blocker()
        );
        assert_eq!(h.state.magic.mana, mana - crate::paladin::REPRISAL_MP);
        assert_eq!(
            h.state.paladin.reprisal_cast_ticks(),
            crate::paladin::REPRISAL_CAST
        );
    }
    /// Schedule a real impact on the next host tick and pick an existing saved
    /// stream position which lands. This avoids a flaky probability assertion.
    fn arm_incoming(h: &mut Authority) {
        let actor = 0x01093199;
        h.state.player.position = Vec3::new(0.8, 0., 0.);
        let mut round =
            Round::for_career(Opponent::Area(actor), h.state.health.hp, h.state.career).unwrap();
        round.enemy_swing = Some(14);
        h.state.practice = Some(round);
        for _ in 0..512 {
            let mut probe = h.state.clone();
            if crate::melee_skills::enemy_check(&mut probe, round, None, true, false) {
                return;
            }
            h.state.tactical.skills.roll(100);
        }
        panic!("saved stream contains no landed incoming strike");
    }
    #[test]
    fn ordinary_paladin_commands_pay_once_and_refuse_paused_or_wrong_job() {
        let mut h = fixture(crate::jobs::Job::Paladin);
        let before = h.checkpoint();
        assert!(send(&mut h, Command::UsePaladinAbility(Ability::Sentinel)));
        assert_eq!(h.state.paladin.incoming_physical(100), 50);
        assert!(h.state.paladin.recast(Ability::Sentinel) > 0);
        let paid = h.checkpoint();
        assert!(!send(&mut h, Command::UsePaladinAbility(Ability::Sentinel)));
        assert_eq!(h.checkpoint(), paid);
        assert_ne!(before.paladin, paid.paladin);
        let mut resumed = fixture(crate::jobs::Job::Paladin);
        resumed.restore(paid.clone()).unwrap();
        assert_eq!(resumed.state.paladin, h.state.paladin);
        let mut wrong = fixture(crate::jobs::Job::Warrior);
        assert!(!send(
            &mut wrong,
            Command::UsePaladinAbility(Ability::Invincible)
        ));
        h.state.paused = true;
        assert!(!send(
            &mut h,
            Command::UsePaladinAbility(Ability::Invincible)
        ));
    }

    #[test]
    fn paladin_scroll_level_learning_and_paid_cast_survive_authority_restore() {
        use crate::spellbook::{Scroll, Spell};
        let mut h = fixture(crate::jobs::Job::Paladin);
        h.state.career = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Paladin,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        assert!(h.state.inventory.add(Scroll::CureII.item(), 1));
        let before = h.checkpoint();
        assert!(!send(&mut h, Command::LearnRealScroll(Scroll::CureII)));
        assert_eq!(
            h.checkpoint(),
            before,
            "low-level refusal must not consume the scroll"
        );
        h.state
            .career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(17)
                    .unwrap(),
                crate::job_content::rules_for(h.state.career).unwrap(),
            )
            .unwrap();
        let caps = h.state.resource_caps();
        h.state.magic.mana = caps.mp;
        h.state.health.hp = caps.hp.saturating_sub(100);
        assert!(send(&mut h, Command::LearnRealScroll(Scroll::CureII)));
        assert_eq!(h.state.inventory.count(Scroll::CureII.item()), 0);
        let mana = h.state.magic.mana;
        assert!(send(&mut h, Command::CastReal(Spell::CureII)));
        let pending = h.checkpoint();
        assert!(pending.real_magic.cast().is_some());
        assert!(pending.magic.mana < mana);
        let mut resumed = fixture(crate::jobs::Job::Paladin);
        resumed.restore(pending.clone()).unwrap();
        for _ in 0..240 {
            h.advance(1. / 60.).unwrap();
            resumed.advance(1. / 60.).unwrap();
        }
        assert_eq!(h.checkpoint(), resumed.checkpoint());
        assert!(h.state.health.hp > pending.health.hp);
        assert!(h.state.real_magic.cast().is_none());
        let complete = h.checkpoint();
        for _ in 0..10 {
            h.advance(1. / 60.).unwrap();
        }
        assert_eq!(
            h.state.health.hp, complete.health.hp,
            "restored paid cast resolves once"
        );
    }
    #[test]
    fn reprisal_command_learns_spends_and_continues_one_paid_completion() {
        let mut low = fixture(Job::Paladin);
        assert!(low.state.inventory.add(Item::ReprisalScroll, 1));
        let before = low.checkpoint();
        assert!(!send(&mut low, Command::LearnPaladinReprisal));
        assert_eq!(low.checkpoint(), before);
        let mut h = reprisal_fixture();
        learn_and_cast_reprisal(&mut h);
        let mana = h.state.magic.mana;
        advance(&mut h, 29);
        let pending = h.checkpoint();
        let mut resumed = reprisal_fixture();
        resumed.restore(pending.clone()).unwrap();
        advance(&mut h, 31);
        advance(&mut resumed, 31);
        assert_eq!(h.checkpoint(), resumed.checkpoint());
        assert_eq!(h.state.paladin.reprisal_cast_ticks(), 0);
        assert_eq!(
            h.state.paladin.reprisal_remaining(),
            crate::paladin::REPRISAL_DURATION
        );
        assert_eq!(h.state.magic.mana, mana);
        assert!(!send(&mut h, Command::CastPaladinReprisal));
        advance(&mut h, 1);
        assert_eq!(
            h.state.paladin.reprisal_remaining(),
            crate::paladin::REPRISAL_DURATION - 1
        );
    }
    #[test]
    fn reprisal_final_cast_tick_takes_normal_damage_before_effect_completion() {
        let mut h = reprisal_fixture();
        learn_and_cast_reprisal(&mut h);
        advance(&mut h, 59);
        assert_eq!(h.state.paladin.reprisal_cast_ticks(), 1);
        let mana = h.state.magic.mana;
        arm_incoming(&mut h);
        let hp = h.state.health.hp;
        advance(&mut h, 1);
        assert!(
            h.state.health.hp < hp,
            "fixture must deliver actual incoming HP damage"
        );
        assert_eq!(h.state.paladin.reprisal_cast_ticks(), 0);
        assert_eq!(
            h.state.paladin.reprisal_remaining(),
            0,
            "last-tick damage cancels the paid cast"
        );
        assert_eq!(
            h.state.magic.mana,
            mana + crate::paladin::REPRISAL_MP,
            "interruption returns the MP"
        );
        assert_eq!(h.state.paladin.reprisal_recast(), 0);
    }
    #[test]
    fn reprisal_reflection_uses_the_effect_at_impact_before_cast_completion_or_expiry() {
        for expired in [false, true] {
            let mut h = reprisal_fixture();
            learn_and_cast_reprisal(&mut h);
            advance(&mut h, if expired { 60 } else { 59 });
            if expired {
                let mut bytes = h.state.paladin.encode();
                bytes[74..76].copy_from_slice(&1u16.to_le_bytes());
                h.state.paladin = crate::paladin::State::decode(&bytes).unwrap();
            }
            let opponent = crate::practice::Opponent::Area(0x01093199);
            start_encounter_state(&mut h.state, opponent).unwrap();
            let hp = h.state.practice.unwrap().enemy_hp;
            h.state.battle = crate::battle::Feed::default();
            h.state.battle.push(
                h.state.clock.ticks(),
                crate::battle::Kind::ShieldBlocked {
                    opponent,
                    amount: 100,
                },
            );
            let at_impact = h.state.paladin;
            h.state.paladin.tick(h.state.career, true);
            settle_paladin_blocks(&mut h.state, at_impact).unwrap();
            assert_eq!(
                hp - h.state.practice.unwrap().enemy_hp,
                if expired { 25 } else { 0 }
            );
        }
    }
    #[test]
    fn reprisal_movement_silence_and_sleep_cancel_without_refunding_payment() {
        for mode in 0..3 {
            let mut h = reprisal_fixture();
            learn_and_cast_reprisal(&mut h);
            let mana = h.state.magic.mana;
            if mode == 0 {
                assert!(send(
                    &mut h,
                    Command::Input {
                        movement: Vec2::Y,
                        yaw: 0.
                    }
                ));
            } else if mode == 1 {
                h.state.afflictions.adopt(h.state.career, true).unwrap();
                assert!(h.state.afflictions.apply(
                    0,
                    crate::friendly_afflictions::Effect::Silence,
                    600
                ));
            } else {
                // The same trusted player status written by the live Maat
                // spell producer; the host must cancel before completion.
                h.state.maat.sleep_player();
            }
            advance(&mut h, 1);
            assert_eq!(h.state.paladin.reprisal_cast_ticks(), 0, "mode{mode}");
            assert_eq!(h.state.paladin.reprisal_remaining(), 0, "mode{mode}");
            assert_eq!(
                h.state.magic.mana,
                mana + crate::paladin::REPRISAL_MP,
                "mode{mode} returns the MP"
            );
            assert_eq!(h.state.paladin.reprisal_recast(), 0);
        }
    }
    #[test]
    fn sentinel_and_invincible_change_actual_melee_and_leave_magic_damage_unchanged() {
        let mut plain = fixture(Job::Paladin);
        let mut sentinel = fixture(Job::Paladin);
        let mut invincible = fixture(Job::Paladin);
        assert!(send(
            &mut sentinel,
            Command::UsePaladinAbility(Ability::Sentinel)
        ));
        assert!(send(
            &mut invincible,
            Command::UsePaladinAbility(Ability::Invincible)
        ));
        for h in [&mut plain, &mut sentinel, &mut invincible] {
            arm_incoming(h);
        }
        let hp = plain.state.health.hp;
        advance(&mut plain, 1);
        advance(&mut sentinel, 1);
        advance(&mut invincible, 1);
        let raw = hp - plain.state.health.hp;
        assert!(raw > 0, "the ordinary incoming strike landed");
        assert_eq!(hp - sentinel.state.health.hp, raw / 2);
        assert_eq!(invincible.state.health.hp, hp);
        let mut amounts = Vec::new();
        for h in [&mut plain, &mut sentinel, &mut invincible] {
            let hp = h.state.health.hp;
            apply_enemy_magic_event(
                &mut h.state,
                crate::battle_magic::Event::Impact(
                    0x01093199,
                    crate::battle_magic::Spell::Stone,
                    0,
                    100,
                ),
            );
            amounts.push(hp - h.state.health.hp);
        }
        assert!(amounts[0] > 0);
        assert_eq!(
            amounts, [amounts[0]; 3],
            "physical abilities do not reduce incoming magic"
        );
    }
    #[test]
    fn cover_changes_only_the_physical_recipient_and_retains_the_magic_victim() {
        use crate::party::Member;
        let mut h = fixture(Job::Paladin);
        let member = Member::SanDoriaGuardian;
        h.state
            .career
            .recruit_companion(Member::SanDoriaHealer)
            .unwrap();
        h.state.career.recruit_companion(member).unwrap();
        h.state.career.invite_companion(member).unwrap();
        h.state.party_battle = crate::party_battle::State::adopt(h.state.career).unwrap();
        let scene = h.state.area.as_ref().unwrap().binding().scene;
        h.state.party_battle.move_members(
            &h.state.collision,
            h.state.career.party(),
            crate::party_battle::Movement {
                scene,
                owner: h.state.player.position,
                enemy: None,
                enemy_reach: crate::monster_size::DEFAULT_REACH,
                asleep: [false; 6],
                engaged: true,
            },
            &[],
            &mut std::collections::BTreeMap::new(),
        );
        let ally = h.state.party_battle.actor(member);
        assert!(ally.placed);
        h.state.player.position = ally.position - Vec3::Z;
        // EAB1's authored threat book is the live source of enemy victims.
        h.state
            .party_battle
            .attributes
            .adopt(h.state.career, h.state.inventory, true)
            .unwrap();
        h.state
            .party_battle
            .physical
            .adopt(
                h.state.career,
                h.state.party_battle.attributes,
                h.state.tactical.skills,
                true,
            )
            .unwrap();
        h.state
            .party_abilities
            .adopt(
                h.state.career,
                h.state.party_battle.physical,
                h.state.tactical.abilities,
                true,
            )
            .unwrap();
        let actor = 0x01093199;
        start_encounter_state(&mut h.state, crate::practice::Opponent::Area(actor)).unwrap();
        let population = h.state.area.as_ref().unwrap().identity();
        h.state
            .enmity
            .claim(actor, member as u8, 100, 100, scene, population)
            .unwrap();
        assert_eq!(party_defender_for(&h.state, actor), Some(member));
        // The line drawn in the world follows the same enmity.
        assert_eq!(
            h.state.monster_target(actor),
            Some(crate::pets::Recipient::Companion(member))
        );
        assert_eq!(h.state.monster_target(actor + 1), None);
        assert_eq!(physical_party_defender_for(&h.state, actor), Some(member));
        assert!(
            send(&mut h, Command::UsePaladinAbility(Ability::Cover)),
            "{:?}",
            h.state.paladin_ability_blocker(Ability::Cover)
        );
        assert_eq!(h.state.paladin.cover_target(), Some(member as u32));
        assert_eq!(
            party_defender_for(&h.state, actor),
            Some(member),
            "general spell/status victim stays the threatened ally"
        );
        assert_eq!(
            physical_party_defender_for(&h.state, actor),
            None,
            "the covering player receives physical hits"
        );
    }
}
