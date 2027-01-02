//! Rank points in the authority (`crate::rank_points`): what completed
//! missions add, the crystals a nation's guard takes, and what holds the
//! next mission back.
use super::*;
use crate::conquest as cq;
use crate::rank_points as rp;

/// Why a mission is not offered yet.
pub(super) fn wanting(state: &State) -> Option<String> {
    let need = rp::need(state.missions_done()?);
    let bar = state.rank_bar();
    (bar < need).then(|| {
        format!(
            "Your rank points are {bar} of the {need} the next mission needs {}. Donate crystals to one of your nation's conquest guards.",
            rp::bar(bar)
        )
    })
}

/// Tell why the next mission is held back, in the log and on `npc`'s page;
/// `true` when it is.
pub(super) fn held_back(state: &mut State, npc: u32) -> bool {
    settle(state);
    let Some(page) = wanting(state) else {
        return false;
    };
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::Conquest(cq::Event::RankWanting {
            bar: state.rank_bar(),
            need: state.missions_done().map_or(0, rp::need),
        }),
    );
    if let Some(n) = state.npcs.iter_mut().find(|n| n.id == npc) {
        n.pages = vec![page];
    }
    true
}

/// The bar follows the completed missions; a character without one yet
/// gets its fair start.
pub(super) fn settle(state: &mut State) {
    let Some(done) = state.missions_done() else {
        return;
    };
    let (nation, _) = super::field_drop_actions::nation_rank(state);
    let (bar, counted) = match state.conquest.rank() {
        None if done == 0 => return,
        None => (rp::fair_start(nation, done), done),
        Some((bar, counted)) => {
            let counted = usize::from(counted);
            if counted == done {
                return;
            }
            let bar = (counted..done).fold(bar, |bar, i| rp::completed(bar, nation, i));
            (bar, done)
        }
    };
    state.conquest.set_rank(bar, counted as u8);
}

/// The crystals a guard could take of the character's own.
fn held(state: &State) -> Vec<(u16, u16)> {
    rp::crystals()
        .map(|i| (i, state.fish_held(i)))
        .filter(|(_, n)| *n > 0)
        .collect()
}

/// `crystals` up to the number that brings the bar to `goal`.
fn enough(state: &State, crystals: &[(u16, u16)], goal: u16) -> Vec<(u16, u16)> {
    let (_, rank) = super::field_drop_actions::nation_rank(state);
    let mut left = goal.saturating_sub(state.rank_bar());
    let mut out = Vec::new();
    for (item, count) in crystals {
        let worth = rp::worth(*item, rank).unwrap_or(0).max(1);
        let n = left.div_ceil(worth).min(*count);
        if n > 0 {
            out.push((*item, n));
        }
        left = left.saturating_sub(worth.saturating_mul(n));
    }
    out
}

fn count(crystals: &[(u16, u16)]) -> u16 {
    crystals.iter().map(|(_, n)| n).sum()
}

/// Hand `crystals` to a guard: rank points, and conquest points for what
/// the full bar has no room for.
fn donate(state: &mut State, crystals: &[(u16, u16)]) {
    settle(state);
    let (nation, rank) = super::field_drop_actions::nation_rank(state);
    let bar = state.rank_bar();
    let event = if rank < 2 {
        cq::Event::Refused(cq::text::RANK_ONE)
    } else if bar >= rp::CAP {
        cq::Event::Refused(cq::text::RANK_FULL)
    } else {
        let mut sum = 0u32;
        for (item, n) in crystals {
            if state.fish_take(*item, *n) {
                sum += u32::from(rp::worth(*item, rank).unwrap_or(0)) * u32::from(*n);
            }
        }
        let next = (u32::from(bar) + sum).min(u32::from(rp::CAP));
        let excess = u32::from(bar) + sum - next;
        let done = state.missions_done().unwrap_or(0) as u8;
        state.conquest.set_rank(next as u16, done);
        state.conquest.credit(nation, excess);
        cq::Event::Donated {
            crystals: count(crystals),
            bar: next as u16,
            excess,
        }
    };
    state
        .battle
        .push(state.clock.ticks(), crate::battle::Kind::Conquest(event));
}

/// A trade to a guard of the character's own nation that offers crystals;
/// `true` when it did.
pub(super) fn trade(state: &mut State) -> bool {
    let Some(offer) = state.trade_offer else {
        return false;
    };
    let crystals: Vec<(u16, u16)> = offer
        .into_iter()
        .filter(|(i, n)| *n > 0 && rp::crystals().any(|c| c == *i))
        .map(|(i, n)| (i, u16::from(n)))
        .collect();
    if crystals.is_empty() {
        return false;
    }
    donate(state, &crystals);
    true
}

