//! Limbus in the authority (`crate::limbus`, `crate::limbus_sectors`): the
//! cards Al'Taieu's Aw'euvhi give as they fall, Sagheera's Cosmo-Cleanse and
//! the sectors.
//!
//! Sagheera is a menu site (`warp_network::Role::LimbusVendor`): speaking to
//! her sets her page, and her menu's one row buys the Cosmo-Cleanse. The
//! cards and the Cosmo-Cleanse are key items of the quest ledger.
//!
//! A sector's entry vortex or module is a menu site too
//! (`warp_network::Role::LimbusEntry`): its rows enter its sectors, each
//! while the Cosmo-Cleanse, one of the sector's cards and its chips are
//! held; they are spent, the run opens (`State::limbus_run`, session state)
//! and the character is carried to the first floor. The run's monsters join
//! the population as quest monsters once nothing fights
//! (`Authority::settle_limbus`), a late group's once a fall calls it; their
//! falls open the gates and show the crates (at their place, their drawn
//! spot or the falling monster's); the gates' boxes carry the character up
//! a floor; the crates (undrawn session objects, examined) extend the time,
//! restore HP and MP or pay their loot; the clock, the character's fall or
//! the loot crate end the run, and the character is put out at the
//! sector's exit. A mimic stands disguised as an Armoury Crate (a session
//! object at its place) until examined: then it leaves for its crate, or
//! wakes and joins the population as a monster.
//!
//! A reserve group's monsters join the population unseen with the others
//! (dormant: `limbus_sectors::Run::joins`); a fight rule stands them while
//! their caller fights the character, and again after they fall, and sets
//! them on the character (`aggro_actions::admit`), as a turn timer sets a
//! boss on the character. A crate's roused monster is set on the character
//! as it joins. A guarded monster cannot be targeted until its guard falls.
use super::*;
use crate::limbus as lb;
use crate::limbus_sectors as ls;
use crate::warp_network as wn;

fn zone_of(state: &State) -> Option<u16> {
    state.area.as_ref().map(|a| a.binding().area_ordinal)
}

fn log(state: &mut State, line: lb::Log) {
    state
        .battle
        .push(state.clock.ticks(), crate::battle::Kind::Limbus(line));
}

fn log_sector(state: &mut State, event: ls::Event) {
    log(state, lb::Log::Sector(event));
}

/// A defeated monster: an Aw'euvhi of Al'Taieu gives its card when it is
/// not held (campaign play only, as the field drops).
pub(super) fn defeated(state: &mut State, id: u32) {
    if state.career.campaign().is_none() {
        return;
    }
    let Some(key) = zone_of(state).and_then(|zone| lb::card(zone, id)) else {
        return;
    };
    if state.quest_log.give_key(key) {
        log(state, lb::Log::Obtained(key));
    }
}

/// `at` (engine frame) set on the floor under it (within 2.5 m), else on
/// the nearest floor within 4 m (`limbus_sectors::nudges`).
fn floor_at(collision: &CollisionWorld, at: Vec3) -> Option<Vec3> {
    ls::nudges().find_map(|d| {
        let xz = Vec2::new(at.x + d.x, at.z + d.y);
        let g = collision.ground(xz, at.y + 2.)?;
        ((g.height - at.y).abs() <= 2.5).then(|| Vec3::new(xz.x, g.height, xz.y))
    })
}

/// Where sector monster `id` stands as it is called: its place in the open
/// run (its row's, its drawn post or where its adder fell), on floor
/// (`floor_at`).
pub(super) fn spot(state: &State, id: u32) -> Option<Vec3> {
    let (sector, m) = ls::mob(id)?;
    let at = state
        .limbus_run
        .filter(|r| usize::from(r.sector) == sector)
        .and_then(|r| r.place_of(id))
        .unwrap_or(ls::sectors()[sector].mobs[m].at);
    floor_at(&state.collision, ls::engine(at))
}

/// The crates and mimics' disguises of `zone` where their place has floor
/// on this collision: undrawn session objects
/// (`crate::limbus_sectors::markers`, `crate::limbus_sectors::mimics`).
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    ls::markers(zone)
        .map(|c| (c.id, c.at))
        .chain(ls::mimics(zone).map(|m| (m.id, m.at)))
        .filter_map(|(id, at)| {
            Some(Npc {
                id,
                name: "Armoury Crate".into(),
                position: floor_at(collision, ls::engine(at))?,
                pages: vec![lb::text::SEALED.into()],
            })
        })
        .collect()
}

