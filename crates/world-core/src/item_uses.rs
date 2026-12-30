//! What using an item does: medicines, drinks, powders, containers, and the
//! enchantments of worn pieces.
//!
//! The numbers are LandSandBoat's (`content/lsb/item-uses.tsv`; its item
//! scripts were read as a behaviour reference, no code copied). A use takes
//! the item's activation time, and moving, falling or an affliction that
//! stops every action breaks it off: the item is kept. An item is spent when
//! its use ends; a worn piece loses a charge instead (a piece of one charge
//! only waits), and works again after its wait. A piece must have been worn
//! for its equip delay first.
//!
//! The grammar of the table's `acts` (joined by `;`):
//!
//! - `hp=A[-B]`, `mp=A[-B]`: HP or MP back, at random between the two;
//!   `hpp=P`, `mpp=P`: percent of the maximum;
//! - `tp=N`, `exp=A-B`;
//! - `med=S`: Medicated for S seconds, while no item that medicates works;
//! - `medicine`: what `crate::meals::medicine` says of the item;
//! - `cure=[N:]a,b`: ends the named effects (at most N of them);
//! - `digest`: ends the meal; `firework`: a light, and nothing else;
//! - `give=ITEM*N`, `pick=a,b,..`: items, or one of them at random;
//! - `spell=NAME@S`: the spell's effect for S seconds; `support=NAME`: the
//!   spell's effect for the spell's own time;
//! - `skin=N@S`: Stoneskin; `bad=NAME:POWER@S`, `sleep=S`: an affliction;
//! - `status=ID@S[w]:MOD+N,..`: the client's status ID for S seconds with
//!   those modifiers (`w`: it ends when the piece is taken off);
//! - `warp=home`, `warp=outpost` (the Conquest outpost of the region the
//!   character is in), `to=ZONE:X:Y:Z:ROT` (the server's frame);
//! - `points=dedication|commitment:PERCENT:MOST@S`: more experience or
//!   capacity points, until MOST more were earned.
//!
//! **ENGINE-AUTHORED**: a wait of more than an hour (the original's 20 or 24
//! hours) is one Vana'diel day of play, for the engine counts play time and
//! not the calendar's; two copies of one piece share their charges; a piece
//! that is no longer owned forgets them; an item that would do nothing is
//! refused and kept, where the original spends it.
use crate::{friendly_afflictions::Effect as Affliction, gear_mods::Mod, spellbook::Spell};
use std::{collections::BTreeMap, sync::OnceLock};

pub const SOURCE: &str = include_str!("../content/lsb/item-uses.tsv");
/// Host ticks a second.
pub const TICKS: u32 = 60;
/// The longest wait of a piece: one Vana'diel day of play (57.6 minutes).
pub const LONGEST_WAIT: u32 = 3456;
/// The client's status numbers this module names.
pub const MEDICATED: u16 = 155;
pub const ENCHANTMENT: u16 = 162;
pub const DEDICATION: u16 = 249;
pub const COMMITMENT: u16 = 579;

/// What a held status changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stat {
    Mod(Mod),
    /// Percent more run speed that joins the rest (Quickening).
    Pace,
    /// Percent more run speed of Flee (the strongest counts).
    Flee,
}

