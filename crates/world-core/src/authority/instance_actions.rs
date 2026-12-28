//! re842: the story instances' battles in the authority
//! (`crate::instance_battles`): an arrival opens the battle its quest
//! wants (spending its key), the monsters are quest monsters called up into
//! the live population (`crystal_war_actions::summon_quest_spawns`), their
//! defeats count here and the win moves the quest on; the clock and the
//! character's fall lose it.
use super::*;
use crate::instance_battles::{Battle, Kind};

/// Arriving in `zone` (after the quests' own arrival steps): any open
/// battle ends; an instance's battle opens when its quest wants it (Light
/// in the Darkness: 93/4 and the Mine Shaft Key spent; In a Haze of Glory:
/// the shelter key spent; WotG mission 14 at status 1). The battle that
/// opened, if any.
pub(super) fn arrive(state: &mut State, zone: u16) -> Option<Kind> {
    state.instance_battle = None;
    // re871: Rala Waterways [U] (no [S] access needed): the sluice battle
    // while 2-7-1 wants it; else the instance has nothing to hold the
    // character and LandSandBoat's failure `setPos` carries it back.
    if zone == crate::soa::RALA_WATERWAYS_U {
        if !state.soa.sluice_battle_wanted() {
            leave_sluices(state, crate::gate_passages::SLUICE_LOST_INDEX);
            return None;
        }
        open(state, Kind::Sluices);
        return Some(Kind::Sluices);
    }
    // Cirdas Caverns [U] (no [S] access needed): 3-6-3's battle while it is
    // wanted; else the character is carried back to Kamihr Drifts.
    if zone == crate::gate_passages::CIRDAS_CAVERNS_U {
        // 4-3's foe stands there on its own (`quest_spawns`).
        if state.soa.gates_battle_wanted() {
            return None;
        }
        if !state.soa.stonewall_battle_wanted() {
            leave_sluices(state, crate::gate_passages::STONEWALL_LOST_INDEX);
            return None;
        }
        open(state, Kind::Stonewalled);
        return Some(Kind::Stonewalled);
    }
    if !state
        .key_items
        .has(crate::key_items::KeyItem::PureWhiteFeather)
    {
        return None;
    }
    let keys = state.key_items;
    // WotG mission 37: the Throne Room [S]'s door was taken. In the arena
    // the battle opens; an arrival anywhere else in the zone (the character
    // left and came back) gives the door back.
    if zone == crate::wotg::THRONE_ROOM_S && state.wotg.darkness_battle_entered(&keys) {
        if state.player.position.x >= crate::wotg::THRONE_ARENA_X {
            state.wotg.darkness_battle_left(&keys);
            return None;
        }
        open(state, Kind::Darkness);
        return Some(Kind::Darkness);
    }
    let mut log = state.wotg.quests();
    let today = crate::crystal_war::vanadiel_day(state.clock);
    let kind = match zone {
        // re870: WotG missions 23 and 24 (their bug spent).
        crate::instance_battles::EVERBLOOM_HOLLOW
            if state
                .wotg
                .bug_battle_wanted(&keys, crate::wotg::DUNGEONS_AND_DANCERS) =>
        {
            state.wotg.spend_bug(today);
            Kind::Dancers
        }
        crate::instance_battles::RUHOTZ_SILVERMINES
            if state
                .wotg
                .bug_battle_wanted(&keys, crate::wotg::DISTORTER_OF_TIME) =>
        {
            state.wotg.spend_bug(today);
            Kind::Distorter
        }
        // re906: Fire in the Hole (the Silvermine Key spent).
        crate::instance_battles::RUHOTZ_SILVERMINES if log.enter_fire_instance() => Kind::Fire,
        crate::instance_battles::RUHOTZ_SILVERMINES => {
            let answer = log.enter_light_instance()?;
            if let Some((event, params)) = answer.event {
                let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
                state.maw_event = Some((zone, event, serial, params));
            }
            Kind::Light
        }
        crate::instance_battles::GHOYUS_REVERIE if log.enter_haze_instance() => Kind::Haze,
        // re870: Blood of Heroes (the vial spent).
        crate::instance_battles::GHOYUS_REVERIE if log.enter_heroes_instance() => Kind::Heroes,
        crate::instance_battles::EVERBLOOM_HOLLOW if state.wotg.nation_battle_wanted(&keys) => {
            Kind::Nation
        }
        // re847: Bonds That Never Die at `Prog` 3.
        crate::instance_battles::EVERBLOOM_HOLLOW if log.bonds_battle_wanted() => Kind::Bonds,
        // re906: Honor Under Fire and What Price Loyalty (their key item
        // spent), WotG missions 31 and 32 (their flare spent).
        crate::instance_battles::EVERBLOOM_HOLLOW
            if log.enter_nation_instance(crate::crystal_war::HONOR_UNDER_FIRE) =>
        {
            Kind::Honor
        }
        crate::instance_battles::EVERBLOOM_HOLLOW
            if log.enter_nation_instance(crate::crystal_war::WHAT_PRICE_LOYALTY) =>
        {
            Kind::Loyalty
        }
        crate::instance_battles::GHOYUS_REVERIE
            if state
                .wotg
                .storm_battle_wanted(&keys, crate::wotg::PRELUDE_TO_A_STORM) =>
        {
            state.wotg.spend_flare();
            Kind::Prelude
        }
        crate::instance_battles::GHOYUS_REVERIE
            if state
                .wotg
                .storm_battle_wanted(&keys, crate::wotg::STORMS_CRESCENDO) =>
        {
            state.wotg.spend_flare();
            Kind::Crescendo
        }
        crate::instance_battles::GHOYUS_REVERIE
            if state
                .wotg
                .storm_battle_wanted(&keys, crate::wotg::INTO_THE_BEASTS_MAW) =>
        {
            state.wotg.spend_flare();
            Kind::Maw
        }
        _ => return None,
    };
    *state.wotg.quests_mut() = log;
    let battle = Battle::open(kind);
    state.instance_battle = Some(battle);
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::LimitBreakEvent(battle.begins()),
    );
    Some(kind)
}