/// A mimic's disguise stands at `at` (engine frame), on the floor under it
/// when there is one.
fn place_disguise(state: &mut State, id: u32, at: Vec3) {
    let at = floor_at(&state.collision, at).unwrap_or(at);
    match state.npcs.iter_mut().find(|n| n.id == id) {
        Some(npc) => npc.position = at,
        None => state.npcs.push(Npc {
            id,
            name: "Armoury Crate".into(),
            position: at,
            pages: vec![lb::text::SEALED.into()],
        }),
    }
}

/// The Vana'diel weekday (0 Firesday .. 7 Darksday), as the helm's.
fn weekday(state: &State) -> u8 {
    (state.clock.ticks() / (crate::clock::TICKS_PER_MINUTE * 1440) % 8) as u8
}

/// Crate `id` stands at `at` (engine frame) as it shows, on the floor
/// under it when there is one.
fn place_crate(state: &mut State, id: u32, at: Vec3) {
    let at = floor_at(&state.collision, at).unwrap_or(at);
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == id) {
        npc.position = at;
    }
}

/// Whether Limbus monster `id` stands: one of the open run's, not fallen.
pub(super) fn up(state: &State, id: u32) -> bool {
    state.limbus_run.is_some_and(|r| r.up(id))
}

/// Limbus monster `id` is gone from the open run without its rules (a pet
/// whose master fell, `crate::monster_pets`). `true` when it stood.
pub(super) fn dismiss(state: &mut State, id: u32) -> bool {
    let Some(mut run) = state.limbus_run else {
        return false;
    };
    let gone = run.dismiss(id);
    state.limbus_run = Some(run);
    gone
}

/// Whether Limbus monster `id` joins the population unseen: a reserve
/// member of the open run not standing.
pub(super) fn reserve(state: &State, id: u32) -> bool {
    state.limbus_run.is_some_and(|r| r.joins(id) && !r.up(id))
}

/// Whether monster `id` may be targeted: a sector's guarded monster only
/// once its guard group has fallen enough (any other may).
pub(super) fn targetable(state: &State, id: u32) -> bool {
    state.limbus_run.is_none_or(|r| r.targetable(id))
}

/// Monster `id`'s HP percent while it fights the character (its round
/// active), else `None`.
fn fighting_hp(state: &State, id: u32) -> Option<u8> {
    let r = state.round_for_actor(id).filter(|r| r.active())?;
    let max = u32::from(r.max_hp()).max(1);
    Some((u32::from(r.enemy_hp) * 100).div_ceil(max).min(100) as u8)
}

/// Whether a reserve member's body may stand now: in the population, in
/// no round, its respawn wait over and its pose ready.
fn body_ready(state: &State, id: u32) -> bool {
    state.quest_spawn_present(id)
        && state.round_for_actor(id).is_none()
        && state.area_combat.available(id)
        && state
            .area_motion
            .pose(id)
            .is_none_or(|p| p.phase == crate::area_motion::Phase::Ready)
}

/// Set monster `id` on the character when it stands and is not fighting
/// yet (staged: nothing changes when a rule refuses it).
fn set_on(state: &mut State, id: u32) {
    if state.health.hp > 0
        && state.quest_spawn_present(id)
        && !state.round_for_actor(id).is_some_and(|r| r.active())
    {
        super::aggro_actions::admit(state, id, 0);
    }
}

/// A supported spot near `at` (engine frame): `at` itself, else rings of
/// 2 to 8 m round it (ENGINE-AUTHORED, as a battlefield's placement).
fn stand(state: &State, at: Vec3) -> Option<Vec3> {
    let g = state.collision.ground(Vec2::new(at.x, at.z), at.y + 2.)?;
    let at = Vec3::new(at.x, g.height, at.z);
    state.supported_battlefield_pose(at).or_else(|| {
        [2f32, 4., 6., 8.].into_iter().find_map(|r| {
            (0..16).find_map(|b| {
                let a = b as f32 * std::f32::consts::TAU / 16.;
                state.supported_battlefield_pose(at + Vec3::new(a.cos(), 0., a.sin()) * r)
            })
        })
    })
}

