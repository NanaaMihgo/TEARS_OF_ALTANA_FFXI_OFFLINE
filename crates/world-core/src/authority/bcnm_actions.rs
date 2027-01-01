//! Orb battlefields in play (`crate::bcnm`): examining an arena's entrance
//! actor while holding an orb of one of its fights spends the orb, carries
//! the character into the arena and calls the fight's monsters up (quest
//! monsters, `crystal_war_actions::summon_quest_spawns`); their defeats
//! count here; the last one wins the fight, and its loot waits in the
//! arena's Armoury Crate. The clock and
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

/// Put `worn` back on where its slot is still empty and the item is still
/// owned and allowed.
pub(super) fn wear_again(
    bag: &mut crate::inventory::Bag,
    career: crate::jobs::Career,
    worn: &[(crate::loadout::Slot, crate::inventory::Item)],
) {
    // The main weapon comes first: an off hand may need it.
    for (slot, item) in worn {
        if bag.equipped(*slot).is_none() {
            match slot {
                crate::loadout::Slot::Main => bag.equip(Some(*item), career),
                _ => bag.equip_slot(*slot, Some(*item), career),
            };
        }
    }
}

/// Hold the character at the open fight's level cap, or lift the cap once
/// no fight is open: the gear above it comes off and goes back on after
/// (ENGINE: the original leaves putting it back on to the player), and HP
/// and MP are cut to the capped most, not refilled.
pub(super) fn settle_level_cap(state: &mut State) {
    use crate::loadout::Slot;
    let cap = state
        .orb_battle
        .filter(|b| b.open_fight() || fighting(state))
        .map(|b| b.definition().level_cap)
        // A mission's own fight, and the later stories'.
        .or_else(|| Some(super::arena_actions::level_cap(state)).filter(|c| *c > 0))
        .or_else(|| crate::battlefield::level_cap(state))
        .unwrap_or_else(|| super::side_actions::level_cap(state));
    if state.career.level_cap().unwrap_or(0) == cap {
        return;
    }
    state.career.set_level_cap(cap);
    if cap == 0 {
        let worn = std::mem::take(&mut state.capped_gear);
        wear_again(&mut state.inventory, state.career, &worn);
    } else {
        let before: Vec<_> = Slot::ALL
            .into_iter()
            .filter_map(|s| state.inventory.equipped(s).map(|i| (s, i)))
            .collect();
        if state
            .inventory
            .weapon
            .is_some_and(|i| !crate::equipment::allowed(state.career, i))
        {
            state.inventory.weapon = None;
        }
        state.inventory.reconcile_loadout(state.career);
        state.capped_gear = before
            .into_iter()
            .filter(|(s, _)| state.inventory.equipped(*s).is_none())
            .collect();
    }
    let caps = state.resource_caps();
    state.health.hp = state.health.hp.min(caps.hp);
    state.magic.clamp_to_cap(caps.mp);
    if let Some(round) = state.practice.as_mut() {
        round.hold_level(state.career, state.health.hp);
    }
    state.battle_group.hold_level(state.career, state.health.hp);
    state.party_battle.cancel_actions();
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
        || state.arena_wait.is_some()
        || state.acp_fight.is_some()
        || state.instance_battle.is_some()
        || state.stars.inside()
        || state.puppetmaster_instance.active()
        || fighting(state)
        || state.lifecycle_blocker(true).is_some()
        || state.health.hp == 0
        || !state.area_combat.enabled()
}

/// Where the character stands in the arena: its own start (`crate::arenas`),
/// or, without one, a supported spot 6 to 12 yalms from the middle of the
/// fight's monsters, on the floor of that middle (ENGINE-AUTHORED).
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
    if let Some(start) = state.arena_start_at(spots) {
        return Some(start);
    }
    [8., 10., 6., 12.].into_iter().find_map(|r: f32| {
        (0..16).find_map(|bearing| {
            let a = bearing as f32 * std::f32::consts::TAU / 16.;
            state
                .supported_battlefield_pose(centre + Vec3::new(a.cos(), 0., a.sin()) * r)
                .map(|p| (p, centre))
        })
    })
}

