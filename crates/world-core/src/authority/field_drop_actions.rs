//! re817: field drops, crystals, the treasure pool and Signet in the
//! authority (`crate::field_drops`), and the Waypoints' crystal trade.
use super::*;
use crate::field_drops as fd;

fn log(state: &mut State, events: Vec<fd::Event>) {
    for e in events {
        state
            .battle
            .push(state.clock.ticks(), crate::battle::Kind::FieldDrop(e));
    }
}

/// Whether Signet holds now (`conquest::Record`: its ticks left).
pub(super) fn signet(state: &State) -> bool {
    state.conquest.signet()
}

/// The character's nation (0 San d'Oria, 1 Bastok, 2 Windurst) and its
/// mission rank.
pub(super) fn nation_rank(state: &State) -> (u8, u8) {
    use crate::other_nations::Nation;
    let other = |n: Nation| (state.other_nations.progress(n).rank() + 1).min(10);
    match state.career.campaign() {
        Some(crate::campaign::Campaign::Bastok) => (1, other(Nation::Bastok)),
        Some(crate::campaign::Campaign::Windurst) => (2, other(Nation::Windurst)),
        _ => (0, state.nation_mission.rank().clamp(1, 10)),
    }
}

/// Bestow the nation's Signet; returns its page.
fn bestow(state: &mut State) -> String {
    let (_, rank) = nation_rank(state);
    let ticks = fd::signet_ticks(rank);
    state.conquest.bestow(ticks);
    let hours = (ticks / (3600 * 60)) as u8;
    log(state, vec![fd::Event::Signet(hours)]);
    fd::text::SIGNET.into()
}

/// The option of the guards' conquest event that takes Signet ("Would you
/// cast Signet on me?", LandSandBoat's `overseerOnEventFinish` option 1;
/// checked on the owned events with `event_run`).
pub const SIGNET_OPTION: i32 = 1;
/// Its "set my home point" option (4).
pub const HOME_POINT_OPTION: i32 = 4;

/// A gate or embassy guard of the character's own nation bestows Signet:
/// its owned conquest event plays (`conquest::event_params`: Signet, the
/// nation's stock and questions, run to their ends in `event_run`)
/// and Signet is bestowed at once; another answer than Signet withdraws it
/// (`event_answer::Otherwise::Signet`). `true` when one answered (its
/// resident talk then stays silent).
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    if state.career.campaign().is_none() {
        return false;
    }
    let Some(guard) = fd::guard(actor) else {
        return false;
    };
    let (nation, rank) = nation_rank(state);
    let params =
        crate::conquest::event_params(guard.nation, nation, rank, state.conquest.points(nation));
    if ![nation, crate::conquest::EVERY_NATION].contains(&guard.nation) {
        // Another nation's guard sends the character to its own.
        super::quest_log_actions::play_with(state, guard.zone, actor, guard.event, params);
        return true;
    }
    // An experience band traded to the guard is recharged.
    if super::conquest_actions::recharge(state) {
        return true;
    }
    // Crystals traded to the guard are a donation, not a call for Signet.
    if super::rank_point_actions::trade(state) {
        let bar = state.rank_line().unwrap_or_default();
        if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
            npc.pages = vec![bar];
        }
        return true;
    }
    let before = state.conquest;
    let page = bestow(state);
    let bar = state.rank_line();
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
        npc.pages = vec![page, crate::conquest::text::OVERSEER.into()];
        npc.pages.extend(bar);
    }
    super::quest_log_actions::play_with(state, guard.zone, actor, guard.event, params);
    state.event_answer = Some(crate::event_answer::Pending {
        zone: guard.zone,
        event: guard.event,
        serial: state.resident_talk.map_or(0, |c| c.serial),
        actor,
        keeps: crate::event_answer::Keeps::Is(SIGNET_OPTION),
        otherwise: crate::event_answer::Otherwise::Signet { before },
    });
    true
}

/// The guard's event ended with `option` instead of Signet: the Signet
/// held before it comes back (the points are untouched).
pub(super) fn decline(state: &mut State, before: crate::conquest::Record, option: i32) {
    state.conquest.restore_signet(before);
    if crate::conquest::STOCK_OPTIONS.contains(&option) {
        return super::conquest_actions::chosen(state, option);
    }
    let event = if option == HOME_POINT_OPTION {
        crate::conquest::Event::HomePoint
    } else {
        crate::conquest::Event::Declined
    };
    state
        .battle
        .push(state.clock.ticks(), crate::battle::Kind::Conquest(event));
}