/// re861: a battle opened by a talk; re871: or by the arrival in Rala
/// Waterways [U]: its foes are called up next
/// (`Authority::summon_quest_spawns`).
pub(super) fn open(state: &mut State, kind: Kind) {
    let battle = Battle::open(kind);
    state.instance_battle = Some(battle);
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::LimitBreakEvent(battle.begins()),
    );
}

/// Whether quest monster `id` is up: one of the open battle's own, not yet
/// defeated. `None`: `id` is no instance battle's.
pub(super) fn up(state: &State, id: u32) -> Option<bool> {
    let kind = Kind::of(id)?;
    Some(
        state
            .instance_battle
            .is_some_and(|b| b.kind == kind && b.calls(id)),
    )
}

/// A won fight against `npc`, one of the open battle's monsters: it counts
/// once; at the goal the quest moves on (Light in the Darkness progress 5,
/// In a Haze of Glory `Prog` 2, mission 14 status 2) and the way out is
/// named. `true` when it counted.
pub(super) fn defeated(state: &mut State, npc: u32) -> bool {
    let Some(mut battle) = state.instance_battle else {
        return false;
    };
    if !battle.defeat(npc) {
        return false;
    }
    if battle.winning() {
        let keys = state.key_items;
        let mut log = state.wotg.quests();
        let moved = match battle.kind {
            Kind::Light => log.light_instance_won(),
            Kind::Haze => log.haze_instance_won(),
            Kind::Nation => state.wotg.nation_battle_won(&keys),
            Kind::Bonds => log.bonds_battle_won(),
            Kind::Sluices => state.soa.sluice_battle_won(),
            // re870.
            Kind::Dancers => state
                .wotg
                .bug_battle_won(&keys, crate::wotg::DUNGEONS_AND_DANCERS),
            Kind::Distorter => state
                .wotg
                .bug_battle_won(&keys, crate::wotg::DISTORTER_OF_TIME),
            Kind::Heroes => log.heroes_instance_won(),
            // re906.
            Kind::Fire => log.fire_instance_won(),
            Kind::Honor => log.nation_instance_won(crate::crystal_war::HONOR_UNDER_FIRE),
            Kind::Loyalty => log.nation_instance_won(crate::crystal_war::WHAT_PRICE_LOYALTY),
            Kind::Prelude => state.wotg.storm_battle_won(
                &keys,
                crate::wotg::PRELUDE_TO_A_STORM,
                battle.minutes_left(),
            ),
            Kind::Crescendo => state.wotg.storm_battle_won(
                &keys,
                crate::wotg::STORMS_CRESCENDO,
                battle.minutes_left(),
            ),
            Kind::Maw => state.wotg.storm_battle_won(
                &keys,
                crate::wotg::INTO_THE_BEASTS_MAW,
                battle.minutes_left(),
            ),
            Kind::Darkness => state.wotg.darkness_battle_won(&keys),
            Kind::Stonewalled => state.soa.stonewall_battle_won(),
        };
        if !matches!(
            battle.kind,
            Kind::Nation
                | Kind::Sluices
                | Kind::Dancers
                | Kind::Distorter
                | Kind::Prelude
                | Kind::Crescendo
                | Kind::Maw
                | Kind::Darkness
                | Kind::Stonewalled
        ) {
            *state.wotg.quests_mut() = log;
        }
        battle.credit();
        if moved {
            state.battle.push(
                state.clock.ticks(),
                crate::battle::Kind::LimitBreakEvent(battle.won_text()),
            );
            // re861: LandSandBoat's `setPos` back by the sluice gate (the
            // arrival plays 353). re871: from Rala Waterways [U], after its
            // event 1000 (`onInstanceComplete`; its end carries the
            // character out); Arciela leaves.
            if battle.kind == Kind::Sluices {
                super::trust_actions::release_guest(state);
                let zone = crate::soa::RALA_WATERWAYS_U;
                let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
                state.maw_event = Some((zone, crate::soa::SLUICE_COMPLETE, serial, None));
                leave_sluices(state, crate::gate_passages::SLUICE_WON_INDEX);
            }
            // re847: LandSandBoat's `setPos` back into Jugner Forest [S]
            // (re870: and into Beaucedine Glacier [S]).
            let back = match battle.kind {
                Kind::Bonds => Some(crate::gate_passages::BONDS_RETURN_INDEX),
                Kind::Dancers => Some(crate::gate_passages::DANCERS_RETURN_INDEX),
                Kind::Distorter => Some(crate::gate_passages::DISTORTER_RETURN_INDEX),
                Kind::Heroes => Some(crate::gate_passages::HEROES_RETURN_INDEX),
                // re906.
                Kind::Fire => Some(crate::gate_passages::FIRE_RETURN_INDEX),
                Kind::Honor => Some(crate::gate_passages::HONOR_RETURN_INDEX),
                Kind::Loyalty => Some(crate::gate_passages::LOYALTY_RETURN_INDEX),
                Kind::Prelude => Some(crate::gate_passages::PRELUDE_RETURN_INDEX),
                Kind::Crescendo => Some(crate::gate_passages::CRESCENDO_RETURN_INDEX),
                Kind::Maw => Some(crate::gate_passages::MAW_RETURN_INDEX),
                _ => None,
            };
            // Seekers of Adoulin 3-6-3: Cirdas Caverns [U]'s event 1000,
            // then LandSandBoat's `setPos` into Cirdas Caverns (whose
            // zone-in plays 30).
            if battle.kind == Kind::Stonewalled {
                let zone = crate::gate_passages::CIRDAS_CAVERNS_U;
                let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
                state.maw_event = Some((
                    zone,
                    crate::soa::chapter_three_late::STONEWALL_COMPLETE,
                    serial,
                    None,
                ));
                leave_sluices(state, crate::gate_passages::STONEWALL_WON_INDEX);
            }
            // Mission 37: LandSandBoat's `setPos` before the Throne Room
            // [S]'s door (a same-area re-entry; its arrival plays 10).
            if battle.kind == Kind::Darkness {
                leave_arena(state);
            }
            if let Some(index) = back {
                if let Some(p) = crate::gate_passages::by_index(index) {
                    let scene = state.area.as_ref().map_or(0, |a| a.binding().scene);
                    state.warp_request = Some(crate::warp_network::Request {
                        key: crate::warp_network::Key {
                            network: crate::warp_network::Network::Waypoint,
                            index: p.index,
                        },
                        scene,
                        site: p.id,
                        home: state.player.position,
                        fee: 0,
                    });
                }
            }
        }
    }
    state.instance_battle = Some(battle);
    true
}