/// The points a ring's status adds to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Points {
    Experience,
    Capacity,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Hp(u16, u16),
    Mp(u16, u16),
    HpShare(u8),
    MpShare(u8),
    Tp(u16),
    Exp(u32, u32),
    Medicated(u32),
    Medicine,
    Cure {
        most: u8,
        of: Vec<crate::meals::Cure>,
    },
    Digest,
    Firework,
    Give(u16, u16),
    Pick(Vec<u16>),
    Spell(Spell, u32),
    Support(Spell),
    Skin(u16, u32),
    Bad(Affliction, u16, u32),
    Sleep(u32),
    Status {
        id: u16,
        seconds: u32,
        worn: bool,
        mods: Vec<(Stat, i32)>,
    },
    WarpHome,
    WarpOutpost,
    To(crate::warp_network::Point),
    Points {
        kind: Points,
        percent: u16,
        most: u32,
        seconds: u32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub item: u16,
    pub name: &'static str,
    /// Ticks the use takes.
    pub cast: u32,
    /// Most uses of a worn piece; 0 an item that is spent.
    pub charges: u8,
    /// Seconds the piece is worn first, and between two uses.
    pub equip: u32,
    pub reuse: u32,
    pub acts: Vec<Act>,
}
impl Row {
    /// A worn piece's enchantment.
    pub fn enchantment(&self) -> bool {
        self.charges > 0
    }
    /// The engine's wait between two uses, in seconds.
    pub fn wait(&self) -> u32 {
        if self.reuse > 3600 {
            LONGEST_WAIT
        } else {
            self.reuse
        }
    }
    pub fn medicates(&self) -> bool {
        self.acts.iter().any(|a| matches!(a, Act::Medicated(_)))
    }
}

fn spell(name: &str) -> Result<Spell, String> {
    use Spell as S;
    Ok(match name {
        "reraise" => S::Reraise,
        "reraise_ii" => S::ReraiseII,
        "reraise_iii" => S::ReraiseIII,
        "invisible" => S::Invisible,
        "sneak" => S::Sneak,
        "deodorize" => S::Deodorize,
        "phalanx" => S::Phalanx,
        "blaze_spikes" => S::BlazeSpikes,
        "ice_spikes" => S::IceSpikes,
        "shock_spikes" => S::ShockSpikes,
        "blink" => S::Blink,
        "protect" => S::Protect,
        "shell" => S::Shell,
        "enfire" => S::Enfire,
        "enblizzard" => S::Enblizzard,
        "enaero" => S::Enaero,
        "enstone" => S::Enstone,
        "enthunder" => S::Enthunder,
        "enwater" => S::Enwater,
        _ => return Err(format!("item use spell: {name}")),
    })
}

