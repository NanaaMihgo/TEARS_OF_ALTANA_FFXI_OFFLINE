//! Monsters' pets in the authority (`crate::monster_pets`).
//!
//! A won fight against a master holds its fall (`award_owned_round`); at
//! the start of the next tick, before any fight moves, [`tick`] answers
//! it. A pet that falls with its master ([`Fate::Falls`]) and is fighting
//! the character ends that fight fallen ([`fall_from_fight`]: its body
//! falls and waits for its respawn as any fallen monster's, but its fall
//! pays nothing and fires no defeat rule); one standing out of a fight
//! leaves at once. A pet that stays ([`Fate::Stays`]) fights on and is
//! left behind; once it is out of its fight while its master is down, it
//! leaves without a fall, and once its master stands again (a risen one)
//! it is no longer left behind.
//!
//! A master that calls its pets itself (`monster_pets::Call`) calls them
//! in its fight with the character: a called pet (a quest monster, caller
//! `pet`) joined the area unseen beside its master once nothing fought
//! ([`reserve`], `Authority::settle_pets`); its call stands it beside its
//! master (within its roam leash, else where it joined) and sets it on the
//! character by the engine's admission rules; a wave call stands its next
//! wave's pets so at once, a follow-up call so many of its follow-up pets
//! as the count of them standing gives (a range drawn here, as the Sea's
//! draws). A pet joins with its master when the master joins the area.
//! Once the master stands out
//! of its fight, its call ends: a falling pet leaves at once, a staying
//! one once out of its own fight. A pet whose master's content closed (a
//! Zilart or Promathia battlefield won or lost) leaves at once, its fight ended paying
//! nothing.
//!
//! Its content forgets a pet that falls or leaves: a Limbus sector's run
//! counts it gone without its rules (`limbus_actions::dismiss`; a reserve
//! pet may be called again when its master fights again); a called pet is
//! no longer up (it waits unseen for its master's next call).
use super::*;
use crate::monster_pets::Fate;

/// Whether monster `id` stands in the area: present, its respawn wait
/// over and up for its content (a Limbus monster fallen to rise again is
/// not).
fn standing(state: &State, id: u32) -> bool {
    state.area.as_ref().is_some_and(|a| a.actor(id).is_some())
        && state.area_combat.available(id)
        && !state.field_dormant(id)
}

/// Whether monster `id` fights the character (its round active).
pub(super) fn fighting(state: &State, id: u32) -> bool {
    state.round_for_actor(id).is_some_and(|r| r.active())
}

/// Monster `id`'s active fight with the character ends with its fall,
/// paying nothing: no EXP, drop or defeat rule (the reward sites answer
/// only a fight the character's action won). `true` when it fought.
pub(super) fn fall_from_fight(state: &mut State, id: u32) -> Result<bool, String> {
    let Some(mut round) = state.round_for_actor(id).filter(|r| r.active()) else {
        return Ok(false);
    };
    round.enemy_hp = 0;
    round.finish(crate::practice::Outcome::Won);
    store_control_round(state, round)?;
    state.area_combat.resolve(Some(round));
    state.area_motion.resolve_participants(
        state.area.as_deref(),
        &state.area_combat,
        &[Some(round)],
    );
    Ok(true)
}

/// Pet `id` is gone for its content (a Limbus run's; a called pet is no
/// longer up).
fn forget(state: &mut State, id: u32) {
    if crate::limbus_sectors::mob(id).is_some() {
        super::limbus_actions::dismiss(state, id);
    }
    state.monster_pets.dismiss(id);
}

fn log(state: &mut State, line: &'static str) {
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::LimitBreakEvent(line),
    );
}

/// Whether called pet `id` is up (`quest_spawns::Caller::Pet`).
pub(super) fn up(state: &State, id: u32) -> bool {
    state.monster_pets.up(id)
}

/// Whether called pet `id` joins the area unseen: its master stands in
/// the area, it is not up and its join found floor.
pub(super) fn reserve(state: &State, id: u32) -> bool {
    crate::monster_pets::called(id)
        && !up(state, id)
        && !state.monster_pets.unplaced(id)
        && crate::monster_pets::master_of(id)
            .is_some_and(|m| state.area.as_ref().is_some_and(|a| a.actor(m).is_some()))
}

/// Whether called pet `id` joins the area with its master, which joins it
/// now (one of `joining`): it is not up and has not been left out.
pub(super) fn joins_with(state: &State, id: u32, joining: &[u32]) -> bool {
    crate::monster_pets::called(id)
        && !up(state, id)
        && !state.monster_pets.unplaced(id)
        && crate::monster_pets::master_of(id).is_some_and(|m| joining.contains(&m))
}

