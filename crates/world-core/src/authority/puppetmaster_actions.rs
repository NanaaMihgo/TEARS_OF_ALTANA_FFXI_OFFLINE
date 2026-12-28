//! Autonomous automatons use their own finite PET MP, TP and generation-bound
//! channels. All numerical combat/AI policy here is explicitly authored.
use super::*;
use crate::{
    loadout::Slot,
    pets::{Kind, Order, Owner, Recipient, Status, Target},
    puppetmaster::{self as pup, Ability, Action, Frame, Head, Merits, Receipt},
    puppetmaster_damage::{DamageFlavor, IncomingV2, PacketRole, PhysicalForm},
    puppetmaster_damage_catalog as damage_catalog,
    spellbook::Spell,
};

pub(super) fn merits(state: &State) -> Merits {
    if state.career.main() == Some(crate::jobs::Job::Puppetmaster)
        && pup::effective_level(state.career) >= 75
    {
        state.puppetmaster_rewards.merits()
    } else {
        Merits::default()
    }
}
fn own(state: &State) -> bool {
    let pet = state.pets.player();
    pet.alive()
        && pet.kind() == Some(Kind::Automaton)
        && pet.owner() == Some(Owner::Player)
        && pup::assembly_from_profile(pet.profile_reference().map_or(0, |p| p.id)).is_some()
}
pub(super) fn animator(state: &State) -> bool {
    state
        .inventory
        .equipped(Slot::Range)
        .and_then(crate::puppetmaster_gear::animator)
        .is_some_and(|a| pup::effective_level(state.career) >= a.level)
}
pub(super) fn runtime(state: &State, hostile: bool) -> pup::Actor {
    if hostile {
        state.puppetmaster.hostile
    } else {
        state.puppetmaster.player
    }
}
pub(super) fn runtime_mut(state: &mut State, hostile: bool) -> &mut pup::Actor {
    if hostile {
        &mut state.puppetmaster.hostile
    } else {
        &mut state.puppetmaster.player
    }
}
pub(super) fn pet(state: &State, hostile: bool) -> crate::pets::State {
    if hostile {
        state.pets.hostile()
    } else {
        state.pets.player()
    }
}
pub(super) fn pet_mut(state: &mut State, hostile: bool) -> &mut crate::pets::State {
    if hostile {
        state.pets.hostile_mut()
    } else {
        state.pets.player_mut()
    }
}
pub(super) fn assembly(state: &State, hostile: bool) -> pup::State {
    if !hostile {
        return state.puppetmaster;
    }
    let mut a = pup::State::default();
    if let Some((h, f)) =
        pup::assembly_from_profile(state.pets.hostile().profile_reference().map_or(0, |p| p.id))
    {
        let _ = a.configure(h, f, 63, 15, false);
    }
    a.player = state.puppetmaster.hostile;
    a
}
pub(super) fn effective_caps(state: &State, pet: crate::pets::State) -> crate::pets::Caps {
    if pet.kind() != Some(Kind::Automaton)
        || pup::assembly_from_profile(pet.profile_reference().map_or(0, |p| p.id)).is_none()
    {
        return pet.caps();
    }
    if pet.owner() == Some(Owner::Player) && state.puppetmaster_gear_effects.adopted() {
        return crate::puppetmaster_gear_effects::pet_caps(
            state.puppetmaster_gear_effects,
            state.career,
            state.inventory,
            state.puppetmaster,
            pet.level(),
            state.puppetmaster_effects.adopted(),
        );
    }
    puppetmaster_effects_actions::effective_caps(state, pet)
}
pub(super) fn compatible(state: &State, hostile: bool) -> bool {
    let p = pet(state, hostile);
    p.alive()
        && p.kind() == Some(Kind::Automaton)
        && pup::assembly_from_profile(p.profile_reference().map_or(0, |r| r.id)).is_some()
}

impl State {
    pub fn puppetmaster_ability_blocker(&self, a: Ability) -> Option<&'static str> {
        let l = pup::effective_level(self.career);
        if l < a.level()
            || a.main_only() && self.career.main() != Some(crate::jobs::Job::Puppetmaster)
        {
            return Some("Puppetmaster level or main job required");
        }
        if !self.puppetmaster_rewards.starter_earned() {
            return Some("Earn the starter automaton and animator");
        }
        if self.paused
            || self.conversation.is_open()
            || self.health.hp == 0
            || self.player_action_blocked()
        {
            return Some("Cannot command the automaton now");
        }
        if a == Ability::Overdrive && self.shared_special_recast() > 0 {
            return Some("Shared special ability cooldown");
        }
        if self.puppetmaster.recast(a) > 0 {
            return Some("Automaton command recovering");
        }
        if !animator(self) {
            return Some("Equip an eligible animator in Range");
        }
        if a == Ability::Activate {
            if self.pets.player().present() {
                return Some("Only one player pet may be active");
            }
            return None;
        }
        if !own(self) {
            return Some("No earned living automaton");
        }
        if matches!(
            a,
            Ability::Deploy | Ability::Repair | Ability::RoleReversal | Ability::Ventriloquy
        ) {
            let pet = self.pets.player();
            if !pet.placed() || (pet.scene(), pet.population()) != pet_actions::scene(self) {
                return Some("Wait for the automaton to arrive in this area");
            }
        }
        if matches!(
            a,
            Ability::Deploy | Ability::Repair | Ability::RoleReversal | Ability::Ventriloquy
        ) && !pet_actions::reaches(
            self,
            self.player.position,
            self.pets.player().position(),
            20.,
        ) {
            return Some("Automaton beyond 20m or obscured");
        }
        if a == Ability::Deploy && self.pets.player().pending().is_some() {
            return Some("Wait for the automaton paid action to finish");
        }
        if a == Ability::Deploy && dragoon_actions::selected_target(self).is_none() {
            return Some("Select a living hostile recipient");
        }
        if a == Ability::Repair {
            let oil = self
                .inventory
                .equipped(Slot::Ammo)
                .and_then(crate::puppetmaster_gear::oil);
            if oil.is_none_or(|o| l < o.level) {
                return Some("Equip an eligible automaton oil in Ammo");
            }
            if self.puppetmaster.player.repair.remaining > 0 {
                return Some("Repair Regen already active");
            }
        }
        if a.element().is_some() && self.puppetmaster.player.overload > 0 {
            return Some("Automaton is overloaded");
        }
        if matches!(
            a,
            Ability::Deploy | Ability::RoleReversal | Ability::Ventriloquy
        ) && super::bard_sleep_actions::pet_blocked(self, self.pets.player())
        {
            return Some("Automaton cannot act");
        }
        if a == Ability::RoleReversal && merits(self).role_reversal == 0 {
            return Some("Earn the Role Reversal merit");
        }
        if a == Ability::Ventriloquy {
            if merits(self).ventriloquy == 0 {
                return Some("Earn the Ventriloquy merit");
            }
            if !self.party_abilities.enabled()
                || self
                    .selected_target
                    .is_none_or(|id| !self.round_for_actor(id).is_some_and(|r| r.active()))
            {
                return Some("Select an enemy with an actual enmity ledger");
            }
        }
        None
    }
}
/// The automaton comes to its master with full HP and MP.
pub(super) fn admit(n: &mut State) -> Result<bool, String> {
    let (scene, pop) = pet_actions::scene(n);
    let level = pup::effective_level(n.career);
    let caps = crate::puppetmaster_gear_effects::pet_caps(
        n.puppetmaster_gear_effects,
        n.career,
        n.inventory,
        n.puppetmaster,
        level,
        n.puppetmaster_effects.adopted(),
    );
    let mut admission = crate::pets::Admission::called(
        Owner::Player,
        pup::profile(n.puppetmaster.head(), n.puppetmaster.frame()),
        level,
        scene,
        pop,
    )?;
    admission.hp = caps.hp;
    admission.mp = caps.mp;
    if !n.pets.player_mut().admit(admission)? {
        return Ok(false);
    }
    let g = n.pets.player().generation();
    n.puppetmaster.player.bind(g);
    Ok(true)
}
/// Every automaton book agrees after a command.
pub(super) fn settle(n: &mut State) -> Result<(), String> {
    puppetmaster_effects_actions::reconcile(n);
    puppetmaster_triggers_actions::reconcile(n);
    puppetmaster_feedback_actions::reconcile(n)?;
    puppetmaster_circuits_actions::reconcile(n)?;
    puppetmaster_damage_actions::reconcile(n);
    puppetmaster_toolkit_actions::reconcile(n)?;
    n.puppetmaster.validate()?;
    n.puppetmaster_effects.validate()?;
    n.puppetmaster_triggers.validate()?;
    n.puppetmaster_feedback
        .expanded(&n.mixed.feedback)
        .validate()?;
    n.puppetmaster_circuits
        .expanded(&n.mixed.circuits)
        .validate(&n.puppetmaster_feedback.expanded(&n.mixed.feedback))?;
    n.puppetmaster_damage.validate()?;
    n.puppetmaster_toolkit
        .expanded(&n.mixed.toolkit)
        .validate(&n.puppetmaster_feedback.expanded(&n.mixed.feedback))?;
    puppetmaster_gear_effects_actions::reconcile(n);
    Ok(())
}
impl Authority {
    pub(super) fn use_puppetmaster_ability(&mut self, a: Ability) -> Result<bool, String> {
        if self.state.puppetmaster_ability_blocker(a).is_some() {
            return Ok(false);
        }
        let mut n = self.state.clone();
        let m = merits(&n);
        if !n.puppetmaster.pay(a, m) {
            return Ok(false);
        }
        match a {
            Ability::Activate => {
                if !admit(&mut n)? {
                    return Ok(false);
                }
            }
            Ability::Deactivate => {
                // Authored ordinary full-HP reset; automatic level restriction
                // departure is deliberately not this explicit command.
                let full = n.pets.player().hp() == effective_caps(&n, n.pets.player()).hp;
                pet_actions::release_player(&mut n)?;
                n.puppetmaster.player = pup::Actor::default();
                if full {
                    n.puppetmaster.reset_activate();
                }
            }
            Ability::Deploy => {
                let target = dragoon_actions::selected_target(&n).ok_or("Deploy target changed")?;
                if let Target::Enemy(id) = target {
                    pet_actions::claim_enemy(&mut n, id, false)?;
                }
                n.pets.player_mut().set_target(Some(target));
                n.pets.player_mut().set_order(Order::Attack);
                n.puppetmaster.player.pending = None;
            }
            Ability::Retrieve => {
                n.pets.player_mut().set_order(Order::Follow);
                n.pets.player_mut().cancel_action();
                n.puppetmaster.player.pending = None;
            }
            Ability::Repair => {
                let item = n
                    .inventory
                    .equipped(Slot::Ammo)
                    .ok_or("Repair oil disappeared")?;
                let o = crate::puppetmaster_gear::oil(item).ok_or("Repair oil changed")?;
                if !n.inventory.consume_equipped_ammo(item) {
                    return Err("Equipped Repair oil could not be paid".into());
                }
                n.puppetmaster.player.repair = pup::Repair {
                    remaining: o.duration.min(5400) as u16,
                    phase: 180,
                    power: crate::job_traits_extra::scale_up(
                        o.regen,
                        n.gear(crate::gear_mods::Mod::RepairPotency).clamp(0, 50) as u16
                            + n.merit("repair_effect"),
                    ),
                    oil: item as u16,
                };
                puppetmaster_gear_effects_actions::repair_cleanse(&mut n);
            }
            Ability::Overdrive => {
                n.puppetmaster.player.overdrive = pup::OVERDRIVE_DURATION;
                n.puppetmaster.player.overload = 0;
            }
            Ability::RoleReversal => {
                let hp = n.health.hp;
                let ph = n.pets.player().hp();
                let cap = effective_caps(&n, n.pets.player()).hp;
                let newp = ph.min(n.resource_caps().hp).max(1);
                let newpet = hp.min(cap).max(1);
                n.health.hp = newp;
                let before = n.pets.player().hp();
                if newpet < before {
                    let caps = effective_caps(&n, n.pets.player());
                    n.pets
                        .player_mut()
                        .clamp_caps(crate::pets::Caps { hp: newpet, ..caps });
                } else {
                    n.pets.player_mut().heal_capped(newpet - before, cap);
                }
                sync_player_hp(&mut n);
            }
            Ability::Ventriloquy => {
                let id = n.selected_target.ok_or("Ventriloquy recipient changed")?;
                let master = n
                    .enmity_view()
                    .and_then(|v| v.entry(id, 0))
                    .unwrap_or((0, 0));
                let automaton = n.pet_enmity_entry(id).unwrap_or((0, 0));
                let (s, p) = pet_actions::scene(&n);
                n.enmity.set_entry(id, 0, automaton.0, automaton.1, s, p)?;
                pet_hate!(n).set_enmity(id, master.0, master.1)?;
            }
            _ => {
                let e = a.element().ok_or("Unknown maneuver")?;
                let before = n.puppetmaster.player;
                let sink = n.puppetmaster.attachment(2259) || n.puppetmaster.attachment(2352);
                if !(if n.puppetmaster_effects.adopted() {
                    puppetmaster_effects_actions::maneuver(&mut n, false, e)
                } else {
                    n.puppetmaster.player.maneuver(e, sink)
                }) {
                    return Ok(false);
                } // All eight use one shared maneuver recast.
                puppetmaster_gear_effects_actions::record_maneuver(&mut n, before);
                for maneuver in Ability::ALL.into_iter().filter(|a| a.element().is_some()) {
                    if maneuver != a {
                        n.puppetmaster.pay(maneuver, m);
                    }
                }
            }
        }
        settle(&mut n)?;
        self.state = n;
        Ok(true)
    }
    pub(super) fn configure_puppetmaster(&mut self, h: Head, f: Frame) -> Result<bool, String> {
        if self.state.paused || !self.state.puppetmaster_rewards.starter_earned() {
            return Ok(false);
        }
        let mut n = self.state.clone();
        let b = n.puppetmaster_rewards;
        let changed = n.puppetmaster.configure(
            h,
            f,
            b.owned_heads(),
            b.owned_frames(),
            n.pets.player().present(),
        )?;
        if changed {
            self.state = n;
        }
        Ok(changed)
    }
    pub(super) fn equip_puppetmaster_attachment(
        &mut self,
        slot: u8,
        id: u16,
    ) -> Result<bool, String> {
        if self.state.paused || !self.state.puppetmaster_rewards.starter_earned() {
            return Ok(false);
        }
        let mut n = self.state.clone();
        let changed = n.puppetmaster.equip_attachment(
            slot,
            id,
            n.puppetmaster_rewards.owned_attachments(),
            n.pets.player().present(),
        )?;
        if changed {
            self.state = n;
        }
        Ok(changed)
    }
}