/// The character's race kind and main job, as the fights count them
/// (`bcnm::When::NotRace`, `bcnm::For`).
fn who(state: &State) -> (u8, u8) {
    let race = state
        .party_battle
        .race_attributes
        .race()
        .map_or(u8::MAX, |r| r as u8 - 1);
    (race, state.career.main().map_or(0, |j| j as u8))
}

/// The share of monster `id`'s HP left while it is fought, percent.
fn fought(state: &State, id: u32) -> bcnm::Fighting {
    let r = state.round_for_actor(id).filter(|r| r.active())?;
    let max = u32::from(r.max_hp()).max(1);
    Some((u32::from(r.enemy_hp) * 100).div_ceil(max).min(100) as u8)
}

/// Whether the character holds what fight `f` costs.
fn pays(state: &State, f: &bcnm::Fight) -> bool {
    match f.pass {
        Some(p) => state.side.enm.holds(p),
        None => state.fish_held(f.orb) > 0,
    }
}

/// Examine `actor`: with an orb held for a fight it opens here, enter that
/// fight. `true` when it answered (entered, or refused with the orb kept);
/// `false` without such an orb (nothing happens).
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return false;
    };
    // The story's gate to an arena carries the holder of its pass in.
    if let Some(gate) = crate::enm::gate(zone, actor).filter(|g| state.side.enm.holds(g.pass)) {
        if busy(state) {
            log(state, Event::Busy);
        } else {
            state.side_run.arena = Some(gate.arena);
        }
        return true;
    }
    let held: Vec<usize> = bcnm::at_circle(zone, actor)
        .filter(|i| {
            let f = &bcnm::table()[*i];
            if f.mission() {
                super::nation_event_actions::mission_fight(state)
                    .is_some_and(|(key, entrance)| key == f.key && entrance == actor)
            } else {
                pays(state, f)
            }
        })
        .collect();
    // A mission's battlefield comes before an orb's.
    let mission = held.iter().copied().find(|i| bcnm::table()[*i].mission());
    let Some(first) = held.first().copied() else {
        return false;
    };
    if busy(state) {
        log(state, Event::Busy);
        return true;
    }
    // Each later entry in the session takes the next fight the held orbs
    // open here (ENGINE-AUTHORED: there is no fight menu).
    let index = mission.unwrap_or_else(|| {
        state
            .orb_last
            .and_then(|last| held.iter().copied().find(|i| *i > usize::from(last)))
            .unwrap_or(first)
    });
    let fight = &bcnm::table()[index];
    let Some((pose, centre)) = arena_pose(state, fight) else {
        log(state, Event::NoFloor);
        return true;
    };
    let paid = match fight.pass {
        Some(p) => state.side.enm.spend(p),
        None => fight.mission() || state.fish_take(fight.orb, 1),
    };
    if !paid {
        return false;
    }
    let seed = state
        .clock
        .ticks()
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .rotate_left(17)
        ^ u64::from(state.progression.wins);
    state.orb_battle = Some(Battle::open_for(index, who(state).0, seed));
    state.orb_last = Some(index as u8);
    settle_level_cap(state);
    state.move_battlefield_player(pose, centre);
    log(state, Event::Entered(index as u8));
    if fight.mission() {
        super::arena_actions::enter_scene(state, MISSION_SCENE);
    }
    true
}

/// The rank 2 mission's fight number in the owned battlefield events.
const MISSION_SCENE: i32 = 0;

/// Whether an orb battlefield holds the character.
pub(super) fn inside(state: &State) -> bool {
    state.orb_battle.is_some()
}

