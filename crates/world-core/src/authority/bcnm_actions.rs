//! Orb battlefields in play (`crate::bcnm`): examining an arena's entrance
//! actor while holding an orb of one of its fights spends the orb, carries
//! the character into the arena and calls the fight's monsters up (quest
//! monsters, `crystal_war_actions::summon_quest_spawns`); their defeats
//! count here; the last one wins the fight and pays its loot. The clock and
//! the character's fall lose it. Once it has ended and nothing is still
//! fighting, the monsters leave and the character is carried back to the
//! area's entrance.
use super::*;
use crate::bcnm::{self, Battle, Event, Prize};

fn log(state: &mut State, event: Event) {
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::OrbBattlefield(event),
    );
}

/// Whether a round or a battlefield formation is still being fought.
pub(super) fn fighting(state: &State) -> bool {
    state.practice.is_some_and(|r| r.active())
        || state.ambient.has_rounds()
        || state.battle_group.active()
}

/// Why no orb battlefield (nor A Crystalline Prophecy's, `crate::acp`)
/// may be entered now.
pub(super) fn busy(state: &State) -> bool {
    state.orb_battle.is_some()
        || state.acp_fight.is_some()
        || state.instance_battle.is_some()
        || state.stars.inside()
        || state.puppetmaster_instance.active()
        || fighting(state)
        || state.lifecycle_blocker(true).is_some()
        || state.health.hp == 0
        || !state.area_combat.enabled()
}

/// Where the character stands in the arena: a supported spot 6 to 12
/// yalms from the middle of the fight's monsters, on the floor of that
/// middle (ENGINE-AUTHORED placement, as a mission battlefield's).
fn arena_pose(state: &State, fight: &bcnm::Fight) -> Option<(Vec3, Vec3)> {
    let ids: Vec<u32> = fight.mobs.iter().map(|m| m.id).collect();
    arena_pose_at(state, &fight.spots().collect::<Vec<_>>(), &ids)
}

/// [`arena_pose`] for monsters `ids` at `spots` (engine frame, before
/// grounding); A Crystalline Prophecy's Seed battlefield takes it too.
pub(super) fn arena_pose_at(state: &State, spots: &[Vec3], ids: &[u32]) -> Option<(Vec3, Vec3)> {
    let area = state.area.as_ref()?;
    // Every monster's spot has floor (as `summon_quest_spawns` needs), and
    // none of them stands in the live population already.
    for s in spots {
        state.collision.ground(Vec2::new(s.x, s.z), s.y + 2.)?;
    }
    if spots.is_empty() || ids.iter().any(|id| area.actor(*id).is_some()) {
        return None;
    }
    let c = spots.iter().sum::<Vec3>() / spots.len() as f32;
    let g = state.collision.ground(Vec2::new(c.x, c.z), c.y + 2.)?;
    let centre = Vec3::new(c.x, g.height, c.z);
    [8., 10., 6., 12.].into_iter().find_map(|r: f32| {
        (0..16).find_map(|bearing| {
            let a = bearing as f32 * std::f32::consts::TAU / 16.;
            state
                .supported_battlefield_pose(centre + Vec3::new(a.cos(), 0., a.sin()) * r)
                .map(|p| (p, centre))
        })
    })
}

/// Examine `actor`: with an orb held for a fight it opens here, enter that
/// fight. `true` when it answered (entered, or refused with the orb kept);
/// `false` without such an orb (nothing happens).
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return false;
    };
    let held: Vec<usize> = bcnm::at_circle(zone, actor)
        .filter(|i| state.fish_held(bcnm::table()[*i].orb) > 0)
        .collect();
    let Some(first) = held.first().copied() else {
        return false;
    };
    if busy(state) {
        log(state, Event::Busy);
        return true;
    }
    // Each later entry in the session takes the next fight the held orbs
    // open here (ENGINE-AUTHORED: there is no fight menu).
    let index = state
        .orb_last
        .and_then(|last| held.iter().copied().find(|i| *i > usize::from(last)))
        .unwrap_or(first);
    let fight = &bcnm::table()[index];
    let Some((pose, centre)) = arena_pose(state, fight) else {
        log(state, Event::NoFloor);
        return true;
    };
    if !state.fish_take(fight.orb, 1) {
        return false;
    }
    state.orb_battle = Some(Battle::open(index));
    state.orb_last = Some(index as u8);
    state.move_battlefield_player(pose, centre);
    log(state, Event::Entered(index as u8));
    true
}