pub(super) fn reconcile(state: &mut State) {
    for h in [false, true] {
        let p = pet(state, h);
        if !compatible(state, h) {
            *runtime_mut(state, h) = pup::Actor::default();
            continue;
        }
        runtime_mut(state, h).bind(p.generation());
        if runtime(state, h).pending.is_some_and(|r| {
            p.pending().is_none_or(|a| {
                a.action != r.action as u16
                    || a.generation != r.generation
                    || a.target != r.target
                    || a.scene != r.scene
                    || a.paid_mp != r.mp
                    || a.paid_tp != r.tp
            })
        }) {
            runtime_mut(state, h).pending = None;
        }
        let caps = effective_caps(state, p);
        pet_mut(state, h).clamp_caps(caps);
    }
    puppetmaster_gear_effects_actions::reconcile(state);
}
pub(super) fn tick(state: &mut State) -> Result<(), String> {
    reconcile(state);
    let heals = state.puppetmaster.tick();
    puppetmaster_gear_effects_actions::tick(state);
    for (h, repair) in [(false, heals.0), (true, heals.1)] {
        if !compatible(state, h) {
            continue;
        }
        let p = pet(state, h);
        let cap = effective_caps(state, p);
        let a = assembly(state, h);
        let r = runtime(state, h);
        let mut hp = repair;
        let mut mp = 0;
        if r.pulse == 0 && p.placed() {
            if a.attachment(2262) {
                hp += (1 + r.stacks(6))
                    * if state.puppetmaster_effects.adopted() {
                        puppetmaster_effects_actions::optic(a)
                    } else {
                        1
                    };
            }
            if a.attachment(2265) {
                hp += (2 + 2 * r.stacks(6))
                    * if state.puppetmaster_effects.adopted() {
                        puppetmaster_effects_actions::optic(a)
                    } else {
                        1
                    };
            }
            if a.attachment(2266) {
                mp += (1 + r.stacks(7))
                    * if state.puppetmaster_effects.adopted() {
                        puppetmaster_effects_actions::optic(a)
                    } else {
                        1
                    };
            }
            if a.attachment(2269) {
                mp += (2 + 2 * r.stacks(7))
                    * if state.puppetmaster_effects.adopted() {
                        puppetmaster_effects_actions::optic(a)
                    } else {
                        1
                    };
            }
        }
        pet_mut(state, h).heal_capped(hp, cap.hp);
        pet_mut(state, h).restore_mp_capped(mp, cap.mp);
    }
    Ok(())
}