/// An outpost's Conquest Overseer of the character's nation bestows Signet
/// as it registers the outpost (ENGINE POLICY: every region allied): its
/// owned conquest event plays, as a gate guard's does, and another answer
/// withdraws the Signet. The engine's menu of its stock and services is open
/// again when the event ends ([`outpost_menu`]).
pub(super) fn overseer(state: &mut State, site: &crate::warp_network::Site) {
    let crate::warp_network::Role::Overseer(_, nation) = site.role else {
        return;
    };
    if nation != crate::warp_network::Nation::of(state.career.campaign()) {
        return;
    }
    if super::conquest_actions::recharge(state) {
        return;
    }
    let before = state.conquest;
    let page = bestow(state);
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == site.id) {
        npc.pages.push(page);
    }
    let (nation, rank) = nation_rank(state);
    let event = crate::conquest::outpost_event(nation);
    let params = crate::conquest::outpost_params(nation, rank, state.conquest.points(nation));
    super::quest_log_actions::play_with(state, site.at.zone, site.id, event, params);
    state.event_answer = Some(crate::event_answer::Pending {
        zone: site.at.zone,
        event,
        serial: state.resident_talk.map_or(0, |c| c.serial),
        actor: site.id,
        keeps: crate::event_answer::Keeps::Is(SIGNET_OPTION),
        otherwise: crate::event_answer::Otherwise::Signet { before },
    });
}

/// `actor`'s Signet event ended: an outpost overseer's menu opens again.
pub(super) fn outpost_menu(state: &mut State, actor: u32) {
    let site = state
        .area
        .as_ref()
        .and_then(|a| crate::warp_network::site_for(a.binding().area_ordinal, actor));
    if site.is_some_and(|s| matches!(s.role, crate::warp_network::Role::Overseer(..))) {
        let talkable = state.talkable();
        let at = state.player.position;
        state
            .conversation
            .open_talk(&state.collision, at, &talkable, Some(actor));
    }
}

/// A won fight's conquest points (`crate::conquest`): under Signet, a share
/// of the experience it gave (`exp`, the kill's experience through the
/// Settings rate) in a conquest region from Ronfaure to Jeuno.
fn conquest_points(state: &mut State, exp: u32) {
    if exp == 0 || !signet(state) {
        return;
    }
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return;
    };
    let (nation, _) = nation_rank(state);
    let earned = crate::conquest::points(state.session_rules.experience(exp), nation, zone);
    let points = state.conquest.credit(nation, earned);
    if points > 0 {
        let total = state.conquest.points(nation);
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::Conquest(crate::conquest::Event::Earned { points, total }),
        );
    }
}

/// A won fight's drops, crystal and conquest points (`exp`: the kill's
/// experience; above zero passes the crystal's "not too weak" test).
pub(super) fn defeat(state: &mut State, exp: u32, id: u32) {
    if state.career.campaign().is_none() {
        return;
    }
    let gives_exp = exp > 0;
    conquest_points(state, exp);
    // The first Jailer of Prudence to fall pays nothing (`crate::sea`).
    if super::sea_actions::withholds(state, id) {
        return;
    }
    // An area plan's own camp monster drops what its kind does.
    let kind = || fd::source(super::field_kin(state, id)?.id);
    let Some(source) = fd::source(id).or_else(kind) else {
        return;
    };
    // And the plan's own drop for it, paid already, is not paid twice.
    let paid = state
        .area_loot_def
        .as_ref()
        .filter(|_| state.area_loot.enabled())
        .and_then(|d| d.offer(id))
        .map(|d| d.material.item());
    let seed = state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(state.progression.wins).rotate_left(23)
        ^ u64::from(id);
    let rolls = fd::rolls(source.zone, &source.template);
    // A bag item to the bag (or the treasure pool); a crafting item the bag
    // does not hold to the satchel; the rest the engine does not carry.
    let mut items = Vec::new();
    let mut satchel = Vec::new();
    let mut creel = Vec::new();
    let mut left_out = 0u8;
    // ENGINE: Treasure Hunter, the trait's and the worn gear's, makes each
    // drop more frequent by its percent.
    let rules = state.session_rules.hunting(state.gear_hunter());
    for drop in fd::chosen(rolls, rules, seed) {
        if let Ok(item) = crate::inventory::Item::decode(u32::from(drop)) {
            if Some(item) != paid {
                items.push(item);
            }
        } else if crate::fishing::creel_item(drop) {
            // A bait of the fishing creel.
            creel.push(drop);
        } else if crate::crafting::item(drop).is_some() && !state.quest_log.wants(drop) {
            satchel.push(drop);
        } else if !state.quest_log.wants(drop) {
            left_out = left_out.saturating_add(1);
        }
    }
    if fd::influence(source.zone) == fd::Influence::Signet && signet(state) && gives_exp {
        let crystal = fd::crystal(source.element, state.session_rules, seed);
        items.extend(crystal);
        // The Grounds' prowess (`side_systems::valor`) brings a second.
        let more = crate::treasure::mix(seed ^ 0x4352_5953) % 100;
        if more < state.side_run.valor.crystals() {
            items.extend(crystal);
        }
    }
    // An accepted quest's own items go to the quest pouch.
    super::quest_log_actions::drops(state, rolls, seed);
    let now = state.clock.ticks();
    for item in items {
        let events = state
            .treasure
            .deliver(item, &mut state.inventory, &state.mog_room.bags, now);
        log(state, events);
    }
    for drop in satchel {
        if state.craft_give(drop, 1) {
            state
                .battle
                .push(now, crate::battle::Kind::TreasureFound(drop));
        }
    }
    for drop in creel {
        if state.fish_give(drop, 1) {
            state
                .battle
                .push(now, crate::battle::Kind::TreasureFound(drop));
        }
    }
    // A Sky notorious monster's loot the engine does not carry (its gear)
    // is counted (`crate::sky`).
    if left_out > 0 && crate::sky::CALLED.contains(&id) {
        super::sky_actions::log(state, crate::sky::Log::LeftOut(left_out));
    }
    // And a Sea notorious monster's (`crate::sea`).
    if left_out > 0 && crate::sea::CALLED.contains(&id) {
        super::sea_actions::log(state, crate::sea::Log::LeftOut(left_out));
    }
    // And a field ??? monster's or a Voidwalker's (`crate::field_pops`).
    if left_out > 0
        && crate::quest_spawns::spawn(id).is_some_and(|s| {
            matches!(
                s.caller,
                crate::quest_spawns::Caller::Field | crate::quest_spawns::Caller::Voidwalker
            )
        })
    {
        super::field_pop_actions::log(state, crate::field_pops::Log::LeftOut(left_out));
    }
    // And an Abyssea notorious monster's (`crate::abyssea_nms`).
    if left_out > 0 && crate::abyssea_nms::called(id) {
        super::abyssea_nm_actions::log(state, crate::abyssea_nms::Log::LeftOut(left_out));
    }
}

