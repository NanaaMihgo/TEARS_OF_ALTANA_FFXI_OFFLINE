//! Wings of the Goddess missions 38 (Adieu, Lilisette) to 54 (Lest We
//! Forget), from the rows of `content/lsb/wotg-epilogue.tsv` (its header
//! names LandSandBoat's scripts and what the engine does otherwise).
//!
//! A row is one step: a mission at a status, a spot of an area (or arriving
//! there), the owned event it plays and what follows. The first row that
//! fits answers. Missions 46 and 51 stop at a battle in the Walk of Echoes'
//! first arena (**ENGINE-AUTHORED**: LandSandBoat has the monsters' rows and
//! no battlefield): the three Spitewardens together, then Lady Lilith and
//! after her Lilith Ascendant (`quest_spawns`). The defeated are counted in
//! `option`; leaving the area gives them back their feet.
//!
//! The progress rides in `.extras`' dusk entry ([`Progress::dusk_story`]) as
//! mission 38 already did.
use super::*;
use std::sync::OnceLock;

/// LandSandBoat's `xi.mission.id.wotg` (one below the mission's number).
pub const BY_THE_FADING_LIGHT: u8 = 38;
pub const HER_MEMORIES: u8 = 40;
pub const WHEN_WILLS_COLLIDE: u8 = 45;
pub const FORK_IN_THE_ROAD: u8 = 49;
pub const MAIDEN_OF_THE_DUSK: u8 = 50;
pub const LEST_WE_FORGET: u8 = 53;
/// The titles of missions 39 to 54.
pub(super) const TITLES: [&str; 16] = [
    "By the Fading Light",
    "Edge of Existence",
    "Her Memories",
    "Forget Me Not",
    "Pillar of Hope",
    "Glimmer of Life",
    "Time Slips Away",
    "When Wills Collide",
    "Whispers of Dawn",
    "A Dreamy Interlude",
    "Cait in the Woods",
    "Fork in the Road",
    "Maiden of the Dusk",
    "Where It All Began",
    "A Token of Troth",
    "Lest We Forget",
];
/// The seven places of Fork in the Road.
const FORK: u8 = 0x7f;
/// The three Spitewardens (mission 46), Lady Lilith and Lilith Ascendant
/// (mission 51): the owned rows of `quest-spawns.tsv`.
pub const SPITEWARDENS: [u32; 3] = [0x010b_61ed, 0x010b_61ee, 0x010b_61ef];
pub const LILITH: [u32; 2] = [0x010b_61f1, 0x010b_61f2];

/// What follows a row's event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    Done,
    Status(u8),
    Bit(u8),
    Give,
    Stay,
}
/// Where a row's end carries the character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carry {
    /// `crate::level99_areas::scene_spot`.
    Scene(u8),
    /// Through this area's Cavernous Maw.
    Maw,
    /// Through the maw mission 42 began at (`option`: its row among
    /// `crate::shadowreign::maws`, plus 1).
    Back,
}
/// What a row asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    Nothing,
    Answer(i32),
    Trade(crate::inventory::Item),
    Armed,
    Gate,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub mission: u8,
    pub status: u8,
    pub zone: u16,
    /// The spot's name; empty: arriving in the area.
    pub target: &'static str,
    pub event: u16,
    params: Vec<Param>,
    pub then: Then,
    pub carry: Option<Carry>,
    pub need: Need,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Param {
    Number(i32),
    Nation,
    Declined,
    Armed,
}

const SOURCE: &str = include_str!("../../content/lsb/wotg-epilogue.tsv");