fn act(text: &'static str) -> Result<Act, String> {
    let bad = || format!("item use act: {text}");
    let n = |s: &str| s.parse::<u32>().map_err(|_| bad());
    let small = |s: &str| s.parse::<u16>().map_err(|_| bad());
    let (kind, rest) = text.split_once('=').unwrap_or((text, ""));
    let range = |s: &str| -> Result<(u32, u32), String> {
        let (a, b) = s.split_once('-').unwrap_or((s, s));
        let r = (n(a)?, n(b)?);
        (r.0 > 0 && r.0 <= r.1).then_some(r).ok_or_else(bad)
    };
    let pair = |s: &str| -> Result<(u16, u16), String> {
        let (a, b) = range(s)?;
        Ok((
            u16::try_from(a).map_err(|_| bad())?,
            u16::try_from(b).map_err(|_| bad())?,
        ))
    };
    let percent = |s: &str| {
        s.parse::<u8>()
            .ok()
            .filter(|p| (1..=100).contains(p))
            .ok_or_else(bad)
    };
    let timed = |s: &'static str| -> Result<(&'static str, u32), String> {
        let (a, t) = s.split_once('@').ok_or_else(bad)?;
        let t = n(t)?;
        (t > 0).then_some((a, t)).ok_or_else(bad)
    };
    Ok(match kind {
        "hp" => pair(rest).map(|(a, b)| Act::Hp(a, b))?,
        "mp" => pair(rest).map(|(a, b)| Act::Mp(a, b))?,
        "hpp" => Act::HpShare(percent(rest)?),
        "mpp" => Act::MpShare(percent(rest)?),
        "tp" => Act::Tp(small(rest)?),
        "exp" => range(rest).map(|(a, b)| Act::Exp(a, b))?,
        "med" => Act::Medicated(n(rest)?),
        "medicine" => Act::Medicine,
        "digest" => Act::Digest,
        "firework" => Act::Firework,
        "cure" => {
            let (most, names) = match rest.split_once(':') {
                Some((most, names)) => (percent(most)?, names),
                None => (u8::MAX, rest),
            };
            let of = names
                .split(',')
                .map(|c| crate::meals::cure(c).ok_or_else(bad))
                .collect::<Result<Vec<_>, _>>()?;
            Act::Cure { most, of }
        }
        "give" => {
            let (item, count) = rest.split_once('*').ok_or_else(bad)?;
            Act::Give(small(item)?, small(count)?)
        }
        "pick" => Act::Pick(rest.split(',').map(small).collect::<Result<_, _>>()?),
        "spell" => {
            let (name, seconds) = timed(rest)?;
            let s = spell(name)?;
            if crate::complete_magic::slot(s) == 0 {
                return Err(bad());
            }
            Act::Spell(s, seconds)
        }
        "support" => {
            let s = spell(rest)?;
            if crate::support_magic::duration(s) == 0 {
                return Err(bad());
            }
            Act::Support(s)
        }
        "skin" => {
            let (amount, seconds) = timed(rest)?;
            Act::Skin(small(amount)?, seconds)
        }
        "sleep" => Act::Sleep(n(rest)?),
        "bad" => {
            let (what, seconds) = timed(rest)?;
            let (name, power) = what.split_once(':').ok_or_else(bad)?;
            let effect = match name {
                "poison" => Affliction::Poison,
                "paralysis" => Affliction::Paralyze,
                "blindness" => Affliction::Blind,
                "silence" => Affliction::Silence,
                _ => return Err(bad()),
            };
            Act::Bad(effect, small(power)?, seconds)
        }
        "status" => {
            let (head, list) = rest.split_once(':').ok_or_else(bad)?;
            let (id, time) = head.split_once('@').ok_or_else(bad)?;
            let worn = time.ends_with('w');
            let seconds = n(time.trim_end_matches('w'))?;
            let mut mods = Vec::new();
            for m in list.split(',') {
                let at = m.find(['+', '-']).ok_or_else(bad)?;
                let value: i32 = m[at..].parse().map_err(|_| bad())?;
                let stat = match &m[..at] {
                    "PACE" => Stat::Pace,
                    "FLEE" => Stat::Flee,
                    name => Stat::Mod(Mod::decode(name)?.ok_or_else(bad)?),
                };
                mods.push((stat, value));
            }
            if seconds == 0 || mods.is_empty() {
                return Err(bad());
            }
            Act::Status {
                id: small(id)?,
                seconds,
                worn,
                mods,
            }
        }
        "warp" if rest == "home" => Act::WarpHome,
        "warp" if rest == "outpost" => Act::WarpOutpost,
        "to" => {
            let f: Vec<&str> = rest.split(':').collect();
            let [zone, x, y, z, rot] = f[..] else {
                return Err(bad());
            };
            let v = |s: &str| {
                s.parse::<f32>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or_else(bad)
            };
            Act::To(crate::warp_network::server_point(
                small(zone)?,
                v(x)?,
                v(y)?,
                v(z)?,
                rot.parse().map_err(|_| bad())?,
            ))
        }
        "points" => {
            let (what, seconds) = timed(rest)?;
            let f: Vec<&str> = what.split(':').collect();
            let [kind, percent, most] = f[..] else {
                return Err(bad());
            };
            Act::Points {
                kind: match kind {
                    "dedication" => Points::Experience,
                    "commitment" => Points::Capacity,
                    _ => return Err(bad()),
                },
                percent: small(percent)?,
                most: n(most)?,
                seconds,
            }
        }
        _ => return Err(bad()),
    })
}