/// Run away from the open fight through the arena's circle: it is lost (a
/// won one's crate is emptied first). `false` when none is open.
pub(super) fn run_away(state: &mut State) -> bool {
    let Some(mut battle) = state.orb_battle else {
        return false;
    };
    let ids: Vec<u32> = battle.definition().mobs.iter().map(|m| m.id).collect();
    if battle.crate_waits() {
        battle.open_crate();
        pay(state, battle.definition());
    } else {
        battle.lose();
    }
    state.orb_battle = Some(battle);
    send_away(state, ids);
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

/// Whether fight monster `id` joins the area unseen as the fight opens: it
/// comes later.
pub(super) fn reserve(state: &State, id: u32) -> bool {
    state.orb_battle.is_some_and(|b| b.reserve(id))
}

/// The monsters of the fight that still fight the character stop: it is
/// over, or another choice sent them away.
fn send_away(state: &mut State, ids: impl IntoIterator<Item = u32>) {
    for id in ids {
        if fought(state, id).is_some() {
            super::aggro_actions::stop(state, id);
        }
    }
}

/// A won fight against `npc`, one of the open fight's monsters: it counts
/// once; the last one wins the fight and brings its crate. `true` when it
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
        // What is left of its cast goes with it.
        send_away(state, battle.definition().mobs.iter().map(|m| m.id));
        let experience = battle.definition().experience;
        if experience > 0 {
            let gained = super::regime_actions::award_exp(state, u32::from(experience));
            if gained > 0 {
                log(
                    state,
                    Event::Experience(u16::try_from(gained).unwrap_or(u16::MAX)),
                );
            }
        }
        if battle.definition().mission() {
            super::nation_event_actions::fight_won(state, &battle.definition().key);
            let seconds = (battle.definition().limit() - battle.remaining()) / 60;
            super::arena_actions::win_scene(state, MISSION_SCENE, seconds as i32);
            state.orb_battle = Some(battle);
            return true;
        }
        let zone = battle.definition().zone;
        // Without its crate (no floor for it here) the loot is given at once.
        if bcnm::CRATES
            .iter()
            .any(|(z, id, _)| *z == zone && state.npcs.iter().any(|n| n.id == *id))
        {
            battle.show_crate();
            log(state, Event::Crate);
        } else {
            pay(state, battle.definition());
        }
    }
    state.orb_battle = Some(battle);
    true
}

/// The arena's Armoury Crate, where its place has floor on this collision.
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    bcnm::CRATES
        .iter()
        .filter(|(z, ..)| *z == zone)
        .filter_map(|(_, id, [x, y, z])| {
            let g = collision.ground(Vec2::new(*x, *z), -y + 2.)?;
            Some(Npc {
                id: *id,
                name: "Armoury Crate".into(),
                position: Vec3::new(*x, g.height, *z),
                pages: vec![crate::limbus::text::EMPTY.into()],
            })
        })
        .chain(
            bcnm::ENTRANCES
                .iter()
                .filter(|(z, ..)| *z == zone)
                .filter_map(|(_, id, name, [x, y, z])| {
                    let g = collision.ground(Vec2::new(*x, *z), *y + 2.)?;
                    Some(Npc {
                        id: *id,
                        name: (*name).into(),
                        position: Vec3::new(*x, g.height, *z),
                        pages: vec!["A battlefield lies beyond.".into()],
                    })
                }),
        )
        // The circles inside the arenas.
        .chain(
            crate::arenas::EXITS
                .iter()
                .filter(|(z, ..)| *z == zone)
                .filter_map(|(_, id, name, [x, y, z])| {
                    let g = collision.ground(Vec2::new(*x, *z), *y + 2.)?;
                    Some(Npc {
                        id: *id,
                        name: (*name).into(),
                        position: Vec3::new(*x, g.height, *z),
                        pages: vec!["This leads out of the battlefield.".into()],
                    })
                }),
        )
        .collect()
}

/// Whether `id` is an arena's crate that is not there (no won fight waits
/// for it to be opened).
pub(super) fn crate_hidden(state: &State, id: u32) -> bool {
    bcnm::crate_zone(id).is_some() && !state.orb_battle.is_some_and(|b| b.crate_waits())
}

