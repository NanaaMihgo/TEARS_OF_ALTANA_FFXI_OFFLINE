//! Paid Dark Knight scroll and spell intents. Live loaded actors, collision,
//! career and resource pools supply evidence; commands carry only spell IDs.
use super::*;
use crate::dark_magic::{CastContext, Resolution, Spell};

impl State {
    pub fn dark_magic_buy_blocker(&self, spell: Spell) -> Option<&'static str> {
        if let Some(reason) = self.lifecycle_blocker(true) {
            return Some(reason);
        }
        if self.area.as_ref().is_none_or(|a| {
            a.binding().scene != crate::campaign::SOUTHERN_SAN_DORIA
                || a.binding().area_ordinal != crate::dark_magic::SUPPLIER_AREA
                || a.actor(crate::dark_magic::SUPPLIER)
                    .is_none_or(|a| a.role != crate::area::Role::Interactable)
        }) || !self.npcs.iter().any(|n| {
            n.id == crate::dark_magic::SUPPLIER
                && n.position.distance_squared(self.player.position) <= 2.5 * 2.5
                && self
                    .collision
                    .segment_hit(n.position + Vec3::Y, self.player.position + Vec3::Y)
                    .is_none()
        }) {
            return Some("Speak with Endracion in Southern San d'Oria");
        }
        if !self.wallet.enabled() || self.wallet.gil() < spell.definition().price {
            return Some("Not enough gil for this dark magic scroll");
        }
        if self.dark_magic.learned(spell) || self.inventory.count(spell.scroll_item()) > 0 {
            return Some("This dark spell is already learned or carried");
        }
        let mut bag = self.inventory;
        (!bag.add(spell.scroll_item(), 1)).then_some("Make one space in your bag")
    }
    pub fn dark_magic_learn_blocker(&self, spell: Spell) -> Option<&'static str> {
        if let Some(reason) = self.lifecycle_blocker(false) {
            return Some(reason);
        }
        if self.dark_magic.cast().is_some() {
            return Some("Finish casting first");
        }
        if self.inventory.count(spell.scroll_item()) == 0 {
            return Some("Carry this dark magic scroll");
        }
        let mut probe = self.dark_magic;
        (!probe.learn(self.career, spell))
            .then_some("Unlearned spell requires its native Dark Knight main-job level")
    }
    pub fn dark_magic_cast_blocker(&self, spell: Spell) -> Option<&'static str> {
        if self.selected_hostile_pet.is_some() {
            return self.pet_dark_spell_blocker(spell);
        }
        // A swing in progress gives way to the spell (`cast_actions`).
        if let Some(reason) = self
            .standing_lifecycle_blocker()
            .filter(|r| *r != cast_actions::STRIKING)
        {
            return Some(reason);
        }
        if self.shop.is_some() {
            return Some("Close supplies first");
        }
        if self.afflictions.silenced(0) {
            return Some("Silenced");
        }
        if self.party_battle.traits_extra.petrified(0) {
            return Some("Petrified");
        }
        if self.projectile.busy() || self.item_use.busy() || self.medicine.locked(0) {
            return Some("Finish the current action first");
        }
        if self.special.actor(0).aftercast() > 0 || self.after_cast() {
            return Some("Recovering after spellcasting");
        }
        if self
            .afflictions
            .retry(0, crate::friendly_afflictions::Action::Spell)
            > 0
        {
            return Some("Recovering from paralysis");
        }
        if !self.career.real_casts_enabled() || self.career.campaign().is_none() {
            return Some("Campaign real-cast rules required");
        }
        if !self.dark_magic.learned(spell) {
            return Some("Learn this dark magic spell first");
        }
        if !crate::dark_magic::eligible(self.career, spell) {
            return Some("Dark Knight main/support level is too low");
        }
        if self.dark_magic.recast(spell) > 0 {
            return Some("Dark spell recast is recovering");
        }
        if self.magic.mana < spell.definition().mp {
            return Some("Not enough MP");
        }
        if self.area.as_ref().is_none_or(|a| a.binding().scene == 0) {
            return Some("A loaded campaign area is required");
        }
        if spell.hostile() {
            if let Some(reason) = self.real_damage_target_blocker(20.) {
                return Some(reason);
            }
            let target = self.attack_target().unwrap();
            if control_position(self, target).is_none_or(|p| {
                p.distance(self.player.position) > 20.
                    || self
                        .collision
                        .segment_hit(p + Vec3::Y, self.player.position + Vec3::Y)
                        .is_some()
            }) {
                return Some("Target is out of range or sight");
            }
        }
        None
    }
}