/// Where floor `floor` of `sector` puts the character, and what it faces
/// (the floor's gate, or on the last floor its loot crate).
fn floor_pose(state: &State, sector: &ls::Sector, floor: u8) -> Option<(Vec3, Vec3)> {
    let at = stand(state, sector.arrival(floor)?)?;
    let face = sector.gate(floor).map(|(_, g)| g).or_else(|| {
        sector
            .crates
            .iter()
            .find(|c| c.kind == ls::CrateKind::Loot)
            .map(|c| ls::engine(c.at))
    })?;
    Some((at, face))
}

/// Why sector `index` cannot be entered at entry `entry` now.
fn entry_reason(state: &State, entry: u8, index: usize) -> Option<String> {
    let e = ls::entries().get(usize::from(entry))?;
    let Some(s) = ls::sector(index).filter(|s| s.zone == e.zone && s.entry == e.id) else {
        return Some("This site does not offer that".into());
    };
    if !state.quest_log.has_key(lb::COSMO_CLEANSE) {
        return Some("Requires the Cosmo-Cleanse".into());
    }
    if !s.cards.iter().any(|c| state.quest_log.has_key(*c)) {
        return Some(format!("Requires the {}", s.card_label()));
    }
    for chip in &s.chips {
        let item = crate::inventory::Item::decode(u32::from(*chip)).ok()?;
        if state.inventory.count(item) == 0 {
            return Some(format!("Requires a {}", item.label()));
        }
    }
    if state.limbus_run.is_some() || super::bcnm_actions::busy(state) {
        return Some("You cannot enter now".into());
    }
    None
}

impl State {
    fn cosmo_cleanse_mauve(&self) -> bool {
        self.quest_log.has_key(lb::RHAPSODY_IN_MAUVE)
    }

    /// Sagheera's menu: the Cosmo-Cleanse, once Chains of Promathia has
    /// reached Garden of Antiquity. An entry vortex's: its sectors.
    pub fn limbus_menu(&self, site: &wn::Site) -> Option<wn::Menu> {
        if let wn::Role::LimbusEntry(entry) = site.role {
            let e = ls::entries().get(usize::from(entry))?;
            let entries: Vec<wn::Entry> = ls::at_entry(e.zone, e.id)
                .map(|i| {
                    let s = &ls::sectors()[i];
                    let choice = wn::Choice::Limbus(ls::ENTER + i as u8);
                    let chips: String = s
                        .chips
                        .iter()
                        .filter_map(|c| crate::inventory::Item::decode(u32::from(*c)).ok())
                        .map(|c| format!(", {}", c.label()))
                        .collect();
                    wn::Entry {
                        choice,
                        label: format!(
                            "{} | {}{chips} | {} minutes (Earth time)",
                            s.name,
                            s.card_label(),
                            s.minutes
                        ),
                        fee: 0,
                        blocker: self.limbus_blocker(site, choice),
                    }
                })
                .collect();
            return Some(wn::Menu {
                site: site.id,
                title: format!("{} | {}", wn::zone_label(site.at.zone), site.name),
                lines: vec![lb::text::entry(&e.name).into()],
                entries,
            });
        }
        if site.role != wn::Role::LimbusVendor
            || self.cop.completed() < crate::mission_line::GARDEN_OF_ANTIQUITY
        {
            return None;
        }
        let price = lb::cosmo_cleanse_price(self.cosmo_cleanse_mauve());
        let choice = wn::Choice::Limbus(lb::BUY_COSMO_CLEANSE);
        Some(wn::Menu {
            site: site.id,
            title: format!("{} | {}", wn::zone_label(site.at.zone), site.name),
            lines: vec![
                lb::text::SAGHEERA.into(),
                format!("{} gil on hand", self.wallet.gil()),
            ],
            entries: vec![wn::Entry {
                choice,
                label: format!("Cosmo-Cleanse | {price} gil"),
                fee: price,
                blocker: self.limbus_blocker(site, choice),
            }],
        })
    }