fn parse(text: &'static str) -> Result<Vec<Row>, String> {
    let mut lines = text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty());
    if lines.next() != Some("item\tname\tcast\tcharges\tequip\treuse\tacts") {
        return Err("item use table header".into());
    }
    let mut out: Vec<Row> = Vec::new();
    for line in lines {
        let f: Vec<&'static str> = line.split('\t').collect();
        let [item, name, cast, charges, equip, reuse, acts] = f[..] else {
            return Err(format!("item use row: {line}"));
        };
        let n = |s: &str| {
            s.parse::<u32>()
                .map_err(|_| format!("item use number: {line}"))
        };
        let row = Row {
            item: item.parse().map_err(|_| format!("item use id: {line}"))?,
            name,
            cast: (cast
                .parse::<f32>()
                .map_err(|_| format!("item use cast: {line}"))?
                * TICKS as f32) as u32,
            charges: charges
                .parse()
                .map_err(|_| format!("item use charges: {line}"))?,
            equip: n(equip)?,
            reuse: n(reuse)?,
            acts: acts.split(';').map(act).collect::<Result<_, _>>()?,
        };
        if out.last().is_some_and(|r| r.item >= row.item) || !(1..=3600).contains(&row.cast) {
            return Err(format!("item use row: {line}"));
        }
        out.push(row);
    }
    Ok(out)
}

pub fn rows() -> &'static [Row] {
    static T: OnceLock<Vec<Row>> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("content/lsb/item-uses.tsv"))
}
pub fn validate_definition() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}
/// What using `item` does; `None` when the engine has no use for it.
pub fn row(item: u16) -> Option<&'static Row> {
    let all = rows();
    all.binary_search_by_key(&item, |r| r.item)
        .ok()
        .map(|i| &all[i])
}
/// A worn piece's enchantment.
pub fn enchantment(item: u16) -> Option<&'static Row> {
    row(item).filter(|r| r.enchantment())
}
/// Where the items that go to one place go, by their row: the warp network's
/// `Network::Item` destinations.
pub fn places() -> impl Iterator<Item = (u8, &'static Row, crate::warp_network::Point)> {
    rows()
        .iter()
        .filter_map(|r| {
            r.acts.iter().find_map(|a| match a {
                Act::To(p) => Some((r, *p)),
                _ => None,
            })
        })
        .enumerate()
        .map(|(i, (r, p))| (i as u8, r, p))
}

/// A status an item raised: which act of which item, and its time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    pub item: u16,
    act: u8,
    pub left: u32,
    /// The points a Dedication or Commitment still adds.
    pub pool: u32,
}
impl Held {
    pub fn act(&self) -> &'static Act {
        &row(self.item).expect("held item use").acts[usize::from(self.act)]
    }
    /// The client's status number.
    pub fn status(&self) -> u16 {
        match self.act() {
            Act::Status { id, .. } => *id,
            Act::Points { kind, .. } => match kind {
                Points::Experience => DEDICATION,
                Points::Capacity => COMMITMENT,
            },
            _ => 0,
        }
    }
    fn worn(&self) -> bool {
        matches!(self.act(), Act::Status { worn: true, .. })
    }
    fn mods(&self) -> &'static [(Stat, i32)] {
        match self.act() {
            Act::Status { mods, .. } => mods,
            _ => &[],
        }
    }
    fn spell(&self) -> Option<Spell> {
        match self.act() {
            Act::Spell(s, _) => Some(*s),
            _ => None,
        }
    }
}

/// A piece's uses gone and the ticks to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Charge {
    pub used: u8,
    pub wait: u32,
}

/// What items did that lasts, and the charges of the pieces. Kept beside the
/// save (`world_host::item_uses`, `.uses`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    held: Vec<Held>,
    medicated: u32,
    charges: BTreeMap<u16, Charge>,
}

/// The longest any of it lasts, in ticks (a Dedication's twelve hours).
const LONGEST: u32 = 12 * 60 * 60 * TICKS;

