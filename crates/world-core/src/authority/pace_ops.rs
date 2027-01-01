//! The player's movement this tick: the rules the collision step runs by
//! and the stride the statuses give. One rule for the host's step and for
//! whoever presents it (the follow camera keeps pace with it).
use super::State;
use crate::collision::Rules;
use glam::Vec3;

impl State {
    /// The movement rules and stride of the player's next step.
    ///
    /// re754: the session movement rate scales the original's speed (walk
    /// and run together). A chocobo rider runs at the mount speed
    /// (`crate::chocobo`), which the session rate scales too and the
    /// walker's modifiers do not touch (LandSandBoat's mount speed).
    pub fn player_step(&self) -> (Rules, f32) {
        let mut rules = self.session_rules.player_movement();
        let riding = self.ride.is_some();
        if riding {
            rules.speed *= crate::chocobo::speed_scale();
        }
        let mut stride = if self.limit_break.crests.cursed() {
            0.5
        } else {
            1.
        };
        if self.party_battle.traits_extra.slowed(0) {
            stride *= 0.5;
        }
        if self.thf.fleeing() {
            stride *= crate::thf_toolkit::FLEE_STRIDE;
        }
        if self.support_abilities.retaliating() {
            stride *= crate::support_abilities::RETALIATION_STRIDE;
        }
        stride *= self.item_uses.stride();
        stride *= self.ailment_stride();
        // Gated Dancer Chocobo Jig.
        if self.dancer_state.jig_active() {
            stride *= crate::dancer::JIG_STRIDE;
        }
        // Gated Bolter's Roll: its strength in percent.
        stride *= 1.
            + f32::from(
                self.corsair_roll
                    .strength(crate::corsair_rolls::Effect::MovementSpeed),
            ) / 100.;
        stride *= self.gear_stride();
        (rules, if riding { 1. } else { stride })
    }
    /// The player's run speed over the original's (5 units a second): the
    /// Gameplay movement rate, a mount, Flee, Chocobo Jig, Bolter's Roll,
    /// and the slowing statuses.
    pub fn player_pace(&self) -> f32 {
        let (rules, stride) = self.player_step();
        rules.speed * stride / crate::collision::RUN_SPEED
    }
}

impl super::State {
    /// Where the player meets `npc`: its own spot or, for a mission door, the
    /// drawn door itself when that is closer (the actor's spot may be inside
    /// the leaf, on top of it, or an authored one elsewhere).
    pub fn target_spot(&self, npc: &crate::interaction::Npc) -> Vec3 {
        let feet = self.player.position;
        self.field_doors
            .door(npc.id)
            .map(crate::field_doors::Door::sill)
            .filter(|sill| sill.distance_squared(feet) < npc.position.distance_squared(feet))
            .unwrap_or(npc.position)
    }
    /// Whether the player sees `npc`, or the door it is.
    pub fn target_in_sight(&self, npc: &crate::interaction::Npc) -> bool {
        let feet = self.player.position;
        crate::interaction::in_sight(&self.collision, feet, npc)
            || self
                .field_doors
                .door(npc.id)
                .is_some_and(|d| d.in_sight(&self.collision, feet + Vec3::Y))
    }
    /// Whether actor `id` is a gate of the Eldieme Necropolis or Garlaige
    /// Citadel (`crate::dungeon_gates`): the area plan's Banishing Gate #1
    /// stands in its own doorway, and has neither a body nor words there.
    pub fn is_a_gate(&self, id: u32) -> bool {
        super::dungeon_gate_actions::part(self, id).is_some()
    }
    /// The visible actors as a talk finds them: one that is a door in reach
    /// answers from the door, as far away as its leaf is. A dungeon's gate
    /// answers as a door, not as an actor (`Authority::talk_to_door`).
    pub fn talkable(&self) -> Vec<crate::interaction::Npc> {
        let feet = self.player.position;
        self.npcs
            .iter()
            .filter(|n| self.npc_visible(n.id) && !self.is_a_gate(n.id))
            .map(|n| {
                let mut n = n.clone();
                if let Some(d) = self.field_doors.door(n.id).filter(|d| d.in_reach(feet)) {
                    // Straight up, within the space the player's own body
                    // takes: nothing can stand between the two.
                    n.position = feet + Vec3::Y * d.footprint_distance(feet).min(0.8);
                }
                n
            })
            .collect()
    }
}