impl Authority {
    pub(super) fn buy_dark_scroll(&mut self, spell: Spell) -> Result<bool, String> {
        if self.state.dark_magic_buy_blocker(spell).is_some() || self.movement != Vec2::ZERO {
            return Ok(false);
        }
        let mut staged = self.state.clone();
        if !staged.wallet.debit(spell.definition().price)
            || !staged.inventory.add(spell.scroll_item(), 1)
        {
            return Ok(false);
        }
        staged.battle.push(
            staged.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent("Purchased a dark magic scroll from Endracion."),
        );
        self.state = staged;
        Ok(true)
    }
    pub(super) fn learn_dark_scroll(&mut self, spell: Spell) -> Result<bool, String> {
        if self.state.dark_magic_learn_blocker(spell).is_some() || self.movement != Vec2::ZERO {
            return Ok(false);
        }
        let mut staged = self.state.clone();
        if !staged.dark_magic.learn(staged.career, spell)
            || !staged.inventory.remove(spell.scroll_item(), 1)
        {
            return Ok(false);
        }
        staged.battle.push(
            staged.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent("Learned dark magic. One scroll consumed."),
        );
        self.state = staged;
        Ok(true)
    }
    pub(super) fn cast_dark_magic(&mut self, spell: Spell) -> Result<bool, String> {
        if self.state.selected_hostile_pet.is_some() {
            return self.begin_pet_dark_spell(spell);
        }
        if self.state.dark_magic_cast_blocker(spell).is_some() || self.movement != Vec2::ZERO {
            return Ok(false);
        }
        if paralyzed_attempt(
            &mut self.state,
            0,
            crate::friendly_afflictions::Action::Spell,
        ) {
            return Ok(true);
        }
        let mut staged = self.state.clone();
        let target = if spell.hostile() {
            staged.attack_opponent()
        } else {
            None
        };
        // Dread Spikes has no hostile resistance roll and preserves the armed
        // earned seal for the next applicable spell.
        let sealed = staged
            .dark_knight
            .consume_dark_seal(staged.career, spell.hostile());
        if !staged.dark_magic.begin(
            staged.career,
            spell,
            CastContext {
                ready: true,
                mana: staged.magic.mana,
                scene: staged.area.as_ref().unwrap().binding().scene,
                target: target.map(|t| t.npc_id()),
                sealed,
            },
        ) {
            return Ok(false);
        }
        staged.magic.mana -= spell.definition().mp;
        bard_tempo_actions::paid_spell(
            &mut staged,
            crate::bard_tempo::Channel::Dark(spell),
            u32::from(spell.definition().recast_ticks),
            spell.definition().spell_id,
        )?;
        hurry(&mut staged, spell)?;
        // Retain paid recovery and auto-attack intent, while a newly paid cast
        // cannot carry a simultaneous ordinary strike into its channel.
        if let Some(round) = &mut staged.practice {
            round.player_swing = None;
        }
        staged.thf.break_hide();
        staged.battle.push(
            staged.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(
                "Dark magic begins casting. MP and recast are paid.",
            ),
        );
        self.state = staged;
        if let Some(target) = target {
            self.start_encounter(target)?;
        }
        Ok(true)
    }
}