fn parse(source: &'static str) -> Result<Vec<Row>, String> {
    let mut out: Vec<Row> = Vec::new();
    for line in source
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let at = |what: &str| format!("wotg-epilogue.tsv {what}: {line}");
        let f: Vec<&'static str> = line.split('\t').collect();
        let [mission, status, zone, target, event, params, then, carry, need] = f[..] else {
            return Err(at("columns"));
        };
        let n = |s: &str| s.parse::<u16>().map_err(|_| at("number"));
        let params = match params {
            "-" => Vec::new(),
            p => p
                .split(',')
                .map(|p| {
                    Ok(match p {
                        "N" => Param::Nation,
                        "O" => Param::Declined,
                        "W" => Param::Armed,
                        v => Param::Number(v.parse().map_err(|_| at("parameter"))?),
                    })
                })
                .collect::<Result<_, String>>()?,
        };
        let then = match then {
            "done" => Then::Done,
            "give" => Then::Give,
            "stay" => Then::Stay,
            t => match t.strip_prefix("bit:") {
                Some(b) => Then::Bit(n(b)? as u8),
                None => Then::Status(n(t)? as u8),
            },
        };
        let carry = match carry {
            "-" => None,
            "maw" => Some(Carry::Maw),
            "back" => Some(Carry::Back),
            c => Some(Carry::Scene(
                crate::level99_areas::scene_point(c).ok_or_else(|| at("scene point"))?,
            )),
        };
        let need = match need {
            "-" => Need::Nothing,
            "armed" => Need::Armed,
            "gate" => Need::Gate,
            t => match (t.strip_prefix("answer:"), t.strip_prefix("trade:")) {
                (Some(a), _) => Need::Answer(i32::from(n(a)?)),
                (_, Some(i)) => Need::Trade(
                    crate::inventory::Item::decode(u32::from(n(i)?)).map_err(|_| at("item"))?,
                ),
                _ => return Err(at("need")),
            },
        };
        let row = Row {
            mission: (n(mission)? as u8).wrapping_sub(1),
            status: n(status)? as u8,
            zone: n(zone)?,
            target: if target == "-" { "" } else { target },
            event: if event == "-" { 0 } else { n(event)? },
            params,
            then,
            carry,
            need,
        };
        if !(ADIEU_LILISETTE..=LEST_WE_FORGET).contains(&row.mission)
            || row.params.len() > 8
            || matches!(row.then, Then::Bit(b) if b > 6 || row.mission != FORK_IN_THE_ROAD)
            || matches!(row.then, Then::Status(s) if s <= row.status)
            || out.last().is_some_and(|p| p.mission > row.mission)
            || (row.event == 0 && row.carry.is_none())
            || (row.target.is_empty() && matches!(row.need, Need::Trade(_) | Need::Answer(_)))
            || !crate::warp_network::carried(row.zone)
        {
            return Err(at("row"));
        }
        out.push(row);
    }
    Ok(out)
}

/// Every step of missions 38 to 54, in table order.
pub fn rows() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| parse(SOURCE).expect("content/lsb/wotg-epilogue.tsv"))
}

/// What a row may ask of the character.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Asks {
    /// A weapon or shield in hand.
    pub armed: bool,
    /// Face of the Future or Bonds of Mythril completed.
    pub gate: bool,
}

/// The last status of an epilogue mission.
pub(super) fn last_status(m: u8) -> u8 {
    match m {
        41 | 52 | LEST_WE_FORGET => 1,
        WHEN_WILLS_COLLIDE => 2,
        MAIDEN_OF_THE_DUSK => 7,
        _ => 0,
    }
}

