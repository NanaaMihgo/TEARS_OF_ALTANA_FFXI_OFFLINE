//! Records of Eminence in the authority (`crate::roe`): the day's
//! objective, what counts toward it, its reward, and the people who sell
//! for sparks (`warp_network::Role::Eminence`), whose open dialogue offers
//! the stock as `Command::Warp(Choice::Eminence(row))` rows.
use super::*;
use crate::objectives::{self, Counts, Deed, Mission, Step};
use crate::roe;
use crate::warp_network as wn;

fn log(state: &mut State, event: roe::Event) {
    state
        .battle
        .push(state.clock.ticks(), crate::battle::Kind::Eminence(event));
}

/// A new Vana'diel day brings another objective.
pub(super) fn tick(state: &mut State) {
    if state.career.campaign().is_none() {
        return;
    }
    let day = roe::day(state.clock.ticks());
    if state.roe.turn(day) {
        log(state, roe::Event::New { day });
    }
    read_log(state);
    // What is read from the character, and what waits for room.
    if state.clock.ticks().is_multiple_of(60) {
        let held: Vec<_> = state
            .roe
            .ledger
            .active()
            .filter(|(o, n)| *n < o.goal && o.counts.held() && holds(state, &o.counts))
            .map(|(o, _)| o)
            .collect();
        for o in held {
            state.roe.ledger.fill(o);
            settle(state, o, true);
        }
        let waiting: Vec<_> = state.roe.ledger.full().collect();
        for o in waiting {
            settle(state, o, false);
        }
    }
}

/// Spoken to: a Records of Eminence person counts for "First Step Forward".
/// (Not in [`tick`]: the world stands still while a conversation is open.)
pub(super) fn greeted(state: &mut State) {
    let site = state.warp_site();
    if site.is_some_and(|s| s.role == wn::Role::Eminence) {
        count(state, Deed::First);
    }
}

/// Take on objective `id`, or give it up when it is under way.
pub(super) fn objective(state: &mut State, id: u16) -> bool {
    if state.career.campaign().is_none() {
        return false;
    }
    let day = roe::day(state.clock.ticks());
    if state.roe.ledger.give_up(id) {
        log(state, roe::Event::GivenUp(id));
    } else if state.roe.ledger.take(id, day) {
        log(state, roe::Event::Taken(id));
    } else {
        return false;
    }
    true
}

/// Count a deed toward the objectives under way.
pub(super) fn count(state: &mut State, deed: Deed) {
    if state.career.campaign().is_none() {
        return;
    }
    let mut steps = Vec::new();
    state.roe.ledger.count_deed(deed, &mut steps);
    for step in steps {
        match step {
            Step::Progress(id, count) => log(state, roe::Event::Counted { id, count }),
            Step::Full(id) => {
                if let Some(o) = objectives::get(id) {
                    settle(state, o, true);
                }
            }
        }
    }
}

/// Pay a full objective out, once its bonus items have room (`tell`: say so
/// when they have not).
fn settle(state: &mut State, o: &'static objectives::Objective, tell: bool) {
    let first = !state.roe.ledger.completed(o.id);
    if first {
        let before = (state.inventory, state.crafts);
        if !o.gifts().all(|(id, n)| state.craft_give(id, n.into())) {
            (state.inventory, state.crafts) = before;
            if tell {
                log(state, roe::Event::Waiting(o.id));
            }
            return;
        }
    }
    state.roe.ledger.complete(o, roe::day(state.clock.ticks()));
    let times = if first { roe::FIRST_TIME } else { 1 };
    let sparks = state.roe.earn(o.sparks * times);
    let exp = super::regime_actions::award_exp(state, o.exp);
    let total = state.roe.sparks();
    log(
        state,
        roe::Event::Done {
            id: o.id,
            sparks,
            total,
            exp,
        },
    );
    for (item, count) in o.gifts().filter(|_| first) {
        log(state, roe::Event::Gift { item, count });
    }
}