/// Take a guard's donation row.
pub(super) fn choose(state: &mut State, code: u8) {
    let crystals = held(state);
    let crystals = match state.rank_goal().filter(|_| code == cq::DONATE_NEED) {
        Some(goal) => enough(state, &crystals, goal),
        None => crystals,
    };
    donate(state, &crystals);
}

impl State {
    /// Whether Endracion may have a mission to offer: none is under way,
    /// and the next is not Nelcabrit's Magicite.
    pub(super) fn san_doria_mission_waits(&self) -> bool {
        self.nation_mission.active().is_none()
            && self.nation_mission.available() != Some(crate::nation_mission::Id::Magicite)
            && self.royal_mission.active().is_none()
            && self.rank_seven.active().is_none()
            && self.finale.active().is_none()
    }
    /// How many of its nation's missions the character has completed, in
    /// their order (`None`: no nation, or a rank without mission data).
    pub fn missions_done(&self) -> Option<usize> {
        use crate::nation_mission::{finale, rank_seven, royal, Id};
        let campaign = self.career.campaign()?;
        if let Some(nation) = campaign.own_rank_chain() {
            let p = self.other_nations.progress(nation);
            if p.rank() >= crate::other_nations::MAX_RANK {
                return Some(rp::MISSIONS.len());
            }
            let line = crate::nation_events::line_any(nation, p.rank() + 1)?;
            let next = crate::nation_events::next_step(line, p.active(), p.stage())?;
            return rp::index(line.step(next)?.mission);
        }
        let s = &self.nation_mission;
        let done = [
            Id::SmashTheOrcishScouts,
            Id::BatHunt,
            Id::SaveTheChildren,
            Id::RescueDrill,
            Id::DavoiReport,
            Id::JourneyAbroad,
            Id::InfiltrateDavoi,
            Id::CrystalSpring,
            Id::AppointmentToJeuno,
            Id::Magicite,
            Id::RuinsOfFeiYin,
            Id::ShadowLord,
        ]
        .map(|m| s.completed(m));
        let r = &self.royal_mission;
        let q = &self.rank_seven;
        let f = &self.finale;
        let later = [
            r.completed(royal::Mission::LeautesLastWishes),
            r.completed(royal::Mission::RanperresFinalRest),
            q.completed(rank_seven::Mission::PrestigeOfThePapsque),
            q.completed(rank_seven::Mission::TheSecretWeapon),
        ];
        Some(
            done.into_iter()
                .chain(later)
                .chain(finale::Mission::ALL.map(|m| f.completed(m)))
                .take_while(|d| *d)
                .count(),
        )
    }
    /// The character's nation (0 San d'Oria, 1 Bastok, 2 Windurst) and rank
    /// in it, from every mission line that raises it (`None` without a
    /// nation).
    pub fn citizen_rank(&self) -> Option<(u8, u8)> {
        self.career.campaign()?;
        Some(match super::field_drop_actions::nation_rank(self) {
            (0, _) => (0, self.nation_rank()),
            other => other,
        })
    }
    /// The character's rank in its own nation, whichever that is (0 without
    /// one). [`Self::nation_rank`] is San d'Oria's alone.
    pub fn own_rank(&self) -> u8 {
        self.citizen_rank().map_or(0, |(_, rank)| rank)
    }
    /// The rank points held.
    pub fn rank_bar(&self) -> u16 {
        self.conquest.rank().map_or(0, |(bar, _)| bar)
    }
    /// The bar the next mission needs, while it is not full enough.
    fn rank_goal(&self) -> Option<u16> {
        let need = rp::need(self.missions_done()?);
        (self.rank_bar() < need).then_some(need)
    }
    /// "Rank 2 | Rank points [###-------] 1200/4000", for the status window
    /// and the guards (`None` without a nation).
    pub fn rank_line(&self) -> Option<String> {
        self.career.campaign()?;
        let (_, rank) = super::field_drop_actions::nation_rank(self);
        let bar = self.rank_bar();
        Some(format!(
            "Rank {rank} | Rank points {} {bar}/{}",
            rp::bar(bar),
            rp::CAP
        ))
    }
    /// A guard's donation rows: the crystals the next mission still needs,
    /// then all of them. None without a crystal or at rank 1.
    pub(super) fn donation_rows(&self) -> Vec<(u8, String)> {
        let crystals = held(self);
        let (_, rank) = super::field_drop_actions::nation_rank(self);
        let all = count(&crystals);
        if all == 0 || rank < 2 {
            return Vec::new();
        }
        let mut rows = Vec::new();
        if let Some(goal) = self.rank_goal() {
            let n = count(&enough(self, &crystals, goal));
            if n < all {
                rows.push((
                    cq::DONATE_NEED,
                    format!("Donate {n} crystals toward the next mission"),
                ));
            }
        }
        rows.push((cq::DONATE_ALL, format!("Donate all {all} crystals")));
        rows
    }
}