impl Record {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    /// The statuses the items hold up, newest last.
    pub fn held(&self) -> impl Iterator<Item = &Held> {
        self.held.iter()
    }
    pub fn medicated(&self) -> u32 {
        self.medicated
    }
    pub fn up(&self, status: u16) -> bool {
        self.held.iter().any(|h| h.status() == status)
    }
    pub fn charge(&self, item: u16) -> Charge {
        self.charges.get(&item).copied().unwrap_or_default()
    }
    /// The uses a piece has left.
    pub fn charges_left(&self, row: &Row) -> u8 {
        row.charges.saturating_sub(self.charge(row.item).used)
    }
    fn sum(&self, stat: Stat) -> i32 {
        self.held
            .iter()
            .flat_map(|h| h.mods())
            .filter(|(s, _)| *s == stat)
            .map(|(_, n)| *n)
            .sum()
    }
    pub fn modifier(&self, m: Mod) -> i32 {
        if self.held.is_empty() {
            0
        } else {
            self.sum(Stat::Mod(m))
        }
    }
    /// The run speed's factor of Quickening and Flee.
    pub fn stride(&self) -> f32 {
        if self.held.is_empty() {
            return 1.;
        }
        (100 + self.sum(Stat::Pace)) as f32 / 100. * (100 + self.sum(Stat::Flee)) as f32 / 100.
    }
    /// Percent more points of `kind`; [`Self::earn`] takes them off the pool.
    fn points(&self, kind: Points) -> Option<(usize, u16)> {
        self.held
            .iter()
            .enumerate()
            .find_map(|(i, h)| match h.act() {
                Act::Points {
                    kind: k, percent, ..
                } if *k == kind => Some((i, *percent)),
                _ => None,
            })
    }
    /// What `amount` points of `kind` become; the status ends with its pool.
    pub fn earn(&mut self, kind: Points, amount: u32) -> u32 {
        let Some((i, percent)) = self.points(kind) else {
            return amount;
        };
        let more = (u64::from(amount) * u64::from(percent) / 100) as u32;
        let more = more.min(self.held[i].pool);
        self.held[i].pool -= more;
        if self.held[i].pool == 0 {
            self.held[i].left = 1;
        }
        amount.saturating_add(more)
    }
    /// Raise act `at` of `row` (it replaces the same status, an enchantment
    /// only its own piece's).
    pub fn raise(&mut self, row: &'static Row, at: usize) {
        let (seconds, pool) = match &row.acts[at] {
            Act::Status { seconds, .. } | Act::Spell(_, seconds) => (*seconds, 0),
            Act::Points { seconds, most, .. } => (*seconds, *most),
            _ => return,
        };
        let new = Held {
            item: row.item,
            act: at as u8,
            left: (seconds * TICKS).min(LONGEST),
            pool,
        };
        self.held.retain(|h| match (h.spell(), new.spell()) {
            (Some(a), Some(b)) => crate::complete_magic::slot(a) != crate::complete_magic::slot(b),
            (None, None) => {
                let points = |h: &Held| matches!(h.act(), Act::Points { .. });
                !(points(h) && points(&new))
                    && (h.status() != new.status()
                        || (new.status() == ENCHANTMENT && h.item != new.item))
            }
            _ => true,
        });
        self.held.push(new);
    }
    pub fn medicate(&mut self, seconds: u32) {
        self.medicated = (seconds * TICKS).min(LONGEST);
    }
    /// End a status (dispelled, or the spell of the same kind took over).
    pub fn end(&mut self, status: u16) -> bool {
        let n = self.held.len();
        self.held.retain(|h| h.status() != status);
        n != self.held.len()
    }
    /// Death ends what the items gave, but for Reraise, the medicine and the
    /// points of the rings.
    pub fn fall(&mut self) {
        self.held.retain(|h| {
            matches!(
                h.act(),
                Act::Points { .. }
                    | Act::Spell(Spell::Reraise | Spell::ReraiseII | Spell::ReraiseIII, _)
            )
        });
    }
    /// Spend a use of `row`'s piece.
    pub fn spend(&mut self, row: &Row) {
        let c = self.charges.entry(row.item).or_default();
        if row.charges > 1 {
            c.used = (c.used + 1).min(row.charges);
        }
        c.wait = row.wait() * TICKS;
    }
    /// Fill a piece's charges again (a conquest guard's service); its wait
    /// goes on.
    pub fn recharge(&mut self, item: u16) {
        if let Some(c) = self.charges.get_mut(&item) {
            c.used = 0;
            if *c == Charge::default() {
                self.charges.remove(&item);
            }
        }
    }
    /// The pieces `owned` says are gone forget their charges.
    pub fn forget(&mut self, owned: impl Fn(u16) -> bool) {
        self.charges.retain(|item, _| owned(*item));
    }
    /// The timed spells the items keep up, and the ticks each has left.
    pub fn spells(&self) -> impl Iterator<Item = (Spell, u32)> + '_ {
        self.held.iter().filter_map(|h| Some((h.spell()?, h.left)))
    }
    pub fn end_spell(&mut self, spell: Spell) {
        self.held.retain(|h| h.spell() != Some(spell));
    }
    /// One tick; the client's numbers of the statuses that ended on it.
    /// `worn` says whether a piece is still worn.
    pub fn tick(&mut self, worn: impl Fn(u16) -> bool) -> Vec<u16> {
        self.medicated = self.medicated.saturating_sub(1);
        self.charges.retain(|_, c| {
            c.wait = c.wait.saturating_sub(1);
            *c != Charge::default()
        });
        let mut ended = Vec::new();
        self.held.retain_mut(|h| {
            h.left = h.left.saturating_sub(1);
            let keep = h.left > 0 && (!h.worn() || worn(h.item));
            if !keep && h.status() != 0 {
                ended.push(h.status());
            }
            keep
        });
        ended
    }
    pub fn validate(&self) -> Result<(), String> {
        let bad = self.medicated > LONGEST
            || self.held.iter().any(|h| h.left == 0 || h.left > LONGEST)
            || self.charges.iter().any(|(item, c)| {
                *c == Charge::default()
                    || enchantment(*item)
                        .is_none_or(|r| c.used > r.charges || c.wait > r.wait() * TICKS)
            });
        if bad {
            return Err("Invalid item use record".into());
        }
        Ok(())
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(&self.medicated.to_le_bytes());
        b.push(self.held.len() as u8);
        for h in &self.held {
            b.extend_from_slice(&h.item.to_le_bytes());
            b.push(h.act);
            b.extend_from_slice(&h.left.to_le_bytes());
            b.extend_from_slice(&h.pool.to_le_bytes());
        }
        b.push(self.charges.len() as u8);
        for (item, c) in &self.charges {
            b.extend_from_slice(&item.to_le_bytes());
            b.push(c.used);
            b.extend_from_slice(&c.wait.to_le_bytes());
        }
        b
    }
    /// A row the table no longer has, or one it changed, is left out: the
    /// status ends, the piece is whole again.
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        fn take<const N: usize>(b: &mut &[u8]) -> Result<[u8; N], String> {
            let (head, rest) = b.split_first_chunk::<N>().ok_or("Item use extent")?;
            *b = rest;
            Ok(*head)
        }
        let mut b = b;
        let mut out = Self {
            medicated: u32::from_le_bytes(take(&mut b)?).min(LONGEST),
            ..Self::default()
        };
        for _ in 0..take::<1>(&mut b)?[0] {
            let item = u16::from_le_bytes(take(&mut b)?);
            let [act] = take(&mut b)?;
            let left = u32::from_le_bytes(take(&mut b)?);
            let pool = u32::from_le_bytes(take(&mut b)?);
            let known = row(item)
                .and_then(|r| r.acts.get(usize::from(act)))
                .is_some_and(|a| {
                    matches!(a, Act::Status { .. } | Act::Points { .. } | Act::Spell(..))
                });
            if known && (1..=LONGEST).contains(&left) {
                out.held.push(Held {
                    item,
                    act,
                    left,
                    pool,
                });
            }
        }
        for _ in 0..take::<1>(&mut b)?[0] {
            let item = u16::from_le_bytes(take(&mut b)?);
            let [used] = take(&mut b)?;
            let wait = u32::from_le_bytes(take(&mut b)?);
            if let Some(r) = enchantment(item) {
                let c = Charge {
                    used: used.min(r.charges),
                    wait: wait.min(r.wait() * TICKS),
                };
                if c != Charge::default() {
                    out.charges.insert(item, c);
                }
            }
        }
        if !b.is_empty() {
            return Err("Item use extent".into());
        }
        out.validate()?;
        Ok(out)
    }
}