    /// Why a Limbus row cannot be taken now.
    pub fn limbus_blocker(&self, site: &wn::Site, choice: wn::Choice) -> Option<String> {
        if let Some(reason) = self.warp_lifecycle_blocker() {
            return Some(reason.into());
        }
        match (site.role, choice) {
            (wn::Role::LimbusVendor, wn::Choice::Limbus(lb::BUY_COSMO_CLEANSE)) => {
                lb::cosmo_cleanse_blocker(
                    self.cop.completed(),
                    self.quest_log.has_key(lb::COSMO_CLEANSE),
                    self.wallet.gil(),
                    self.cosmo_cleanse_mauve(),
                )
            }
            (wn::Role::LimbusEntry(entry), wn::Choice::Limbus(action)) if action >= ls::ENTER => {
                entry_reason(self, entry, usize::from(action - ls::ENTER))
            }
            _ => Some("This site does not offer that".into()),
        }
    }
}

/// Speaking to Sagheera, or examining an entry vortex: its page. `true` when
/// `actor` is one of them.
pub(super) fn examine(state: &mut State, actor: u32) -> bool {
    let Some(zone) = zone_of(state) else {
        return false;
    };
    let Some(site) = wn::site_for(zone, actor) else {
        return false;
    };
    let page = match site.role {
        wn::Role::LimbusVendor
            if state.cop.completed() < crate::mission_line::GARDEN_OF_ANTIQUITY =>
        {
            lb::text::NOT_YET
        }
        wn::Role::LimbusVendor => lb::text::SAGHEERA,
        wn::Role::LimbusEntry(_) => lb::text::entry(site.name),
        _ => return false,
    };
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == site.id) {
        npc.pages = vec![page.into()];
    }
    true
}

/// Enter sector `index`: spend the Cosmo-Cleanse, its card (the first of its
/// cards held) and its chips, open the run, set its crates at their own
/// places and carry the character to its first floor. `false` (nothing
/// spent) when the first floor has no standable spot.
fn enter(state: &mut State, index: usize) -> bool {
    let Some(sector) = ls::sector(index) else {
        return false;
    };
    let Some((pose, face)) = floor_pose(state, sector, 1) else {
        log_sector(state, ls::Event::NoFloor);
        return false;
    };
    let seed = state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(state.progression.wins).rotate_left(31)
        ^ u64::from(sector.entry);
    // The character's race (Hume when the engine draws none other).
    let race = state
        .party_battle
        .race_attributes
        .race()
        .unwrap_or(crate::attributes::Race::Hume);
    let Some(run) = ls::Run::open_as(index, seed, race) else {
        return false;
    };
    if !state.quest_log.spend_key(lb::COSMO_CLEANSE) {
        return false;
    }
    let Some(card) = sector
        .cards
        .iter()
        .copied()
        .find(|c| state.quest_log.has_key(*c))
    else {
        state.quest_log.give_key(lb::COSMO_CLEANSE);
        return false;
    };
    let chips: Vec<crate::inventory::Item> = sector
        .chips
        .iter()
        .filter_map(|c| crate::inventory::Item::decode(u32::from(*c)).ok())
        .collect();
    if chips.iter().any(|c| state.inventory.count(*c) == 0) || !state.quest_log.spend_key(card) {
        state.quest_log.give_key(lb::COSMO_CLEANSE);
        return false;
    }
    for chip in chips {
        state.inventory.remove(chip, 1);
    }
    for c in &sector.crates {
        place_crate(state, c.id, ls::engine(c.at));
    }
    // The mimics stand disguised again (a woken one left with the last
    // run's monsters, a swapped one with its crate).
    for m in sector.mobs.iter().filter(|m| m.mimic) {
        if !state.quest_spawn_present(m.id) {
            place_disguise(state, m.id, ls::engine(m.at));
        }
    }
    state.limbus_run = Some(run);
    state.move_battlefield_player(pose, face);
    log_sector(state, ls::Event::Entered(index as u8, card));
    true
}

/// Take a Limbus row. `Ok(false)` when it cannot be taken now.
pub(super) fn choose(
    state: &mut State,
    site: &wn::Site,
    choice: wn::Choice,
) -> Result<bool, String> {
    if state.limbus_blocker(site, choice).is_some() {
        return Ok(false);
    }
    match (site.role, choice) {
        (wn::Role::LimbusVendor, wn::Choice::Limbus(lb::BUY_COSMO_CLEANSE)) => {
            let price = lb::cosmo_cleanse_price(state.cosmo_cleanse_mauve());
            if !state.wallet.debit(price) {
                return Ok(false);
            }
            state.quest_log.give_key(lb::COSMO_CLEANSE);
            log(state, lb::Log::Paid(price));
            log(state, lb::Log::Obtained(lb::COSMO_CLEANSE));
        }
        (wn::Role::LimbusEntry(_), wn::Choice::Limbus(action)) if action >= ls::ENTER => {
            if !enter(state, usize::from(action - ls::ENTER)) {
                return Ok(false);
            }
        }
        _ => return Ok(false),
    }
    state.conversation.close();
    Ok(true)
}