/// Open the won fight's Armoury Crate: its loot. `true` when `actor` is one.
pub(super) fn open_crate(state: &mut State, actor: u32) -> bool {
    if bcnm::crate_zone(actor).is_none() {
        return false;
    }
    if let Some(mut battle) = state.orb_battle {
        if battle.open_crate() {
            state.orb_battle = Some(battle);
            pay(state, battle.definition());
        }
    }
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
    let (race, job) = who(state);
    for prize in fight.roll_for(seed, race, job) {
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
            Prize::Item(item) => match crate::crafting::bag_item(item) {
                Some(bag) => {
                    let events = state.treasure.deliver(
                        bag,
                        &mut state.inventory,
                        &state.mog_room.bags,
                        now,
                    );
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
    if state.side_run.arena.is_some()
        && state.side_run.arena == state.area.as_ref().map(|a| a.binding().area_ordinal)
    {
        state.side_run.arena = None;
    }
    let Some(mut battle) = state.orb_battle else {
        return;
    };
    if battle.crate_waits() {
        if battle.tick() || state.health.hp == 0 {
            battle.open_crate();
            pay(state, battle.definition());
        }
        state.orb_battle = Some(battle);
        return;
    }
    if !battle.open_fight() {
        return;
    }
    let fell = state.health.hp == 0;
    let late = battle.tick();
    if fell || late || battle.blown() {
        battle.lose();
        log(
            state,
            if fell {
                Event::Fell(battle.fight)
            } else if late {
                Event::TimedOut(battle.fight)
            } else {
                Event::BlewUp(battle.fight)
            },
        );
        if !fell && !late {
            send_away(state, battle.definition().mobs.iter().map(|m| m.id));
        }
        state.orb_battle = Some(battle);
        return;
    }
    let joined = battle.advance(|id| fought(state, id));
    state.orb_battle = Some(battle);
    send_away(state, battle.away().collect::<Vec<_>>());
    if !joined.is_empty() {
        log(state, Event::MoreCome(battle.fight));
        // They come at the character (their place is the fight's own).
        for id in joined {
            if state.quest_spawn_present(id) {
                super::aggro_actions::admit(state, id, 0);
            }
        }
    }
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

/// Shami's answer `option`: an orb of the nine, bought with its seals when enough are held and the orb fits (else nothing changes).
/// `true` when an orb was bought.
pub(super) fn buy_orb(state: &mut State, option: i32) -> bool {
    use crate::inventory::Item;
    let Some((orb, seal, cost)) = crate::seals::orb(option) else {
        return false;
    };
    let now = state.clock.ticks();
    let Ok(item) = Item::decode(u32::from(orb)) else {
        return false;
    };
    if state.inventory.count(seal.item()) < cost {
        state.battle.push(
            now,
            crate::battle::Kind::LimitBreakEvent(match seal {
                crate::seals::Seal::Beastmen => "You do not hold enough Beastmen's Seals.",
                crate::seals::Seal::Kindred => "You do not hold enough Kindred's Seals.",
            }),
        );
        return false;
    }
    let mut bag = state.inventory;
    if !bag.remove(seal.item(), cost) || !bag.add(item, 1) {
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

impl State {
    /// The passage the holder of a battlefield's key item asked for at the
    /// story's gate (`crate::enm::GATES`): its scene and row, for the host.
    pub fn arena_way_in(&self) -> Option<(u64, String)> {
        let zone = self.area.as_ref()?.binding().area_ordinal;
        crate::enm::passage(zone, self.side_run.arena?)
    }
    /// Whether the character stands in a story arena for one of its orb-less
    /// battlefields: the story's way out does not carry it off.
    pub fn arena_keeps(&self) -> bool {
        let Some(zone) = self.area.as_ref().map(|a| a.binding().area_ordinal) else {
            return false;
        };
        crate::enm::GATES
            .iter()
            .any(|g| g.arena == zone && (self.orb_battle.is_some() || self.side.enm.holds(g.pass)))
    }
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
        if battle.open_fight()
            || battle.crate_waits()
            || fighting(state)
            || state.conversation.is_open()
        {
            return;
        }
        if self.dismiss_quest_spawns().is_err() {
            return;
        }
        let state = self.state.as_mut();
        state.orb_battle = None;
        settle_level_cap(state);
        if state.health.hp == 0 {
            return;
        }
        if let Some(position) = state.battlefield_return_pose() {
            let face = state
                .area
                .as_ref()
                .and_then(|area| {
                    area.actor(battle.definition().circle)
                        .map(|a| area.standing(a))
                })
                .unwrap_or(position + Vec3::Z);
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
        let (x0, x1) = (-1200., 1200.);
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
        // At the arena's own start, not among its monsters.
        let own = crate::arenas::start(fight.zone, &fight.spots().collect::<Vec<_>>()).unwrap();
        assert!(h.state.player.position.distance(own) < 4.);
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
        assert!(b.won() && !b.open_fight() && b.crate_waits());
        // The loot waits in the crate, which was not there before.
        let crate_id = 0x0109_0031;
        assert_eq!(h.state.wallet.gil(), gil);
        assert!(h.state.npc_visible(crate_id));
        h.settle_orb_battle();
        assert!(h.state.orb_battle.is_some());
        assert!(open_crate(&mut h.state, crate_id));
        assert_eq!(h.state.wallet.gil(), gil + 1500);
        assert!(!h.state.npc_visible(crate_id));
        // Opened once.
        assert!(open_crate(&mut h.state, crate_id));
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

    /// The first fight of `key`, entered with its orb in a host standing in
    /// its arena.
    fn entered(key: &str) -> Authority {
        let fight = &bcnm::table()[index(key)];
        let mut h = host_in(fight.zone, fight.centre().y);
        assert!(h
            .state
            .inventory
            .add(Item::decode(u32::from(fight.orb)).unwrap(), 1));
        // The rotation of the fights the orb opens reaches it.
        h.state.orb_last = index(key).checked_sub(1).map(|i| i as u8);
        assert!(talk(&mut h.state, fight.circle));
        assert_eq!(usize::from(h.state.orb_battle.unwrap().fight), index(key));
        h.summon_quest_spawns().unwrap();
        h
    }

    /// A KSNM: its orb, bought for Kindred's Seals, opens it without a level
    /// cap; its fall gives the item that calls a land king.
    #[test]
    fn a_kindred_seal_orb_opens_a_fight_that_gives_a_pop_item() {
        for (key, item) in [
            ("hills-are-alive", 3343),
            ("horns-of-war", 3341),
            ("early-bird-catches-the-wyrm", 3339),
        ] {
            let mut h = entered(key);
            let fight = &bcnm::table()[index(key)];
            assert_eq!(fight.orb, 1553);
            assert_eq!(h.state.career.level_cap(), None);
            assert!(defeated(&mut h.state, fight.mobs[0].id));
            assert!(h.state.orb_battle.unwrap().crate_waits());
            let before = h.state.wallet.gil();
            assert!(open_crate(
                &mut h.state,
                bcnm::CRATES.iter().find(|c| c.0 == fight.zone).unwrap().1
            ));
            assert!(h.state.wallet.gil() > before);
            assert!(fight.roll(7).contains(&Prize::Item(item)), "{key}");
        }
    }

    /// Later monsters join unseen as the fight opens and stand as their time
    /// comes; the fight is won when the last has fallen.
    #[test]
    fn every_key_item_fight_can_be_entered_and_won() {
        let fights: Vec<_> = bcnm::table().iter().filter(|f| f.pass.is_some()).collect();
        assert_eq!(fights.len(), 20);
        for fight in fights {
            let key = &fight.key;
            let mut h = host_in(fight.zone, fight.centre().y);
            let pass = fight.pass.unwrap();
            assert!(!talk(&mut h.state, fight.circle), "{key}: no key item");
            assert!(h.state.side.enm.give(pass));
            // The fights of one key item take turns at its entrance.
            h.state.orb_last = index(key).checked_sub(1).map(|i| i as u8);
            assert!(talk(&mut h.state, fight.circle), "{key}");
            let b = h.state.orb_battle.unwrap_or_else(|| panic!("{key}: open"));
            assert_eq!(usize::from(b.fight), index(key));
            assert!(!h.state.side.enm.holds(pass));
            for _ in 0..30 * 60 {
                tick(&mut h.state);
                for m in &fight.mobs {
                    if up(&h.state, m.id) == Some(true) {
                        defeated(&mut h.state, m.id);
                    }
                }
                if h.state.orb_battle.unwrap().won() {
                    break;
                }
            }
            let b = h.state.orb_battle.unwrap();
            assert!(b.won(), "{key}");
            let crate_id = bcnm::CRATES.iter().find(|c| c.0 == fight.zone).unwrap().1;
            // The flat test floor does not reach every sloping arena's crate:
            // the loot is then given at once.
            let placed = h.state.npcs.iter().any(|n| n.id == crate_id);
            assert_eq!(b.crate_waits(), placed, "{key}");
            if placed {
                assert!(h.state.npc_visible(crate_id), "{key}");
                assert!(open_crate(&mut h.state, crate_id));
            } else {
                assert_eq!(fight.zone, 8, "{key}");
            }
            h.settle_orb_battle();
            assert!(h.state.orb_battle.is_none(), "{key}");
        }
    }

    #[test]
    fn a_storys_gate_leads_the_holder_of_its_pass_into_the_arena() {
        for gate in crate::enm::GATES {
            let mut h = host_in(gate.zone, 0.);
            assert!(!talk(&mut h.state, gate.id));
            assert!(h.state.side.enm.give(gate.pass));
            assert!(h.state.arena_way_in().is_none());
            assert!(talk(&mut h.state, gate.id), "{gate:?}");
            assert_eq!(
                h.state.arena_way_in(),
                crate::enm::passage(gate.zone, gate.arena)
            );
            assert!(!h.state.arena_keeps());
            // Inside, its entrance stands and the story's way out waits.
            let (_, id, _, [_, y, _]) =
                *bcnm::ENTRANCES.iter().find(|e| e.0 == gate.arena).unwrap();
            let mut inside = host_in(gate.arena, y);
            inside.state.side = h.state.side.clone();
            inside.state.side_run.arena = Some(gate.arena);
            tick(&mut inside.state);
            assert!(inside.state.side_run.arena.is_none());
            assert!(inside.state.npcs.iter().any(|n| n.id == id));
            assert!(inside.state.arena_keeps());
            assert!(inside.state.side.enm.spend(gate.pass));
            assert!(!inside.state.arena_keeps());
        }
    }

    #[test]
    fn the_spiders_sons_come_as_it_falls() {
        let mut h = entered("come-into-my-parlor");
        let mobs = &bcnm::table()[index("come-into-my-parlor")].mobs;
        for m in mobs {
            assert!(h.state.quest_spawn_present(m.id), "{:#010x}", m.id);
        }
        assert_eq!(up(&h.state, mobs[0].id), Some(true));
        assert!(!h.state.npc_visible(mobs[1].id));
        assert!(!defeated(&mut h.state, mobs[1].id));
        assert!(defeated(&mut h.state, mobs[0].id));
        tick(&mut h.state);
        assert!(h.state.orb_battle.unwrap().open_fight());
        for m in &mobs[1..] {
            assert_eq!(up(&h.state, m.id), Some(true));
            assert!(h.state.npc_visible(m.id));
        }
        // One son more than half down does not end it; the last does.
        for m in &mobs[1..] {
            assert!(h.state.orb_battle.unwrap().open_fight());
            assert!(defeated(&mut h.state, m.id));
        }
        assert!(h.state.orb_battle.unwrap().won());
    }

    /// Of the four kings one is fought: the others leave and both queens
    /// come.
    #[test]
    fn a_king_chosen_sends_the_others_away() {
        let mut h = entered("royale-ramble");
        let mobs = &bcnm::table()[index("royale-ramble")].mobs;
        assert!(mobs[..4].iter().all(|m| up(&h.state, m.id) == Some(true)));
        assert!(mobs[4..].iter().all(|m| up(&h.state, m.id) == Some(false)));
        assert!(defeated(&mut h.state, mobs[2].id));
        tick(&mut h.state);
        for i in [0, 1, 3] {
            assert_eq!(up(&h.state, mobs[i].id), Some(false));
            assert!(!defeated(&mut h.state, mobs[i].id));
        }
        for m in &mobs[4..] {
            assert_eq!(up(&h.state, m.id), Some(true));
            assert!(defeated(&mut h.state, m.id));
        }
        assert!(h.state.orb_battle.unwrap().won());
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
        // A KSNM's orb costs Kindred's Seals.
        assert!(!buy_orb(&mut h.state, 9));
        assert!(h.state.inventory.add(Item::KindredSeal, 99));
        assert!(buy_orb(&mut h.state, 9));
        assert_eq!(h.state.inventory.count(Item::ThemisOrb), 1);
        assert_eq!(h.state.inventory.count(Item::KindredSeal), 0);
        // A cancelled menu (0) buys nothing either.
        assert!(!buy_orb(&mut h.state, 0));
    }

    #[test]
    fn the_level_is_held_while_the_fight_is_open_and_no_record_knows_it() {
        let mut h = host();
        let i = index(CRABS);
        let cap = bcnm::table()[i].level_cap;
        let rules = crate::job_content::rules_for(h.state.career).unwrap();
        h.state.career.award(u32::MAX / 2, rules).unwrap();
        let level = |h: &Authority| {
            h.state
                .career
                .progress(crate::jobs::Job::Warrior, rules)
                .unwrap()
                .level
        };
        let own = level(&h);
        assert!(own > cap);
        let mut held = h.state.career;
        held.set_level_cap(cap);
        let weapon = crate::equipment::all_weapons()
            .map(|w| w.item)
            .find(|w| {
                crate::equipment::allowed(h.state.career, *w)
                    && !crate::equipment::allowed(held, *w)
            })
            .expect("a weapon above the cap");
        assert!(h.state.inventory.add(weapon, 1));
        assert!(h.state.inventory.equip(Some(weapon), h.state.career));
        h.state.health.hp = h.state.resource_caps().hp;
        let full = h.state.health.hp;
        assert!(h.state.inventory.add(Item::CloudyOrb, 1));
        assert!(talk(&mut h.state, bcnm::table()[i].circle));
        assert_eq!(level(&h), cap);
        assert_eq!(h.state.inventory.weapon, None);
        assert!(h.state.health.hp < full);
        assert_eq!(h.state.health.hp, h.state.resource_caps().hp);
        // A record made now holds the level and the weapon as they are.
        let record = h.checkpoint();
        assert_eq!(record.career.level_cap(), None);
        assert_eq!(record.inventory.weapon, Some(weapon));
        // Lost: the cap is lifted and the weapon is back in hand.
        let mut b = h.state.orb_battle.unwrap();
        b.lose();
        h.state.orb_battle = Some(b);
        h.settle_orb_battle();
        assert_eq!(level(&h), own);
        assert_eq!(h.state.inventory.weapon, Some(weapon));
        assert!(h.state.capped_gear.is_empty());
    }

    #[test]
    fn their_monsters_know_special_moves() {
        let mut without = Vec::new();
        for m in bcnm::table().iter().flat_map(|f| &f.mobs) {
            if crate::monster_skills::table()
                .family_of_variant(&m.name)
                .is_none()
                && !without.contains(&m.name)
            {
                without.push(m.name.clone());
            }
        }
        // The leech's only move is one the engine does not have.
        assert_eq!(without, ["Phoedme"]);
    }

    fn shami_talk(h: &mut Authority, actor: u32) -> bool {
        shami(&mut h.state, actor)
    }
}