/// Whether quest monster `id` is up: one of the open fight's own, not yet
/// defeated. `None`: `id` is no orb battlefield's.
pub(super) fn up(state: &State, id: u32) -> Option<bool> {
    let fight = bcnm::of(id)?;
    Some(
        state
            .orb_battle
            .is_some_and(|b| usize::from(b.fight) == fight && b.calls(id)),
    )
}

/// A won fight against `npc`, one of the open fight's monsters: it counts
/// once; the last one wins the fight and pays its loot. `true` when it
/// counted.
pub(super) fn defeated(state: &mut State, npc: u32) -> bool {
    let Some(mut battle) = state.orb_battle else {
        return false;
    };
    if !battle.defeat(npc) {
        return false;
    }
    if battle.winning() {
        battle.credit();
        log(state, Event::Won(battle.fight));
        pay(state, battle.definition());
    }
    state.orb_battle = Some(battle);
    true
}

/// A win's loot: gil to the wallet, a bag item to the bag (or the treasure
/// pool), a crafting item to the satchel; what the engine does not carry is
/// left out and counted.
fn pay(state: &mut State, fight: &bcnm::Fight) {
    let now = state.clock.ticks();
    let seed = now.wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(state.progression.wins).rotate_left(29)
        ^ u64::from(fight.circle);
    let mut left_out = 0u8;
    for prize in fight.roll(seed) {
        match prize {
            Prize::Gil(amount) => {
                let received = state.wallet.credit(amount);
                state
                    .battle
                    .push(now, crate::battle::Kind::EnemyGil { amount, received });
            }
            Prize::Item(item) if !crate::treasure::carried(item) => {
                left_out = left_out.saturating_add(1);
            }
            Prize::Item(item) => match crate::inventory::Item::decode(u32::from(item)) {
                Ok(bag) if crate::crafting::item(item).is_none_or(|i| i.catalog) => {
                    let events = state.treasure.deliver(bag, &mut state.inventory, now);
                    for e in events {
                        state.battle.push(now, crate::battle::Kind::FieldDrop(e));
                    }
                }
                _ => {
                    if state.fish_give(item, 1) {
                        state
                            .battle
                            .push(now, crate::battle::Kind::TreasureFound(item));
                    }
                }
            },
        }
    }
    if left_out > 0 {
        log(state, Event::LeftOut(left_out));
    }
}

/// The open fight's clock (60 Hz): at the time limit, or when the
/// character falls, it is lost.
pub(super) fn tick(state: &mut State) {
    let Some(mut battle) = state.orb_battle else {
        return;
    };
    if !battle.open_fight() {
        return;
    }
    let fell = state.health.hp == 0;
    if fell || battle.tick() {
        battle.lose();
        log(
            state,
            if fell {
                Event::Fell(battle.fight)
            } else {
                Event::TimedOut(battle.fight)
            },
        );
    }
    state.orb_battle = Some(battle);
}

