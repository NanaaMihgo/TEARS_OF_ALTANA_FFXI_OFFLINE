//! re828: `Command::EventAnswer`, an offer event's answer read back
//! (`crate::event_answer`).
use super::*;
use crate::event_answer::{Otherwise, Pending};

/// Record that the maw-channel event just named in `zone` (the latest
/// serial) waits for its answer.
pub(super) fn expect(
    state: &mut State,
    actor: u32,
    keeps: crate::event_answer::Keeps,
    otherwise: Otherwise,
) {
    let Some((zone, event, serial, _)) = state.maw_event else {
        return;
    };
    state.event_answer = Some(Pending {
        zone,
        event,
        serial,
        actor,
        keeps,
        otherwise,
    });
}

/// The offer event `zone`/`event` ended with `option` (zone work 0x1001),
/// or could not play (`played` false: the applied outcome stands). `false`
/// when no such offer waits.
pub(super) fn answer(
    state: &mut State,
    zone: u16,
    event: u16,
    played: bool,
    option: i32,
    frames: u32,
) -> bool {
    let serial = state.maw_event.map(|(_, _, s, _)| s);
    // re847: a title changer's menu was named on the resident channel.
    let resident = state.resident_talk.map(|c| c.serial);
    let Some(pending) = state.event_answer.take_if(|p| {
        (p.zone, p.event) == (zone, event)
            && if matches!(
                p.otherwise,
                Otherwise::TitleChanger
                    | Otherwise::MapVendor
                    | Otherwise::OrbSeller
                    | Otherwise::Pouch
                    | Otherwise::Astrolabe
                    | Otherwise::Assault
                    | Otherwise::Nyzul
                    | Otherwise::Signet { .. }
                    | Otherwise::LimitBreak { .. }
                    | Otherwise::ChocoboRental
                    | Otherwise::Exit { .. }
            ) {
                Some(p.serial) == resident
            } else {
                Some(p.serial) == serial
            }
    }) else {
        return false;
    };
    let keep = !played || pending.keeps.holds(option);
    match pending.otherwise {
        Otherwise::CrystalWar(offer) => {
            if keep {
                return true;
            }
            if let Some(log) = offer.settle(option) {
                *state.wotg.quests_mut() = log;
            }
            if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == pending.actor) {
                npc.pages = vec![offer.page];
            }
        }
        Otherwise::StoryPassage(row) => {
            super::story_beat_actions::answered(state, row, played.then_some(option));
        }
        Otherwise::StoryFight(row) => {
            super::story_beat_actions::pad_answered(state, row, keep);
        }
        Otherwise::TraverserStones => {
            if keep {
                super::abyssea_actions::take_stones(state);
            }
        }
        Otherwise::Epilogue(row) => {
            wotg_actions::settle_epilogue(state, row, keep);
            state.conversation.close();
        }
        Otherwise::MawPassage { before } => {
            if !keep {
                state.warp_request = None;
                state.wotg = *before;
            }
            // The event was the maw's whole dialogue: the passage leaves
            // as it ends (LandSandBoat moves the character in
            // `onEventFinish`), a declined one simply ends.
            state.conversation.close();
        }
        Otherwise::Adoulin { record, lines } => {
            if keep {
                for e in lines {
                    state
                        .battle
                        .push(state.clock.ticks(), crate::battle::Kind::Adoulin(e));
                }
            } else {
                state.soa = *record;
            }
        }
        Otherwise::SluiceEntry { record, lines } => {
            if keep {
                for e in lines {
                    state
                        .battle
                        .push(state.clock.ticks(), crate::battle::Kind::Adoulin(e));
                }
            } else {
                state.soa = *record;
                state.warp_request = None;
            }
            // The menu was the gate's whole dialogue: the passage leaves as
            // it ends (LandSandBoat's `xi.instance.onEventFinish`).
            state.conversation.close();
        }
        Otherwise::BoomOrBust => {
            super::soa_actions::settle_boom_or_bust(state, played, option);
        }
        Otherwise::TitleChanger => {
            if played {
                change_title(state, pending.actor, event, option);
            }
        }
        Otherwise::LeaveArena => {
            state.conversation.close();
            if keep {
                super::arena_actions::leave(state);
            }
        }
        Otherwise::OrbSeller => {
            if played {
                super::bcnm_actions::buy_orb(state, option);
            }
        }
        Otherwise::Pouch => {
            super::dungeon_gate_actions::pouch_answer(state, pending.actor, keep);
        }
        Otherwise::Astrolabe => {
            if played {
                super::dungeon_gate_actions::astrolabe_answer(state, option);
            }
        }
        Otherwise::Assault => {
            if played {
                super::assault_actions::answer(state, pending.actor, event, option);
            }
        }
        Otherwise::Nyzul => {
            // The Vending Box's menu stays open (the pending answer is
            // kept) while its answers are purchases, as a map vendor's.
            if played && super::nyzul_actions::answer(state, pending.actor, event, option) {
                state.event_answer = Some(pending);
            }
        }
        Otherwise::Signet { before } => {
            if !keep {
                super::field_drop_actions::decline(state, before, option);
            }
            super::field_drop_actions::outpost_menu(state, pending.actor);
        }
        Otherwise::LimitBreak { before } => {
            if !keep {
                super::maat_actions::decline(state, *before);
            }
        }
        Otherwise::ChocoboRental => {
            if played {
                super::chocobo_actions::hire(state, pending.actor, option);
            }
        }
        Otherwise::MapVendor => {
            // One answer per confirmed purchase; the menu stays open (the
            // pending answer is kept) until an answer that buys nothing.
            if played && super::quest_log_actions::buy_map(state, option) {
                state.event_answer = Some(pending);
            }
        }
        Otherwise::Pawprint(p) => {
            let keys = state.key_items;
            let won = p.wins(played, option, frames) && state.wotg.win_pawprint(&keys, p.bit);
            state.battle.push(
                state.clock.ticks(),
                crate::battle::Kind::LimitBreakEvent(if won {
                    crate::wotg::text::PAWPRINT_WON
                } else {
                    crate::wotg::text::PAWPRINT_LOST
                }),
            );
        }
        Otherwise::Wings(a) => {
            let keys = state.key_items;
            let bag = state.inventory;
            let mut progress = state.wotg;
            let settled = progress.settle(&keys, a, keep, |item| {
                let mut b = bag;
                b.add(item, 1)
            });
            if let Some(item) = settled.give {
                state.inventory.add(item, 1);
                state.battle.push(
                    state.clock.ticks(),
                    crate::battle::Kind::RewardObtained { item, count: 1 },
                );
            }
            state.wotg = progress;
            for line in settled.log {
                state.battle.push(state.clock.ticks(), line);
            }
            if let Some(id) = settled.completed {
                state
                    .battle
                    .push(state.clock.ticks(), crate::battle::Kind::WingsMission(id));
            }
        }
        Otherwise::Moogle {
            record,
            ledger,
            gil,
            lines,
        } => {
            if keep {
                for line in lines {
                    state
                        .battle
                        .push(state.clock.ticks(), crate::battle::Kind::Moogle(line));
                }
            } else {
                state.amk = *record;
                state.quest_log = *ledger;
                state.wallet.credit(gil);
                if let Some(f) = state.amk_fight.as_mut() {
                    f.ended = true;
                }
            }
        }
        Otherwise::Rhapsodies {
            record,
            ledger,
            lines,
            to_norg,
        } => {
            if keep {
                for line in lines {
                    state
                        .battle
                        .push(state.clock.ticks(), crate::battle::Kind::Rhapsodies(line));
                }
                if to_norg {
                    super::rov_actions::to_norg(state);
                }
                // Brushing Up's answer names the dish.
                if played {
                    state.rov.choose_dish(option);
                }
                super::trust_actions::rov_ciphers(state);
            } else {
                state.rov = *record;
                state.quest_log = *ledger;
            }
        }
        // re906.
        Otherwise::FollowUp {
            zone,
            event,
            params,
        } => {
            let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
            state.maw_event = Some((zone, event, serial, params));
        }
        Otherwise::Trust { before, card } => {
            if keep {
                state.battle.push(
                    state.clock.ticks(),
                    crate::battle::Kind::Trust(crate::trust::Event::KeyItem(card)),
                );
            } else {
                state.trust = *before;
            }
        }
        Otherwise::Exit { to } => {
            let fare = crate::event_exits::fare(to);
            let paid = fare.is_none_or(|i| super::quest_log_actions::held(state, i) > 0);
            if played && keep && paid {
                if let Some(item) = fare {
                    state.fish_take(item, 1);
                    super::quest_log_actions::handed_over(state, item, 1);
                }
                super::level99_actions::request(state, pending.actor, to);
                // The event was the resident's whole dialogue: the way out
                // is taken as it ends.
                state.conversation.close();
            }
        }
        Otherwise::GatePassage => {
            if !keep {
                state.warp_request = None;
            }
            // The event was the door's whole dialogue: the passage leaves
            // as it ends (LandSandBoat's `onEventFinish` `setPos`).
            state.conversation.close();
        }
    }
    true
}