/// A sector's monster fell: it counts once for the run, its group's rules
/// fire (gates, crates), and it may drop an Ancient Beastcoin at its
/// group's rate (campaign play only, as the field drops). A riser's fall
/// may raise it instead (no rule fires; it rises where it fell once its
/// wait is over), and each of its falls pays one more coin for each time
/// it rose before, up to its row's count. `true` when it counted.
pub(super) fn sector_defeated(state: &mut State, id: u32) -> bool {
    let Some(mut run) = state.limbus_run else {
        return false;
    };
    if !run.up(id) {
        return false;
    }
    // Where it fell (its pose, else its spot).
    let fallen = Some(state.area_actor_position(id))
        .filter(|p| p.is_finite())
        .or_else(|| {
            let s = run.definition();
            s.mob_index(id).map(|i| ls::engine(s.mobs[i].at))
        })
        .unwrap_or(state.player.position);
    let fall = run.defeat_at(id, Some([fallen.x, -fallen.y, fallen.z]));
    state.limbus_run = Some(run);
    for (crate_id, place) in fall.shown {
        let at = match place {
            ls::Place::At(at) => ls::engine(at),
            ls::Place::Fallen => fallen,
        };
        place_crate(state, crate_id, at);
    }
    for e in fall.events {
        log_sector(state, e);
    }
    let s = run.definition();
    let coin = s.mob_index(id).map_or(0, |i| s.mobs[i].coin);
    let roll = (state.clock.ticks().wrapping_mul(0xd1b5_4a32_d192_ed03)
        ^ u64::from(state.progression.wins).rotate_left(17)
        ^ u64::from(id).rotate_left(43))
        % 1000;
    let bonus = s
        .mob_index(id)
        .and_then(|i| s.riser(s.mobs[i].group))
        .map_or(0, |r| fall.risen.min(r.coins));
    if state.career.campaign().is_some() {
        let coins = u8::from(roll < u64::from(coin)) + bonus;
        for _ in 0..coins {
            pay_item(state, crate::inventory::Item::AncientBeastcoin as u16);
        }
    }
    true
}

/// One item of a crate or a drop: a bag item to the bag (or the treasure
/// pool), a crafting item the bag does not hold to the satchel. `false` when
/// the engine does not carry it.
fn pay_item(state: &mut State, item: u16) -> bool {
    let now = state.clock.ticks();
    if !crate::treasure::carried(item) {
        return false;
    }
    match crate::crafting::bag_item(item) {
        Some(bag) => {
            let events =
                state
                    .treasure
                    .deliver(bag, &mut state.inventory, &state.mog_room.bags, now);
            for e in events {
                state.battle.push(now, crate::battle::Kind::FieldDrop(e));
            }
        }
        _ => {
            if state.craft_give(item, 1) {
                state
                    .battle
                    .push(now, crate::battle::Kind::TreasureFound(item));
            }
        }
    }
    true
}

/// A crate's loot groups rolled and paid.
fn pay_loot(state: &mut State, groups: &[crate::bcnm::Group], crate_id: u32) {
    let seed = state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(state.progression.wins).rotate_left(29)
        ^ u64::from(crate_id);
    let mut left_out = 0u8;
    for prize in crate::bcnm::roll_groups(groups, seed) {
        match prize {
            crate::bcnm::Prize::Item(item) => {
                if !pay_item(state, item) {
                    left_out = left_out.saturating_add(1);
                }
            }
            crate::bcnm::Prize::Gil(amount) => {
                let received = state.wallet.credit(amount);
                state.battle.push(
                    state.clock.ticks(),
                    crate::battle::Kind::EnemyGil { amount, received },
                );
            }
        }
    }
    if left_out > 0 {
        log_sector(state, ls::Event::LeftOut(left_out));
    }
}

fn crate_page(state: &mut State, actor: u32, page: &str) {
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
        npc.pages = vec![page.into()];
    }
}