impl Progress {
    /// The variables of missions 39 to 54: only `option`, where it is used.
    pub(super) fn epilogue_vars_fit(self, m: u8) -> bool {
        self.day == 0
            && self.petition == 0
            && self.flags == 0
            && self.option
                <= match (m, self.status) {
                    (41, 1) => crate::shadowreign::maws().len() as u8,
                    // Missions 43, 47 and 51: their scene was declined.
                    (42 | 46 | MAIDEN_OF_THE_DUSK, 0) => 1,
                    (WHEN_WILLS_COLLIDE, 1) => 0b110 | 1,
                    (FORK_IN_THE_ROAD, 0) => FORK,
                    (MAIDEN_OF_THE_DUSK, 3) => 1,
                    _ => 0,
                }
    }
    /// Mission `m` current at status 0 with a Crystal War quest completed.
    #[cfg(test)]
    pub(crate) fn epilogue_seed(m: u8, status: u8, quest: Option<u8>) -> Self {
        let mut p = Self {
            mission: Some(m),
            status,
            ..Self::default()
        };
        if let Some(q) = quest {
            assert!(p.quests.begin(q) && p.quests.complete(q));
        }
        p
    }
    /// The step of the epilogue at `target` of `zone` (`None`: arriving),
    /// applied. `held` counts an item in the bag.
    pub fn epilogue(
        &mut self,
        keys: &KeyItems,
        zone: u16,
        target: Option<&str>,
        asks: Asks,
        held: impl Fn(crate::inventory::Item) -> bool,
    ) -> Option<Step> {
        let m = self.later(keys).filter(|m| *m >= ADIEU_LILISETTE)?;
        let (index, row) = rows().iter().enumerate().find(|(_, r)| {
            (r.mission, r.status, r.zone, r.target)
                == (m, self.status, zone, target.unwrap_or_default())
                && match r.need {
                    Need::Nothing | Need::Answer(_) => true,
                    Need::Trade(item) => held(item),
                    Need::Armed => asks.armed,
                    Need::Gate => asks.gate,
                }
                && !matches!(r.then, Then::Bit(b) if self.option & (1 << b) != 0)
        })?;
        let mut params = [0; 8];
        for (p, v) in params.iter_mut().zip(&row.params) {
            *p = match v {
                Param::Number(n) => *n,
                Param::Nation => i32::from(self.quests.allegiance()),
                Param::Declined => i32::from(self.option & 1),
                Param::Armed => i32::from(asks.armed),
            };
        }
        let mut step = Self::play(zone, row.event, (params != [0; 8]).then_some(params));
        step.take = match row.need {
            Need::Trade(item) => Some(item),
            _ => None,
        };
        // An answer read back settles the step.
        if let Need::Answer(keeps) = row.need {
            step.epilogue = Some((index as u8, keeps));
            return Some(step);
        }
        self.follow(row, &mut step);
        Some(step)
    }
    /// What follows `row`'s event.
    fn follow(&mut self, row: &'static Row, step: &mut Step) {
        let from = self.option;
        match row.then {
            Then::Done => step.completed = self.advance(row.zone, 0, None, Vec::new()).completed,
            Then::Status(s) => {
                self.status = s;
                self.option = 0;
            }
            Then::Bit(b) => {
                self.option |= 1 << b;
                step.notes.push(epilogue_text::DAWNDROP);
                if self.option == FORK {
                    step.completed = self.advance(row.zone, 0, None, Vec::new()).completed;
                    step.notes.push(epilogue_text::PRIMAL_GLOW);
                }
            }
            Then::Give => {
                self.status = 1;
                step.give = Some(crate::inventory::Item::MoonshadeEarring);
            }
            Then::Stay => {}
        }
        step.carry = match row.carry {
            None => None,
            Some(Carry::Scene(index)) => {
                // Mission 42 remembers the maw it leaves from.
                if row.target == "Cavernous_Maw" {
                    self.option = maw_row(row.zone).map_or(0, |i| i + 1);
                }
                Some((crate::warp_network::Network::Level99, index))
            }
            Some(Carry::Maw) => maw_row(row.zone).map(|i| (crate::warp_network::Network::Maw, i)),
            Some(Carry::Back) => from
                .checked_sub(1)
                .map(|i| (crate::warp_network::Network::Maw, i)),
        };
    }
    /// The answer to row `index`'s scene: the step follows, or (declined)
    /// the mission stays and the scene knows it was refused.
    pub fn settle_epilogue(&mut self, index: u8, keep: bool) -> Option<Step> {
        let row = rows()
            .get(usize::from(index))
            .filter(|r| (self.mission, self.status) == (Some(r.mission), r.status))?;
        let mut step = Step::default();
        if keep {
            self.follow(row, &mut step);
        } else {
            self.option = 1;
        }
        Some(step)
    }
    /// Mission 41, Her Memories, ends once its four quests are done: the
    /// mission completed.
    pub fn memories_gathered(&mut self, keys: &KeyItems) -> Option<u8> {
        if self.later(keys) != Some(HER_MEMORIES) {
            return None;
        }
        self.advance(0, 0, None, Vec::new()).completed
    }
    /// The monsters the current battle wants, with their `option` bits.
    fn epilogue_foes(self) -> &'static [u32] {
        match (self.mission, self.status) {
            (Some(WHEN_WILLS_COLLIDE), 1) => &SPITEWARDENS,
            (Some(MAIDEN_OF_THE_DUSK), 3) => &LILITH,
            _ => &[],
        }
    }
    /// Whether monster `id` stands in the arena now (Lilith Ascendant only
    /// after Lady Lilith's fall).
    pub fn epilogue_foe_up(self, id: u32) -> bool {
        self.epilogue_foes()
            .iter()
            .position(|f| *f == id)
            .is_some_and(|i| {
                self.option & (1 << i) == 0 && (id != LILITH[1] || self.option & 1 != 0)
            })
    }
    /// `id` defeated: `None` when it is no monster of the current battle;
    /// `Some(true)` when it was the last (the next status, and the way back
    /// to the hall).
    pub fn epilogue_foe_fell(&mut self, id: u32) -> Option<bool> {
        if !self.epilogue_foe_up(id) {
            return None;
        }
        let foes = self.epilogue_foes();
        let i = foes.iter().position(|f| *f == id)?;
        self.option |= 1 << i;
        let won = usize::from(self.option.count_ones() as u8) == foes.len();
        if won {
            self.option = 0;
            self.status += 1;
        }
        Some(won)
    }
    /// Arriving anywhere: a battle left unfinished begins afresh.
    pub(super) fn epilogue_zoned(&mut self) {
        if !self.epilogue_foes().is_empty() {
            self.option = 0;
        }
    }
    /// The key items of the epilogue held at mission `m`.
    pub(super) fn epilogue_key_items(self, m: u8, out: &mut Vec<&'static str>) {
        if m == WHEN_WILLS_COLLIDE && self.status < 2 {
            out.push("Bottled Punch Bug");
        }
        if m == FORK_IN_THE_ROAD {
            out.push("Ronfaure Dawndrop");
        }
        if m == MAIDEN_OF_THE_DUSK && self.status < 4 {
            out.push("Primal Glow");
        }
        if m > MAIDEN_OF_THE_DUSK {
            out.push("Moonshade Earring");
        }
        if m == 52 {
            out.push("Wedding Invitation");
        }
    }
}