/// Where called pet `id` joins: beside its master.
pub(super) fn spot(state: &State, id: u32) -> Option<Vec3> {
    let master = crate::monster_pets::master_of(id)?;
    let at = state.area_actor_position(master);
    at.is_finite().then_some(at)
}

/// Whether master `id`'s content closed while it did not fall: a Zilart
/// battlefield's opponent once its battlefield is over, a Promathia
/// battlefield's once its own battlefield is not the open one.
fn closed(state: &State, id: u32) -> bool {
    (super::zilart_actions::opponent_visible(state, id).is_some()
        && state.battlefields.active_index().is_none())
        || (super::cop_actions::opponent_visible(state, id).is_some()
            && !state
                .cop_battlefields
                .active()
                .is_some_and(|(b, _)| b.opponent(id).is_some()))
}

/// The called pets that are opponents of their master's battlefield
/// (`monster_pets::opponent`: Head Wind's) in this area's population.
fn opponent_pets(state: &State) -> Vec<u32> {
    let Some(area) = state.area.as_ref() else {
        return Vec::new();
    };
    crate::promathia_zones::arena_opponents(area.binding().area_ordinal)
        .map(|o| o.id)
        .filter(|id| crate::monster_pets::opponent(*id) && area.actor(*id).is_some())
        .collect()
}

/// Whether called pet `id`'s body is in this area: a `pet` quest monster
/// that joined it, or an opponent of its master's battlefield the area
/// holds.
fn present(state: &State, id: u32) -> bool {
    if crate::monster_pets::opponent(id) {
        state.area.as_ref().is_some_and(|a| a.actor(id).is_some())
    } else {
        state.quest_spawn_present(id)
    }
}

/// Whether pet `id` stands in the area: an opponent of its master's
/// battlefield only while it is up or fights (it is hidden otherwise).
fn pet_standing(state: &State, id: u32) -> bool {
    if crate::monster_pets::opponent(id) {
        up(state, id) || fighting(state, id)
    } else {
        standing(state, id)
    }
}

/// The pets (called or left behind) whose master's content closed leave
/// at once, their fights ended paying nothing: a Zilart or Promathia
/// battlefield won or lost, before the host carries the character out of
/// its arena. A battlefield's opponent pet still fighting (a fight a
/// restore brought back) leaves so too.
pub(super) fn settle_closed(state: &mut State) -> Result<(), String> {
    let mut pets: Vec<u32> = state
        .monster_pets
        .called()
        .iter()
        .chain(state.monster_pets.orphans())
        .copied()
        .collect();
    pets.extend(
        opponent_pets(state)
            .into_iter()
            .filter(|p| fighting(state, *p)),
    );
    for pet in pets {
        if crate::monster_pets::master_of(pet).is_some_and(|m| closed(state, m)) {
            fall_from_fight(state, pet)?;
            forget(state, pet);
        }
    }
    Ok(())
}

/// Whether called pet `id`'s body may stand now: in the population, in
/// no active fight, its respawn wait over and its pose ready (a
/// battlefield's opponent pet is woken afresh as it is called).
fn body_ready(state: &State, id: u32) -> bool {
    present(state, id)
        && !fighting(state, id)
        && (crate::monster_pets::opponent(id)
            || (state.area_combat.available(id)
                && state
                    .area_motion
                    .pose(id)
                    .is_none_or(|p| p.phase == crate::area_motion::Phase::Ready)))
}

/// Battlefield opponent pet `id` is woken as a fresh instance at its home
/// as its master calls it (as entering the battlefield wakes its
/// opponents, `cop_actions`): a pet that fell may be called again.
fn wake(state: &mut State, id: u32) -> Result<(), String> {
    let area = state.area.clone().ok_or("Called pet's area missing")?;
    let actor = area.actor(id).ok_or("Called pet missing from its area")?;
    // A settled earlier fight against it is cleared, as its own respawn
    // would, so it cannot re-apply its recovery.
    if state
        .practice
        .is_some_and(|r| !r.active() && r.opponent.npc_id() == id)
    {
        state.practice = None;
    }
    state.area_combat.prepare_trial_actor(id)?;
    state.area_motion.prepare_trial_actor(actor)?;
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == id) {
        npc.position = actor.home;
    }
    Ok(())
}

/// A spot beside master `master` that bears a body (ENGINE-AUTHORED:
/// rings of 1.5 to 4.5 m round it, as a battlefield's placement).
fn beside(state: &State, master: u32) -> Option<Vec3> {
    let at = state.area_actor_position(master);
    if !at.is_finite() {
        return None;
    }
    [1.5f32, 3., 4.5].into_iter().find_map(|r| {
        (0..12).find_map(|b| {
            let a = b as f32 * std::f32::consts::TAU / 12.;
            state.supported_battlefield_pose(at + Vec3::new(a.cos() * r, 0., a.sin() * r))
        })
    })
}