impl super::Authority {
    /// ENGINE: whether, with nothing targeted, a shut door that opens to
    /// whoever uses it stands closer than every person of the area.
    fn door_is_nearest(&self) -> bool {
        let state = &self.state;
        let feet = state.player.position;
        if state.selected_target.is_some() {
            return false;
        }
        let Some(door) = state.field_doors.reachable(feet, None).filter(|d| {
            let plain = !d.locked
                && !crate::field_doors::gated(d.id)
                && !state.npcs.iter().any(|n| n.id == d.id);
            let plate = d.is_lever() && state.is_a_gate(d.id);
            plate || !state.field_doors.opens(d.id) && (plain || state.is_a_gate(d.id))
        }) else {
            return false;
        };
        let near = door.footprint_distance(feet);
        !state.npcs.iter().any(|n| {
            n.id != door.id && state.npc_visible(n.id) && n.position.distance(feet) <= near
        })
    }
    /// What an Interact does (and a trade, with its offer standing).
    pub(super) fn interact_command(&mut self) -> Result<bool, String> {
        if self.claim_live_artifact()? {
            Ok(true)
        } else if self.talk_to_door(true) || self.door_is_nearest() && self.talk_to_door(false) {
            // re735: the targeted door in reach answers first, and without a
            // target one that is closer than anybody.
            Ok(true)
        } else {
            // Otherwise the nearest talkable actor, else the nearest door
            // in reach.
            let talked = self.interact()?;
            // re807: a quest monster the event called up appears.
            self.summon_quest_spawns()?;
            Ok(talked || self.talk_to_door(false))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;

    /// The pace is the step's own speed over the original's run: 1 by
    /// default, the Gameplay movement rate when that is raised or lowered.
    #[test]
    fn the_pace_is_the_steps_speed_over_the_original_run() {
        let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
        let (rules, stride) = h.state.player_step();
        assert_eq!(rules, crate::collision::Rules::ORIGINAL);
        assert_eq!(stride.to_bits(), 1f32.to_bits());
        assert_eq!(h.state.player_pace(), 1.);
        for (percent, pace) in [(200u16, 2.), (150, 1.5), (50, 0.5)] {
            h.state.session_rules =
                crate::session_rules::Rules::new(100, 100, 100, 100, percent, 100, 100);
            assert_eq!(h.state.player_pace(), pace, "{percent}");
            assert_eq!(
                h.state.player_step().0,
                h.state.session_rules.player_movement()
            );
        }
    }

    fn send(h: &mut Authority, command: Command) -> bool {
        h.request(Request {
            sequence: h.next_sequence(),
            command,
        })
        .unwrap()
    }
    fn last_line(h: &Authority) -> String {
        h.state
            .battle
            .entries()
            .back()
            .map_or_else(String::new, |e| match e.kind {
                crate::battle::Kind::LimitBreakEvent(line) => line.to_string(),
                _ => String::new(),
            })
    }

    /// A trade's offer travels in the 32-byte intent, and only a real
    /// offer is accepted: distinct items with counts, then empty rows.
    #[test]
    fn a_trade_offer_round_trips_and_a_bad_one_is_refused() {
        let offer: TradeOffer = [(880, 3), (1030, 1), (0, 0), (0, 0)];
        let request = Request {
            sequence: 7,
            command: Command::Trade { offer },
        };
        let bytes = request.encode().unwrap();
        assert_eq!(Request::decode(&bytes).unwrap(), request);
        for bad in [
            [(0, 0); TRADE_KINDS],
            [(880, 0), (0, 0), (0, 0), (0, 0)],
            [(0, 0), (880, 1), (0, 0), (0, 0)],
            [(880, 1), (880, 2), (0, 0), (0, 0)],
            [(880, 1), (0, 3), (0, 0), (0, 0)],
        ] {
            assert!(
                Request {
                    sequence: 7,
                    command: Command::Trade { offer: bad }
                }
                .encode()
                .is_err(),
                "{bad:?}"
            );
        }
    }

    /// While a trade is answered a quest's hand-over counts only what was
    /// offered, never more than is held; the offer does not outlive it.
    #[test]
    fn a_trade_counts_only_what_was_offered() {
        use crate::inventory::Item;
        let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
        let key = Item::OrdelleChestKey as u32 as u16;
        let other = Item::GusgenChestKey as u32 as u16;
        assert!(h.state.inventory.add(Item::OrdelleChestKey, 1));
        assert_eq!(quest_log_actions::held(&h.state, key), 1);
        h.state.trade_offer = Some([(other, 1), (0, 0), (0, 0), (0, 0)]);
        assert_eq!(quest_log_actions::held(&h.state, key), 0);
        h.state.trade_offer = Some([(key, 9), (0, 0), (0, 0), (0, 0)]);
        assert_eq!(quest_log_actions::held(&h.state, key), 1);
        h.state.trade_offer = None;
        // Offering what is not held is refused with its own line ...
        assert!(!send(
            &mut h,
            Command::Trade {
                offer: [(other, 1), (0, 0), (0, 0), (0, 0)]
            }
        ));
        assert_eq!(last_line(&h), "You do not hold what you offered.");
        // ... and an offer nobody takes leaves the bag as it was.
        send(
            &mut h,
            Command::Trade {
                offer: [(key, 1), (0, 0), (0, 0), (0, 0)],
            },
        );
        assert_eq!(last_line(&h), "Nothing you offered was taken.");
        assert_eq!(h.state.inventory.count(Item::OrdelleChestKey), 1);
        assert!(h.state.trade_offer.is_none());
    }
}