pub(super) fn percent(n: u16, p: u16) -> u16 {
    (u32::from(n) * u32::from(p) / 100).min(65535) as u16
}
pub(super) fn expected_mp(config: pup::State, action: Action) -> u16 {
    let mut mp = action.mp();
    if config.attachment(2268) {
        mp = percent(mp, 90);
    }
    if config.attachment(2327) && action.spell() {
        mp = percent(mp, 120);
    }
    mp
}
pub(super) fn eligible_action(
    config: pup::State,
    action: Action,
    level: u8,
    m: Merits,
    hostile: bool,
) -> bool {
    let caps = pup::skill_caps(config.head(), config.frame(), level);
    let skill = |i: usize| {
        if hostile {
            caps[i]
        } else {
            config.skill(i, level, m)
        }
    };
    let healing = !matches!(
        config.head(),
        Head::Valoredge | Head::Sharpshot | Head::Spiritreaver
    );
    let offensive = !matches!(
        config.head(),
        Head::Valoredge | Head::Sharpshot | Head::Soulsoother
    );
    let caster = matches!(config.frame(), Frame::Harlequin | Frame::Stormwaker);
    match action {
        Action::Melee => true,
        Action::Ranged => config.frame() == Frame::Sharpshot,
        Action::Slapstick => {
            matches!(config.frame(), Frame::Harlequin | Frame::Stormwaker) && skill(0) >= 50
        }
        Action::Knockout => config.frame() == Frame::Harlequin && skill(0) >= 100,
        Action::MagicMortar => config.frame() == Frame::Harlequin && skill(0) >= 150,
        Action::ChimeraRipper => config.frame() == Frame::Valoredge && skill(0) >= 50,
        Action::StringClipper => config.frame() == Frame::Valoredge && skill(0) >= 100,
        Action::CannibalBlade => config.frame() == Frame::Valoredge && skill(0) >= 150,
        Action::Arcuballista => config.frame() == Frame::Sharpshot && skill(1) >= 50,
        Action::Daze => config.frame() == Frame::Sharpshot && skill(1) >= 100,
        Action::ArmorPiercer => config.frame() == Frame::Sharpshot && skill(1) >= 150,
        Action::Cure => caster && healing,
        Action::CureII => caster && healing && skill(2) >= 50,
        Action::CureIII => caster && healing && skill(2) >= 120,
        Action::CureIV => caster && healing && skill(2) >= 200,
        Action::CureV => caster && healing && skill(2) >= 280,
        Action::PoisonCleanse | Action::BlindCleanse | Action::ParalyzeCleanse => {
            caster && healing && (config.head() == Head::Soulsoother || skill(2) >= 30)
        }
        Action::Protect | Action::Shell => caster && healing && skill(2) >= 20,
        Action::Haste => caster && healing && skill(2) >= 100,
        Action::Slow | Action::Paralyze | Action::Blind | Action::Silence => {
            caster && offensive && config.head() != Head::Spiritreaver && skill(2) >= 30
        }
        Action::Drain | Action::Aspir => caster && config.head() == Head::Spiritreaver,
        Action::Fire
        | Action::Blizzard
        | Action::Aero
        | Action::Stone
        | Action::Thunder
        | Action::Water => caster && offensive,
        Action::Strobe => config.attachment(2238),
        Action::Flash => config.attachment(2263),
        Action::Shield => config.attachment(2250),
        Action::Erase => config.attachment(2328),
        Action::Converter => config.attachment(2267),
        Action::Economizer => config.attachment(2354),
    }
}
pub(super) fn permitted_target(p: crate::pets::State, action: Action, target: Target) -> bool {
    match p.owner() {
        Some(Owner::Player) if action.friendly() => {
            matches!(
                target,
                Target::Friendly(Recipient::Player | Recipient::Companion(_))
            ) || p.recipient().is_some_and(|r| target == Target::Friendly(r))
        }
        Some(Owner::Player) => matches!(
            target,
            Target::Enemy(_) | Target::Friendly(Recipient::HostilePet { .. })
        ),
        Some(Owner::Hostile(owner)) if action.friendly() => {
            target == Target::Enemy(owner)
                || p.recipient().is_some_and(|r| target == Target::Friendly(r))
        }
        Some(Owner::Hostile(_)) => matches!(
            target,
            Target::Friendly(
                Recipient::Player | Recipient::Companion(_) | Recipient::PlayerPet { .. }
            )
        ),
        None => false,
    }
}
pub(super) fn fighter(
    state: &State,
    p: crate::pets::State,
    mut f: crate::physical::Fighter,
) -> crate::physical::Fighter {
    if p.kind() != Some(Kind::Automaton)
        || pup::assembly_from_profile(p.profile_reference().map_or(0, |r| r.id)).is_none()
    {
        return f;
    }
    let h = matches!(p.owner(), Some(Owner::Hostile(_)));
    let a = assembly(state, h);
    let r = runtime(state, h);
    let m = if h { Merits::default() } else { merits(state) };
    let skill = if h {
        pup::skill_caps(a.head(), a.frame(), p.level())[0]
    } else {
        a.skill(0, p.level(), m)
    };
    f.damage = 8 + u16::from(p.level()) / 2 + skill / 12;
    f.rank = f.damage / 9;
    f.attack = 20 + skill + u16::from(p.level());
    f.accuracy = 20 + crate::physical::skill_accuracy(skill) + u16::from(p.level()) / 2;
    f.defense = 20 + u16::from(p.level()) * 3;
    f.evasion = 20 + u16::from(p.level()) * 2;
    if !h {
        let bonuses = state.puppetmaster_gear_effects.maneuver_bonuses(
            p.generation(),
            r.maneuvers,
            p.level(),
        );
        for (stat, bonus) in f.stats.0.iter_mut().zip(bonuses) {
            *stat = stat.saturating_add(bonus).min(999);
        }
        use crate::attributes::Attribute as A;
        f.attack = f.attack.saturating_add(bonuses[A::Strength as usize] / 2);
        f.defense = f.defense.saturating_add(bonuses[A::Vitality as usize] / 2);
        f.accuracy = f
            .accuracy
            .saturating_add(bonuses[A::Dexterity as usize] / 2);
        f.evasion = f.evasion.saturating_add(bonuses[A::Agility as usize] / 2);
    }
    let scale = 1 + if a.attachment(2353) { 1 } else { 0 };
    f.attack = f
        .attack
        .saturating_add(r.stacks(0) * u16::from(p.level()) / 5);
    f.defense += r.stacks(3) * u16::from(p.level()) / 5;
    f.accuracy += r.stacks(4) * u16::from(p.level()) / 8;
    f.evasion += r.stacks(2) * u16::from(p.level()) / 8;
    for id in a.equipped() {
        let (n, e) =
            pup::attachment(id).map_or((0, 0), |x| (u16::from(x.capacity), usize::from(x.element)));
        let v = n * (1 + r.stacks(e)) * scale;
        if state.puppetmaster_feedback.adopted() && matches!(id, 2248 | 2256 | 2322 | 2326 | 2413) {
            continue;
        }
        if state.puppetmaster_effects.adopted() && matches!(id, 2411 | 2347 | 2252 | 2325 | 2350) {
            continue;
        }
        if state.puppetmaster_damage.adopted() && id == 2255 {
            continue;
        }
        match id {
            2239 | 2241 | 2322 => f.attack = f.attack.saturating_add(5 * v),
            2246 | 2249 | 2248 | 2411 => f.evasion += 4 * v,
            2251 | 2253 | 2252 | 2325 | 2350 => f.defense += 6 * v,
            2254 | 2257 | 2256 | 2326 => f.accuracy += 4 * v,
            2351 => f.critical_bonus = f.critical_bonus.saturating_add(v.min(20) as u8),
            2413 | 2347 | 2255 => f.attack = f.attack.saturating_add(2 * v),
            _ => {}
        }
    }
    f.attack = percent(f.attack, 100 + 5 * u16::from(m.optimization));
    f.defense = percent(f.defense, 100 + 5 * u16::from(m.optimization));
    f.accuracy += 5 * u16::from(m.fine_tuning);
    f.evasion += 5 * u16::from(m.fine_tuning);
    if r.overdrive > 0 {
        f.attack = percent(f.attack, 150);
        f.defense = percent(f.defense, 150);
        f.accuracy += 30;
    }
    if r.overload > 0 {
        f.attack = percent(f.attack, 50);
        f.defense = percent(f.defense, 50);
        f.accuracy = percent(f.accuracy, 50);
        f.evasion = percent(f.evasion, 50);
    }
    if p.remaining(Status::Blind) > 0 {
        f.accuracy /= 2;
    }
    p.apply_fighter_modifiers(&mut f);
    f.evasion = puppetmaster_damage_actions::smoke_evasion(state, p, f.evasion);
    f
}
pub(super) fn incoming_damage(
    state: &State,
    p: crate::pets::State,
    amount: u16,
    magical: bool,
) -> u16 {
    if !compatible(state, matches!(p.owner(), Some(Owner::Hostile(_))))
        || p.kind() != Some(Kind::Automaton)
    {
        return amount;
    }
    let h = matches!(p.owner(), Some(Owner::Hostile(_)));
    let a = assembly(state, h);
    let r = runtime(state, h);
    let m = if h { Merits::default() } else { merits(state) };
    let mut reduction = if magical {
        u16::from(m.fine_tuning) * 2
    } else {
        0
    };
    for id in a.equipped() {
        if state.puppetmaster_effects.adopted() && matches!(id, 2252 | 2325) {
            continue;
        }
        if state.puppetmaster_circuits.adopted() && matches!(id, 2251 | 2253) {
            continue;
        }
        if state.puppetmaster_damage.adopted() && id == 2414 {
            continue;
        }
        let add = match (id, magical) {
            (2251, false) => 3 + 2 * r.stacks(3),
            (2253, false) => 6 + 3 * r.stacks(3),
            (2325, false) | (2252, false) => 2 + r.stacks(3),
            (2258, true) => 3 + 2 * r.stacks(5),
            (2261, true) => 6 + 3 * r.stacks(5),
            (2414, true) => 2 + r.stacks(5),
            _ => 0,
        };
        reduction += add
            * if state.puppetmaster_effects.adopted() {
                puppetmaster_effects_actions::optic(a)
            } else {
                1
            };
    }
    if r.overdrive > 0 {
        reduction += 20;
    }
    percent(amount, 100 - reduction.min(60))
}
pub(super) fn melee_cycle(state: &State, p: crate::pets::State, base: u16) -> u16 {
    if p.kind() != Some(Kind::Automaton) {
        return base;
    }
    let h = matches!(p.owner(), Some(Owner::Hostile(_)));
    let a = assembly(state, h);
    let r = runtime(state, h);
    let mut v = if a.attachment(2349) {
        let scale = if state.puppetmaster_effects.adopted() {
            puppetmaster_effects_actions::optic(a)
        } else {
            1
        };
        percent(base, 100 - ((5 + 5 * r.stacks(2)) * scale).min(30))
    } else {
        base
    };
    if r.overdrive > 0 {
        v /= 2;
    }
    if r.overload > 0 {
        v = v.saturating_mul(2);
    }
    let v = p.recipient().map_or(v, |r| {
        puppetmaster_circuits_shared::slow_cycle(state, Target::Friendly(r), v)
    });
    v.max(15)
}
pub(super) fn movement_goal(state: &State, p: crate::pets::State, owner: Vec3) -> Option<Vec3> {
    if p.kind() != Some(Kind::Automaton) || p.order() != Order::Attack {
        return None;
    }
    let h = matches!(p.owner(), Some(Owner::Hostile(_)));
    let a = assembly(state, h);
    let target = pet_actions::target_position(state, p.target()?)?;
    let distance = match a.head() {
        Head::Sharpshot => 12.,
        Head::Stormwaker | Head::Soulsoother | Head::Spiritreaver => 15.,
        _ => 1.8,
    };
    let delta = (owner - target).with_y(0.);
    let away = delta.try_normalize().unwrap_or(Vec3::X);
    Some(target + away * distance)
}