/// Master `master` calls pet `pet` at tick `now` (its call rule's call,
/// counted): it stands and is set on the character ([`stand`]).
fn call(state: &mut State, master: u32, pet: u32, now: u64) -> Result<(), String> {
    if stand(state, master, pet)? {
        state.monster_pets.count(master, now);
        log(state, "A foe calls its pet!");
    }
    Ok(())
}

/// Master `master` stands pet `pet` (its call counted apart): it stands
/// beside its master (within its roam leash of where it joined) and is set
/// on the character. `false` when nothing stood.
fn stand(state: &mut State, master: u32, pet: u32) -> Result<bool, String> {
    // Its master fights and it is not up (`calls`): the call stands it.
    if crate::monster_pets::opponent(pet) && !up(state, pet) {
        wake(state, pet)?;
    }
    if !state.monster_pets.stand(master, pet) {
        return Ok(false);
    }
    let home = state
        .area
        .as_ref()
        .and_then(|a| a.actor(pet))
        .map(|a| a.home);
    if let (Some(at), Some(home)) = (beside(state, master), home) {
        if at.xz().distance(home.xz()) <= crate::area_motion::ROAM_LEASH
            && state.area_motion.place_ready(pet, at)
        {
            if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == pet) {
                npc.position = at;
            }
        }
    }
    // A battlefield's opponent pet stands where the battlefield stages it
    // (its home in the area's saved population; Head Wind's 20 to 25 m
    // from their masters) and is set on the character only within its home
    // range, where its fight may hold (ENGINE-AUTHORED; beyond it, it
    // waits standing for the character as any hostile does).
    let reach = !crate::monster_pets::opponent(pet)
        || home.is_some_and(|h| {
            h.xz().distance(state.player.position.xz()) <= crate::area_combat::HOME_RANGE
        });
    if state.health.hp > 0 && reach {
        super::aggro_actions::admit(state, pet, 0);
    }
    Ok(true)
}

/// A uniform draw for master `id` at this tick and win count (as the
/// Sea's draws).
fn draw(state: &State, id: u32) -> u64 {
    let mut x = state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(state.progression.wins).rotate_left(29)
        ^ u64::from(id).rotate_left(41);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Master `master`'s wave call at tick `now`: its next wave's pets stand
/// at once (each whose body is ready; the wave counts whatever stood).
fn call_wave(state: &mut State, master: u32, now: u64) -> Result<(), String> {
    let wave = state.monster_pets.wave(master);
    state.monster_pets.count(master, now);
    let mut stood = 0;
    for pet in wave {
        if !up(state, pet) && body_ready(state, pet) && stand(state, master, pet)? {
            stood += 1;
        }
    }
    if stood > 0 {
        log(state, "A foe calls its pets!");
    }
    Ok(())
}

/// Master `master`'s follow-up call at tick `now`: by how many of its
/// follow-up pets stand, so many more (drawn between the rule's least and
/// most) of those not up whose body is ready stand, in table order.
fn call_then(state: &mut State, master: u32, now: u64) -> Result<(), String> {
    let Some((then, pets)) = crate::monster_pets::then_of(master) else {
        return Ok(());
    };
    let pets: Vec<u32> = pets.collect();
    state.monster_pets.followed(master, now);
    let standing = pets.iter().filter(|p| up(state, **p)).count();
    let (least, most) = then.count(standing);
    let n = u64::from(least) + draw(state, master) % (u64::from(most - least) + 1);
    let mut stood = 0;
    for pet in pets {
        if stood >= n {
            break;
        }
        if !up(state, pet) && body_ready(state, pet) && stand(state, master, pet)? {
            stood += 1;
        }
    }
    if stood > 0 {
        log(state, "A foe calls its pets!");
    }
    Ok(())
}

/// Whether master `id`'s HP lets its call rule call (a dragoon's Call
/// Wyvern at half its HP or below): its fight's HP percent, rounded up.
fn hp_allows(state: &State, id: u32) -> bool {
    let Some(call) = crate::monster_pets::call_of(id) else {
        return false;
    };
    if call.hp.is_none() {
        return true;
    }
    state.round_for_actor(id).is_some_and(|r| {
        let max = u32::from(r.max_hp().max(1));
        call.allows((u32::from(r.enemy_hp) * 100).div_ceil(max).min(100) as u8)
    })
}

/// The masters' calls: a master fighting the character calls when its
/// rule is due; out of its fight, its call ends and its pets leave; a pet
/// whose master's content closed leaves at once.
fn calls(state: &mut State) -> Result<(), String> {
    let now = state.clock.ticks();
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return Ok(());
    };
    // The masters of this area's called pets that joined it, and of the
    // battlefield opponent pets it holds.
    let mut masters: Vec<u32> = crate::quest_spawns::zone_spawns(zone)
        .filter(|s| s.caller == crate::quest_spawns::Caller::Pet)
        .filter(|s| state.quest_spawn_present(s.id))
        .map(|s| s.id)
        .chain(opponent_pets(state))
        .filter_map(crate::monster_pets::master_of)
        .collect();
    masters.sort_unstable();
    masters.dedup();
    for master in masters {
        if standing(state, master) && fighting(state, master) {
            state.monster_pets.fights(master, now);
            let wave = crate::monster_pets::call_of(master).is_some_and(|c| c.wave.is_some());
            if state.health.hp > 0
                && state.monster_pets.due(master, now)
                && hp_allows(state, master)
            {
                if wave {
                    call_wave(state, master, now)?;
                } else {
                    let pet = crate::monster_pets::called_by(master)
                        .find(|p| !up(state, *p) && body_ready(state, *p));
                    if let Some(pet) = pet {
                        call(state, master, pet, now)?;
                    }
                }
            }
            if state.health.hp > 0 && state.monster_pets.then_due(master, now) {
                call_then(state, master, now)?;
            }
            continue;
        }
        state.monster_pets.quiet(master);
    }
    // The called pets up: gone from the area, their master's content
    // closed, or their master out of its fight.
    let pets = state.monster_pets.called().to_vec();
    for pet in pets {
        let Some(master) = crate::monster_pets::master_of(pet) else {
            continue;
        };
        if !present(state, pet) {
            state.monster_pets.dismiss(pet);
            continue;
        }
        if closed(state, master) {
            fall_from_fight(state, pet)?;
            forget(state, pet);
            continue;
        }
        // A fallen master's pets answer its fall (above): left behind, or
        // gone.
        if fighting(state, master) || state.monster_pets.orphans().contains(&pet) {
            continue;
        }
        let fate = crate::monster_pets::fate_of(pet);
        if fate == Some(Fate::Falls) {
            if fall_from_fight(state, pet)? {
                log(state, "A pet leaves with its master.");
            }
            forget(state, pet);
        } else if !fighting(state, pet) {
            forget(state, pet);
        }
    }
    Ok(())
}