/// Examine `actor`: an Armoury Crate of a sector. A crate of the open run's
/// sector that has shown opens once unless locked (a time crate extends the
/// run, a recovery crate restores HP and MP, an item or loot crate pays its
/// loot, the loot crate wins the sector, and its role's rules may send the
/// floor's monsters away, empty or lock the floor's other crates, open the
/// gate or raise a monster where it stands); any other is sealed, an opened
/// one empty. `true` when `actor` is a crate.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = zone_of(state) else {
        return false;
    };
    if let Some((sector, _)) = ls::mimic_of(zone, actor) {
        return examine_mimic(state, sector, actor);
    }
    let Some((sector, _)) = ls::crate_of(zone, actor) else {
        return false;
    };
    let Some(mut run) = state.limbus_run.filter(|r| usize::from(r.sector) == sector) else {
        crate_page(state, actor, lb::text::SEALED);
        return true;
    };
    // Where it stands (a summoned monster rises there).
    let at = state
        .npcs
        .iter()
        .find(|n| n.id == actor)
        .map(|n| [n.position.x, -n.position.y, n.position.z]);
    let (opened, events) = run.open_crate_at(actor, at);
    state.limbus_run = Some(run);
    for e in events {
        log_sector(state, e);
    }
    match opened {
        ls::Opened::Sealed => crate_page(state, actor, lb::text::SEALED),
        ls::Opened::Empty | ls::Opened::Mystic => crate_page(state, actor, lb::text::EMPTY),
        ls::Opened::Locked => crate_page(state, actor, lb::text::LOCKED),
        ls::Opened::Time(minutes) => {
            crate_page(state, actor, lb::text::EMPTY);
            log_sector(state, ls::Event::Extended(minutes, run.minutes_left()));
        }
        ls::Opened::Recover => {
            crate_page(state, actor, lb::text::EMPTY);
            let caps = state.resource_caps();
            if state.health.hp > 0 {
                state.health.hp = caps.hp;
                state.health.resting = None;
                state.magic.mana = caps.mp;
            }
            log_sector(state, ls::Event::Recovered);
        }
        ls::Opened::Item(groups) => {
            crate_page(state, actor, lb::text::EMPTY);
            pay_loot(state, groups, actor);
        }
        ls::Opened::Loot(groups) => {
            crate_page(state, actor, lb::text::EMPTY);
            pay_loot(state, groups, actor);
            log_sector(state, ls::Event::Won(run.sector));
        }
    }
    true
}

/// Examine mimic `actor` of `sector`'s disguise: in the open run, the drawn
/// one leaves and its crate shows where it stood; any other wakes and the
/// disguise leaves (the monster joins the population as the run settles).
/// Without a run the disguise is sealed. `false` when it is no disguise (a
/// woken mimic is a monster).
fn examine_mimic(state: &mut State, sector: usize, actor: u32) -> bool {
    let Some(mut run) = state.limbus_run.filter(|r| usize::from(r.sector) == sector) else {
        crate_page(state, actor, lb::text::SEALED);
        return true;
    };
    if !run.disguised(actor) {
        return false;
    }
    let examined = run.examine(actor);
    state.limbus_run = Some(run);
    match examined {
        ls::Examined::Sealed => return false,
        ls::Examined::Swap(crate_id, at) => {
            state.npcs.retain(|n| n.id != actor);
            place_crate(state, crate_id, ls::engine(at));
        }
        ls::Examined::Woke => {
            state.npcs.retain(|n| n.id != actor);
            log_sector(state, ls::Event::Mimic);
        }
    }
    true
}