/// Fast Cast on the dark magic just paid for.
pub(super) fn hurry(s: &mut State, spell: Spell) -> Result<(), String> {
    let percent = s.fast_cast();
    s.dark_magic.hurry(percent);
    bard_tempo_actions::hurried(
        s,
        crate::bard_tempo::Channel::Dark(spell),
        spell.definition().spell_id,
        u32::from(s.dark_magic.recast(spell)),
    )
}
/// Parent calls after incoming physical hits and their interruption checks.
/// The release rechecks its original scene/actor, range, sight, survival and
/// immunity. No current selection can redirect an already paid cast.
pub(super) fn tick_dark_magic(state: &mut State, spell_clock: bool) -> Result<(), String> {
    let master = super::master_completion::pending(state);
    let scene = state.area.as_ref().map_or(0, |a| a.binding().scene);
    if let Some((source_scene, target)) = state.dark_magic.transfer_source() {
        if source_scene != scene || state.round_for_actor(target).is_none_or(|r| !r.active()) {
            state.dark_magic.clear_transfers();
        }
    }
    if let Some((source_scene, target)) = state.dark_magic.enemy_tp_source() {
        if source_scene != scene || state.round_for_actor(target).is_none_or(|r| !r.active()) {
            state.dark_magic.clear_enemy_tp();
        }
    }
    if state.moving
        || state.player_asleep()
        || state.afflictions.silenced(0)
        || state.party_battle.traits_extra.petrified(0)
        || state.player.motion.airborne()
    {
        state.dark_magic.cancel();
    }
    let Some(impact) = state.dark_magic.tick_with_clock(
        state.career,
        state.health.hp > 0,
        state.paused,
        spell_clock,
    ) else {
        return Ok(());
    };
    let base_max_hp = state
        .resource_caps()
        .hp
        .saturating_sub(state.dark_magic.max_hp_bonus());
    if !impact.spell.hostile() {
        let completed = state.dark_magic.resolve(
            impact,
            state.career,
            Resolution {
                landed: impact.scene == scene && state.health.hp > 0,
                base_max_hp: state.resource_caps().hp,
                ..Default::default()
            },
        );
        if completed.is_some() {
            super::train_magic(state, impact.spell.definition().spell_id, None);
            if let Some(action) = master {
                super::wyvern_actions::master_completed(state, action)?;
            }
        }
        return Ok(());
    }
    let target = impact.target.unwrap_or(0);
    let round = state.round_for_actor(target).filter(|r| r.active());
    let position = control_position(state, target);
    let reaches = impact.scene == scene
        && state.health.hp > 0
        && state.encounter_target_blocker(target).is_none()
        && position.is_some_and(|p| {
            p.distance(state.player.position) <= 20.
                && state
                    .collision
                    .segment_hit(p + Vec3::Y, state.player.position + Vec3::Y)
                    .is_none()
        });
    let Some(mut round) = round.filter(|_| reaches) else {
        if state
            .dark_magic
            .resolve(impact, state.career, Resolution::default())
            .is_some()
        {
            if let Some(action) = master {
                super::wyvern_actions::master_completed(state, action)?;
            }
        }
        return Ok(());
    };
    super::concealment_actions::shed(state, super::concealment_actions::Shed::Detectable);
    super::aggro_actions::landed(state, target);
    let immune = crate::control_magic::undead(round) && impact.spell == Spell::DrainII;
    let sealed = if impact.sealed {
        crate::dark_magic::DARK_SEAL_ACCURACY as i16
    } else {
        0
    };
    let bonus = sealed
        + super::bard_enfeebling_actions::dark_bonus(
            state,
            crate::pets::Target::Enemy(round.opponent.npc_id()),
            impact.spell,
        );
    let native = impact.spell.definition().spell_id;
    let landing = super::magic_landing(state, native, round, bonus, false);
    let divisor = if immune {
        0
    } else {
        super::magic_divisor(state, landing)
    };
    state.spend_elemental_seal(native);
    let mut amount = 0;
    if divisor > 0 {
        amount = if let Some(stat) = impact.spell.stat() {
            let fighter = crate::physical::enemy(state, round);
            if stat == crate::dark_magic::Stat::Accuracy {
                fighter.accuracy
            } else {
                fighter.stats.0[stat as usize].saturating_sub(1)
            }
        } else if impact.spell == Spell::AbsorbTp {
            state
                .dark_magic
                .enemy_tp(scene, target)
                .min(crate::tactical::MAX_TP.saturating_sub(state.tactical.amount()))
                / u16::from(divisor)
        } else {
            let power = puppetmaster_feedback_shared::spell_power(
                state,
                crate::pets::Target::Enemy(target),
                crate::spellbook::Spell::Drain,
                impact.spell.potency(state.career),
            );
            let damage = state.gear_drain(power) / u16::from(divisor);
            round.support_magic_damage(damage)
        };
    }
    let result = state.dark_magic.resolve(
        impact,
        state.career,
        Resolution {
            landed: divisor > 0,
            partial_resist: divisor > 1,
            amount,
            missing_hp: base_max_hp.saturating_sub(state.health.hp),
            base_max_hp,
        },
    );
    if let Some(result) = result {
        if let Some(stat) = impact.spell.stat().filter(|_| result.amount > 0) {
            let more = state.gear_ticks(
                crate::gear_mods::Mod::AbsorbSeconds,
                crate::gear_mods::LONGEST_ABSORB,
            );
            state.dark_magic.lengthen_absorb(stat, more);
        }
        if impact.spell == Spell::DrainII {
            state.gear_occult_acumen(impact.spell.definition().mp, result.amount);
        }
        match impact.spell {
            Spell::AbsorbTp => state.tactical.weapon_skill_return(result.amount),
            Spell::DrainII if result.amount > 0 => {
                let hp_before = state.health.hp;
                state
                    .health
                    .heal_for_cap(result.healing, state.resource_caps().hp);
                enmity_damage(state, target, 0, result.amount);
                enmity_heal(state, 0, state.health.hp - hp_before);
                hurt_control_target(state, target, true);
                state.party_battle.player_hit(result.amount);
                round.player_hp = state.health.hp;
                store_control_round(state, round)?;
                if !round.active() {
                    state.dark_magic.spend_enemy_tp(scene, target);
                    if state.dark_magic.transfer_source() == Some((scene, target)) {
                        state.dark_magic.clear_transfers();
                    }
                }
                award_control_secondary(state, round)?;
            }
            _ => {}
        }
        if impact.spell != Spell::DrainII || result.amount == 0 {
            enmity_action(state, target, 0);
        }
    }
    if result.is_some() {
        super::train_magic(state, impact.spell.definition().spell_id, Some(round));
        if let Some(action) = master {
            super::wyvern_actions::master_completed(state, action)?;
        }
    }
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::LimitBreakEvent(if divisor == 0 {
            "Dark magic was resisted or the enemy was immune."
        } else {
            "Dark magic resolves against its original enemy."
        }),
    );
    Ok(())
}