pub(super) fn friend_health(state: &State, t: Target) -> Option<(u16, u16)> {
    match t {
        Target::Friendly(Recipient::Player) if state.health.hp > 0 => {
            Some((state.health.hp, state.resource_caps().hp))
        }
        Target::Friendly(Recipient::Companion(m))
            if state.career.party().is_active(m)
                && state.party_battle.actor(m).placed
                && state.party_battle.actor(m).hp > 0 =>
        {
            Some((
                state.party_battle.actor(m).hp,
                state.party_battle.member_caps(m).hp,
            ))
        }
        Target::Friendly(r) if state.pets.player().admits(r) => Some((
            state.pets.player().hp(),
            effective_caps(state, state.pets.player()).hp,
        )),
        Target::Friendly(r) if state.pets.hostile().admits(r) => Some((
            state.pets.hostile().hp(),
            effective_caps(state, state.pets.hostile()).hp,
        )),
        Target::Enemy(id) => state
            .round_for_actor(id)
            .filter(|r| r.active())
            .map(|r| (r.enemy_hp, r.max_hp())),
        _ => None,
    }
}
pub(super) fn support_targets(state: &State, h: bool) -> Vec<Target> {
    if h {
        let mut v = vec![Target::Friendly(state.pets.hostile().recipient().unwrap())];
        if let Some(Owner::Hostile(o)) = state.pets.hostile().owner() {
            v.push(Target::Enemy(o));
        }
        v
    } else {
        std::iter::once(Target::Friendly(Recipient::Player))
            .chain(
                state
                    .career
                    .party()
                    .members()
                    .map(|m| Target::Friendly(Recipient::Companion(m))),
            )
            .chain(state.pets.player().recipient().map(Target::Friendly))
            .collect()
    }
}
pub(super) fn within(state: &State, p: crate::pets::State, t: Target, range: f32) -> bool {
    pet_actions::target_position(state, t)
        .is_some_and(|x| pet_actions::reaches(state, p.position(), x, range))
}
fn native_actor(t: Target) -> Option<u8> {
    match t {
        Target::Friendly(Recipient::Player) => Some(0),
        Target::Friendly(Recipient::Companion(m)) => Some(m as u8),
        _ => None,
    }
}
fn status_for(a: Action) -> Option<(crate::friendly_afflictions::Effect, Status)> {
    use crate::friendly_afflictions::Effect;
    match a {
        Action::PoisonCleanse => Some((Effect::Poison, Status::Poison)),
        Action::BlindCleanse => Some((Effect::Blind, Status::Blind)),
        Action::ParalyzeCleanse => Some((Effect::Paralyze, Status::Paralyze)),
        _ => None,
    }
}
fn afflicted(state: &State, t: Target, a: Action) -> bool {
    let Some((e, s)) = status_for(a) else {
        return false;
    };
    if let Some(actor) = native_actor(t) {
        state.afflictions.remaining(actor, e) > 0
    } else {
        match t {
            Target::Friendly(r) if state.pets.player().admits(r) => {
                state.pets.player().remaining(s) > 0
            }
            Target::Friendly(r) if state.pets.hostile().admits(r) => {
                state.pets.hostile().remaining(s) > 0
            }
            _ => false,
        }
    }
}
pub(super) fn spell(a: Action) -> Option<Spell> {
    Some(match a {
        Action::Protect => Spell::Protect,
        Action::Shell => Spell::Shell,
        Action::Haste => Spell::Haste,
        Action::Slow => Spell::Slow,
        Action::Paralyze => Spell::Paralyze,
        Action::Blind => Spell::Blind,
        Action::Silence => Spell::Silence,
        Action::Fire => Spell::Fire,
        Action::Blizzard => Spell::Blizzard,
        Action::Aero => Spell::Aero,
        Action::Stone => Spell::Stone,
        Action::Thunder => Spell::Thunder,
        Action::Water => Spell::Water,
        Action::Drain => Spell::Drain,
        Action::Aspir => Spell::Aspir,
        _ => return None,
    })
}
fn has_support(state: &State, t: Target, a: Action) -> bool {
    let Some(s) = spell(a) else {
        return false;
    };
    if let Some(actor) = native_actor(t) {
        state.real_magic.effects.buff_for(actor, s).spell.is_some()
    } else {
        match t {
            Target::Friendly(r) if state.pets.player().admits(r) => {
                state.pets.player().benefit(s).spell.is_some()
            }
            Target::Friendly(r) if state.pets.hostile().admits(r) => {
                state.pets.hostile().benefit(s).spell.is_some()
            }
            _ => false,
        }
    }
}
fn healing_action(
    state: &State,
    h: bool,
    config: pup::State,
    skill: u16,
    mp: u16,
) -> Option<Action> {
    [
        (280, Action::CureV),
        (200, Action::CureIV),
        (120, Action::CureIII),
        (50, Action::CureII),
        (0, Action::Cure),
    ]
    .into_iter()
    .find(|(minimum, action)| {
        skill >= *minimum
            && mp >= puppetmaster_effects_actions::admission_mp(state, h, config, *action)
    })
    .map(|(_, action)| action)
}
pub(super) fn choose_spell(state: &State, h: bool) -> Option<(Action, Target)> {
    let p = pet(state, h);
    let a = assembly(state, h);
    let r = runtime(state, h);
    if r.spell_clock > 0
        || p.remaining(Status::Silence) > 0
        || !matches!(a.frame(), Frame::Harlequin | Frame::Stormwaker)
    {
        return None;
    }
    let skill = if h {
        pup::skill_caps(a.head(), a.frame(), p.level())[2]
    } else {
        a.skill(2, p.level(), merits(state))
    };
    let can_heal = !matches!(
        a.head(),
        Head::Valoredge | Head::Sharpshot | Head::Spiritreaver
    );
    let can_offense = !matches!(
        a.head(),
        Head::Valoredge | Head::Sharpshot | Head::Soulsoother
    );
    if can_heal {
        let targets: Vec<_> = support_targets(state, h)
            .into_iter()
            .filter(|t| within(state, p, *t, 20.))
            .collect();
        // Maneuvers change actual priorities, including light-assisted healing
        // before cleansing. Stable tie order never samples an unrelated actor.
        let threshold = if a.attachment(2264) { 90 } else { 65 } + 5 * r.stacks(6).min(2);
        if let Some(t) = targets
            .iter()
            .copied()
            .filter_map(|t| friend_health(state, t).map(|(hp, cap)| (t, hp, cap)))
            .filter(|(_, hp, cap)| u32::from(*hp) * 100 < u32::from(*cap) * u32::from(threshold))
            .min_by_key(|(_, hp, cap)| u32::from(*hp) * 10000 / u32::from((*cap).max(1)))
            .map(|v| v.0)
        {
            if let Some(action) = healing_action(state, h, a, skill, p.mp()) {
                return Some((action, t));
            }
        }
        if a.head() == Head::Soulsoother || skill >= 30 {
            for action in [
                Action::PoisonCleanse,
                Action::BlindCleanse,
                Action::ParalyzeCleanse,
            ] {
                if let Some(t) = targets
                    .iter()
                    .copied()
                    .find(|t| afflicted(state, *t, action))
                {
                    if p.mp() >= puppetmaster_effects_actions::admission_mp(state, h, a, action) {
                        return Some((action, t));
                    }
                }
            }
        }
        if skill >= 20 {
            for action in [Action::Protect, Action::Shell, Action::Haste] {
                if state.puppetmaster_feedback.adopted() {
                    continue;
                }
                if action == Action::Haste && skill < 100 {
                    continue;
                }
                if let Some(t) = targets
                    .iter()
                    .copied()
                    .find(|t| native_actor(*t).is_some() && !has_support(state, *t, action))
                {
                    if p.mp() >= puppetmaster_effects_actions::admission_mp(state, h, a, action) {
                        return Some((action, t));
                    }
                }
            }
        }
    }
    if !can_offense {
        return None;
    }
    let t = p.target().filter(|t| within(state, p, *t, 20.))?;
    if a.head() == Head::Spiritreaver {
        if p.hp() < effective_caps(state, p).hp / 2
            && p.mp() >= puppetmaster_effects_actions::admission_mp(state, h, a, Action::Drain)
        {
            return Some((Action::Drain, t));
        }
        if p.mp() < effective_caps(state, p).mp / 3
            && p.mp() >= puppetmaster_effects_actions::admission_mp(state, h, a, Action::Aspir)
        {
            return Some((Action::Aspir, t));
        }
    }
    if a.head() != Head::Spiritreaver && skill >= 30 && r.stacks(1) == 0 {
        for act in [
            Action::Slow,
            Action::Paralyze,
            Action::Blind,
            Action::Silence,
        ] {
            let missing = match t {
                Target::Enemy(id) => {
                    // Complete Control view: an overflow-debuffed target is
                    // not recast onto.
                    let (c, legacy) = (&state.mixed.control, &state.battle_group.controls);
                    match act {
                        Action::Slow => c.buff_for(legacy, id, Spell::Slow).remaining == 0,
                        Action::Paralyze => !c.paralyzed(legacy, id),
                        Action::Blind => c.buff_for(legacy, id, Spell::Blind).remaining == 0,
                        Action::Silence => !c.silenced(legacy, id),
                        _ => false,
                    }
                }
                _ => false,
            };
            if missing && p.mp() >= puppetmaster_effects_actions::admission_mp(state, h, a, act) {
                return Some((act, t));
            }
        }
    }
    let elements = [
        Action::Fire,
        Action::Blizzard,
        Action::Aero,
        Action::Stone,
        Action::Thunder,
        Action::Water,
    ];
    let e = (0..6)
        .max_by_key(|i| {
            (
                r.stacks(*i),
                if a.attachment(2244) && (!state.puppetmaster_feedback.adopted() || r.stacks(1) > 0)
                {
                    let legacy = match t {
                        Target::Enemy(id) => {
                            -crate::campaign_magic::elemental_resistance_adjustment(
                                id,
                                spell(elements[*i]).unwrap(),
                            )
                        }
                        _ => 0,
                    };
                    legacy
                        + super::bard_enfeebling_actions::threshold_bonus(
                            state,
                            t,
                            spell(elements[*i]).unwrap(),
                        )
                } else {
                    0
                },
                std::cmp::Reverse(*i),
            )
        })
        .unwrap_or(0);
    let act = elements[e];
    (p.mp() >= puppetmaster_effects_actions::admission_mp(state, h, a, act)).then_some((act, t))
}

fn ws(a: pup::State, skill: u16, r: pup::Actor) -> Action {
    match a.frame() {
        Frame::Harlequin => {
            if skill >= 150 && r.stacks(1) > 0 {
                Action::MagicMortar
            } else if skill >= 100 {
                Action::Knockout
            } else {
                Action::Slapstick
            }
        }
        Frame::Valoredge => {
            if skill >= 150 && r.stacks(7) > 0 {
                Action::CannibalBlade
            } else if skill >= 100 {
                Action::StringClipper
            } else {
                Action::ChimeraRipper
            }
        }
        Frame::Sharpshot => {
            if skill >= 150 && r.stacks(7) > 0 {
                Action::ArmorPiercer
            } else if skill >= 100 {
                Action::Daze
            } else {
                Action::Arcuballista
            }
        }
        Frame::Stormwaker => Action::Slapstick,
    }
}
pub(super) fn begin_ready_action(state: &mut State, h: bool) -> Result<bool, String> {
    if state.puppetmaster_feedback.adopted() {
        return puppetmaster_feedback_actions::begin_ready_action(state, h);
    }
    if !compatible(state, h) {
        return Ok(false);
    }
    let p = pet(state, h);
    let a = assembly(state, h);
    let r = runtime(state, h);
    if !p.placed()
        || super::bard_sleep_actions::pet_blocked(state, p)
        || p.pending().is_some()
        || p.recovery() > 0
        || p.order() != Order::Attack
    {
        return Ok(true);
    }
    if p.remaining(Status::Paralyze) > 0 && state.tactical.skills.roll(20) {
        return Ok(true);
    }
    if puppetmaster_effects_actions::begin_ready_action(state, h)? {
        return Ok(true);
    }
    if let Some((action, target)) = choose_spell(state, h) {
        begin(state, h, action, target)?;
        return Ok(true);
    }
    if r.attachment_clock == 0 {
        let t = p.target();
        for (id, action) in [(2238, Action::Strobe), (2263, Action::Flash)] {
            if a.attachment(id) {
                if let Some(t) = t.filter(|t| within(state, p, *t, 20.)) {
                    begin(state, h, action, t)?;
                    return Ok(true);
                }
            }
        }
        if a.attachment(2267)
            && p.mp() < effective_caps(state, p).mp / 3
            && p.hp() > effective_caps(state, p).hp / 2
        {
            begin(
                state,
                h,
                Action::Converter,
                Target::Friendly(p.recipient().unwrap()),
            )?;
            return Ok(true);
        }
        if a.attachment(2354) && r.stacks(7) > 0 && p.mp() < effective_caps(state, p).mp / 3 {
            begin(
                state,
                h,
                Action::Economizer,
                Target::Friendly(p.recipient().unwrap()),
            )?;
            return Ok(true);
        }
        if a.attachment(2250) && p.benefit(Spell::Stoneskin).spell.is_none() {
            begin(
                state,
                h,
                Action::Shield,
                Target::Friendly(p.recipient().unwrap()),
            )?;
            return Ok(true);
        }
        if a.attachment(2328)
            && r.stacks(6) > 0
            && [
                Status::Poison,
                Status::Blind,
                Status::Paralyze,
                Status::Silence,
            ]
            .into_iter()
            .any(|s| p.remaining(s) > 0)
        {
            begin(
                state,
                h,
                Action::Erase,
                Target::Friendly(p.recipient().unwrap()),
            )?;
            return Ok(true);
        }
    }
    let Some(t) = p.target() else {
        return Ok(true);
    };
    let index = usize::from(a.frame() == Frame::Sharpshot);
    let skill = if h {
        pup::skill_caps(a.head(), a.frame(), p.level())[index]
    } else {
        a.skill(index, p.level(), merits(state))
    };
    if p.tp() >= if a.attachment(2240) { 1250 } else { 1000 } && skill >= 50 {
        let action = ws(a, skill, r);
        if within(state, p, t, action.range()) {
            begin(state, h, action, t)?;
            return Ok(true);
        }
    }
    if a.frame() == Frame::Sharpshot && r.ranged_clock == 0 && within(state, p, t, 20.) {
        begin(state, h, Action::Ranged, t)?;
        return Ok(true);
    }
    if within(state, p, t, 2.5) {
        begin(state, h, Action::Melee, t)?;
    }
    Ok(true)
}
pub(super) fn begin(
    state: &mut State,
    h: bool,
    action: Action,
    target: Target,
) -> Result<(), String> {
    if state.bard_sleep_available && super::bard_sleep_actions::pet_blocked(state, pet(state, h)) {
        return Ok(());
    }
    if state.puppetmaster_feedback.adopted() {
        puppetmaster_feedback_actions::begin_legacy_bound(state, h, action, target)?;
        return Ok(());
    }
    begin_legacy(state, h, action, target)
}
pub(super) fn begin_legacy(
    state: &mut State,
    h: bool,
    action: Action,
    target: Target,
) -> Result<(), String> {
    if state.bard_sleep_available && super::bard_sleep_actions::pet_blocked(state, pet(state, h)) {
        return Ok(());
    }
    if state.puppetmaster_toolkit.adopted() && action.spell() {
        if let Some(native) = puppetmaster_toolkit_actions::legacy_spell(action) {
            puppetmaster_toolkit_actions::begin_spell(state, h, native, target)?;
        }
        return Ok(());
    }
    let p = pet(state, h);
    let a = assembly(state, h);
    if !eligible_action(
        a,
        action,
        p.level(),
        if h { Merits::default() } else { merits(state) },
        h,
    ) || !permitted_target(p, action, target)
    {
        return Ok(());
    }
    let mp = puppetmaster_effects_actions::admission_mp(state, h, a, action);
    let tp = if action.weapon_skill() { 1000 } else { 0 };
    let mut windup = action.windup();
    if a.attachment(2242) && action.spell() && !state.puppetmaster_circuits.adopted() {
        windup = percent(windup, 80);
    }
    let recovery = if action.spell() {
        240
    } else {
        melee_cycle(state, p, p.melee_cycle(p.profile()?.cycle))
    };
    if !pet_mut(state, h).begin_action(action as u16, target, windup, recovery, mp, tp) {
        return Ok(());
    }
    puppetmaster_effects_actions::capture(state, h, a, action, mp, tp);
    let (scene, population) = pet_actions::scene(state);
    runtime_mut(state, h).pending = Some(Receipt {
        action,
        target,
        generation: p.generation(),
        scene,
        population,
        assembly: a.assembly(),
        mp,
        tp,
    });
    if action.spell() {
        let mut clock = 1200;
        if a.attachment(2242) {
            clock = 900;
        }
        if a.attachment(2323) && !state.puppetmaster_feedback.adopted() {
            clock -= 120;
        }
        if a.attachment(2327) {
            clock += 300;
        }
        runtime_mut(state, h).spell_clock = clock;
    }
    if action.ranged() {
        runtime_mut(state, h).ranged_clock = if a.attachment(2324) { 600 } else { 1200 };
    }
    if action as u16 >= 460 {
        runtime_mut(state, h).attachment_clock = 1800;
    }
    Ok(())
}