/// The open battle's clock (60 Hz): at the time limit, or when the
/// character falls, it is lost (its monsters stay until the character
/// leaves; the quest's spent key says what it cost).
pub(super) fn tick(state: &mut State) {
    let Some(mut battle) = state.instance_battle else {
        return;
    };
    if battle.won() || battle.lost() {
        return;
    }
    if state.health.hp == 0 || battle.tick() {
        battle.lose();
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(crate::instance_battles::text::LOST),
        );
        // re871: the sluice battle lost: Arciela leaves; on the time limit
        // LandSandBoat's `onInstanceFailure` carries the character back to
        // the Antiquated Sluice Gate (a fallen one takes its own way home).
        if battle.kind == Kind::Sluices {
            super::trust_actions::release_guest(state);
            if state.health.hp > 0 {
                leave_sluices(state, crate::gate_passages::SLUICE_LOST_INDEX);
            }
        }
        // 3-6-3 lost on the time limit: back to the Hollowed Pathway
        // (ENGINE-AUTHORED), which leads in again.
        if battle.kind == Kind::Stonewalled && state.health.hp > 0 {
            leave_sluices(state, crate::gate_passages::STONEWALL_LOST_INDEX);
        }
        // Mission 37 lost: the door leads in again; on the time limit the
        // character is put back before it (ENGINE-AUTHORED; a fallen one
        // takes its own way home).
        if battle.kind == Kind::Darkness {
            let keys = state.key_items;
            state.wotg.darkness_battle_left(&keys);
            if state.health.hp > 0 {
                leave_arena(state);
            }
        }
    }
    state.instance_battle = Some(battle);
}

/// Mission 37: the same-area re-entry out of the Throne Room [S]'s arena
/// to LandSandBoat's `setPos` before the door.
fn leave_arena(state: &mut State) {
    let to = crate::wotg::DARKNESS_RETURN;
    state.reentry = Some(crate::reentry::Request::new(
        crate::wotg::THRONE_ROOM_S,
        to.at,
        to.rot,
        state.reentry,
    ));
    state.moving = false;
}

/// re871: the passage out of Rala Waterways [U] (`gate_passages`' won or
/// lost `setPos`), unless one is already pending.
fn leave_sluices(state: &mut State, index: u8) {
    if state.warp_request.is_some() {
        return;
    }
    let Some(p) = crate::gate_passages::by_index(index) else {
        return;
    };
    let scene = state.area.as_ref().map_or(0, |a| a.binding().scene);
    state.warp_request = Some(crate::warp_network::Request {
        key: crate::warp_network::Key {
            network: crate::warp_network::Network::Waypoint,
            index: p.index,
        },
        scene,
        site: p.id,
        home: state.player.position,
        fee: 0,
    });
    state.moving = false;
}