/// Talk to Shami in Port Jeuno while holding a seal or crest: his seal
/// menu (event 322) with the seals held; an exchange answer buys an orb
/// ([`buy_orb`]). `false` for anyone else, or with no seal held (his own
/// line plays).
pub(super) fn shami(state: &mut State, actor: u32) -> bool {
    use crate::inventory::Item;
    let zone = state.area.as_ref().map(|a| a.binding().area_ordinal);
    if zone != Some(crate::seals::PORT_JEUNO)
        || crate::lsb_npcs::row(actor)
            .is_none_or(|r| r.zone != crate::seals::PORT_JEUNO || r.name != "Shami")
    {
        return false;
    }
    let held = |i: Item| state.inventory.count(i);
    let (beastmen, kindred, crest, high) = (
        held(Item::BeastmensSeal),
        held(Item::KindredSeal),
        held(Item::KindredsCrest),
        held(Item::HighKindredsCrest),
    );
    if beastmen + kindred + crest + high == 0 {
        return false;
    }
    let serial = state.resident_talk.map_or(1, |c| c.serial + 1);
    let event = crate::seals::SHAMI_MENU;
    state.resident_talk = Some(crate::lsb_talk::Cue {
        zone: crate::seals::PORT_JEUNO,
        actor,
        show: crate::lsb_talk::Show::Event {
            event,
            params: crate::seals::shami_params(beastmen, kindred, crest, high),
        },
        serial,
    });
    state.event_answer = Some(crate::event_answer::Pending {
        zone: crate::seals::PORT_JEUNO,
        event,
        serial,
        actor,
        keeps: crate::event_answer::Keeps::IsNot(i32::MIN),
        otherwise: crate::event_answer::Otherwise::OrbSeller,
    });
    true
}

/// Shami's answer `option`: an orb of the five, bought with Beastmen's
/// Seals when enough are held and the orb fits (else nothing changes).
/// `true` when an orb was bought.
pub(super) fn buy_orb(state: &mut State, option: i32) -> bool {
    use crate::inventory::Item;
    let Some((orb, cost)) = crate::seals::orb(option) else {
        return false;
    };
    let now = state.clock.ticks();
    let Ok(item) = Item::decode(u32::from(orb)) else {
        return false;
    };
    if state.inventory.count(Item::BeastmensSeal) < cost {
        state.battle.push(
            now,
            crate::battle::Kind::LimitBreakEvent("You do not hold enough Beastmen's Seals."),
        );
        return false;
    }
    let mut bag = state.inventory;
    if !bag.remove(Item::BeastmensSeal, cost) || !bag.add(item, 1) {
        state.battle.push(
            now,
            crate::battle::Kind::LimitBreakEvent("Make room in your bag for the orb."),
        );
        return false;
    }
    state.inventory = bag;
    state
        .battle
        .push(now, crate::battle::Kind::RewardObtained { item, count: 1 });
    true
}

