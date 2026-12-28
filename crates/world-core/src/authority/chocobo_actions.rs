//! Chocobo rental and riding in play (`crate::chocobo`): a city renter's
//! menu, the ride it gives, its end, and what a rider may not do.
use super::*;
use crate::chocobo::{self, text, Ride};
use crate::event_answer::{Keeps, Otherwise, Pending};

/// The character's main job level.
fn level(state: &State) -> u8 {
    crate::melee_skills::career_level(state.career)
}

/// The stable of the current area and `actor`, when `actor` is its renter.
pub(super) fn stable_of(
    state: &State,
    actor: u32,
) -> Option<(&'static chocobo::Renter, &'static chocobo::Stable)> {
    let zone = state.area.as_ref()?.binding().area_ordinal;
    let renter = chocobo::renter(actor).filter(|r| r.zone == zone)?;
    Some((renter, chocobo::stable(zone)?))
}

/// Whether the character may rent at `stable`: the Chocobo License held
/// and the stable's level reached.
pub(super) fn qualifies(state: &State, stable: &chocobo::Stable) -> bool {
    state.quest_log.has_key(chocobo::LICENCE) && level(state) >= stable.level
}

/// What a ride from `stable` costs now.
pub(super) fn price(state: &State, stable: &chocobo::Stable) -> u32 {
    chocobo::price(stable, level(state), state.chocobo_sales.count(stable.zone))
}

/// Talk to a stable's renter: with the licence and the level, the renter's
/// own rental menu (its success event, with LandSandBoat's parameters: the
/// price, the gil held, the low-level flag), whose answer rents
/// ([`hire`]). `false` for anyone else, or without the licence or level
/// (the renter's own refusal plays, its LandSandBoat talk rule).
/// A ride's length, with the minutes of the worn gear.
fn ride_ticks(state: &State) -> u64 {
    let more = state.gear(crate::gear_mods::Mod::RidingTime).clamp(0, 60) as u64;
    chocobo::duration(level(state)) + more * 3600
}

pub(super) fn rent(state: &mut State, actor: u32) -> bool {
    let Some((renter, stable)) = stable_of(state, actor) else {
        return false;
    };
    if renter.succeed == 0 || !qualifies(state, stable) {
        return false;
    }
    let now = state.clock.ticks();
    if state.practice.is_some_and(|r| r.active()) || state.battle_group.active() {
        state.battle.push(
            now,
            crate::battle::Kind::LimitBreakEvent("Finish the fight before renting a chocobo."),
        );
        return true;
    }
    let price = price(state, stable);
    let serial = state.resident_talk.map_or(1, |c| c.serial + 1);
    state.resident_talk = Some(crate::lsb_talk::Cue {
        zone: renter.zone,
        actor,
        show: crate::lsb_talk::Show::Event {
            event: renter.succeed,
            params: chocobo::menu_params(price, state.wallet.gil(), level(state)),
        },
        serial,
    });
    state.event_answer = Some(Pending {
        zone: renter.zone,
        event: renter.succeed,
        serial,
        actor,
        keeps: Keeps::Is(0),
        otherwise: Otherwise::ChocoboRental,
    });
    true
}