/// A scripted drop (outside the drop lists) to the bag or the treasure
/// pool, as a field drop goes (campaign play only, as the field drops).
pub(super) fn pay(state: &mut State, item: crate::inventory::Item) {
    if state.career.campaign().is_none() {
        return;
    }
    let now = state.clock.ticks();
    let events = state
        .treasure
        .deliver(item, &mut state.inventory, &state.mog_room.bags, now);
    log(state, events);
}

/// Claim pooled items the bag has room for; lose those that waited too
/// long.
pub(super) fn tick(state: &mut State) {
    if state.treasure.held.is_empty() {
        return;
    }
    let now = state.clock.ticks();
    let events = state
        .treasure
        .tick(&mut state.inventory, &state.mog_room.bags, now);
    log(state, events);
}

/// LandSandBoat's kinetic units for one crystal or cluster
/// (`crystalTradeValues`).
pub fn kinetic_value(item: crate::inventory::Item) -> Option<u16> {
    use crate::inventory::Item;
    Some(match item {
        Item::EarthCrystal | Item::FireCrystal | Item::WaterCrystal | Item::WindCrystal => 15,
        Item::IceCrystal | Item::LightningCrystal => 30,
        Item::DarkCrystal | Item::LightCrystal => 80,
        Item::EarthCluster | Item::FireCluster | Item::WaterCluster | Item::WindCluster => 200,
        Item::IceCluster | Item::LightningCluster => 400,
        Item::DarkCluster | Item::LightCluster => 1000,
        _ => return None,
    })
}

/// The kinetic units every crystal and cluster carried would charge.
pub(super) fn carried_units(state: &State) -> u32 {
    crate::inventory::CRYSTALS
        .iter()
        .chain(crate::inventory::CLUSTERS.iter())
        .map(|i| u32::from(state.inventory.count(*i)) * u32::from(kinetic_value(*i).unwrap_or(0)))
        .sum()
}

/// Trade every crystal and cluster carried to a Waypoint (LandSandBoat's
/// `waypoint.onTrade`): the units charge the stock up to its terminal
/// volume, the surplus is lost to the aether. Returns the page it shows.
pub(super) fn trade_crystals(state: &mut State) -> Option<String> {
    let before = state.soa.kinetic();
    if before >= crate::soa::KINETIC_CAP {
        return Some(crate::soa::text::KINETIC_LIMIT.into());
    }
    let units = carried_units(state);
    if units == 0 {
        return None;
    }
    for item in crate::inventory::CRYSTALS
        .iter()
        .chain(crate::inventory::CLUSTERS.iter())
    {
        let n = state.inventory.count(*item);
        if n > 0 && !state.inventory.remove(*item, n) {
            return None;
        }
    }
    let total = u32::from(before) + units;
    let charged = state
        .soa
        .charge_kinetic(units.min(u32::from(u16::MAX)) as u16);
    let page = if total > u32::from(crate::soa::KINETIC_CAP) {
        format!(
            "{} {}",
            crate::soa::text::KINETIC_TERMINAL,
            crate::soa::text::KINETIC_SURPLUS.replace(
                "{n}",
                &(total - u32::from(crate::soa::KINETIC_CAP)).to_string()
            )
        )
    } else {
        crate::soa::text::KINETIC_CHARGED
            .replace("{n}", &charged.to_string())
            .replace("{s}", if charged == 1 { "" } else { "s" })
            .replace("{total}", &state.soa.kinetic().to_string())
    };
    Some(page)
}