pub(super) fn heal(state: &mut State, t: Target, power: u16) -> Result<u16, String> {
    let healed = match t {
        Target::Friendly(Recipient::Player) if state.health.hp > 0 => {
            let before = state.health.hp;
            state.health.heal_for_cap(power, state.resource_caps().hp);
            sync_player_hp(state);
            state.health.hp - before
        }
        Target::Friendly(Recipient::Companion(m)) => {
            state
                .party_battle
                .heal_member(state.career.party(), m, power)
        }
        Target::Friendly(r) if state.pets.player().admits(r) => {
            let cap = effective_caps(state, state.pets.player()).hp;
            state.pets.player_mut().heal_capped(power, cap)
        }
        Target::Friendly(r) if state.pets.hostile().admits(r) => {
            let cap = effective_caps(state, state.pets.hostile()).hp;
            state.pets.hostile_mut().heal_capped(power, cap)
        }
        Target::Enemy(id) => {
            let Some(mut r) = state.round_for_actor(id).filter(|r| r.active()) else {
                return Ok(0);
            };
            let actual = power.min(r.max_hp().saturating_sub(r.enemy_hp));
            r.enemy_hp += actual;
            store_control_round(state, r)?;
            actual
        }
        _ => 0,
    };
    Ok(healed)
}

