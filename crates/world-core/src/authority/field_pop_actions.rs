//! The field areas' ??? monsters (`crate::field_pops`) and the Voidwalkers
//! (`crate::voidwalker`) in play: the ??? as undrawn markers, the calls
//! (session state, `State::field_pops`) and the abyssites. A called
//! monster's loot is its LandSandBoat drop list, paid as any field
//! monster's (`field_drop_actions::defeat`).
use super::*;
use crate::field_pops::{self as fp, Examined, Log};
use crate::quest_spawns::Caller;
use crate::voidwalker as vw;

fn zone(state: &State) -> Option<u16> {
    state.area.as_ref().map(|a| a.binding().area_ordinal)
}

pub(super) fn log(state: &mut State, line: Log) {
    state
        .battle
        .push(state.clock.ticks(), crate::battle::Kind::FieldPop(line));
}

/// A uniform draw for `id` at this tick and win count.
fn draw(state: &State, id: u32) -> u64 {
    let mut x = state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(state.progression.wins).rotate_left(31)
        ^ u64::from(id).rotate_left(43);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// The ??? of `zone` where their spot stands on this collision.
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    fp::markers(zone)
        .into_iter()
        .filter_map(|(id, at)| {
            let g = collision.ground(Vec2::new(at.x, at.z), at.y + 2.)?;
            ((g.height - at.y).abs() <= fp::FLOOR_REACH).then(|| Npc {
                id,
                name: fp::finds()
                    .iter()
                    .find(|f| f.id == id)
                    .map_or_else(|| "???".into(), |f| f.name.clone()),
                position: Vec3::new(at.x, g.height, at.z),
                pages: vec![fp::hint(zone, id)],
            })
        })
        .collect()
}

/// Examine `actor`: a field ???, or the Voidwalkers' abyssite seller.
/// `true` when a ??? took something or called its monster.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = zone(state) else {
        return false;
    };
    if actor == vw::SELLER {
        if !state.quest_log.has_key(vw::CLEAR) && state.wallet.debit(vw::PRICE) {
            state.quest_log.give_key(vw::CLEAR);
            log(state, Log::Void(vw::Log::Bought));
        }
        return false;
    }
    if let Some(find) = fp::finds().iter().find(|f| f.zone == zone && f.id == actor) {
        return search(state, find);
    }
    if fp::rows(zone, actor).next().is_none() {
        return false;
    }
    let sky = crate::fishing::Sky::from_clock(state.clock);
    let now = fp::Now {
        hour: sky.hour,
        moon: sky.phase(),
        race: state.party_battle.race_attributes.race(),
        tick: state.clock.ticks(),
        draw: draw(state, actor),
    };
    let mut session = std::mem::take(&mut state.field_pops);
    let examined = session.examine(zone, actor, |item| state.craft_held(item), &now);
    state.field_pops = session;
    match examined {
        Examined::Up => false,
        Examined::NotNow => {
            log(state, Log::NotNow);
            false
        }
        Examined::Asks => {
            if actor == fp::SHOWMAN {
                log(state, Log::Showman);
            }
            false
        }
        Examined::Takes(items, came) => {
            for item in items {
                state.craft_take(item, 1);
                log(state, Log::Handed(item));
            }
            log(state, came.map_or(Log::Nothing, Log::Called));
            true
        }
    }
}

/// Look for the item ??? `find` hides: found while none is held and it is
/// not resting.
fn search(state: &mut State, find: &fp::Find) -> bool {
    let now = state.clock.ticks();
    if state.fish_held(find.item) > 0 || state.field_pops.rests(find.id, now) {
        log(state, Log::NotNow);
        return false;
    }
    if find.takes != 0 && state.fish_held(find.takes) == 0 {
        log(state, Log::Nothing);
        return false;
    }
    if !state.fish_give(find.item, 1) {
        log(state, Log::NoRoom(find.item));
        return false;
    }
    if find.takes != 0 {
        state.fish_take(find.takes, 1);
    }
    state.field_pops.rest(find.id, now);
    log(state, Log::Found(find.item));
    true
}