/// Each authority tick: the run's clock and warnings, the character's fall,
/// and an open gate's box carrying the character up a floor. Without a run,
/// a character standing in a sector is put out at its loss exit (a game
/// saved inside, ENGINE-AUTHORED as Dynamis's hour).
pub(super) fn tick(state: &mut State) {
    let Some(zone) = zone_of(state) else {
        return;
    };
    if !lb::is_limbus(zone) {
        state.limbus_run = None;
        return;
    }
    let Some(mut run) = state.limbus_run else {
        if state.health.hp == 0 || state.conversation.is_open() {
            return;
        }
        let at = state.player.position;
        let Some(sector) = ls::sectors().iter().find(|s| s.zone == zone && s.holds(at)) else {
            return;
        };
        if let Some(pose) = stand(state, ls::engine(sector.lose)) {
            let face = ls::entries()
                .iter()
                .find(|e| e.id == sector.entry)
                .map_or(pose + Vec3::Z, |e| ls::engine(e.at));
            state.move_battlefield_player(pose, face);
        }
        return;
    };
    let mut events = Vec::new();
    if state.health.hp == 0 {
        events.extend(run.fall());
    }
    events.extend(run.tick());
    // The fight rules and the turn timer: monsters called or turned are
    // set on the character.
    let (mut stood, fought) = run.fight(|id| fighting_hp(state, id), |id| body_ready(state, id));
    events.extend(fought);
    if let Some(id) = run.turn_tick(|id| fighting_hp(state, id).is_some()) {
        if fighting_hp(state, id).is_none() && state.quest_spawn_present(id) {
            events.push(ls::Event::Turned);
            stood.push(id);
        }
    }
    // A riser whose wait is over rises where it fell once its body is
    // back, set on the character.
    let rose = run.rise_tick(|id| super::reraise_actions::ready(state, id));
    if let Some(next) = run.at_gate(state.player.position) {
        if !super::bcnm_actions::fighting(state) {
            if let Some((pose, face)) = floor_pose(state, run.definition(), next) {
                run.arrive(next, weekday(state));
                state.move_battlefield_player(pose, face);
                events.push(ls::Event::Floor(next));
            }
        }
    }
    state.limbus_run = Some(run);
    for e in events {
        log_sector(state, e);
    }
    for id in stood {
        set_on(state, id);
    }
    for (id, at, hp) in rose {
        log_sector(state, ls::Event::Rose);
        let at = floor_at(&state.collision, ls::engine(at));
        super::reraise_actions::rise(state, id, at, hp);
    }
}