/// Direct Cure restoration has a wake callback; resource/Regeneration callers
/// retain the generic helper and its existing independent sleep policy.
pub(super) fn heal_direct(state: &mut State, target: Target, power: u16) -> Result<u16, String> {
    let actual = heal(state, target, power)?;
    super::bard_sleep_actions::direct_heal(state, target, actual);
    Ok(actual)
}
#[allow(clippy::too_many_arguments)] // Captured typed producer context accompanies the actual damage packet.
fn damage(
    state: &mut State,
    h: bool,
    p: crate::pets::State,
    t: Target,
    amount: u16,
    magical: bool,
    action: u16,
    attack: crate::puppetmaster_effects::AttackKind,
) -> Result<u16, String> {
    damage_v2(
        state,
        h,
        p,
        t,
        amount,
        magical,
        action,
        attack,
        DamageFlavor::Unknown,
        PacketRole::Primary,
    )
}
#[allow(clippy::too_many_arguments)]
fn damage_v2(
    state: &mut State,
    h: bool,
    p: crate::pets::State,
    t: Target,
    amount: u16,
    magical: bool,
    action: u16,
    attack: crate::puppetmaster_effects::AttackKind,
    flavor: DamageFlavor,
    role: PacketRole,
) -> Result<u16, String> {
    let actual = if !h {
        match t {
            Target::Enemy(id) => {
                let Some(mut r) = state.round_for_actor(id).filter(|r| r.active()) else {
                    return Ok(0);
                };
                let actual = if magical {
                    r.support_magic_damage(amount)
                } else {
                    r.support_damage(amount)
                };
                store_control_round(state, r)?;
                if actual > 0 {
                    let config = assembly(state, false);
                    let stealth = if config.attachment(2260) { 75 } else { 100 };
                    let smoke = if !state.puppetmaster_damage.adopted()
                        && config.attachment(2329)
                        && config.frame() == Frame::Sharpshot
                    {
                        75
                    } else {
                        100
                    };
                    pet_hate!(state).enmity_damage(id, percent(percent(actual, stealth), smoke))?;
                    hurt_control_target(state, id, true);
                    record_dark_enemy_tp(state, id, 45);
                }
                if r.outcome == crate::practice::Outcome::Won
                    && state.practice.is_some_and(|x| x.opponent == r.opponent)
                {
                    award_victory(state)?;
                } else {
                    award_control_secondary(state, r)?;
                }
                actual
            }
            Target::Friendly(r) if state.pets.hostile().admits(r) => {
                let target = state.pets.hostile();
                let n = incoming_damage(
                    state,
                    target,
                    if magical {
                        target.magical_damage(amount)
                    } else {
                        amount
                    },
                    magical,
                );
                let actual = pet_actions::apply_pet_damage_v2(
                    state,
                    target,
                    IncomingV2 {
                        base: crate::puppetmaster_effects::Incoming {
                            source: p.recipient().map(Target::Friendly),
                            action,
                            attack,
                            event: state.clock.ticks().saturating_add(1),
                            kind: if magical {
                                crate::puppetmaster_effects::DamageKind::Magical
                            } else {
                                crate::puppetmaster_effects::DamageKind::Physical
                            },
                            amount: n,
                            area: false,
                            retaliation: false,
                        },
                        flavor,
                        role,
                    },
                )?;
                if actual > 0 && state.pets.hostile().alive() {
                    state.pets.hostile_mut().enmity_recipient(
                        p.recipient().ok_or("Automaton source retired")?,
                        actual.saturating_mul(2),
                        actual.saturating_mul(6),
                    )?;
                }
                actual
            }
            _ => 0,
        }
    } else {
        match t {
            Target::Friendly(Recipient::Player) => {
                let n = if magical {
                    paladin_actions::magic_damage(
                        state,
                        0,
                        state.real_magic.effects.magical(0, amount),
                    )
                } else {
                    amount
                };
                let actual = hurt_player(state, n);
                sync_player_hp(state);
                actual
            }
            Target::Friendly(Recipient::Companion(m)) => {
                let n = if magical {
                    paladin_actions::magic_damage(
                        state,
                        m as u8,
                        state.real_magic.effects.magical(m as u8, amount),
                    )
                } else {
                    amount
                };
                hurt_companion(state, m, n)
            }
            Target::Friendly(r) if state.pets.player().admits(r) => {
                beastmaster_actions::hurt_player_pet_from_v2(
                    state,
                    amount,
                    magical,
                    p.recipient().map(Target::Friendly),
                    action,
                    attack,
                    false,
                    flavor,
                    role,
                )?
            }
            _ => 0,
        }
    };
    if actual > 0 {
        if let Target::Friendly(r) = t {
            let cap = friend_health(state, t).map_or(1, |(_, cap)| cap);
            if h && state.pets.hostile().alive() {
                state
                    .pets
                    .hostile_mut()
                    .recipient_hurt_with_cap(r, actual, cap);
            }
        }
    }
    Ok(actual)
}
pub(super) fn control(state: &mut State, h: bool, t: Target, s: Spell) -> bool {
    if super::bard_sleep_actions::sleep_blocked(state, t, s) {
        return false;
    }
    let applied = match t {
        Target::Enemy(id) if !h => {
            let rounds = state.combat_rounds();
            control_ops!(state).prepare_pools(&rounds);
            control_ops!(state).apply(id, s, 1)
        }
        Target::Friendly(r) => {
            let status = match s {
                Spell::Slow => Status::Slow,
                Spell::Paralyze => Status::Paralyze,
                Spell::Blind | Spell::Flash => Status::Blind,
                Spell::Silence => Status::Silence,
                Spell::Stun => Status::Stun,
                _ => return false,
            };
            if state.pets.player().admits(r) {
                state.pets.player_mut().apply_status(status, 1800, 0)
            } else if state.pets.hostile().admits(r) {
                state.pets.hostile_mut().apply_status(status, 1800, 0)
            } else if let Some(actor) = native_actor(t) {
                let e = match s {
                    Spell::Paralyze => crate::friendly_afflictions::Effect::Paralyze,
                    Spell::Blind | Spell::Flash => crate::friendly_afflictions::Effect::Blind,
                    Spell::Silence => crate::friendly_afflictions::Effect::Silence,
                    _ => return false,
                };
                state.apply_affliction(actor, e, 1800)
            } else {
                false
            }
        }
        _ => false,
    };
    super::bard_sleep_actions::sleep_landed(state, t, s, applied);
    applied
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PayloadAugment {
    pub fire: u8,
    pub ice: u8,
    pub optic: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ImpactContext {
    pub action: Action,
    pub target: Target,
    pub augmentation: Option<PayloadAugment>,
}
pub(super) fn impact(
    state: &mut State,
    h: bool,
    p: crate::pets::State,
    pending: crate::pets::Pending,
) -> Result<bool, String> {
    if state.puppetmaster_toolkit.adopted()
        && puppetmaster_toolkit_actions::impact(state, h, p, pending)?
    {
        return Ok(true);
    }
    if state.puppetmaster_circuits.adopted()
        && puppetmaster_circuits_actions::impact(state, h, p, pending)?
    {
        return Ok(true);
    }
    if state.puppetmaster_feedback.adopted()
        && puppetmaster_feedback_actions::impact(state, h, p, pending)?
    {
        return Ok(true);
    }
    if pending.action == crate::puppetmaster_effects::REPLICATOR
        || pending.action == crate::puppetmaster_triggers::REACTIVE_SHIELD
    {
        return puppetmaster_effects_actions::impact(state, h, p, pending);
    }
    let Some(action) = Action::decode(pending.action) else {
        return Ok(false);
    };
    let paid = runtime_mut(state, h).pending.take();
    let Some(paid) = paid else {
        return Ok(true);
    };
    let a = assembly(state, h);
    let expected_payment =
        puppetmaster_effects_actions::paid_mp(state.puppetmaster_effects, h, a, action);
    let captured = puppetmaster_effects_actions::take_capture(state, h);
    if p.kind() != Some(Kind::Automaton)
        || !eligible_action(
            a,
            action,
            p.level(),
            if h { Merits::default() } else { merits(state) },
            h,
        )
        || !permitted_target(p, action, paid.target)
        || paid.mp != expected_payment
        || paid.tp != if action.weapon_skill() { 1000 } else { 0 }
        || paid.action != action
        || paid.generation != p.generation()
        || paid.scene != pet_actions::scene(state).0
        || paid.population != pet_actions::scene(state).1
        || paid.assembly != a.assembly()
        || paid.target != pending.target
        || paid.mp != pending.paid_mp
        || paid.tp != pending.paid_tp
        || pending.generation != p.generation()
        || pending.scene != paid.scene
        || !within(
            state,
            p,
            paid.target,
            action.range().max(if action.friendly() { 20. } else { 0. }),
        )
    {
        return Ok(true);
    }
    if action.spell() && p.remaining(Status::Silence) > 0 {
        return Ok(true);
    }
    resolve_validated_action(
        state,
        h,
        p,
        ImpactContext {
            action,
            target: paid.target,
            augmentation: captured.map(|x| PayloadAugment {
                fire: x.fire,
                ice: x.ice,
                optic: x.optic,
            }),
        },
    )
}
pub(super) fn resolve_validated_action(
    state: &mut State,
    h: bool,
    p: crate::pets::State,
    context: ImpactContext,
) -> Result<bool, String> {
    let action = context.action;
    let captured = context.augmentation;
    let a = assembly(state, h);
    let r = runtime(state, h);
    let skill = if h {
        pup::skill_caps(a.head(), a.frame(), p.level())[2]
    } else {
        a.skill(2, p.level(), merits(state))
    };
    let action_scale = if state.puppetmaster_effects.adopted() {
        puppetmaster_effects_actions::optic(a)
    } else {
        1
    };
    let magic_bonus = action_scale
        * (if a.attachment(2243) { 10 } else { 0 }
            + if a.attachment(2245) { 20 } else { 0 }
            + if a.attachment(2410) && !state.puppetmaster_effects.adopted() {
                10 * r.stacks(1)
            } else {
                0
            }
            + if a.attachment(2327) { 15 } else { 0 })
        + captured.map_or(0, |x| 10 * u16::from(x.ice) * u16::from(x.optic))
        + 5 * u16::from(if h { 0 } else { merits(state).optimization });
    let attack = if action.weapon_skill() {
        crate::puppetmaster_effects::AttackKind::Special
    } else if action.ranged() {
        crate::puppetmaster_effects::AttackKind::Ranged
    } else if action.spell() {
        crate::puppetmaster_effects::AttackKind::Spell
    } else {
        crate::puppetmaster_effects::AttackKind::Melee
    };
    let mut amount = 0;
    match action {
        Action::Cure | Action::CureII | Action::CureIII | Action::CureIV | Action::CureV => {
            let power = match action {
                Action::Cure => 30,
                Action::CureII => 90,
                Action::CureIII => 180,
                Action::CureIV => 360,
                _ => 550,
            } + skill / 3;
            let power = if !h {
                crate::puppetmaster_gear_effects::cure_power(
                    state.puppetmaster_gear_effects,
                    state.career,
                    state.inventory,
                    power,
                )
            } else {
                power
            };
            amount = heal_direct(state, context.target, power)?;
        }
        Action::PoisonCleanse | Action::BlindCleanse | Action::ParalyzeCleanse => {
            let (e, s) = status_for(action).unwrap();
            if let Some(actor) = native_actor(context.target) {
                state.afflictions.remove(actor, e);
            } else if let Target::Friendly(t) = context.target {
                if state.pets.player().admits(t) {
                    state.pets.player_mut().clear_status(s);
                } else if state.pets.hostile().admits(t) {
                    state.pets.hostile_mut().clear_status(s);
                }
            }
        }
        Action::Protect | Action::Shell | Action::Haste => {
            let s = spell(action).unwrap();
            if let Some(actor) = native_actor(context.target) {
                state.real_magic.effects.apply(actor, s);
            } else if let Target::Friendly(t) = context.target {
                let b = crate::pets::Benefit {
                    spell: Some(s),
                    remaining: crate::support_magic::duration(s),
                    pool: 0,
                };
                if state.pets.player().admits(t) {
                    state.pets.player_mut().apply_benefit(b);
                } else if state.pets.hostile().admits(t) {
                    state.pets.hostile_mut().apply_benefit(b);
                }
            }
        }
        Action::Slow | Action::Paralyze | Action::Blind | Action::Silence => {
            let spell = spell(action).unwrap();
            if state.puppetmaster_feedback.adopted() {
                let level = match context.target {
                    Target::Enemy(id) => state
                        .round_for_actor(id)
                        .map(crate::melee_skills::foe_level),
                    Target::Friendly(Recipient::Player) => {
                        Some(crate::melee_skills::career_level(state.career))
                    }
                    Target::Friendly(Recipient::Companion(_)) => Some(state.party_battle.level()),
                    Target::Friendly(r) if state.pets.player().admits(r) => {
                        Some(state.pets.player().level())
                    }
                    Target::Friendly(r) if state.pets.hostile().admits(r) => {
                        Some(state.pets.hostile().level())
                    }
                    _ => None,
                };
                if let Some(level) = level {
                    let id = match context.target {
                        Target::Enemy(id) => id,
                        _ => 0,
                    };
                    let adjustment = puppetmaster_feedback_actions::spell_adjustment(
                        state,
                        h,
                        spell,
                        context.target,
                    );
                    if crate::campaign_magic::resistance_divisor_with_adjustment(
                        state.clock.ticks(),
                        spell,
                        id,
                        p.level(),
                        level,
                        adjustment,
                    ) > 0
                    {
                        control(state, h, context.target, spell);
                    }
                }
            } else {
                control(state, h, context.target, spell);
            }
        }
        Action::Fire
        | Action::Blizzard
        | Action::Aero
        | Action::Stone
        | Action::Thunder
        | Action::Water
        | Action::Drain
        | Action::Aspir => {
            let s = spell(action).unwrap();
            let defender = match context.target {
                Target::Enemy(id) => state
                    .round_for_actor(id)
                    .map(crate::melee_skills::foe_level),
                Target::Friendly(Recipient::Player) => {
                    Some(crate::melee_skills::career_level(state.career))
                }
                Target::Friendly(Recipient::Companion(_)) => Some(state.party_battle.level()),
                Target::Friendly(t) if state.pets.player().admits(t) => {
                    Some(state.pets.player().level())
                }
                Target::Friendly(t) if state.pets.hostile().admits(t) => {
                    Some(state.pets.hostile().level())
                }
                _ => None,
            };
            if let Some(level) = defender {
                let id = match context.target {
                    Target::Enemy(id) => id,
                    _ => 0,
                };
                let adjustment = if state.puppetmaster_feedback.adopted() {
                    puppetmaster_feedback_actions::spell_adjustment(state, h, s, context.target)
                } else {
                    (if a.attachment(2348) { -10 } else { 0 })
                        + super::bard_enfeebling_actions::threshold_bonus(state, context.target, s)
                };
                let div = crate::campaign_magic::resistance_divisor_with_adjustment(
                    state.clock.ticks(),
                    s,
                    id,
                    p.level(),
                    level,
                    adjustment,
                );
                if div > 0 {
                    let raw = percent(25 + skill / 2 + u16::from(p.level()), 100 + magic_bonus);
                    let raw = if state.puppetmaster_feedback.adopted() {
                        state
                            .pfd_key(context.target)
                            .and_then(|k| puppetmaster_feedback_actions::burst(state, k, s))
                            .map_or(raw, |(_, percent)| self::percent(raw, percent))
                    } else {
                        raw
                    };
                    let power = raw / u16::from(div);
                    if action == Action::Aspir {
                        let drained = match context.target {
                            Target::Enemy(id) if !h => control_ops!(state).drain_mp(id, power),
                            Target::Friendly(Recipient::Player) if h => {
                                let n = power.min(state.magic.mana);
                                state.magic.mana -= n;
                                n
                            }
                            Target::Friendly(t) if state.pets.player().admits(t) => {
                                let n = power.min(state.pets.player().mp());
                                state.pets.player_mut().spend_mp(n);
                                n
                            }
                            Target::Friendly(t) if state.pets.hostile().admits(t) => {
                                let n = power.min(state.pets.hostile().mp());
                                state.pets.hostile_mut().spend_mp(n);
                                n
                            }
                            _ => 0,
                        };
                        let cap = effective_caps(state, p).mp;
                        amount = pet_mut(state, h).restore_mp_capped(drained, cap);
                    } else {
                        amount = damage_v2(
                            state,
                            h,
                            p,
                            context.target,
                            power,
                            true,
                            action as u16,
                            attack,
                            damage_catalog::spell(s),
                            PacketRole::Primary,
                        )?;
                        if action == Action::Drain {
                            let cap = effective_caps(state, p).hp;
                            pet_mut(state, h).heal_capped(amount, cap);
                        }
                    }
                }
            }
        }
        Action::Strobe => match context.target {
            Target::Enemy(id) if !h => {
                pet_hate!(state).enmity_claim(id, action_scale, 1200 * action_scale)?;
            }
            Target::Friendly(t) if h => {
                state
                    .pets
                    .hostile_mut()
                    .enmity_recipient(t, action_scale, 1200 * action_scale)?;
            }
            _ => {}
        },
        Action::Flash => {
            control(state, h, context.target, Spell::Flash);
        }
        Action::Shield => {
            pet_mut(state, h).apply_benefit(crate::pets::Benefit {
                spell: Some(Spell::Stoneskin),
                remaining: u32::from(crate::stoneskin::DURATION),
                pool: (100 + 25 * r.stacks(3)) * action_scale,
            });
        }
        Action::Erase => {
            if state.puppetmaster_effects.adopted() {
                puppetmaster_effects_actions::erase(state, h);
            } else {
                for s in [
                    Status::Poison,
                    Status::Blind,
                    Status::Paralyze,
                    Status::Silence,
                ] {
                    pet_mut(state, h).clear_status(s);
                }
                runtime_mut(state, h).maneuvers = pup::Actor::default().maneuvers;
            }
        }
        Action::Converter => {
            let cost = (p.hp() / 10).min(p.hp().saturating_sub(1));
            pet_mut(state, h).receive_damage(cost);
            let cap = effective_caps(state, p).mp;
            amount = pet_mut(state, h).restore_mp_capped(cost, cap);
        }
        Action::Economizer => {
            let cap = effective_caps(state, p).mp;
            amount =
                pet_mut(state, h).restore_mp_capped((30 + 20 * r.stacks(7)) * action_scale, cap);
            if state.puppetmaster_effects.adopted() {
                puppetmaster_effects_actions::consume(runtime_mut(state, h), 7, 3);
            } else {
                runtime_mut(state, h).maneuvers = pup::Actor::default().maneuvers;
            }
        }
        _ => {
            let mut f = pet_actions::fighter_without_smoke_accuracy(state, p)?;
            let index = usize::from(action.ranged());
            let sk = if h {
                pup::skill_caps(a.head(), a.frame(), p.level())[index]
            } else {
                a.skill(index, p.level(), merits(state))
            };
            if action.ranged() {
                let melee_skill = if h {
                    pup::skill_caps(a.head(), a.frame(), p.level())[0]
                } else {
                    a.skill(0, p.level(), merits(state))
                };
                let divisor = if p.remaining(Status::Blind) > 0 { 2 } else { 1 };
                let melee_accuracy = crate::physical::skill_accuracy(melee_skill) / divisor;
                let ranged_accuracy = crate::physical::skill_accuracy(sk) / divisor;
                f.accuracy = f
                    .accuracy
                    .saturating_sub(melee_accuracy)
                    .saturating_add(ranged_accuracy);
                f.damage = f
                    .damage
                    .saturating_sub(melee_skill / 12)
                    .saturating_add(sk / 12);
                if a.attachment(2247) {
                    f.accuracy += 10 * (1 + r.stacks(2));
                }
                if a.attachment(2324) {
                    f.accuracy = f.accuracy.saturating_sub(10);
                } // March2010: no distance accuracy penalty.
            }
            f.accuracy = puppetmaster_damage_actions::smoke_accuracy(state, p, f.accuracy);
            let defender = match context.target {
                Target::Enemy(id) => state
                    .round_for_actor(id)
                    .map(|x| crate::physical::enemy(state, x)),
                Target::Friendly(Recipient::Player) => Some(crate::physical::player(state)),
                Target::Friendly(t) if state.pets.player().admits(t) => Some(
                    pet_actions::fighter_with_effects(state, state.pets.player())?,
                ),
                Target::Friendly(t) if state.pets.hostile().admits(t) => Some(
                    pet_actions::fighter_with_effects(state, state.pets.hostile())?,
                ),
                Target::Friendly(Recipient::Companion(m)) => {
                    Some(crate::physical::companion(state, m))
                }
                _ => None,
            };
            let evasion = defender.map_or(20 + u16::from(p.level()) * 2, |f| f.evasion);
            let chance = crate::melee_skills::hit_rate(
                f.accuracy,
                evasion,
                p.level(),
                defender.map_or(p.level(), |f| f.level),
            );
            let hit = match p.recipient() {
                Some(source) => puppetmaster_damage_actions::roll_accuracy(
                    state,
                    Target::Friendly(source),
                    context.target,
                    chance,
                ),
                None => state.tactical.skills.roll(chance),
            };
            if hit {
                let mut power = defender.map_or(f.damage + f.attack / 8, |defender| {
                    crate::physical::resolve(f, defender, &mut state.tactical.skills)
                });
                let magical = action == Action::MagicMortar;
                if action.weapon_skill() {
                    power = power.saturating_mul(
                        if matches!(action, Action::StringClipper | Action::ArmorPiercer) {
                            4
                        } else {
                            3
                        },
                    );
                    if a.attachment(2409) {
                        power = percent(
                            power,
                            if state.puppetmaster_effects.adopted() {
                                100 + captured
                                    .map_or(0, |x| 10 * u16::from(x.fire) * u16::from(x.optic))
                            } else {
                                110 + 10 * r.stacks(0)
                            },
                        );
                    }
                }
                if a.attachment(2413)
                    && !action.ranged()
                    && state
                        .tactical
                        .skills
                        .roll((5 + 5 * r.stacks(4)).min(25) as u8)
                {
                    power = power.saturating_mul(2);
                }
                amount = damage_v2(
                    state,
                    h,
                    p,
                    context.target,
                    power,
                    magical,
                    action as u16,
                    attack,
                    if action.weapon_skill() {
                        damage_catalog::pup_ws(action as u16)
                    } else if action.ranged() {
                        DamageFlavor::Physical(PhysicalForm::Piercing)
                    } else {
                        damage_catalog::pup_melee(a.frame())
                    },
                    PacketRole::Primary,
                )?;
                if a.attachment(2255) && !action.weapon_skill() && !action.ranged() && amount > 0 {
                    if state.puppetmaster_damage.adopted() {
                        puppetmaster_damage_actions::volt(state, h, p, context.target)?;
                    } else {
                        let extra = damage(
                            state,
                            h,
                            p,
                            context.target,
                            3 + 3 * r.stacks(4),
                            true,
                            2255,
                            // An added elemental proc is not an independently admitted special.
                            crate::puppetmaster_effects::AttackKind::Unknown,
                        )?;
                        amount = amount.saturating_add(extra);
                    }
                }
                if a.attachment(2412)
                    && !state.puppetmaster_circuits.adopted()
                    && action.weapon_skill()
                    && amount > 0
                {
                    control(state, h, context.target, Spell::Stun);
                }
                if action == Action::CannibalBlade {
                    let cap = effective_caps(state, p).hp;
                    pet_mut(state, h).heal_capped(amount, cap);
                }
                if action == Action::Daze {
                    control(state, h, context.target, Spell::Stun);
                }
                if amount > 0 && !action.weapon_skill() {
                    pet_mut(state, h).grant_tp(100);
                }
            }
            if !h
                && within(state, p, context.target, action.range())
                && state.tactical.skills.roll(35)
            {
                state.puppetmaster.award_skill(index, p.level());
            }
        }
    }
    if action.spell() && !h && state.tactical.skills.roll(50) {
        state.puppetmaster.award_skill(2, p.level());
    }
    if !h && action.friendly() && amount > 0 {
        for round in state
            .combat_rounds()
            .into_iter()
            .flatten()
            .filter(|r| r.active())
        {
            pet_hate!(state).enmity_claim(
                round.opponent.npc_id(),
                amount,
                amount.saturating_mul(3),
            )?;
        }
    }
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::PetHit {
            pet: p.recipient().ok_or("Automaton source retired")?,
            target: context.target,
            amount,
            outgoing: true,
        },
    );
    pet_actions::settle_lifecycle(state)?;
    Ok(true)
}

pub(super) fn validate_checkpoint(cp: &Checkpoint, scene: u64) -> Result<(), String> {
    cp.puppetmaster.validate()?;
    cp.puppetmaster_rewards.validate()?;
    let book = cp.puppetmaster_rewards;
    let s = cp.puppetmaster;
    if s.used() && !book.starter_earned() {
        return Err("PUP runtime requires earned starter provenance".into());
    }
    if book.starter_earned()
        && (book.owned_heads() & s.head().bit() == 0 || book.owned_frames() & s.frame().bit() == 0)
    {
        return Err("PUP assembly is not owned".into());
    }
    for id in s.equipped() {
        if id != 0
            && pup::attachment_index(id).is_none_or(|i| book.owned_attachments() & (1 << i) == 0)
        {
            return Err("PUP attachment lacks ownership".into());
        }
    }
    for h in [false, true] {
        let p = if h {
            cp.pets.hostile()
        } else {
            cp.pets.player()
        };
        let r = if h { s.hostile } else { s.player };
        if r.generation == 0 {
            if p.kind() == Some(Kind::Automaton)
                && pup::assembly_from_profile(p.profile_reference().map_or(0, |x| x.id)).is_some()
            {
                return Err("Automaton lacks its independent runtime".into());
            }
            continue;
        }
        let Some((head, frame)) =
            pup::assembly_from_profile(p.profile_reference().map_or(0, |x| x.id))
        else {
            return Err("Runtime cannot adopt legacy profile5".into());
        };
        if !p.alive()
            || p.kind() != Some(Kind::Automaton)
            || p.generation() != r.generation
            || !h
                && (head != s.head()
                    || frame != s.frame()
                    || p.owner() != Some(Owner::Player)
                    || p.level() > pup::effective_level(cp.career))
        {
            return Err("Automaton generation or configuration differs".into());
        }
        let mut config = if h { pup::State::default() } else { s };
        if h {
            config.configure(head, frame, 63, 15, false)?;
        }
        let caps = if h {
            puppetmaster_effects_actions::configured_caps(
                config,
                p.level(),
                cp.puppetmaster_effects.adopted(),
            )
        } else {
            crate::puppetmaster_gear_effects::pet_caps(
                cp.puppetmaster_gear_effects,
                cp.career,
                cp.inventory,
                config,
                p.level(),
                cp.puppetmaster_effects.adopted(),
            )
        };
        if p.hp() > caps.hp || p.mp() > caps.mp {
            return Err("Automaton exceeds its effective assembly resources".into());
        }
        if r.repair.remaining > 0 && !h && s.recast(Ability::Repair) == 0 {
            return Err("Repair pulse lacks its paid recast".into());
        }
        if r.overdrive > 0
            && !h
            && (s.recast(Ability::Overdrive) == 0
                || cp.career.main() != Some(crate::jobs::Job::Puppetmaster))
        {
            return Err("Overdrive lacks its paid main-job clock".into());
        }
        if p.pending().is_some_and(|q| {
            puppetmaster_trial_runtime_actions::owns_checkpoint(cp, h, q)
                || puppetmaster_toolkit_actions::owns_checkpoint(cp, h, q)
                || puppetmaster_circuits_actions::owns_checkpoint(cp, h, q)
        }) {
            continue;
        }
        match (r.pending, p.pending()) {
            (Some(receipt), Some(pending)) => {
                let m = if !h
                    && cp.career.main() == Some(crate::jobs::Job::Puppetmaster)
                    && pup::effective_level(cp.career) >= 75
                {
                    book.merits()
                } else {
                    Merits::default()
                };
                if !eligible_action(config, receipt.action, p.level(), m, h)
                    || !permitted_target(p, receipt.action, receipt.target)
                    || receipt.mp
                        != puppetmaster_effects_actions::paid_mp(
                            cp.puppetmaster_effects,
                            h,
                            config,
                            receipt.action,
                        )
                    || receipt.tp
                        != if receipt.action.weapon_skill() {
                            1000
                        } else {
                            0
                        }
                    || receipt.action.spell() && r.spell_clock == 0
                    || receipt.action.ranged() && r.ranged_clock == 0
                    || receipt.action as u16 >= 460 && r.attachment_clock == 0
                    || receipt.action as u16 != pending.action
                    || receipt.generation != pending.generation
                    || receipt.target != pending.target
                    || receipt.scene != pending.scene
                    || receipt.scene != scene
                    || receipt.population != cp.area_identity
                    || receipt.assembly != config.assembly()
                    || receipt.mp != pending.paid_mp
                    || receipt.tp != pending.paid_tp
                {
                    return Err("Automaton action differs from its actual paid PET channel".into());
                }
            }
            (None, Some(pending))
                if cp.puppetmaster_feedback.adopted()
                    && (if h {
                        cp.puppetmaster_feedback.hostile
                    } else {
                        cp.puppetmaster_feedback.player
                    })
                    .pending
                    .is_some_and(|r| r.action == pending.action) => {}
            (None, Some(pending))
                if cp.puppetmaster_effects.adopted()
                    && (pending.action == crate::puppetmaster_effects::REPLICATOR
                        || cp.puppetmaster_triggers.adopted()
                            && pending.action == crate::puppetmaster_triggers::REACTIVE_SHIELD) => {
            }
            (None, None) => {}
            _ => return Err("Automaton typed action receipt missing".into()),
        }
    }
    Ok(())
}

/// Private codec fixture only. Ordinary job-access capabilities remain gated.
#[cfg(test)]
pub(super) fn fixture(level: u8) -> Authority {
    let mut h = summoner_tests::at_level(level);
    for slot in Slot::ALL {
        if h.state.inventory.equipped(slot).is_some() {
            assert!(h.state.inventory.equip_slot(slot, None, h.state.career));
        }
    }
    let rules = crate::job_content::rules_for(h.state.career).unwrap();
    let roster = h.state.career.encode_roster_xp();
    let mut encoded = h.state.career.encode(rules).unwrap();
    encoded[4] = crate::jobs::Job::Puppetmaster as u8;
    h.state.career = crate::jobs::Career::decode(&encoded, rules).unwrap();
    h.state.career.restore_roster_xp(&roster).unwrap();
    h.state
        .career
        .award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            rules,
        )
        .unwrap();
    h.state
        .paladin
        .reconcile(h.state.career, true, h.state.paladin_rewards.merits());
    h.state
        .dark_knight
        .reconcile(h.state.career, true, h.state.dark_knight_rewards.merits());
    h.state.support_abilities.reconcile(h.state.career, true);
    h.state.mnk_toolkit.reconcile(h.state.career, true);
    h.state
        .tactical
        .abilities
        .reconcile(h.state.career, true, h.state.party_battle);
    h.state.party_battle.reconcile_level(h.state.career);
    h.state.health.hp = h.state.resource_caps().hp;
    h.state.magic.mana = h.state.resource_caps().mp;
    if let Some(r) = h.state.practice {
        h.state.practice = Some(if let Some(reference) = r.enemy_reference() {
            crate::practice::Round::for_bound_enemy(
                r.opponent,
                h.state.health.hp,
                h.state.career,
                reference,
            )
            .unwrap()
        } else {
            crate::practice::Round::for_career(r.opponent, h.state.health.hp, h.state.career)
                .unwrap()
        });
    }
    h.state
        .puppetmaster_rewards
        .acquire_component(crate::puppetmaster_rewards::Component::Starter)
        .unwrap();
    let animator = crate::inventory::Item::decode(17859).unwrap();
    assert!(h.state.inventory.add(animator, 1));
    assert!(h
        .state
        .inventory
        .equip_slot(Slot::Range, Some(animator), h.state.career));
    h
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    pub(in crate::authority) fn activate(h: &mut Authority) {
        assert_eq!(
            h.state.puppetmaster_ability_blocker(Ability::Activate),
            None
        );
        assert!(h.use_puppetmaster_ability(Ability::Activate).unwrap());
        let (s, p) = pet_actions::scene(&h.state);
        let pos = h.state.player.position + Vec3::X;
        assert!(h.state.pets.player_mut().place(s, p, pos, 0.));
    }
    fn finish(h: &mut Authority) {
        let ticks = h.state.pets.player().pending().unwrap().remaining;
        for _ in 0..ticks {
            h.state.pets.player_mut().tick();
        }
        let pending = h.state.pets.player_mut().take_ready_action().unwrap();
        let p = h.state.pets.player();
        assert!(impact(&mut h.state, false, p, pending).unwrap());
    }
    #[test]
    fn puppetmaster_actual_repair_consumes_equipped_oil_once_and_continue_phase() {
        let mut h = fixture(15);
        activate(&mut h);
        let oil = crate::inventory::Item::decode(18731).unwrap();
        h.state.inventory.add(oil, 2);
        assert!(h
            .state
            .inventory
            .equip_slot(Slot::Ammo, Some(oil), h.state.career));
        h.state.pets.player_mut().receive_damage(50);
        let hp = h.state.pets.player().hp();
        assert!(h.use_puppetmaster_ability(Ability::Repair).unwrap());
        assert_eq!(h.state.pets.player().hp(), hp);
        assert_eq!(h.state.inventory.count(oil), 1);
        assert!(!h.use_puppetmaster_ability(Ability::Repair).unwrap());
        for _ in 0..77 {
            tick(&mut h.state).unwrap();
        }
        let encoded = h.state.puppetmaster.encode();
        let mut copy = h.state.clone();
        copy.puppetmaster = pup::State::decode(&encoded).unwrap();
        for _ in 0..103 {
            tick(&mut h.state).unwrap();
            tick(&mut copy).unwrap();
        }
        assert_eq!(h.state.pets.player().hp(), hp + 10);
        assert_eq!(h.state.pets.player(), copy.pets.player());
        assert_eq!(h.state.puppetmaster, copy.puppetmaster);
    }
    #[test]
    fn puppetmaster_autonomous_heal_pays_actual_pet_mp_and_preserves_deploy_channel() {
        let mut h = fixture(30);
        activate(&mut h);
        h.state.health.hp = 1;
        sync_player_hp(&mut h.state);
        let master = h.state.magic.mana;
        let mp = h.state.pets.player().mp();
        let target = Target::Friendly(Recipient::Player);
        assert_eq!(choose_spell(&h.state, false), Some((Action::Cure, target)));
        begin(&mut h.state, false, Action::Cure, target).unwrap();
        assert_eq!(h.state.pets.player().mp(), mp - 8);
        assert_eq!(h.state.magic.mana, master);
        let before = h.checkpoint();
        let scene = pet_actions::scene(&h.state).0;
        validate_checkpoint(&before, scene).unwrap();
        validate_pet_checkpoint(&before, scene).unwrap();
        assert!(!h.use_puppetmaster_ability(Ability::Deploy).unwrap());
        assert_eq!(h.checkpoint(), before);
        finish(&mut h);
        assert!(h.state.health.hp > 1);
        assert_eq!(h.state.magic.mana, master);
        assert!(h.state.puppetmaster.player.pending.is_none());
        assert!(h.state.puppetmaster.player.spell_clock > 0);
    }
    #[test]
    fn puppetmaster_forged_spell_receipt_or_wrong_generation_cannot_heal() {
        let mut h = fixture(30);
        activate(&mut h);
        h.state.health.hp = 1;
        sync_player_hp(&mut h.state);
        begin(
            &mut h.state,
            false,
            Action::Cure,
            Target::Friendly(Recipient::Player),
        )
        .unwrap();
        let actual = h.state.puppetmaster.player.pending.unwrap();
        h.state.puppetmaster.player.pending.as_mut().unwrap().mp = 0;
        let cp = h.checkpoint();
        assert!(validate_checkpoint(&cp, pet_actions::scene(&h.state).0).is_err());
        finish(&mut h);
        assert_eq!(h.state.health.hp, 1);
        h.state.puppetmaster.player.pending = Some(actual);
        reconcile(&mut h.state);
        assert!(h.state.puppetmaster.player.pending.is_none());
    }
    #[test]
    fn puppetmaster_frame_skills_maneuvers_and_merits_feed_actual_fighters() {
        let mut h = fixture(75);
        for c in [
            crate::puppetmaster_rewards::Component::ValoredgeKit,
            crate::puppetmaster_rewards::Component::SharpshotKit,
            crate::puppetmaster_rewards::Component::StormwakerKit,
        ] {
            h.state.puppetmaster_rewards.acquire_component(c).unwrap();
        }
        assert!(h
            .configure_puppetmaster(Head::Valoredge, Frame::Valoredge)
            .unwrap());
        activate(&mut h);
        let p = h.state.pets.player();
        let before = pet_actions::fighter_with_effects(&h.state, p).unwrap();
        for _ in 0..100 {
            h.state.puppetmaster.award_skill(0, 75);
        }
        assert!(h.state.puppetmaster.player.maneuver(0, false));
        let after = pet_actions::fighter_with_effects(&h.state, p).unwrap();
        assert!(after.attack > before.attack);
        assert!(after.accuracy > before.accuracy);
        h.state.puppetmaster.player.overload = 600;
        let overloaded = pet_actions::fighter_with_effects(&h.state, p).unwrap();
        assert!(overloaded.attack < after.attack);
        assert!(h.use_puppetmaster_ability(Ability::Overdrive).unwrap());
        let driven = pet_actions::fighter_with_effects(&h.state, p).unwrap();
        assert!(driven.attack > after.attack);
        assert_eq!(h.state.puppetmaster.player.overdrive, 3600);
        assert_eq!(h.state.puppetmaster.player.overload, 0);
    }
    #[test]
    fn puppetmaster_ranged_and_hostile_automaton_use_distinct_actual_resources() {
        let mut h = fixture(30);
        h.state
            .puppetmaster_rewards
            .acquire_component(crate::puppetmaster_rewards::Component::SharpshotKit)
            .unwrap();
        h.configure_puppetmaster(Head::Sharpshot, Frame::Sharpshot)
            .unwrap();
        activate(&mut h);
        let target = h.state.practice.unwrap().opponent.npc_id();
        let pos = control_position(&h.state, target).unwrap();
        let (s, pop) = pet_actions::scene(&h.state);
        h.state
            .pets
            .player_mut()
            .place(s, pop, pos - Vec3::X * 8., 0.);
        h.state
            .pets
            .player_mut()
            .set_target(Some(Target::Enemy(target)));
        h.state.pets.player_mut().set_order(Order::Attack);
        assert!(begin_ready_action(&mut h.state, false).unwrap());
        assert_eq!(
            h.state.pets.player().pending().unwrap().action,
            Action::Ranged as u16
        );
        assert_eq!(h.state.pets.player().mp(), 0);
        let caps = {
            let mut c = pup::State::default();
            c.configure(Head::Spiritreaver, Frame::Stormwaker, 63, 15, false)
                .unwrap();
            c.effective_caps(30)
        };
        let mut admission = crate::pets::Admission::called(
            Owner::Hostile(target),
            pup::profile(Head::Spiritreaver, Frame::Stormwaker),
            30,
            s,
            pop,
        )
        .unwrap();
        admission.hp = caps.hp;
        admission.mp = caps.mp;
        h.state.pets.hostile_mut().admit(admission).unwrap();
        h.state
            .pets
            .hostile_mut()
            .place(s, pop, h.state.player.position + Vec3::X * 2., 0.);
        reconcile(&mut h.state);
        let mp = h.state.pets.hostile().mp();
        let own = h.state.pets.player().mp();
        begin(
            &mut h.state,
            true,
            Action::Fire,
            Target::Friendly(Recipient::Player),
        )
        .unwrap();
        assert_eq!(h.state.pets.hostile().mp(), mp - 12);
        assert_eq!(h.state.pets.player().mp(), own);
        assert_ne!(
            h.state.puppetmaster.player.pending,
            h.state.puppetmaster.hostile.pending
        );
    }
    #[test]
    fn puppetmaster_shared_stat_absorb_and_elemental_debuffs_apply_exactly_once() {
        use crate::attributes::Attribute;
        let mut h = fixture(30);
        activate(&mut h);
        let p = h.state.pets.player();
        let raw = pet_actions::base_fighter(p).unwrap();
        let before = pet_actions::fighter_with_effects(&h.state, p).unwrap();
        h.state
            .pets
            .player_mut()
            .apply_stat_absorb(crate::dark_magic::Stat::Strength, 10, 300);
        h.state.pet_effects.apply_elemental(p, Spell::Frost, 1);
        h.state.pet_effects.apply_elemental(p, Spell::Rasp, 1);
        h.state.pet_effects.apply_elemental(p, Spell::Drown, 1);
        h.state.pet_effects.apply_shield_break(p, 300);
        let after = pet_actions::fighter_with_effects(&h.state, h.state.pets.player()).unwrap();
        assert_eq!(
            after.stats.get(Attribute::Strength),
            raw.stats
                .get(Attribute::Strength)
                .saturating_sub(10)
                .max(1)
                .saturating_sub(5)
                .max(1)
        );
        assert_eq!(after.accuracy, before.accuracy.saturating_sub(10));
        assert_eq!(after.defense, before.defense.saturating_sub(15));
        assert_eq!(after.evasion, before.evasion.saturating_sub(40));
        assert!(after.attack < before.attack);
    }
    #[test]
    fn puppetmaster_modified_spell_cost_drives_actual_affordability() {
        let mut h = fixture(30);
        h.state.puppetmaster_rewards.learn_attachment(2327).unwrap();
        h.state
            .puppetmaster
            .equip_attachment(
                0,
                2327,
                h.state.puppetmaster_rewards.owned_attachments(),
                false,
            )
            .unwrap();
        activate(&mut h);
        let id = h.state.practice.unwrap().opponent.npc_id();
        let pos = control_position(&h.state, id).unwrap();
        let (s, pop) = pet_actions::scene(&h.state);
        h.state.pets.player_mut().place(s, pop, pos - Vec3::X, 0.);
        h.state
            .pets
            .player_mut()
            .set_target(Some(Target::Enemy(id)));
        h.state.pets.player_mut().set_order(Order::Attack);
        let mp = h.state.pets.player().mp();
        h.state.pets.player_mut().spend_mp(mp - 13);
        assert_eq!(expected_mp(h.state.puppetmaster, Action::Fire), 14);
        assert!(choose_spell(&h.state, false).is_none());
        begin_ready_action(&mut h.state, false).unwrap();
        assert_eq!(
            h.state.pets.player().pending().unwrap().action,
            Action::Melee as u16
        );
        assert_eq!(h.state.pets.player().mp(), 13);
    }
}