/// A use under way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Using {
    pub item: u16,
    pub left: u32,
    pub total: u32,
}

/// The session's part, never saved: the use under way, and how long each
/// worn piece with an enchantment has been worn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Run {
    pub using: Option<Using>,
    worn: BTreeMap<u16, u32>,
}
impl Run {
    pub fn busy(&self) -> bool {
        self.using.is_some()
    }
    /// The enchanted pieces worn this tick.
    pub fn wear(&mut self, worn: &[u16]) {
        self.worn.retain(|item, _| worn.contains(item));
        for item in worn {
            let t = self.worn.entry(*item).or_default();
            *t = t.saturating_add(1);
        }
    }
    /// Seconds until a worn piece may be used.
    pub fn equip_wait(&self, row: &Row) -> u32 {
        let worn = self.worn.get(&row.item).copied().unwrap_or(0);
        (row.equip * TICKS).saturating_sub(worn).div_ceil(TICKS)
    }
}

/// A line of the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The player uses the item.
    Used(u16),
    /// The use was broken off; the item is kept.
    BrokenOff(u16),
    /// The item did nothing.
    NoEffect(u16),
    Recovered {
        hp: u16,
        mp: u16,
    },
    Tp(u16),
    Experience(u32),
    Gained(u16),
    WoreOff(u16),
    Cured(u16),
    Received {
        item: u16,
        count: u16,
    },
    /// The meal was brought up.
    Digested,
}
impl Event {
    pub fn line(self) -> String {
        let name = crate::crafting::item_name;
        let status = |id| crate::status_icons::label(id).unwrap_or("effect");
        match self {
            Self::Used(i) => format!("You use the {}.", label(i)),
            Self::BrokenOff(i) => format!("You stop using the {}.", label(i)),
            Self::NoEffect(i) => format!("The {} has no effect.", label(i)),
            Self::Recovered { hp, mp: 0 } => format!("You recover {hp} HP."),
            Self::Recovered { hp: 0, mp } => format!("You recover {mp} MP."),
            Self::Recovered { hp, mp } => format!("You recover {hp} HP and {mp} MP."),
            Self::Tp(n) => format!("You gain {n} TP."),
            Self::Experience(n) => format!("You gain {n} experience points."),
            Self::Gained(id) => format!("You gain the effect of {}.", status(id)),
            Self::WoreOff(id) => format!("Your {} effect wears off.", status(id)),
            Self::Cured(id) => format!("You are no longer under {}.", status(id)),
            Self::Received { item, count: 1 } => format!("Obtained: {}.", name(item)),
            Self::Received { item, count } => format!("Obtained: {} x{count}.", name(item)),
            Self::Digested => "The effects of your meal are gone.".into(),
        }
    }
}
/// The engine's name of an item.
pub fn label(item: u16) -> String {
    crate::inventory::Item::decode(u32::from(item)).map_or_else(
        |_| crate::crafting::item_name(item),
        |i| i.label().to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_whole_and_every_item_can_be_held() {
        validate_definition().unwrap();
        assert!(rows().len() > 240);
        for r in rows() {
            let held = crate::inventory::Item::decode(u32::from(r.item)).is_ok()
                || crate::crafting::satchel_item(r.item);
            assert!(held, "{} {}", r.item, r.name);
            assert_eq!(
                r.enchantment(),
                crate::inventory::Item::decode(u32::from(r.item))
                    .is_ok_and(crate::kept_gear::is_gear),
                "{} {}",
                r.item,
                r.name
            );
            for a in &r.acts {
                match a {
                    Act::Give(item, n) => assert!(gives(*item) && *n > 0, "{} {item}", r.name),
                    Act::Pick(items) => {
                        assert!(items.iter().any(|i| gives(*i)), "{}", r.name)
                    }
                    Act::Status { id, .. } => assert!(
                        crate::status_icons::label(*id).is_some(),
                        "{} status {id}",
                        r.name
                    ),
                    Act::To(p) => assert!(crate::warp_network::carried(p.zone), "{}", r.name),
                    Act::Medicine => assert!(crate::meals::medicine(r.item).is_some()),
                    _ => {}
                }
            }
        }
        // Every medicine of `crate::meals` has its cast time here.
        for m in crate::meals::medicines() {
            assert_eq!(row(m.item).unwrap().acts, [Act::Medicine]);
        }
    }

    #[test]
    fn the_numbers_are_landsandboats() {
        let r = row(4120).unwrap();
        assert_eq!((r.cast, r.charges), (4 * TICKS, 0));
        assert_eq!(r.acts, [Act::Hp(150, 150), Act::Medicated(5)]);
        assert!(r.medicates());
        let ring = row(14672).unwrap();
        assert_eq!((ring.charges, ring.equip, ring.reuse), (1, 30, 86400));
        assert_eq!(ring.wait(), LONGEST_WAIT);
        assert_eq!(row(14790).unwrap().wait(), 60);
        assert!(row(4096).is_none());
        for bad in [
            "hp=0",
            "status=1@0:STR+1",
            "status=1@5:FOO+1",
            "x",
            "mpp=101",
        ] {
            assert!(act(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn charges_waits_and_statuses_are_kept_and_run_out() {
        let mut r = Record::default();
        let ring = row(15558).unwrap();
        let hat = row(15268).unwrap();
        r.spend(ring);
        r.raise(ring, 0);
        r.raise(hat, 0);
        r.medicate(5);
        assert_eq!(r.charges_left(ring), 49);
        assert_eq!(r.modifier(Mod::Attack), 5);
        // Two pieces' enchantments stand side by side; the same one renews.
        assert_eq!(r.modifier(Mod::Mnd), 2);
        r.raise(ring, 0);
        assert_eq!(r.held().count(), 2);
        assert_eq!(Record::decode(&r.encode()).unwrap(), r);
        assert!(Record::decode(&r.encode()[1..]).is_err());
        // The ring comes off: its enchantment ends, the hat's goes on.
        assert_eq!(r.tick(|i| i == 15268), [ENCHANTMENT]);
        assert_eq!((r.modifier(Mod::Attack), r.modifier(Mod::Mnd)), (0, 2));
        for _ in 0..1800 * TICKS {
            r.tick(|_| true);
        }
        assert_eq!(r.held().count(), 0);
        assert_eq!((r.charge(15558).wait, r.charge(15558).used), (0, 1));
        // A piece of one charge only waits.
        let one = row(14516).unwrap();
        r.spend(one);
        assert_eq!(r.charges_left(one), 1);
        assert_eq!(r.charge(14516).wait, LONGEST_WAIT * TICKS);
        r.forget(|i| i != 15558);
        assert_eq!(r.charges_left(ring), 50);
    }

    #[test]
    fn a_dedication_pays_until_its_pool_is_empty() {
        let mut r = Record::default();
        r.raise(row(28568).unwrap(), 0);
        assert_eq!(r.earn(Points::Capacity, 100), 100);
        assert_eq!(r.earn(Points::Experience, 100), 150);
        assert_eq!(r.earn(Points::Experience, 100_000), 129_950);
        assert_eq!(r.tick(|_| true), [DEDICATION]);
        assert_eq!(r.earn(Points::Experience, 100), 100);
    }

    #[test]
    fn only_the_medicine_reraise_and_the_points_outlast_a_fall() {
        let mut r = Record::default();
        for item in [4172, 28568, 4199] {
            r.raise(row(item).unwrap(), 0);
        }
        r.medicate(900);
        assert_eq!(r.modifier(Mod::Str), 7);
        r.fall();
        assert_eq!(r.held().count(), 2);
        assert!(r.up(DEDICATION) && r.medicated() > 0);
        assert_eq!(r.modifier(Mod::Str), 0);
    }

    fn gives(item: u16) -> bool {
        crate::inventory::Item::decode(u32::from(item)).is_ok()
            || crate::crafting::satchel_item(item)
    }
}