/// Whether the character already is or has what `counts` asks for.
fn holds(state: &State, counts: &Counts) -> bool {
    use crate::other_nations::Nation;
    match counts {
        Counts::Level(level, job) => match job {
            Some(job) => crate::jobs::Job::decode(*job)
                .ok()
                .and_then(|j| crate::expansion_runtime::job_level(state.career, j))
                .is_some_and(|(l, _)| l >= *level),
            None => crate::melee_skills::career_level(state.career) >= *level,
        },
        Counts::Quest(log, id) => {
            state.quest_log.status(*log, *id) == crate::quest_log::Status::Completed
        }
        Counts::Sparks(n) => state.roe.sparks() >= *n,
        Counts::Mission(m) => match *m {
            Mission::Nation(0, rank, step) => {
                use crate::nation_mission::Id;
                const EARLY: [(u8, u8, Id); 12] = [
                    (1, 1, Id::SmashTheOrcishScouts),
                    (1, 2, Id::BatHunt),
                    (1, 3, Id::SaveTheChildren),
                    (2, 1, Id::RescueDrill),
                    (2, 2, Id::DavoiReport),
                    (2, 3, Id::JourneyAbroad),
                    (3, 1, Id::InfiltrateDavoi),
                    (3, 2, Id::CrystalSpring),
                    (3, 3, Id::AppointmentToJeuno),
                    (4, 1, Id::Magicite),
                    (5, 1, Id::RuinsOfFeiYin),
                    (5, 2, Id::ShadowLord),
                ];
                match EARLY.iter().find(|e| (e.0, e.1) == (rank, step)) {
                    Some(e) => state.nation_mission.completed(e.2),
                    None => late_san_doria(state, rank, step),
                }
            }
            Mission::Nation(n, rank, _) => {
                let nation = if n == 1 {
                    Nation::Bastok
                } else {
                    Nation::Windurst
                };
                state.other_nations.progress(nation).rank() >= rank
            }
            Mission::Zilart(step) => state.zilart.completed() > step,
            Mission::Promathia(step) => state.cop.completed() > step,
            Mission::AhtUrhgan(step) => state.aht.completed() > step,
            Mission::Wings(m) => state.wotg.mission(&state.key_items) > m,
            Mission::Adoulin(m) => state.soa.mission() > m,
            Mission::Rhapsodies(m) => state.rov.mission() > m,
        },
        _ => false,
    }
}

/// San d'Oria's missions of rank 6 and up.
fn late_san_doria(state: &State, rank: u8, step: u8) -> bool {
    use crate::nation_mission::{finale, rank_seven, royal};
    match (rank, step) {
        (6, 1) => state
            .royal_mission
            .completed(royal::Mission::LeautesLastWishes),
        (6, 2) => state
            .royal_mission
            .completed(royal::Mission::RanperresFinalRest),
        (7, 1) => state
            .rank_seven
            .completed(rank_seven::Mission::PrestigeOfThePapsque),
        (7, 2) => state
            .rank_seven
            .completed(rank_seven::Mission::TheSecretWeapon),
        (8, 1) => state.finale.completed(finale::Mission::ComingOfAge),
        (8, 2) => state.finale.completed(finale::Mission::Lightbringer),
        (9, 1) => state.finale.completed(finale::Mission::BreakingBarriers),
        (9, 2) => state.finale.completed(finale::Mission::HeirToTheLight),
        _ => false,
    }
}