/// The renter's menu answered `option` (0: "Yes, I do." with enough gil;
/// the owned menu itself refuses too little gil): the price is paid, the
/// ride starts, and a city renter sends the rider out to its field. `true`
/// when a ride began.
pub(super) fn hire(state: &mut State, actor: u32, option: i32) -> bool {
    let now = state.clock.ticks();
    let Some((_, stable)) = stable_of(state, actor) else {
        return false;
    };
    if option != 0 || state.ride.is_some() || !qualifies(state, stable) {
        return false;
    }
    let exit = chocobo::exit_index(stable.zone);
    if exit.is_some() {
        if let Some(reason) = state.warp_lifecycle_blocker() {
            state
                .battle
                .push(now, crate::battle::Kind::LimitBreakEvent(reason));
            return false;
        }
    }
    let price = price(state, stable);
    if !state.wallet.debit(price) {
        state
            .battle
            .push(now, crate::battle::Kind::LimitBreakEvent(text::NO_GIL));
        return false;
    }
    state.chocobo_sales.sold(stable.zone);
    state.ride = Some(Ride {
        until: now + ride_ticks(state),
    });
    state
        .battle
        .push(now, crate::battle::Kind::LimitBreakEvent(text::MOUNTED));
    if let Some(index) = exit {
        let scene = state.area.as_ref().map_or(0, |a| a.binding().scene);
        state.warp_request = Some(crate::warp_network::Request {
            key: crate::warp_network::Key {
                network: crate::warp_network::Network::Waypoint,
                index,
            },
            scene,
            site: actor,
            home: state.player.position,
            fee: 0,
        });
        state.moving = false;
    }
    state.conversation.close();
    true
}

/// End the ride with `line`; `false` when not riding.
pub(super) fn dismount(state: &mut State, line: &'static str) -> bool {
    if state.ride.take().is_none() {
        return false;
    }
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::LimitBreakEvent(line),
    );
    true
}

/// A developer-only grant (`crate::debug_grants`): refused unless the
/// process turned the grants on, and when it would change nothing.
pub(super) fn debug_grant(state: &mut State, grant: crate::debug_grants::Grant) -> bool {
    use crate::debug_grants::{self, Grant};
    if !debug_grants::enabled() || state.health.hp == 0 {
        return false;
    }
    let now = state.clock.ticks();
    let given = match grant {
        Grant::Licence => state.quest_log.give_key(chocobo::LICENCE),
        Grant::Trust => state.trust.learn(crate::trust::FIRST_SPELL),
        Grant::Gil => state.wallet.credit(debug_grants::GIL),
        Grant::Ride => {
            let free = state.ride.is_none()
                && !state.mog_house.inside()
                && !state.conversation.is_open()
                && !state.practice.is_some_and(|r| r.active());
            if free {
                state.ride = Some(Ride {
                    until: now + ride_ticks(state),
                });
                state.moving = false;
            }
            free
        }
        // The main job's experience raised to the level's threshold.
        Grant::Level(level) => (|| {
            let job = state.career.main()?;
            let rules = crate::job_content::rules_for(state.career).ok()?;
            let need = crate::campaign::progression()
                .ok()?
                .threshold(level)?
                .checked_sub(state.career.xp_of(job))
                .filter(|xp| *xp > 0)?;
            state.career.award(need, rules).ok()?;
            state.inventory.reconcile_loadout(state.career);
            Some(())
        })()
        .is_some(),
        // An item the engine knows: a catalog item to the bag, a crafting
        // item to its satchel.
        Grant::Item { id, count } => {
            (crate::inventory::Item::decode(u32::from(id)).is_ok()
                || crate::crafting::item(id).is_some())
                && state.craft_give(id, u16::from(count))
        }
        // The authority places the player itself (`debug_near`).
        Grant::Near(_) | Grant::At(_) | Grant::Mog => false,
    };
    if given {
        state
            .battle
            .push(now, crate::battle::Kind::LimitBreakEvent(grant.line()));
    }
    given
}

/// What a rider may not do: talk (LandSandBoat refuses a mounted
/// character's talk), cast, use abilities or weapon skills, shoot or fish
/// (its mounted checks); ENGINE-AUTHORED: use items, rest, spar, craft, call
/// companions or enter a battlefield.
pub(super) fn refused(command: Command) -> bool {
    let (ability, magic) = super::aggro_actions::noticed(&command);
    ability
        || magic
        || matches!(
            command,
            Command::Interact
                | Command::Practice
                | Command::Rest
                | Command::Brace
                | Command::FireRanged
                | Command::CastBardSong { .. }
                | Command::CastNinjutsu(_)
                | Command::SummonAvatar(_)
                | Command::PetOrder(_)
                | Command::UseSalve
                | Command::UseEchoDrops
                | Command::UseMedicine(_)
                | Command::UseInstantWarp
                | Command::UseTemporaryItem(1..=u16::MAX)
                | Command::Craft(_)
                | Command::Fish(_)
                | Command::Trust(_)
                | Command::InviteCompanion(_)
                | Command::EnterBattlefield
                | Command::UseStarsCircle
        )
}