/// The battle the quest has entered in `zone` (its key spent, not yet won),
/// which a restore or a Continue inside the instance brings back.
fn entered(state: &State, zone: u16) -> Option<Kind> {
    // re871: the sluice battle (no [S] access needed).
    if zone == crate::soa::RALA_WATERWAYS_U {
        return state.soa.sluice_battle_wanted().then_some(Kind::Sluices);
    }
    // Seekers of Adoulin 3-6-3's battle.
    if zone == crate::gate_passages::CIRDAS_CAVERNS_U {
        return state
            .soa
            .stonewall_battle_wanted()
            .then_some(Kind::Stonewalled);
    }
    if !state
        .key_items
        .has(crate::key_items::KeyItem::PureWhiteFeather)
    {
        return None;
    }
    let log = state.wotg.quests();
    let keys = state.key_items;
    match zone {
        // Mission 37, in the Throne Room [S]'s arena.
        crate::wotg::THRONE_ROOM_S
            if state.wotg.darkness_battle_entered(&keys)
                && state.player.position.x < crate::wotg::THRONE_ARENA_X =>
        {
            Some(Kind::Darkness)
        }
        // re870.
        crate::instance_battles::EVERBLOOM_HOLLOW
            if state
                .wotg
                .bug_battle_entered(&keys, crate::wotg::DUNGEONS_AND_DANCERS) =>
        {
            Some(Kind::Dancers)
        }
        crate::instance_battles::RUHOTZ_SILVERMINES
            if state
                .wotg
                .bug_battle_entered(&keys, crate::wotg::DISTORTER_OF_TIME) =>
        {
            Some(Kind::Distorter)
        }
        crate::instance_battles::RUHOTZ_SILVERMINES if log.light_entered() => Some(Kind::Light),
        crate::instance_battles::GHOYUS_REVERIE
            if log.accepted(crate::crystal_war::IN_A_HAZE_OF_GLORY)
                && log.haze_progress() == 1
                && !log.shelter_key() =>
        {
            Some(Kind::Haze)
        }
        crate::instance_battles::EVERBLOOM_HOLLOW if state.wotg.nation_battle_wanted(&keys) => {
            Some(Kind::Nation)
        }
        crate::instance_battles::EVERBLOOM_HOLLOW if log.bonds_battle_wanted() => Some(Kind::Bonds),
        // re870.
        crate::instance_battles::GHOYUS_REVERIE if log.heroes_entered() => Some(Kind::Heroes),
        // re906.
        crate::instance_battles::RUHOTZ_SILVERMINES if log.fire_entered() => Some(Kind::Fire),
        crate::instance_battles::EVERBLOOM_HOLLOW
            if log.nation_entered(crate::crystal_war::HONOR_UNDER_FIRE) =>
        {
            Some(Kind::Honor)
        }
        crate::instance_battles::EVERBLOOM_HOLLOW
            if log.nation_entered(crate::crystal_war::WHAT_PRICE_LOYALTY) =>
        {
            Some(Kind::Loyalty)
        }
        crate::instance_battles::GHOYUS_REVERIE
            if state
                .wotg
                .storm_battle_entered(&keys, crate::wotg::PRELUDE_TO_A_STORM) =>
        {
            Some(Kind::Prelude)
        }
        crate::instance_battles::GHOYUS_REVERIE
            if state
                .wotg
                .storm_battle_entered(&keys, crate::wotg::STORMS_CRESCENDO) =>
        {
            Some(Kind::Crescendo)
        }
        crate::instance_battles::GHOYUS_REVERIE
            if state
                .wotg
                .storm_battle_entered(&keys, crate::wotg::INTO_THE_BEASTS_MAW) =>
        {
            Some(Kind::Maw)
        }
        _ => None,
    }
}