/// The row of `zone`'s maw among `crate::shadowreign::maws`.
fn maw_row(zone: u16) -> Option<u8> {
    crate::shadowreign::index_of(&crate::shadowreign::maw(zone)?)
}

/// The engine's own lines.
pub mod epilogue_text {
    pub const DAWNDROP: &str = "Obtained key item: a dawndrop.";
    pub const PRIMAL_GLOW: &str = "The dawndrops join. Obtained key item: Primal Glow.";
    pub const BATTLE_WON: &str = "The battle in the echoes is won.";
    pub const PORTCULLIS: &str = "The portcullis is lowered.";
}

/// The owned events with their parameters (the certification candidates).
pub fn epilogue_scenes() -> Vec<(u16, u16, [i32; 8])> {
    rows()
        .iter()
        .filter(|r| r.event != 0)
        .map(|r| {
            let mut p = [0; 8];
            for (p, v) in p.iter_mut().zip(&r.params) {
                if let Param::Number(n) = v {
                    *p = *n;
                }
            }
            (r.zone, r.event, p)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(mission: u8, status: u8) -> Progress {
        Progress {
            mission: Some(mission),
            status,
            ..Progress::default()
        }
    }

    /// Mission 38 to 54, every step in turn, each state one a save may hold.
    #[test]
    fn the_epilogue_runs_from_adieu_to_lest_we_forget() {
        let mut k = KeyItems::default();
        k.grant(KeyItem::PureWhiteFeather);
        let mut p = at(ADIEU_LILISETTE, 0);
        let none = |_| false;
        let asks = Asks::default();
        assert!(p
            .epilogue(&k, 80, Some("Lion_Springs"), asks, none)
            .is_none());
        let gate = Asks { gate: true, ..asks };
        let mut done = Vec::new();
        let mut guard = 0;
        while !(p.mission == Some(LEST_WE_FORGET) && p.status == 1) {
            guard += 1;
            assert!(guard < 60, "{p:?}");
            assert!(p.validate(&k).is_ok(), "{p:?}");
            let kept = p.dusk_story().unwrap();
            assert_eq!(at(LAST_NATION, 0).with_dusk_story(kept, &k), p);
            if p.mission == Some(HER_MEMORIES) {
                done.extend(p.memories_gathered(&k));
                continue;
            }
            if !p.epilogue_foes().is_empty() {
                let foes = p.epilogue_foes();
                if foes == LILITH {
                    assert!(!p.epilogue_foe_up(LILITH[1]), "after Lady Lilith");
                }
                for (i, id) in foes.iter().enumerate() {
                    assert!(p.epilogue_foe_up(*id));
                    assert_eq!(p.epilogue_foe_fell(*id), Some(i + 1 == foes.len()));
                    assert!(p.validate(&k).is_ok());
                }
                continue;
            }
            let (m, s) = (p.mission.unwrap(), p.status);
            let row = rows()
                .iter()
                .find(|r| {
                    (r.mission, r.status) == (m, s)
                        && !matches!(r.then, Then::Stay)
                        && !matches!(r.then, Then::Bit(b) if p.option & (1 << b) != 0)
                })
                .unwrap();
            let target = (!row.target.is_empty()).then_some(row.target);
            let mut step = p.epilogue(&k, row.zone, target, gate, |_| true).unwrap();
            assert_eq!((step.zone, step.event), (row.zone, row.event));
            if let Some((index, _)) = step.epilogue {
                assert_eq!((p.mission, p.status), (Some(m), s), "it waits");
                let mut declined = p;
                declined.settle_epilogue(index, false).unwrap();
                assert_eq!((declined.mission, declined.option), (Some(m), 1));
                assert!(declined.validate(&k).is_ok());
                step = p.settle_epilogue(index, true).unwrap();
            }
            assert_eq!(step.carry.is_some(), row.carry.is_some(), "{row:?}");
            done.extend(step.completed);
        }
        assert_eq!(done, (ADIEU_LILISETTE..LEST_WE_FORGET).collect::<Vec<_>>());
        assert!(p.validate(&k).is_ok());
        assert!(at(LEST_WE_FORGET, 2).validate(&k).is_err());
        assert!(at(LEST_WE_FORGET + 1, 0).validate(&k).is_err());
    }

    #[test]
    fn an_unfinished_battle_begins_afresh_on_arrival() {
        let mut p = at(WHEN_WILLS_COLLIDE, 1);
        assert_eq!(p.epilogue_foe_fell(SPITEWARDENS[1]), Some(false));
        assert!(!p.epilogue_foe_up(SPITEWARDENS[1]));
        p.epilogue_zoned();
        assert!(p.epilogue_foe_up(SPITEWARDENS[1]));
        assert_eq!(at(ADIEU_LILISETTE, 0).epilogue_foe_fell(LILITH[0]), None);
    }
}