#[cfg(test)]
mod auxiliary_casting_tests {
    use super::*;
    use crate::jobs::{Career, Job};

    fn caster(job: Job) -> Authority {
        let mut authority = crate::steal::tests::authority_fixture();
        let mut career =
            Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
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
                    .threshold(75)
                    .unwrap(),
                crate::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        authority.state.career = career;
        authority.state.practice = None;
        authority.state.auto_attack = None;
        authority.state.inventory.equip(None, career);
        authority.state.magic = crate::magic::Magic::default();
        authority.state.health.hp = authority.state.resource_caps().hp;
        authority.state.magic.mana = authority.state.resource_caps().mp - 1;
        authority
    }
    fn send(authority: &mut Authority, command: Command) -> bool {
        authority
            .receive(
                &Request {
                    sequence: authority.next_sequence(),
                    command,
                }
                .encode()
                .unwrap(),
            )
            .unwrap()
    }

    #[test]
    fn dark_magic_and_reprisal_paid_casts_suppress_an_imminent_idle_mp_pulse() {
        for job in [Job::DarkKnight, Job::Paladin] {
            let mut authority = caster(job);
            let cap = authority.state.resource_caps().mp;
            for _ in 0..119 {
                authority.state.magic.tick_for_cap(false, false, cap);
            }
            let command = if job == Job::DarkKnight {
                assert!(authority
                    .state
                    .dark_magic
                    .learn(authority.state.career, Spell::DreadSpikes));
                Command::CastDark(Spell::DreadSpikes)
            } else {
                assert!(authority
                    .state
                    .paladin
                    .learn_reprisal(authority.state.career));
                let shield = crate::inventory::Item::LauanShield;
                assert!(authority.state.inventory.add(shield, 1));
                assert!(authority.state.inventory.equip_slot(
                    crate::loadout::Slot::Sub,
                    Some(shield),
                    authority.state.career
                ));
                Command::CastPaladinReprisal
            };
            let before = authority.state.magic.mana;
            assert!(send(&mut authority, command));
            let paid = authority.state.magic.mana;
            assert!(paid < before);
            authority.advance(1. / 60.).unwrap();
            assert_eq!(
                authority.state.magic.mana, paid,
                "{job:?} must not gain the idle pulse while its paid cast is pending"
            );
        }
    }