impl Authority {
    /// The open run's monsters join the population once nothing fights
    /// (after the entry, and again after a save dismissed them); an ended
    /// run's way out, once nothing fights: its monsters leave and a standing
    /// character is put out at the sector's exit.
    pub(super) fn settle_limbus(&mut self) {
        let state = self.state.as_ref();
        let Some(run) = state.limbus_run else {
            return;
        };
        if super::bcnm_actions::fighting(state) || state.conversation.is_open() {
            return;
        }
        if run.open_run() {
            let missing = run
                .definition()
                .mobs
                .iter()
                .any(|m| run.joins(m.id) && !state.quest_spawn_present(m.id));
            // A call that fails (a spot that bears no body) is not tried
            // again this run.
            if missing && !run.stranded && self.summon_quest_spawns().is_err() {
                if let Some(r) = self.state.as_mut().limbus_run.as_mut() {
                    r.stranded = true;
                }
            }
            // A crate's roused monster is set on the character as it joins.
            if !self.state.limbus_run.is_some_and(|r| r.waking()) {
                return;
            }
            let state = self.state.as_mut();
            let Some(mut run) = state.limbus_run else {
                return;
            };
            let wake = run.take_wake(|id| state.quest_spawn_present(id));
            state.limbus_run = Some(run);
            for id in wake {
                set_on(state, id);
            }
            return;
        }
        if !run.out_due() || self.dismiss_quest_spawns().is_err() {
            return;
        }
        let state = self.state.as_mut();
        state.limbus_run = None;
        if state.health.hp == 0 {
            return;
        }
        if let Some(pose) = stand(state, run.exit()) {
            let face = ls::entries()
                .iter()
                .find(|e| e.id == run.definition().entry)
                .map_or(pose + Vec3::Z, |e| ls::engine(e.at));
            state.move_battlefield_player(pose, face);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(zone: u16, at: glam::Vec3) -> Authority {
        const H: f32 = 40.;
        let (x, y, z) = (at.x, at.y, at.z);
        let collision = CollisionWorld::new([
            [[x - H, y, z - H], [x + H, y, z + H], [x + H, y, z - H]],
            [[x - H, y, z - H], [x - H, y, z + H], [x + H, y, z + H]],
        ]);
        let scene = wn::scene(zone).unwrap();
        let definition = std::sync::Arc::new(
            crate::area::Definition::new_with_spawn(
                crate::area::Binding {
                    scene,
                    area_ordinal: zone,
                    entity_slot: 6720 + u32::from(zone),
                    entity_source: 91,
                    area_source: 97,
                },
                vec![],
                at,
            )
            .unwrap(),
        );
        let mut h = Authority::new_area(collision, glam::Vec2::ZERO, scene, definition).unwrap();
        h.state.as_mut().career = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        h
    }

    /// Chains of Promathia with `completed` missions done.
    fn cop_at(completed: u8) -> crate::mission_line::PromathiaProgress {
        use crate::mission_line::{Line, Promathia, PromathiaProgress, RECORD_SIZE};
        let mut b = [0u8; RECORD_SIZE];
        b[..8].copy_from_slice(&Promathia::MAGIC);
        b[8] = completed;
        b[9..11].copy_from_slice(&Promathia::BRANCHES.to_le_bytes());
        PromathiaProgress::decode(&b).unwrap()
    }

    fn obtained(h: &Authority, key: u16) -> usize {
        h.state
            .battle
            .entries()
            .iter()
            .filter(|l| l.kind == crate::battle::Kind::Limbus(lb::Log::Obtained(key)))
            .count()
    }

    /// Each Aw'euvhi of Al'Taieu gives its card once; a held card is not
    /// given again, and another monster gives none.
    #[test]
    fn the_aweuvhi_give_their_cards() {
        let mut h = area(lb::AL_TAIEU, glam::Vec3::new(300., 0., 440.));
        defeated(h.state.as_mut(), 0x0102_11ab);
        assert!(h.state.quest_log.has_key(lb::WHITE_CARD));
        assert_eq!(obtained(&h, lb::WHITE_CARD), 1);
        defeated(h.state.as_mut(), 0x0102_11af);
        assert_eq!(obtained(&h, lb::WHITE_CARD), 1);
        defeated(h.state.as_mut(), 0x0102_11b3);
        defeated(h.state.as_mut(), 0x0102_11bb);
        assert!(h.state.quest_log.has_key(lb::RED_CARD));
        assert!(h.state.quest_log.has_key(lb::BLACK_CARD));
        // An Om'aern gives nothing.
        let before = h.state.quest_log;
        defeated(h.state.as_mut(), 0x0102_1003);
        assert_eq!(h.state.quest_log, before);
    }

    /// Sagheera sells the Cosmo-Cleanse once Chains of Promathia has
    /// reached Garden of Antiquity, for 15,000 gil, while it is not held.
    #[test]
    fn sagheera_sells_the_cosmo_cleanse() {
        let (_, _, at) = lb::vendor().unwrap();
        let mut h = area(lb::PORT_JEUNO, at.position);
        let site = wn::site_for(lb::PORT_JEUNO, lb::SAGHEERA).unwrap().clone();
        assert_eq!(site.role, wn::Role::LimbusVendor);
        let buy = wn::Choice::Limbus(lb::BUY_COSMO_CLEANSE);
        // Before 8-1: her page says so, and she has no menu.
        assert!(examine(h.state.as_mut(), lb::SAGHEERA));
        assert_eq!(h.state.limbus_menu(&site), None);
        assert!(h.state.limbus_blocker(&site, buy).is_some());
        h.state.as_mut().cop = cop_at(crate::mission_line::GARDEN_OF_ANTIQUITY);
        h.state.as_mut().wallet = h.state.wallet.prepare();
        assert!(h.state.as_mut().wallet.credit(20_000));
        let menu = h.state.limbus_menu(&site).unwrap();
        assert_eq!(menu.entries.len(), 1);
        assert_eq!(menu.entries[0].choice, buy);
        assert_eq!(menu.entries[0].fee, lb::COSMO_CLEANSE_PRICE);
        assert_eq!(menu.entries[0].blocker, None);
        assert!(choose(h.state.as_mut(), &site, buy).unwrap());
        assert!(h.state.quest_log.has_key(lb::COSMO_CLEANSE));
        assert_eq!(h.state.wallet.gil(), 5_000);
        assert_eq!(obtained(&h, lb::COSMO_CLEANSE), 1);
        // Held: not sold again.
        assert_eq!(
            h.state.limbus_blocker(&site, buy).as_deref(),
            Some("You already hold the Cosmo-Cleanse")
        );
        assert!(!choose(h.state.as_mut(), &site, buy).unwrap());
        assert_eq!(h.state.wallet.gil(), 5_000);
        // Not enough gil.
        assert!(h.state.as_mut().quest_log.spend_key(lb::COSMO_CLEANSE));
        assert_eq!(
            h.state.limbus_blocker(&site, buy).as_deref(),
            Some("Requires 15000 gil")
        );
    }
}