/// The character sits down to rest: a held abyssite senses the nearest
/// Voidwalker, or brings out the one beside.
pub(super) fn sense(state: &mut State) {
    let Some(zone) = zone(state) else {
        return;
    };
    if !vw::walkers().iter().any(|w| w.zone == zone) {
        return;
    }
    let Some(first) = vw::abyssites()
        .into_iter()
        .find(|k| state.quest_log.has_key(*k))
    else {
        return;
    };
    let from = state.player.position;
    let found = vw::nearest(
        zone,
        from,
        state.field_pops.moves,
        |k| state.quest_log.has_key(k),
        |id| state.field_pops.up(id),
    );
    let line = match found {
        None => vw::Log::Faint(first),
        Some((w, _, far)) if far >= vw::SENSED => vw::Log::Faint(w.abyssite),
        Some((w, at, far)) if far > vw::REACH => {
            vw::Log::Sensed(w.abyssite, far.round() as u16, vw::bearing(from, at))
        }
        Some((w, at, _)) => {
            // It comes out at the character's height: the spots are rough.
            state
                .field_pops
                .call(w.id, 0, Vec3::new(at.x, from.y, at.z));
            state.health.resting = None;
            if w.abyssite != vw::CLEAR && w.abyssite != vw::COLORFUL {
                state.quest_log.spend_key(w.abyssite);
                log(state, Log::Void(vw::Log::Shatters(w.abyssite)));
            }
            vw::Log::Appears
        }
    };
    log(state, Log::Void(line));
}

pub(super) fn up(state: &State, id: u32) -> bool {
    state.field_pops.up(id)
}

/// Where a called monster stands (engine frame).
pub(super) fn spot(state: &State, id: u32) -> Option<Vec3> {
    state.field_pops.spot(id)
}

/// A defeated monster: a called one is no longer called; a Voidwalker's may
/// turn the abyssite, and they all move on.
pub(super) fn defeated(state: &mut State, id: u32) {
    let tick = state.clock.ticks();
    if !state.field_pops.defeated(id, tick) {
        return;
    }
    let Some(w) = vw::walker(id) else {
        return;
    };
    state.field_pops.moves = state.field_pops.moves.wrapping_add(1);
    let Some(next) = w.next.filter(|n| !state.quest_log.has_key(*n)) else {
        return;
    };
    if !draw(state, id).is_multiple_of(vw::TURN_ODDS) {
        return;
    }
    let line = if state.quest_log.spend_key(w.abyssite) {
        vw::Log::Turns(w.abyssite, next)
    } else {
        vw::Log::Obtained(next)
    };
    state.quest_log.give_key(next);
    log(state, Log::Void(line));
}