/// Counts what the battle log says happened since the last look.
fn read_log(state: &mut State) {
    use crate::battle::{Kind, Source};
    // One past the newest entry: they are numbered from 0.
    let next = state.battle.entries().back().map_or(0, |e| e.sequence + 1);
    let seen = std::mem::replace(&mut state.objectives_seen, next);
    // Each area's log begins empty, so its first entry counts too (an alter
    // ego called at once on arrival). Less than before: a log begun again.
    if next <= seen {
        return;
    }
    let zone = state.area.as_ref().map_or(0, |a| a.binding().area_ordinal);
    let craft = |item: u16| {
        let made = |r: &&crate::crafting::Recipe| r.results.iter().any(|x| x.0 == item);
        let r = crate::crafting::recipes().iter().find(made)?;
        let main = (0..8).max_by_key(|i| (r.skills[*i], 7 - i))?;
        crate::crafting::Craft::ALL.into_iter().nth(main + 1)
    };
    let mut deeds: Vec<Deed> = Vec::new();
    // A weapon skill's hits come together: one skill a tick.
    let mut skill = None;
    let own = state
        .battle
        .entries()
        .iter()
        .filter(|e| e.sequence >= seen)
        .map(|e| (e.tick, e.kind));
    for (tick, kind) in own {
        match kind {
            Kind::Hit {
                outgoing,
                amount,
                source,
                ..
            } => {
                let n = u32::from(amount);
                if !outgoing {
                    deeds.push(Deed::Take(n));
                    continue;
                }
                if matches!(source, Source::WeaponSkill(_)) && skill != Some(tick) {
                    skill = Some(tick);
                    deeds.push(Deed::WeaponSkill);
                }
                if n > 0 {
                    deeds.push(Deed::Deal(n));
                }
            }
            Kind::NinjutsuDamage { amount, .. }
            | Kind::BlueMagicHit { amount, .. }
            | Kind::HelixHit { amount, .. }
            | Kind::QuickDraw { amount, .. }
                if amount > 0 =>
            {
                deeds.push(Deed::Deal(amount.into()))
            }
            Kind::FriendlyMagic { amount, .. }
            | Kind::WaltzHealed { amount, .. }
            | Kind::BlueMagicHealed { amount, .. }
                if amount > 1 =>
            {
                deeds.push(Deed::Heal(amount.into()))
            }
            Kind::Healed {
                source: Source::Rest,
                amount,
            } if amount > 0 => deeds.push(Deed::Rest),
            Kind::SupportMagic {
                member: Some(_), ..
            } => deeds.push(Deed::Buff),
            Kind::FieldDrop(
                crate::field_drops::Event::Obtained(i) | crate::field_drops::Event::Claimed(i),
            ) => deeds.push(Deed::Loot(i as u16)),
            Kind::FieldDrop(crate::field_drops::Event::Signet(_)) => deeds.push(Deed::Signet),
            Kind::TreasureFound(item) => deeds.push(Deed::Loot(item)),
            Kind::Helm(crate::helm::Event::Found(kind, _)) => deeds.push(Deed::Gather {
                zone,
                kind: kind as u8 + 1,
            }),
            Kind::Synthesized { item, .. } => deeds.push(Deed::Make {
                item,
                craft: craft(item),
            }),
            Kind::Trust(crate::trust::Event::Called(name)) => deeds.push(Deed::Trust(name)),
            _ => {}
        }
    }
    for deed in deeds {
        count(state, deed);
    }
}

fn deed(state: &mut State, deed: roe::Deed) {
    if state.career.campaign().is_none() {
        return;
    }
    // Abyssea counts toward none of them.
    let zone = state.area.as_ref().map(|a| a.binding().area_ordinal);
    if zone.is_some_and(crate::abyssea::is_abyssea) {
        return;
    }
    let day = roe::day(state.clock.ticks());
    let Some((count, paid)) = state.roe.count_deed(day, deed) else {
        return;
    };
    let Some(sparks) = paid else {
        log(state, roe::Event::Progress { day, count });
        return;
    };
    let exp = super::regime_actions::award_exp(state, roe::objective(day).exp);
    let total = state.roe.sparks();
    log(
        state,
        roe::Event::Complete {
            day,
            sparks,
            total,
            exp,
        },
    );
}

/// A field fight won against actor `id`, for `exp` experience before the
/// Settings rate.
pub(super) fn defeat(state: &mut State, exp: u32, id: u32) {
    let exp = state.session_rules.experience(exp);
    let ecosystem = roe::ecosystem(id);
    let name = state
        .npcs
        .iter()
        .find(|n| n.id == id)
        .map(|n| n.name.clone());
    let foe = Deed::Defeat {
        id,
        zone: roe::zone_of(id),
        name: name.as_deref().unwrap_or_default(),
        system: ecosystem,
        exp: exp > 0,
    };
    count(state, foe);
    deed(state, roe::Deed::Defeat { ecosystem, exp });
}