/// One host tick: the stables' sales fall, and the ride ends when its time
/// is up or the rider is defeated.
pub(super) fn tick(state: &mut State) {
    let now = state.clock.ticks();
    state.chocobo_sales.tick(now);
    if state
        .ride
        .is_some_and(|r| now >= r.until || state.health.hp == 0)
    {
        dismount(state, text::ENDED);
    }
}

/// The session carried into a new area (`Authority::with_session`): the
/// sales, and the ride when the new area allows mounts (LandSandBoat keeps a
/// mount into a zone that allows it and takes it away elsewhere).
pub(super) fn carry(next: &mut State, previous: &State) {
    next.chocobo_sales = previous.chocobo_sales.clone();
    let zone = next.area.as_ref().map(|a| a.binding().area_ordinal);
    next.ride = previous
        .ride
        .filter(|_| zone.is_some_and(chocobo::rideable));
    if previous.ride.is_some() && next.ride.is_none() {
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(text::LEFT),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collision::CollisionWorld;
    use crate::jobs::{Career, Job};
    use glam::{Vec2, Vec3};

    const CAMEREINE: u32 = 0x010e_602f;

    /// An Authority of `zone` on a flat floor.
    fn host(zone: u16) -> Authority {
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
                Vec3::new(0., 0., 1.5),
            )
            .unwrap(),
        );
        Authority::new_area(
            CollisionWorld::new([
                [[-200., 0., -200.], [200., 0., 200.], [200., 0., -200.]],
                [[-200., 0., -200.], [-200., 0., 200.], [200., 0., 200.]],
            ]),
            Vec2::new(0., 1.5),
            scene,
            area,
        )
        .unwrap()
    }

    /// A Warrior of `level` with `gil`, and the licence when `licence`.
    fn rider(zone: u16, level: u8, gil: u32, licence: bool) -> Authority {
        let mut h = host(zone);
        let mut c =
            Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
                .unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        h.state.career = c;
        assert_eq!(super::level(&h.state), level);
        h.state.wallet = h.state.wallet.prepare();
        if gil > 0 {
            assert!(h.state.wallet.credit(gil));
        }
        if licence {
            h.state.quest_log.buy_key(chocobo::LICENCE);
        }
        h
    }

    fn answer(h: &mut Authority, event: u16, option: i32) -> bool {
        super::super::event_answer_actions::answer(&mut h.state, 230, event, true, option, 400)
    }

    fn lines(h: &Authority) -> Vec<&'static str> {
        h.state
            .battle
            .entries()
            .iter()
            .filter_map(|e| match e.kind {
                crate::battle::Kind::LimitBreakEvent(l) => Some(l),
                _ => None,
            })
            .collect()
    }

    fn send(h: &mut Authority, command: Command) -> bool {
        h.request(Request {
            sequence: h.next_sequence(),
            command,
        })
        .unwrap()
    }

    /// Renting pays LandSandBoat's price, starts the ride for its time and
    /// sends the rider to the field beside the city.
    #[test]
    fn renting_pays_and_starts_the_ride() {
        let mut h = rider(230, 15, 1000, true);
        assert!(rent(&mut h.state, CAMEREINE));
        let cue = h.state.resident_talk.unwrap();
        assert_eq!(
            cue.show,
            crate::lsb_talk::Show::Event {
                event: 599,
                params: [65, 1000, 1, 0, 0, 0, 0, 0]
            }
        );
        assert!(answer(&mut h, 599, 0));
        assert_eq!(h.state.wallet.gil(), 1000 - 65);
        let now = h.state.clock.ticks();
        assert_eq!(h.state.ride.unwrap().remaining(now), chocobo::SHORT_RIDE);
        let request = h.state.warp_request.unwrap();
        let d = crate::warp_network::destination(request.key).unwrap();
        assert_eq!((d.arrival.zone, request.fee), (100, 0));
        assert_eq!(
            super::super::soa_actions::passage_units(&h.state, request),
            Some(0)
        );
        assert_eq!(lines(&h), vec![text::MOUNTED]);
        assert!(h
            .state
            .friendly_status_ids(0)
            .contains(&chocobo::MOUNTED_STATUS));
        // The next rental there costs 5 % more.
        let stable = chocobo::stable(230).unwrap();
        assert_eq!(
            chocobo::price(stable, 15, h.state.chocobo_sales.count(230)),
            68
        );
    }

    /// Without the licence, the level, or the gil (the menu's own refusal,
    /// or a "No"), nothing is rented and nothing is paid.
    #[test]
    fn renting_without_licence_level_or_gil_does_nothing() {
        // No licence: the renter's own refusal plays (no menu here).
        let mut h = rider(230, 30, 1000, false);
        assert!(!rent(&mut h.state, CAMEREINE));
        assert!(h.state.event_answer.is_none());
        // Too low a level: 14 at a level 15 stable.
        let mut h = rider(230, 14, 1000, true);
        assert!(!rent(&mut h.state, CAMEREINE));
        // Not a renter, or another area's renter.
        let mut h = rider(230, 30, 1000, true);
        assert!(!rent(&mut h.state, 0x010e_6001));
        assert!(!rent(&mut h.state, 0x010f_4048));
        // Too little gil: the menu answers 0x40000000 (its own refusal).
        let mut h = rider(230, 30, 40, true);
        assert!(rent(&mut h.state, CAMEREINE));
        assert!(answer(&mut h, 599, 0x4000_0000));
        assert_eq!((h.state.wallet.gil(), h.state.ride), (40, None));
        // An answer of 0 without the gil pays nothing either.
        assert!(rent(&mut h.state, CAMEREINE));
        assert!(answer(&mut h, 599, 0));
        assert_eq!((h.state.wallet.gil(), h.state.ride), (40, None));
        assert_eq!(lines(&h), vec![text::NO_GIL]);
        assert!(h.state.warp_request.is_none());
    }

    /// A rider runs 1.6 times as fast, on top of the session's rate.
    #[test]
    fn a_rider_runs_at_the_mount_speed() {
        let walk = |riding: bool, rate: u16| {
            let mut h = rider(100, 20, 0, true);
            let rules = crate::session_rules::Rules::new(100, 100, 100, 100, rate, 100, 100);
            h.set_session_rules(rules);
            if riding {
                h.state.ride = Some(Ride { until: u64::MAX });
            }
            let start = h.state.player.position;
            assert!(send(
                &mut h,
                Command::Input {
                    movement: Vec2::new(0., 1.),
                    yaw: 0.,
                }
            ));
            for _ in 0..60 {
                h.advance(1. / 60.).unwrap();
            }
            h.state.player.position.distance(start)
        };
        let (on_foot, riding) = (walk(false, 100), walk(true, 100));
        assert!(on_foot > 1., "{on_foot}");
        assert!((riding / on_foot - 1.6).abs() < 0.05, "{riding} {on_foot}");
        let fast = walk(true, 200);
        assert!((fast / riding - 2.).abs() < 0.05, "{fast} {riding}");
    }

    /// The developer-only grants do nothing until the process turns them
    /// on; then each is given once, through the same request the viewer
    /// sends, and a licence granted this way rents like an earned one.
    #[test]
    fn debug_grants_are_refused_until_enabled_and_then_given_once() {
        use crate::debug_grants::{self, Grant};
        // Level 20 in a field (100), no licence, no gil.
        let mut h = rider(100, 20, 0, false);
        let crystal = Grant::Item {
            id: 4096,
            count: 12,
        };
        let all = [
            Grant::Licence,
            Grant::Gil,
            Grant::Trust,
            Grant::Level(30),
            crystal,
            Grant::Ride,
        ];
        for grant in all {
            let request = Request {
                sequence: 7,
                command: Command::DebugGrant(grant),
            };
            assert_eq!(
                Request::decode(&request.encode().unwrap()).unwrap(),
                request
            );
            assert!(!send(&mut h, Command::DebugGrant(grant)), "{grant:?} off");
        }
        assert!(h.state.ride.is_none() && h.state.wallet.gil() == 0);
        assert!(!h.state.quest_log.has_key(chocobo::LICENCE));
        assert_eq!(level(&h.state), 20);
        debug_grants::enable();
        assert!(send(&mut h, Command::DebugGrant(Grant::Licence)));
        assert!(h.state.quest_log.has_key(chocobo::LICENCE));
        assert!(!send(&mut h, Command::DebugGrant(Grant::Licence)), "held");
        assert!(send(&mut h, Command::DebugGrant(Grant::Gil)));
        assert_eq!(h.state.wallet.gil(), debug_grants::GIL);
        assert!(send(&mut h, Command::DebugGrant(Grant::Trust)));
        assert!(h.state.trust.learned(crate::trust::FIRST_SPELL));
        assert!(!send(&mut h, Command::DebugGrant(Grant::Trust)), "learned");
        // The level only rises.
        assert!(send(&mut h, Command::DebugGrant(Grant::Level(30))));
        assert_eq!(level(&h.state), 30);
        assert!(!send(&mut h, Command::DebugGrant(Grant::Level(30))));
        assert!(!send(&mut h, Command::DebugGrant(Grant::Level(12))));
        assert_eq!(level(&h.state), 30);
        // A crystal goes where crafting finds it; an unknown id is refused.
        let before = h.state.craft_held(4096);
        assert!(send(&mut h, Command::DebugGrant(crystal)));
        assert_eq!(h.state.craft_held(4096), before + 12);
        assert!(!send(
            &mut h,
            Command::DebugGrant(Grant::Item {
                id: 65_000,
                count: 1
            })
        ));
        // Beside an actor of the area: a step from it; no such actor, no
        // move.
        assert!(!send(&mut h, Command::DebugGrant(Grant::Near(0x7fff_ffff))));
        let mut near_line = Vec::new();
        if let Some((actor, at)) = h.state.npcs.first().map(|n| (n.id, n.position)) {
            if send(&mut h, Command::DebugGrant(Grant::Near(actor))) {
                let flat = (h.state.player.position - at) * Vec3::new(1., 0., 1.);
                assert!((flat.length() - 1.5).abs() < 0.05, "{flat:?}");
                near_line.push(Grant::Near(actor).line());
            }
        }
        assert!(send(&mut h, Command::DebugGrant(Grant::Ride)));
        // Not while riding.
        assert!(!send(&mut h, Command::DebugGrant(Grant::Near(0x7fff_ffff))));
        let now = h.state.clock.ticks();
        assert_eq!(h.state.ride.unwrap().remaining(now), chocobo::duration(30));
        assert!(!send(&mut h, Command::DebugGrant(Grant::Ride)), "riding");
        assert!(send(&mut h, Command::Dismount));
        let mut expected = vec![
            Grant::Licence.line(),
            Grant::Gil.line(),
            Grant::Trust.line(),
            Grant::Level(30).line(),
            crystal.line(),
        ];
        expected.extend(near_line);
        expected.extend([Grant::Ride.line(), text::DISMOUNTED]);
        assert_eq!(lines(&h), expected);
    }

    /// A rider cannot talk, attack without dismounting, cast or use items;
    /// dismounting ends the ride.
    #[test]
    fn a_rider_neither_talks_fights_nor_uses_items() {
        let mut h = rider(100, 20, 0, true);
        h.state.ride = Some(Ride { until: u64::MAX });
        for command in [
            Command::Interact,
            Command::Practice,
            Command::UseSalve,
            Command::Rest,
            Command::CastSpark,
            Command::FastBlade,
            Command::FireRanged,
        ] {
            assert!(!send(&mut h, command), "{command:?}");
            assert!(h.state.ride.is_some(), "{command:?}");
        }
        assert!(h.state.practice.is_none());
        // An attack dismounts first (LandSandBoat's).
        send(&mut h, Command::Attack);
        assert!(h.state.ride.is_none());
        assert_eq!(lines(&h), vec![text::DISMOUNTED]);
        // Dismounting on foot does nothing.
        assert!(!send(&mut h, Command::Dismount));
        h.state.ride = Some(Ride { until: u64::MAX });
        assert!(send(&mut h, Command::Dismount));
        assert!(h.state.ride.is_none());
        // The dismount intent on the wire: page 1, code 6, no payload.
        let request = Request {
            sequence: 7,
            command: Command::Dismount,
        };
        let mut bytes = request.encode().unwrap();
        assert_eq!(Request::decode(&bytes).unwrap(), request);
        bytes[20] = 1;
        assert!(Request::decode(&bytes).is_err());
    }

    /// The ride ends when its time is up, and on defeat.
    #[test]
    fn the_ride_ends_after_its_time() {
        let mut h = rider(100, 20, 0, true);
        let now = h.state.clock.ticks();
        h.state.ride = Some(Ride { until: now + 30 });
        for _ in 0..20 {
            h.advance(1. / 60.).unwrap();
        }
        assert!(h.state.ride.is_some());
        for _ in 0..20 {
            h.advance(1. / 60.).unwrap();
        }
        assert!(h.state.ride.is_none());
        assert_eq!(lines(&h), vec![text::ENDED]);
        let mut h = rider(100, 20, 0, true);
        h.state.ride = Some(Ride { until: u64::MAX });
        h.state.health.hp = 0;
        tick(&mut h.state);
        assert!(h.state.ride.is_none());
    }

    /// No monster notices a rider: aggression does not scan.
    #[test]
    fn monsters_do_not_aggro_a_rider() {
        let mut h = rider(100, 20, 0, true);
        assert!(super::super::aggro_actions::eligible(&h.state));
        h.state.ride = Some(Ride { until: u64::MAX });
        assert!(!super::super::aggro_actions::eligible(&h.state));
    }

    /// The ride carries into an area that allows mounts and ends in one
    /// that does not (a city); the sales carry too.
    #[test]
    fn the_ride_follows_the_zone_rules() {
        let mut from = rider(100, 20, 0, true);
        from.state.ride = Some(Ride { until: 5000 });
        from.state.chocobo_sales.sold(230);
        let next = host(102).with_session(from.state());
        assert_eq!(next.state.ride, Some(Ride { until: 5000 }));
        assert_eq!(next.state.chocobo_sales.count(230), 1);
        let city = host(230).with_session(from.state());
        assert!(city.state.ride.is_none());
        assert_eq!(lines(&city), vec![text::LEFT]);
        assert!(chocobo::rideable(100) && !chocobo::rideable(230));
    }

    /// Every stable exit the engine carries is a Waypoint destination.
    #[test]
    fn the_stable_exits_are_destinations() {
        for (index, arrival) in chocobo::exits() {
            let key = crate::warp_network::Key {
                network: crate::warp_network::Network::Waypoint,
                index,
            };
            let d = crate::warp_network::destination(key).unwrap();
            assert_eq!(d.arrival, arrival);
        }
    }
}