impl Authority {
    /// The calls settle once nothing fights: the fallen leave the
    /// population, and a called monster not yet standing joins it.
    pub(super) fn settle_field_pops(&mut self) {
        let state = self.state.as_ref();
        let Some(zone) = zone(state) else {
            return;
        };
        let ours = |c: Caller| matches!(c, Caller::Field | Caller::Voidwalker);
        let standing = |state: &State| {
            crate::quest_spawns::zone_spawns(zone)
                .any(|s| ours(s.caller) && state.quest_spawn_present(s.id) && !up(state, s.id))
        };
        if (state.field_pops.called().next().is_none() && !standing(state))
            || super::bcnm_actions::fighting(state)
            || state.conversation.is_open()
        {
            return;
        }
        if standing(state) && self.dismiss_quest_spawns().is_err() {
            return;
        }
        let state = self.state.as_ref();
        // (A mission's lured monster is a field spawn: it joins nothing.)
        let called: Vec<u32> = (state.field_pops.called())
            .filter(|m| crate::nation_events::lured(*m).is_none())
            .collect();
        // No owned floor bears a monster that does not join: its call is
        // lost.
        if called.iter().any(|m| !state.quest_spawn_present(*m))
            && self.summon_quest_spawns().is_err()
        {
            let state = self.state.as_mut();
            for m in called {
                if !state.quest_spawn_present(m) {
                    state.field_pops.forget(m);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(zone: u16, spawn: Vec3) -> Authority {
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|l| l.area == zone)
            .unwrap()
            .scene;
        let area = std::sync::Arc::new(
            crate::area::Definition::new_with_spawn(
                crate::area::Binding {
                    scene,
                    area_ordinal: zone,
                    entity_slot: 6964,
                    entity_source: 91,
                    area_source: 92,
                },
                Vec::new(),
                spawn,
            )
            .unwrap(),
        );
        let (x, y, z, d) = (spawn.x, spawn.y, spawn.z, 30.);
        let mut h = Authority::new_area(
            CollisionWorld::new([
                [[x - d, y, z - d], [x + d, y, z + d], [x + d, y, z - d]],
                [[x - d, y, z - d], [x - d, y, z + d], [x + d, y, z + d]],
            ]),
            Vec2::new(x, z),
            scene,
            area,
        )
        .unwrap();
        h.state.as_mut().career = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        h
    }

    #[test]
    fn fafnir_comes_for_honey_wine_and_leaves_when_he_falls() {
        let p = fp::pops()
            .iter()
            .find(|p| fp::name(p.monster) == "Fafnir")
            .unwrap();
        let mut h = host(p.zone, p.at + Vec3::Z * 3.);
        assert!(h
            .state
            .npcs
            .iter()
            .any(|n| n.id == p.id && n.pages[0].contains("Honey Wine")));
        assert!(!talk(h.state.as_mut(), p.id));
        assert!(h.state.as_mut().craft_give(3339, 1));
        assert!(talk(h.state.as_mut(), p.id));
        assert_eq!(h.state.craft_held(3339), 0);
        h.settle_field_pops();
        assert!(h.state.quest_spawn_present(p.monster) && h.state.npc_visible(p.monster));
        defeated(h.state.as_mut(), p.monster);
        h.settle_field_pops();
        assert!(!h.state.quest_spawn_present(p.monster));
    }

    #[test]
    fn an_abyssite_leads_to_a_voidwalker_and_brings_it_out() {
        let w = vw::walkers()
            .iter()
            .find(|w| w.zone == 117 && w.abyssite == vw::COLORFUL)
            .unwrap();
        let moves = 1;
        let at = vw::spot(w, moves).unwrap();
        let mut h = host(117, at + Vec3::X * 20.);
        h.state.as_mut().field_pops.moves = moves;
        sense(h.state.as_mut());
        assert!(h.state.field_pops.called().next().is_none());
        h.state.as_mut().quest_log.give_key(vw::COLORFUL);
        sense(h.state.as_mut());
        assert!(h.state.field_pops.called().next().is_none());
        h.state.as_mut().player.position = at;
        sense(h.state.as_mut());
        let id = h.state.field_pops.called().next().unwrap();
        assert_eq!(vw::walker(id).unwrap().abyssite, vw::COLORFUL);
        assert!(h.state.quest_log.has_key(vw::COLORFUL));
        h.settle_field_pops();
        assert!(h.state.quest_spawn_present(id));
        // Some defeat turns the abyssite into the next.
        let next = vw::walker(id).unwrap().next.unwrap();
        for _ in 0..400 {
            defeated(h.state.as_mut(), id);
            if h.state.quest_log.has_key(next) {
                break;
            }
            h.state.as_mut().progression.wins += 1;
            h.state.as_mut().field_pops.call(id, 0, at);
        }
        assert!(h.state.quest_log.has_key(next) && !h.state.quest_log.has_key(vw::COLORFUL));
    }

    #[test]
    fn the_seller_takes_a_thousand_gil_once() {
        let mut h = host(243, Vec3::ZERO);
        let state = h.state.as_mut();
        state.wallet = state.wallet.prepare();
        let had = state.wallet.gil();
        assert!(state.wallet.credit(2500));
        talk(state, vw::SELLER);
        talk(state, vw::SELLER);
        assert!(state.quest_log.has_key(vw::CLEAR));
        assert_eq!(state.wallet.gil(), had + 1500);
    }
}