/// Each tick: the masters' falls held since the last are answered, the
/// pets left behind leave once out of their fights, and the masters call.
pub(super) fn tick(state: &mut State) -> Result<(), String> {
    for master in state.monster_pets.take_fallen() {
        for (pet, fate) in crate::monster_pets::pets_of(master) {
            let fights = fighting(state, pet);
            if !fights && !pet_standing(state, pet) {
                continue;
            }
            match fate {
                Fate::Falls => {
                    if fall_from_fight(state, pet)? {
                        log(state, "A pet falls with its master!");
                    }
                    forget(state, pet);
                    state.monster_pets.settle(pet);
                }
                Fate::Stays => state.monster_pets.leave_behind(pet),
            }
        }
    }
    let orphans = state.monster_pets.orphans().to_vec();
    for pet in orphans {
        let master = crate::monster_pets::master_of(pet);
        if master.is_some_and(|m| standing(state, m)) {
            state.monster_pets.settle(pet);
            continue;
        }
        // Its master's content closed: it leaves at once.
        if master.is_some_and(|m| closed(state, m)) {
            fall_from_fight(state, pet)?;
            forget(state, pet);
            continue;
        }
        if fighting(state, pet) {
            continue;
        }
        if pet_standing(state, pet) {
            forget(state, pet);
            log(state, "A pet leaves its fallen master's side.");
        }
        state.monster_pets.settle(pet);
    }
    calls(state)
}

impl Authority {
    /// The called pets of the masters standing in this area join it unseen
    /// once nothing fights (after an arrival, a master's call, and again
    /// after a save sent them away). A pet no floor beside its master
    /// bears stays out of the area; a join that fails otherwise is not
    /// tried again in this area.
    pub(super) fn settle_pets(&mut self) {
        let state = self.state.as_ref();
        let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
            return;
        };
        if state.monster_pets.stranded()
            || super::bcnm_actions::fighting(state)
            || state.conversation.is_open()
        {
            return;
        }
        let missing = crate::quest_spawns::zone_spawns(zone)
            .filter(|s| s.caller == crate::quest_spawns::Caller::Pet)
            .any(|s| reserve(state, s.id) && !state.quest_spawn_present(s.id));
        if missing && self.summon_quest_spawns().is_err() {
            self.state.as_mut().monster_pets.strand();
        }
    }
}