/// re847: a title changer's answer: the title its menu row names, when
/// held (earned, or implied by completed content) and the cost is paid,
/// becomes current (LandSandBoat's `onEventFinish`: `delGil`, `setTitle`).
fn change_title(state: &mut State, actor: u32, event: u16, option: i32) {
    let Some((title, cost)) = crate::title_changers::pick(actor, event, option) else {
        return;
    };
    let shown = crate::titles::shown(&state.titles, &titles_done(state));
    if !shown.has(title) || shown.current() == Some(title) {
        return;
    }
    if !state.wallet.debit(cost) {
        return;
    }
    state.titles.add(title);
    state.titles.set_current(title);
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::TitleChanged(title),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crystal_war::{self as cw, Key};

    fn send(h: &mut Authority, c: Command) -> bool {
        h.receive(
            &Request {
                sequence: h.next_sequence(),
                command: c,
            }
            .encode()
            .unwrap(),
        )
        .unwrap()
    }

    /// Southern San d'Oria [S] (80) with the Pure White Feather.
    fn town() -> Authority {
        use crate::area::{Binding, Definition};
        let floor = CollisionWorld::new([
            [[-300., 0., -300.], [300., 0., 300.], [300., 0., -300.]],
            [[-300., 0., -300.], [-300., 0., 300.], [300., 0., 300.]],
        ]);
        let scene = crate::warp_network::scene(80).unwrap();
        let base = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: 80,
                    entity_slot: 6800,
                    entity_source: 91,
                    area_source: 97,
                },
                vec![],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let mut h = Authority::new_area(floor, Vec2::ZERO, scene, base).unwrap();
        h.state
            .as_mut()
            .key_items
            .grant(crate::key_items::KeyItem::PureWhiteFeather);
        h
    }

    const MAINCHELITE: u32 = 0x0105_01e6;

    fn offered(h: &mut Authority) {
        let state = h.state.as_mut();
        let mut log = cw::Log::default();
        log.grant(Key::RedRecommendationLetter);
        *state.wotg.quests_mut() = log;
        assert!(crystal_war_actions::talk(state, MAINCHELITE));
        assert_eq!(state.maw_event.map(|m| (m.0, m.1)), Some((80, 7)));
        assert!(state.wotg.quests().accepted(cw::STEAMED_RAMS));
        assert!(state.event_answer.is_some());
    }

    /// re828: Mainchelite's 7 ("Yes." leaves zone work 0x1001 = 0, "No." 1
    /// on the owned event): "No." leaves Steamed Rams available and the
    /// letter held; "Yes." and an event that cannot play keep it.
    #[test]
    fn an_offers_answer_keeps_or_declines_what_its_talk_applied() {
        let answer = |option, played| Command::EventAnswer {
            zone: 80,
            event: 7,
            played,
            option,
            frames: 0,
        };
        let mut h = town();
        offered(&mut h);
        assert!(send(&mut h, answer(1, true)));
        let log = h.state.wotg.quests();
        assert_eq!(log.status(cw::STEAMED_RAMS), cw::Status::Available);
        assert!(log.has(Key::RedRecommendationLetter));
        assert!(h.state.event_answer.is_none());
        // A second answer has nothing to settle.
        assert!(!send(&mut h, answer(0, true)));
        for keep in [answer(0, true), answer(1, false)] {
            let mut h = town();
            offered(&mut h);
            assert!(send(&mut h, keep));
            assert!(h.state.wotg.quests().accepted(cw::STEAMED_RAMS));
        }
        // Another event's answer, or one after a newer maw event, is not it.
        let mut h = town();
        offered(&mut h);
        assert!(!send(
            &mut h,
            Command::EventAnswer {
                zone: 80,
                event: 8,
                played: true,
                option: 1,
                frames: 0,
            }
        ));
        let (z, e, s, p) = h.state.maw_event.unwrap();
        h.state.as_mut().maw_event = Some((z, e, s + 1, p));
        assert!(!send(&mut h, answer(1, true)));
        assert!(h.state.wotg.quests().accepted(cw::STEAMED_RAMS));
    }

    /// re828: a Trust giver's offer: option 2 keeps the quest and logs the
    /// card; another answer restores the record.
    #[test]
    fn a_trust_givers_offer_reads_option_two() {
        for (option, accepted) in [(2, true), (1, false)] {
            let mut h = town();
            let state = h.state.as_mut();
            let before = state.trust;
            let mut record = before;
            record.quests[0] = crate::trust::Status::Accepted;
            state.trust = record;
            state.maw_event = Some((230, 3500, 1, None));
            expect(
                state,
                1,
                crate::event_answer::Keeps::Is(trust_actions::TRUST_ACCEPTS),
                Otherwise::Trust {
                    before: Box::new(before),
                    card: "Red Institute Card",
                },
            );
            assert!(send(
                &mut h,
                Command::EventAnswer {
                    zone: 230,
                    event: 3500,
                    played: true,
                    option,
                    frames: 0,
                }
            ));
            assert_eq!(
                h.state.trust.quests[0] == crate::trust::Status::Accepted,
                accepted
            );
            let carded = h
                .state()
                .battle
                .entries()
                .iter()
                .any(|e| e.kind.line().contains("Red Institute Card"));
            assert_eq!(carded, accepted);
        }
    }

    #[test]
    fn the_answer_intent_round_trips() {
        let command = Command::EventAnswer {
            zone: 256,
            event: 3500,
            played: true,
            option: -2,
            frames: 0x00ab_cdef,
        };
        let bytes = Request {
            sequence: 9,
            command,
        }
        .encode()
        .unwrap();
        assert_eq!(Request::decode(&bytes).unwrap().command, command);
        let mut bad = bytes;
        bad[24] = 2;
        assert!(Request::decode(&bad).is_err());
        // re861: the length rides in bytes 29-31 (24 bits).
        assert_eq!(&bytes[29..32], &[0xef, 0xcd, 0xab]);
    }
}