impl Authority {
    /// re842: the battle the quest has entered here stands again (its
    /// monsters called up) when no battle is open: after a restore, a
    /// Continue inside the instance, or a host that rebuilt the session.
    pub(super) fn resume_instance_battle(&mut self) {
        let state = self.state.as_ref();
        if state.instance_battle.is_some() || state.conversation.is_open() {
            return;
        }
        let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
            return;
        };
        let gates = state.soa.gates_battle_wanted();
        let Some(kind) = entered(state, zone) else {
            // re871: a character in Rala Waterways [U] without the battle
            // (a Continue there after it) is carried back.
            if zone == crate::soa::RALA_WATERWAYS_U {
                leave_sluices(self.state.as_mut(), crate::gate_passages::SLUICE_LOST_INDEX);
            }
            // And one in Cirdas Caverns [U] without 3-6-3's battle.
            if zone == crate::gate_passages::CIRDAS_CAVERNS_U && !gates {
                leave_sluices(
                    self.state.as_mut(),
                    crate::gate_passages::STONEWALL_LOST_INDEX,
                );
            }
            return;
        };
        let state = self.state.as_mut();
        let battle = Battle::open(kind);
        state.instance_battle = Some(battle);
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(battle.begins()),
        );
        if self.summon_quest_spawns().is_ok() {
            self.seat_battle_guest(kind);
        } else {
            // Lost at once: never retried in this session.
            let state = self.state.as_mut();
            if let Some(b) = state.instance_battle.as_mut() {
                b.lose();
            }
            state.battle.push(
                state.clock.ticks(),
                crate::battle::Kind::LimitBreakEvent(crate::instance_battles::text::NO_FLOOR),
            );
        }
    }
    /// re842: the instance battle of this area opens on the arrival (when
    /// its quest wants it) and its monsters are called up. `true` when one
    /// opened.
    pub(super) fn instance_arrival(&mut self) -> bool {
        let state = self.state.as_mut();
        let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
            return false;
        };
        let Some(kind) = arrive(state, zone) else {
            return false;
        };
        if self.summon_quest_spawns().is_ok() {
            self.seat_battle_guest(kind);
        } else {
            // No owned floor under a monster: the battle cannot be fought
            // here and closes (nothing else changes).
            let state = self.state.as_mut();
            state.instance_battle = None;
            state.battle.push(
                state.clock.ticks(),
                crate::battle::Kind::LimitBreakEvent(crate::instance_battles::text::NO_FLOOR),
            );
            return false;
        }
        true
    }
    /// re871: the battle's ally: Arciela beside the character in the
    /// sluice battle (a guest alter ego, at once; LandSandBoat's instance
    /// spawns her as an allied mob). Nothing for the other battles.
    fn seat_battle_guest(&mut self, kind: Kind) {
        if kind == Kind::Sluices {
            super::trust_actions::join_guest(self.state.as_mut(), crate::soa::ARCIELA_TRUST);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crystal_war as cw;

    /// An authority in `kind`'s zone on a flat floor at `y` under every
    /// spawn, with the Pure White Feather.
    fn instance(kind: Kind, y: f32) -> Authority {
        use crate::area::{Binding, Definition};
        let r = 60.;
        let floor = CollisionWorld::new([
            [[-r, y, -r], [r, y, r], [r, y, -r]],
            [[-r, y, -r], [-r, y, r], [r, y, r]],
        ]);
        let zone = kind.zone();
        let scene = crate::warp_network::scene(zone).unwrap();
        let base = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: zone,
                    entity_slot: 6800,
                    entity_source: 91,
                    area_source: 97,
                },
                vec![],
                Vec3::new(0., y, 0.),
            )
            .unwrap(),
        );
        let mut host = Authority::new_area(floor, Vec2::ZERO, scene, base).unwrap();
        host.state
            .key_items
            .grant(crate::key_items::KeyItem::PureWhiteFeather);
        host
    }

    fn present(host: &Authority, kind: Kind) -> usize {
        kind.spawns()
            .filter(|s| host.state.quest_spawn_present(s.id))
            .count()
    }

    fn defeat(host: &mut Authority, id: u32) -> bool {
        super::super::crystal_war_actions::defeat(&mut host.state, id)
    }

    /// An authority in `zone` on a flat floor round `c` (engine frame), a
    /// San d'Oria warrior.
    fn adoulin_host(zone: u16, c: Vec3, r: f32) -> Authority {
        use crate::area::{Binding, Definition};
        let floor = CollisionWorld::new([
            [
                [c.x - r, c.y, c.z - r],
                [c.x + r, c.y, c.z + r],
                [c.x + r, c.y, c.z - r],
            ],
            [
                [c.x - r, c.y, c.z - r],
                [c.x - r, c.y, c.z + r],
                [c.x + r, c.y, c.z + r],
            ],
        ]);
        let scene = crate::warp_network::scene(zone).unwrap();
        let base = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: zone,
                    entity_slot: 86235 + u32::from(zone),
                    entity_source: 91,
                    area_source: 97,
                },
                vec![],
                c,
            )
            .unwrap(),
        );
        let mut host = Authority::new_area(floor, Vec2::ZERO, scene, base).unwrap();
        host.state.career = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        host
    }

    /// re861/re871: Seekers of Adoulin 2-7-1's instance menu at the
    /// Antiquated Sluice Gate (status 2, the crank held): 5511 with
    /// LandSandBoat's parameters, the crank spent and the passage into
    /// Rala Waterways [U] waiting for the answer; "None."/"No." (another
    /// answer than 8) give the crank back and withdraw the passage.
    #[test]
    fn the_antiquated_gate_plays_the_instance_menu_and_reads_its_answer() {
        use crate::soa;
        let mut host = adoulin_host(soa::RALA_WATERWAYS, Vec3::new(-531., 5.7, 60.), 12.);
        let gate = soa::ANTIQUATED_SLUICE_GATE;
        assert!(host.state.npcs.iter().any(|n| n.id == gate));
        let state = host.state.as_mut();
        state.soa = soa::Record::adoulin_seed(soa::BEHIND_THE_SLUICES)
            .unwrap()
            .mission_status_seed(2)
            .unwrap();
        let held = state.soa;
        for (option, entered) in [(0x4000_0000, false), (soa::SLUICE_ENTERED, true)] {
            state.soa = held;
            assert!(super::super::soa_actions::talk(state, gate));
            let (zone, event, _, params) = state.maw_event.unwrap();
            assert_eq!(
                (zone, event, params),
                (
                    soa::RALA_WATERWAYS,
                    soa::SLUICE_INSTANCE,
                    Some(soa::SLUICE_INSTANCE_PARAMS)
                )
            );
            assert!(!state.soa.crank());
            assert_eq!(
                state.warp_request.map(|w| w.key.index),
                Some(crate::gate_passages::SLUICE_ENTRY_INDEX)
            );
            assert!(state.instance_battle.is_none());
            assert!(super::super::event_answer_actions::answer(
                state,
                soa::RALA_WATERWAYS,
                soa::SLUICE_INSTANCE,
                true,
                option,
                300
            ));
            assert_eq!(state.soa.crank(), !entered);
            assert_eq!(state.warp_request.is_some(), entered);
        }
        let p = crate::gate_passages::by_index(crate::gate_passages::SLUICE_ENTRY_INDEX).unwrap();
        assert_eq!(p.arrival.zone, soa::RALA_WATERWAYS_U);
    }

    /// re871: the sluice battle in Rala Waterways [U]: the arrival on 2-7-1
    /// at status 2 (the crank spent) calls the four foes at LandSandBoat's
    /// spots and seats Arciela (a guest alter ego, not learned, never
    /// saved); all four defeated win it (status 3): event 1000, then the
    /// passage back, whose arrival in Rala Waterways plays 353 and
    /// completes the mission. Without the battle the instance sends the
    /// character back at once.
    #[test]
    fn the_sluice_battle_in_rala_waterways_u_is_won_beside_arciela() {
        use crate::soa;
        let mut host = adoulin_host(soa::RALA_WATERWAYS_U, Vec3::new(-125., 6.27, -362.), 25.);
        // Not on the battle: carried back.
        assert!(!host.instance_arrival());
        assert_eq!(
            host.state.warp_request.map(|w| w.key.index),
            Some(crate::gate_passages::SLUICE_LOST_INDEX)
        );
        let state = host.state.as_mut();
        state.warp_request = None;
        let mut record = soa::Record::adoulin_seed(soa::BEHIND_THE_SLUICES)
            .unwrap()
            .mission_status_seed(2)
            .unwrap();
        let mut log = Vec::new();
        record.antiquated_gate(&mut log).unwrap();
        state.soa = record;
        assert!(state.soa.sluice_battle_wanted());
        assert!(host.instance_arrival());
        assert_eq!(host.state.instance_battle.unwrap().kind, Kind::Sluices);
        assert_eq!(present(&host, Kind::Sluices), 4);
        let ids: Vec<u32> = Kind::Sluices.spawns().map(|s| s.id).collect();
        assert_eq!(
            ids,
            [
                soa::THE_KEEPER_U,
                soa::MISTDAGGER,
                soa::THE_BRIARS_ELVAAN,
                soa::THE_BRIARS_GALKA
            ]
        );
        for id in &ids {
            assert!(crate::lsb_npcs::appearance(*id).is_some(), "{id:#x}");
        }
        // Arciela beside the character, valid though unlearned.
        let m = host.state.trust.seat_of(soa::ARCIELA_TRUST).unwrap();
        assert!(host.state.career.party().is_active(m));
        assert!(!host.state.trust.learned(soa::ARCIELA_TRUST));
        host.state.trust.validate().unwrap();
        assert_eq!(host.state.trust_record().guest, soa::ARCIELA_TRUST);
        for (n, id) in ids.iter().enumerate() {
            assert!(defeat(&mut host, *id));
            assert_eq!(host.state.soa.status(), if n == 3 { 3 } else { 2 });
        }
        assert!(host.state.instance_battle.unwrap().won());
        assert_eq!(
            host.state.maw_event.map(|(z, e, _, _)| (z, e)),
            Some((soa::RALA_WATERWAYS_U, soa::SLUICE_COMPLETE))
        );
        assert_eq!(
            host.state.warp_request.map(|w| w.key.index),
            Some(crate::gate_passages::SLUICE_WON_INDEX)
        );
        // Arciela has left; nothing of her rides in the record.
        assert!(host.state.trust.seat_of(soa::ARCIELA_TRUST).is_none());
        assert_eq!(host.state.trust.guest, 0);
        assert!(!host.state.trust.used());
        host.dismiss_quest_spawns().unwrap();
        assert_eq!(present(&host, Kind::Sluices), 0);
        let back = crate::gate_passages::by_index(crate::gate_passages::SLUICE_WON_INDEX).unwrap();
        assert_eq!(back.arrival.zone, soa::RALA_WATERWAYS);
        // The arrival back: 353 completes 2-7-1.
        let won = host.state.soa;
        let mut rala = adoulin_host(soa::RALA_WATERWAYS, Vec3::new(-531., 5.7, 60.), 12.);
        rala.state.as_mut().soa = won;
        assert!(rala.soa_arrival(Some(soa::RALA_WATERWAYS_U)));
        assert_eq!(
            rala.state.maw_event.map(|(_, e, _, _)| e),
            Some(soa::SLUICE_RETURN)
        );
        assert_eq!(rala.state.soa.mission(), soa::THE_LEAFKIN_MONARCH);
    }

    /// re871: a save or departure mid-battle (nothing fighting) releases the
    /// guest with the foes, so TRU1 never holds her; the time limit loses
    /// the battle and carries the character back.
    #[test]
    fn the_sluice_battle_guest_never_reaches_a_save() {
        use crate::soa;
        let mut host = adoulin_host(soa::RALA_WATERWAYS_U, Vec3::new(-125., 6.27, -362.), 25.);
        let mut record = soa::Record::adoulin_seed(soa::BEHIND_THE_SLUICES)
            .unwrap()
            .mission_status_seed(2)
            .unwrap();
        record.antiquated_gate(&mut Vec::new()).unwrap();
        host.state.as_mut().soa = record;
        assert!(host.instance_arrival());
        assert!(host.state.trust.seat_of(soa::ARCIELA_TRUST).is_some());
        host.dismiss_quest_spawns().unwrap();
        assert!(host.state.trust.seat_of(soa::ARCIELA_TRUST).is_none());
        assert_eq!(host.state.trust_record(), crate::trust::Record::default());
        // Resumed (a Continue in the instance): the foes and Arciela again.
        host.state.as_mut().instance_battle = None;
        host.resume_instance_battle();
        assert_eq!(present(&host, Kind::Sluices), 4);
        assert!(host.state.trust.seat_of(soa::ARCIELA_TRUST).is_some());
        // The time limit: lost, Arciela leaves, the way back.
        let state = host.state.as_mut();
        state.warp_request = None;
        for _ in 0..crate::instance_battles::LIMIT {
            tick(state);
        }
        assert!(state.instance_battle.unwrap().lost());
        assert!(state.trust.seat_of(soa::ARCIELA_TRUST).is_none());
        assert_eq!(
            state.warp_request.map(|w| w.key.index),
            Some(crate::gate_passages::SLUICE_LOST_INDEX)
        );
        // The crank waits at the Storage Container again.
        let mut log = Vec::new();
        assert!(state.soa.storage_container(&mut log).is_some());
    }

    /// re842: In a Haze of Glory's Ghoyu's Reverie battle: the arrival with
    /// the shelter key spends it and calls the six; their defeats win it
    /// (`Prog` 2); without the key nothing opens.
    #[test]
    fn the_haze_of_glory_battle_opens_with_the_key_and_is_won_by_all_six() {
        let mut host = instance(Kind::Haze, 10.);
        host.state.wotg = crate::wotg::Progress::story_seed(cw::IN_A_HAZE_OF_GLORY, 0).unwrap();
        // `Prog` 0 (the crates not yet examined): nothing opens.
        assert!(!host.crystal_war_arrival(Some(cw::GARLAIGE_CITADEL_S)));
        assert!(host.state.instance_battle.is_none());
        host.state.wotg = crate::wotg::Progress::story_seed(cw::IN_A_HAZE_OF_GLORY, 1).unwrap();
        assert!(host.crystal_war_arrival(Some(cw::GARLAIGE_CITADEL_S)));
        let b = host.state.instance_battle.unwrap();
        assert_eq!(b.kind, Kind::Haze);
        assert!(!host.state.wotg.quests().shelter_key());
        assert_eq!(present(&host, Kind::Haze), 6);
        crate::enemies::builtin()
            .unwrap()
            .validate_area(host.state.area.as_ref().unwrap())
            .unwrap();
        // A monster of another battle is not up here.
        let light = Kind::Light.spawns().next().unwrap().id;
        assert!(host.state.field_dormant(light));
        let ids: Vec<u32> = Kind::Haze.spawns().map(|s| s.id).collect();
        for (n, id) in ids.iter().enumerate() {
            assert!(!host.state.field_dormant(*id));
            assert!(defeat(&mut host, *id));
            assert!(!defeat(&mut host, *id));
            assert!(host.state.field_dormant(*id));
            let prog = host.state.wotg.quests().haze_progress();
            assert_eq!(prog, if n == 5 { 2 } else { 1 });
        }
        assert!(host.state.instance_battle.unwrap().won());
        // A save dismisses them; the way out plays 33 in the citadel.
        host.dismiss_quest_spawns().unwrap();
        assert_eq!(present(&host, Kind::Haze), 0);
        let mut log = host.state.wotg.quests();
        assert_eq!(
            cw::arrive(&mut log, Some(cw::GHOYUS_REVERIE), cw::GARLAIGE_CITADEL_S)
                .unwrap()
                .event,
            Some((33, None))
        );
        assert_eq!(log.haze_progress(), 3);
    }

    /// re842: Light in the Darkness's Ruhotz Silvermines battle: 93/4 and
    /// the key spent on arrival, seven of ten win it; the clock loses it.
    #[test]
    fn the_ruhotz_battle_is_won_by_seven_and_lost_to_the_clock() {
        let mut host = instance(Kind::Light, 0.);
        host.state.wotg = crate::wotg::Progress::story_seed(cw::LIGHT_IN_THE_DARKNESS, 4).unwrap();
        assert!(host.state.wotg.quests().mine_shaft_key());
        assert!(host.crystal_war_arrival(Some(cw::PASHHOW_MARSHLANDS_S)));
        assert_eq!(
            host.state.maw_event.map(|(z, e, _, _)| (z, e)),
            Some((cw::RUHOTZ_SILVERMINES, 4))
        );
        assert!(!host.state.wotg.quests().mine_shaft_key());
        assert_eq!(present(&host, Kind::Light), 10);
        let ids: Vec<u32> = Kind::Light.spawns().map(|s| s.id).collect();
        for id in &ids[..7] {
            assert!(defeat(&mut host, *id));
        }
        assert_eq!(host.state.wotg.quests().light_progress(), 5);
        // The three left stay up; the won battle never times out.
        assert!(!host.state.field_dormant(ids[8]));
        for _ in 0..10 {
            tick(&mut host.state);
        }
        assert!(host.state.instance_battle.unwrap().won());
        // Again from the start, lost to the time limit: nothing counts.
        let mut host = instance(Kind::Light, 0.);
        host.state.wotg = crate::wotg::Progress::story_seed(cw::LIGHT_IN_THE_DARKNESS, 4).unwrap();
        assert!(host.crystal_war_arrival(Some(cw::PASHHOW_MARSHLANDS_S)));
        for _ in 0..crate::instance_battles::LIMIT {
            tick(&mut host.state);
        }
        assert!(host.state.instance_battle.unwrap().lost());
        for id in &ids[..7] {
            defeat(&mut host, *id);
        }
        assert_eq!(host.state.wotg.quests().light_progress(), 4);
        // Leaving: progress 7, a new key wanted.
        let mut log = host.state.wotg.quests();
        assert!(cw::arrive(&mut log, Some(93), cw::PASHHOW_MARSHLANDS_S).is_none());
        assert_eq!(log.light_progress(), cw::LIGHT_MAX);
        assert!(!log.mine_shaft_key());
    }

    /// re842: WotG mission 14's Everbloom Hollow battle opens at status 1
    /// and its eight won make status 2.
    #[test]
    fn the_everbloom_battle_moves_mission_fourteen_on() {
        let mut host = instance(Kind::Nation, -1.);
        let w = crate::wotg::A_NATION_ON_THE_BRINK;
        host.state.wotg = crate::wotg::Progress::wings_seed(w, 0).unwrap();
        assert!(!host.crystal_war_arrival(Some(crate::wotg::BATALLIA_DOWNS_S)));
        host.state.wotg = crate::wotg::Progress::wings_seed(w, 1).unwrap();
        assert!(host.crystal_war_arrival(Some(crate::wotg::BATALLIA_DOWNS_S)));
        assert_eq!(present(&host, Kind::Nation), 8);
        let ids: Vec<u32> = Kind::Nation.spawns().map(|s| s.id).collect();
        for id in ids {
            assert!(defeat(&mut host, id));
        }
        assert_eq!(host.state.wotg.status(), 2);
        // A won battle is never lost to a fall.
        host.state.health.hp = 0;
        tick(&mut host.state);
        assert!(host.state.instance_battle.unwrap().won());
    }

    /// re846: completing WotG mission 14 earns Battle of Jeuno Veteran
    /// (LandSandBoat's reward), made current with its log line, once; a
    /// title implied before the step is not announced again.
    #[test]
    fn a_completion_earns_its_title_once_and_older_ones_stay_quiet() {
        use crate::authority::{award_titles, titles_done};
        let mut host = instance(Kind::Nation, -1.);
        let w = crate::wotg::A_NATION_ON_THE_BRINK;
        host.state.wotg = crate::wotg::Progress::wings_seed(w, 5).unwrap();
        let before = crate::titles::implied(&titles_done(&host.state));
        assert!(!before.contains(&610));
        host.state.wotg =
            crate::wotg::Progress::wings_seed(crate::wotg::CROSSROADS_OF_TIME, 0).unwrap();
        award_titles(&mut host.state, &before);
        assert!(host.state.titles.has(610));
        assert_eq!(host.state.titles.current(), Some(610));
        assert_eq!(
            host.state.battle.entries().back().map(|e| e.kind),
            Some(crate::battle::Kind::TitleEarned(610))
        );
        assert_eq!(
            host.state.battle.entries().back().unwrap().kind.line(),
            "You have earned the title: Battle of Jeuno Veteran."
        );
        let n = host.state.battle.entries().len();
        let now = crate::titles::implied(&titles_done(&host.state));
        award_titles(&mut host.state, &now);
        assert_eq!(host.state.battle.entries().len(), n);
        // Content completed before titles were kept: shown, not announced.
        let mut quiet = instance(Kind::Nation, -1.);
        quiet.state.wotg = host.state.wotg;
        let already = crate::titles::implied(&titles_done(&quiet.state));
        award_titles(&mut quiet.state, &already);
        assert!(quiet.state.titles.is_empty());
        let shown = crate::titles::shown(&quiet.state.titles, &titles_done(&quiet.state));
        assert!(shown.has(610) && shown.has(542));
        assert_eq!(shown.current(), Some(610));
    }
}