/// A seal or crest went into the bag.
pub(super) fn seal(state: &mut State) {
    deed(state, roe::Deed::Seal);
}

impl State {
    /// The day's objective, its progress and the sparks held.
    pub fn eminence_lines(&self) -> [String; 2] {
        self.roe.lines(self.clock.ticks())
    }
    /// The menu of a sparks seller whose dialogue is open.
    pub fn eminence_menu(&self, site: &wn::Site) -> Option<wn::Menu> {
        self.career.campaign()?;
        let entry = |row: u8, label: String| {
            let choice = wn::Choice::Eminence(row);
            wn::Entry {
                choice,
                label,
                fee: 0,
                blocker: self.eminence_blocker(site, choice),
            }
        };
        let entries = if self.sparks_category == 0 {
            (1..=11)
                .filter(|c| roe::category(*c).next().is_some())
                .map(|c| {
                    let name = roe::category_name(c).unwrap_or_default();
                    entry(roe::OPEN + c, name.into())
                })
                .collect()
        } else {
            let row = |(row, o): (usize, &roe::Offer)| {
                let label = format!("{} | {} sparks", o.item.label(), o.sparks);
                entry(row as u8, label)
            };
            std::iter::once(entry(roe::BACK, "Other categories".into()))
                .chain(roe::category(self.sparks_category).enumerate().map(row))
                .collect()
        };
        Some(wn::Menu {
            site: site.id,
            title: format!("{} | Records of Eminence", site.name),
            lines: self.eminence_lines().into(),
            entries,
        })
    }
    /// What row `row` of the open Sparks category sells.
    pub fn eminence_item(&self, row: u8) -> Option<crate::inventory::Item> {
        roe::category(self.sparks_category)
            .nth(usize::from(row))
            .filter(|_| self.sparks_category != 0 && row < roe::OPEN)
            .map(|o| o.item)
    }
    /// Why a sparks row cannot be taken now.
    pub fn eminence_blocker(&self, site: &wn::Site, choice: wn::Choice) -> Option<String> {
        if let Some(reason) = self.lifecycle_blocker(true) {
            return Some(reason.into());
        }
        let wn::Choice::Eminence(row) = choice else {
            return Some("This person does not offer that".into());
        };
        if site.role != wn::Role::Eminence || self.career.campaign().is_none() {
            return Some("Only the Records of Eminence people sell for sparks".into());
        }
        if row >= roe::OPEN {
            return None;
        }
        let Some(offer) = roe::category(self.sparks_category).nth(usize::from(row)) else {
            return Some("This person does not offer that".into());
        };
        // Gear in the bag needs the equipment rules, as a shop's does.
        if crate::kept_gear::is_gear(offer.item) && !self.inventory.loadout.enabled() {
            return Some("Upgrade campaign equipment rules first".into());
        }
        (self.roe.sparks() < offer.sparks).then(|| format!("Requires {} sparks", offer.sparks))
    }
}

/// Buy a sparks row. `Ok(false)` when it cannot be taken now.
pub(super) fn choose(
    state: &mut State,
    site: &wn::Site,
    choice: wn::Choice,
) -> Result<bool, String> {
    if state.eminence_blocker(site, choice).is_some() {
        return Ok(false);
    }
    let wn::Choice::Eminence(row) = choice else {
        return Ok(false);
    };
    if row >= roe::OPEN {
        state.sparks_category = if row == roe::BACK { 0 } else { row - roe::OPEN };
        return Ok(true);
    }
    let Some(offer) = roe::category(state.sparks_category).nth(usize::from(row)) else {
        return Ok(false);
    };
    // The item must fit before the sparks are spent.
    if !state.inventory.add(offer.item, 1) {
        log(state, roe::Event::BagFull);
        return Ok(true);
    }
    if !state.roe.spend(offer.sparks) {
        // Unreachable after the blocker; take the item back.
        state.inventory.remove(offer.item, 1);
        return Ok(false);
    }
    log(
        state,
        roe::Event::Bought {
            item: offer.item,
            sparks: offer.sparks,
        },
    );
    Ok(true)
}