    /// Fast Cast shortens dark magic too, its bar runs to the real end, and a
    /// save in the middle of the cast still loads.
    #[test]
    fn fast_cast_shortens_dark_magic_and_its_bar() {
        use crate::authority::gear_actions::given;
        use crate::gear_mods::Mod;
        let cast = |percent: i32| {
            given::during(&[(Mod::FastCast, percent)], || {
                let mut h = caster(Job::DarkKnight);
                let career = h.state.career;
                assert!(h.state.dark_magic.learn(career, Spell::DreadSpikes));
                assert!(send(&mut h, Command::CastDark(Spell::DreadSpikes)));
                let (_, left, whole) = h.state.other_cast_left().unwrap();
                assert_eq!(left, whole);
                let shown = h.state.other_magic().unwrap();
                assert_eq!(
                    (shown.spell, shown.left),
                    (Spell::DreadSpikes.native(), left)
                );
                let saved = h.state.dark_magic;
                assert_eq!(
                    crate::dark_magic::State::decode(&saved.encode()).unwrap(),
                    saved
                );
                let mut n = 0;
                while h.state.dark_magic.cast().is_some_and(|c| c.remaining > 0) {
                    h.advance(1. / 60.).unwrap();
                    n += 1;
                    assert!(n < 5000);
                }
                (n, whole)
            })
        };
        let (slow, bar) = cast(0);
        assert_eq!(bar, Spell::DreadSpikes.definition().cast_ticks);
        let (fast, short) = cast(50);
        assert_eq!(short, bar - bar / 2);
        assert_eq!(slow - fast, bar - short);
    }

    #[test]
    fn dark_magic_suspends_auto_attack_until_after_paid_completion() {
        let mut authority = caster(Job::DarkKnight);
        assert!(authority
            .state
            .dark_magic
            .learn(authority.state.career, Spell::DreadSpikes));
        authority.state.player.position = Vec3::new(0.8, 0., 0.);
        assert!(send(
            &mut authority,
            Command::SelectTarget(Some(0x01093199))
        ));
        assert!(send(&mut authority, Command::Engage));
        assert!(send(&mut authority, Command::CastDark(Spell::DreadSpikes)));
        let target = authority.state.practice.unwrap().enemy_hp;
        // The ordinary encounter's opening wind-up keeps its first impact
        // outside this cast interval; no private timer bypass is needed.
        assert!(
            crate::campaign_timing::enemy_recovery(authority.state.career)
                >= Spell::DreadSpikes.definition().cast_ticks
        );
        for _ in 0..Spell::DreadSpikes.definition().cast_ticks {
            authority.advance(1. / 60.).unwrap();
            assert!(authority.state.practice.unwrap().player_swing.is_none());
            assert_eq!(authority.state.practice.unwrap().enemy_hp, target);
        }
        assert!(authority.state.dark_magic.cast().is_none());
        assert!(authority.state.dark_magic.dread_pool() > 0);
        authority.advance(1. / 60.).unwrap();
        assert!(
            authority.state.practice.unwrap().player_swing.is_some(),
            "the retained auto-attack intent resumes after the paid channel completes"
        );
    }
}