impl Authority {
    /// An ended orb battlefield closes once nothing is fighting: its
    /// monsters leave (the quest monsters of the area are dismissed) and a
    /// standing character is carried back to the area's entrance (a fallen
    /// one takes its own way home).
    pub(super) fn settle_orb_battle(&mut self) {
        let state = self.state.as_ref();
        let Some(battle) = state.orb_battle else {
            return;
        };
        if battle.open_fight() || fighting(state) || state.conversation.is_open() {
            return;
        }
        if self.dismiss_quest_spawns().is_err() {
            return;
        }
        let state = self.state.as_mut();
        state.orb_battle = None;
        if state.health.hp == 0 {
            return;
        }
        if let Some(position) = state.battlefield_return_pose() {
            let face = state
                .area
                .as_ref()
                .and_then(|a| a.actor(battle.definition().circle))
                .map_or(position + Vec3::Z, |a| a.home);
            state.move_battlefield_player(position, face);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::Authority;
    use crate::collision::CollisionWorld;
    use crate::inventory::Item;

    const CRABS: &str = "crustacean-conundrum";

    fn index(key: &str) -> usize {
        bcnm::table().iter().position(|f| f.key == key).unwrap()
    }

    /// An Authority in Waughroon Shrine on a flat floor at the arena's
    /// height, with its Burning Circle beside the character.
    fn host() -> Authority {
        host_in(144, bcnm::table()[index(CRABS)].centre().y)
    }

    fn host_in(zone: u16, y: f32) -> Authority {
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|l| l.area == zone)
            .unwrap()
            .scene;
        let start = Vec3::new(0., y, 1.5);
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
                start,
            )
            .unwrap(),
        );
        let (x0, x1) = (-600., 600.);
        let mut h = Authority::new_area(
            CollisionWorld::new([
                [[x0, y, x0], [x1, y, x1], [x1, y, x0]],
                [[x0, y, x0], [x0, y, x1], [x1, y, x1]],
            ]),
            Vec2::new(0., 1.5),
            scene,
            area,
        )
        .unwrap();
        h.state.career = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        h.state.wallet = h.state.wallet.prepare();
        assert!(h.state.area_combat.enabled());
        h
    }

    #[test]
    fn without_an_orb_the_circle_does_nothing() {
        let mut h = host();
        let circle = bcnm::table()[index(CRABS)].circle;
        let at = h.state.player.position;
        let log = h.state.battle.entries().len();
        assert!(!talk(&mut h.state, circle));
        assert!(h.state.orb_battle.is_none());
        assert_eq!(h.state.player.position, at);
        assert_eq!(h.state.battle.entries().len(), log);
    }

    #[test]
    fn an_orb_opens_its_fight_and_a_win_pays_its_loot() {
        let mut h = host();
        let i = index(CRABS);
        let fight = &bcnm::table()[i];
        assert!(h.state.inventory.add(Item::CloudyOrb, 2));
        let start = h.state.player.position;
        assert!(talk(&mut h.state, fight.circle));
        // The orb is spent and the fight is open, the character in the arena.
        assert_eq!(h.state.inventory.count(Item::CloudyOrb), 1);
        let battle = h.state.orb_battle.unwrap();
        assert_eq!(usize::from(battle.fight), i);
        assert!(battle.open_fight());
        assert!(h.state.player.position.distance(fight.centre()) < 13.);
        assert_ne!(h.state.player.position, start);
        // A second examination is refused while it is open (the orb kept).
        assert!(talk(&mut h.state, fight.circle));
        assert_eq!(h.state.inventory.count(Item::CloudyOrb), 1);
        // Its monsters are up, and only they; they join the live
        // population.
        for m in &fight.mobs {
            assert_eq!(up(&h.state, m.id), Some(true));
        }
        h.summon_quest_spawns().unwrap();
        for m in &fight.mobs {
            assert!(h.state.quest_spawn_present(m.id), "{:#010x}", m.id);
        }
        assert_eq!(up(&h.state, 0x0109_0001), None);
        // Each defeat counts once; the last wins and pays.
        let gil = h.state.wallet.gil();
        for m in &fight.mobs[..2] {
            assert!(defeated(&mut h.state, m.id));
            assert!(!defeated(&mut h.state, m.id));
        }
        assert!(h.state.orb_battle.unwrap().open_fight());
        assert!(defeated(&mut h.state, fight.mobs[2].id));
        let b = h.state.orb_battle.unwrap();
        assert!(b.won() && !b.open_fight());
        assert_eq!(h.state.wallet.gil(), gil + 1500);
        assert!(h
            .state
            .battle
            .entries()
            .iter()
            .any(|e| e.kind == crate::battle::Kind::OrbBattlefield(Event::Won(i as u8))));
        // Settled: closed, the monsters gone, the character carried back
        // to the entrance.
        h.settle_orb_battle();
        assert!(h.state.orb_battle.is_none());
        assert!(fight
            .mobs
            .iter()
            .all(|m| !h.state.quest_spawn_present(m.id)));
        assert!(h.state.player.position.distance(start) < 3.);
    }

    #[test]
    fn the_time_limit_loses_the_fight() {
        let mut h = host();
        let i = index(CRABS);
        let fight = &bcnm::table()[i];
        assert!(h.state.inventory.add(Item::CloudyOrb, 1));
        assert!(talk(&mut h.state, fight.circle));
        let gil = h.state.wallet.gil();
        for _ in 0..fight.limit() {
            tick(&mut h.state);
        }
        let b = h.state.orb_battle.unwrap();
        assert!(b.lost() && !b.won());
        assert!(h
            .state
            .battle
            .entries()
            .iter()
            .any(|e| e.kind == crate::battle::Kind::OrbBattlefield(Event::TimedOut(i as u8))));
        // Nothing counts any more, nothing is paid, the orb stays spent.
        assert!(!defeated(&mut h.state, fight.mobs[0].id));
        assert_eq!(up(&h.state, fight.mobs[0].id), Some(false));
        assert_eq!(h.state.wallet.gil(), gil);
        assert_eq!(h.state.inventory.count(Item::CloudyOrb), 0);
        h.settle_orb_battle();
        assert!(h.state.orb_battle.is_none());
    }

    #[test]
    fn each_later_entry_takes_the_next_fight_of_the_held_orbs() {
        let mut h = host();
        let birds = index("birds-of-a-feather");
        let grove = index("grove-guardians");
        let circle = bcnm::table()[birds].circle;
        assert!(h.state.inventory.add(Item::SkyOrb, 3));
        for want in [birds, grove, birds] {
            assert!(talk(&mut h.state, circle));
            assert_eq!(usize::from(h.state.orb_battle.unwrap().fight), want);
            h.state.orb_battle.as_mut().unwrap().lose();
            h.settle_orb_battle();
            assert!(h.state.orb_battle.is_none());
        }
        assert_eq!(h.state.inventory.count(Item::SkyOrb), 0);
    }

    /// Shami's menu opens with the seals held; an exchange answer buys its
    /// orb for LandSandBoat's price in Beastmen's Seals; without enough
    /// seals nothing changes.
    #[test]
    fn shami_trades_beastmens_seals_for_orbs() {
        let shami = crate::seals::SHAMI;
        let row = crate::lsb_npcs::row(shami).unwrap();
        assert_eq!((row.zone, row.name), (crate::seals::PORT_JEUNO, "Shami"));
        let mut h = host_in(crate::seals::PORT_JEUNO, 0.);
        // No seal: his own line (nothing answers here).
        assert!(!shami_talk(&mut h, shami));
        assert!(h.state.event_answer.is_none());
        // Not Shami: nothing.
        assert!(h.state.inventory.add(Item::BeastmensSeal, 25));
        assert!(!shami_talk(&mut h, 0x010f_6048));
        // His menu with the 25 seals held.
        assert!(shami_talk(&mut h, shami));
        let cue = h.state.resident_talk.unwrap();
        assert_eq!(
            cue.show,
            crate::lsb_talk::Show::Event {
                event: crate::seals::SHAMI_MENU,
                params: crate::seals::shami_params(25, 0, 0, 0)
            }
        );
        // "Exchange", the Cloudy Orb (20 seals).
        assert!(super::super::event_answer_actions::answer(
            &mut h.state,
            crate::seals::PORT_JEUNO,
            crate::seals::SHAMI_MENU,
            true,
            1,
            30
        ));
        assert_eq!(h.state.inventory.count(Item::CloudyOrb), 1);
        assert_eq!(h.state.inventory.count(Item::BeastmensSeal), 5);
        // The Sky Orb costs 30: five seals buy nothing.
        assert!(shami_talk(&mut h, shami));
        assert!(super::super::event_answer_actions::answer(
            &mut h.state,
            crate::seals::PORT_JEUNO,
            crate::seals::SHAMI_MENU,
            true,
            2,
            30
        ));
        assert_eq!(h.state.inventory.count(Item::SkyOrb), 0);
        assert_eq!(h.state.inventory.count(Item::BeastmensSeal), 5);
        // A cancelled menu (0) buys nothing either.
        assert!(!buy_orb(&mut h.state, 0));
    }

    fn shami_talk(h: &mut Authority, actor: u32) -> bool {
        shami(&mut h.state, actor)
    }
}
