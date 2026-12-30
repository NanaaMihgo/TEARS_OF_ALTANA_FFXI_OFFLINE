//! Conquest for a single player: conquest points, the Signet's time, the
//! conquest guards' stock and the outpost warps paid in points.
//!
//! Data (LandSandBoat, GPL-3.0-or-later data tables, `content/lsb/`):
//! - `conquest-stock.tsv`: what the nations' conquest guards sell for
//!   conquest points (the common rows and each nation's), only the items the
//!   engine carries (`inventory::Item`); the left-out rows are counted in its
//!   header;
//! - `conquest-control.tsv`: each conquest region's starting owner;
//! - `conquest-guards.tsv` (`field_drops::guards`): the gate and embassy
//!   guards and their conquest event.
//!
//! Behaviour (LandSandBoat's `conquest.lua`, `conquest_system.cpp` and
//! `charutils::DistributeExperiencePoints` read as a behaviour reference; no
//! code copied):
//! - **Earning.** A defeat that gives experience while Signet holds, in a
//!   conquest region from Ronfaure to Jeuno (0-22), earns conquest points:
//!   10 % of the experience in a region the character's nation controls,
//!   15 % anywhere else (a region of another nation or the beastmen, and the
//!   cities and Jeuno, which LandSandBoat counts as no nation's). Points are
//!   kept per nation, as LandSandBoat's `sandoria_cp`, `bastok_cp` and
//!   `windurst_cp`; the character earns and spends its own nation's.
//! - **Spending.** A conquest guard of the character's own nation (its gate
//!   guards, its guards in the other nations' cities and its outposts'
//!   Conquest Overseers) sells the common stock and the nation's stock
//!   for points. A row with a rank needs that mission rank. Every item goes
//!   into the bag; the nations' armour and weapons are kept gear
//!   (`kept_gear`, kept beside the save) and are worn with LandSandBoat's
//!   `item_equipment` and `item_mods` numbers. Their ids are also crafting
//!   materials (`crafting`): a piece an older build put into the crafting
//!   satchel stays there, as it was, and the guards' new ones go into the
//!   bag. A full bag refuses the purchase and keeps the points. A
//!   city's guard sells through its own conquest event ([`event_params`],
//!   [`event_reply`]) and on the engine's menu; Jeuno's four overseers serve
//!   every nation. The four chair sets' rows are refused (the engine has no
//!   new way to sit for them to give). An outpost teleporter also warps to a
//!   registered outpost for a tenth of the outpost's gil fee in points (LandSandBoat's `cpFee`).
//! - **The experience bands** ([`BANDS`]): one band is bought or recharged
//!   for each conquest tally, and none is sold to a character that has one. A
//!   band traded to a guard or an outpost's overseer gets its spent charges
//!   back for points, so much a charge. ENGINE: with no tally, a Vana'diel
//!   week of play (eight days) stands for the time between two.
//! - **Rank points** (`crate::rank_points`): a guard of the character's own
//!   nation, home or in another nation's city, takes crystals for them, by
//!   trade or from its menu; the record carries the bar.
//! - **Signet** lasts (rank + nation rank + 3) hours (`field_drops`), counts
//!   down in play and is kept with the save (retail keeps it through a
//!   logout), with the points, in the [`Record`].
//!
//! ENGINE-AUTHORED:
//! - **Region control is fixed**: every region keeps LandSandBoat's starting
//!   owner ([`owner`]); there is no weekly tally and no influence of other
//!   players. The nation's conquest rank stays 1 (`field_drops::NATION_RANK`),
//!   so a row that needs the nation ranked first or second (LandSandBoat's
//!   `place`) is always on offer.
//! - The crystal drops and outpost warp fees keep their earlier policy
//!   (`field_drops`, `warp_network`: every region allied), so the fixed
//!   control changes only the points a defeat earns.
//! - The four alter ego ciphers are always for sale; the original sells them
//!   while an Alter Ego Extravaganza runs.
//! - The messages are engine text.
//!
//! Left out: the weekly tally, rankings and the tally messages; beastmen
//! sieges of the regions; supply runs, garrisons and expeditionary forces;
//! buying from another nation's guards (their doubled prices); the titles a
//! ranked purchase grants; the chair sets; the nations' flags; setting the
//! home point at a guard; the outpost vendors (their shop and their warp
//! home); Besieged and Campaign links; conquest-based shop prices.
use std::sync::OnceLock;

pub const STOCK_SOURCE: &str = include_str!("../content/lsb/conquest-stock.tsv");
pub const CONTROL_SOURCE: &str = include_str!("../content/lsb/conquest-control.tsv");

/// Percent of the experience a defeat earns in a region the character's
/// nation controls.
pub const OWN_PERCENT: u32 = 10;
/// Percent anywhere else.
pub const OTHER_PERCENT: u32 = 15;
/// The last conquest region whose defeats earn points (Jeuno, 22).
pub const LAST_REGION: u8 = 22;
/// The last region of the control table (the Tavnazian Archipelago).
pub const LAST_CONTROLLED: u8 = 18;
/// The nation of Jeuno's overseers, who serve every nation's citizens
/// (`xi.nation.OTHER`).
pub const EVERY_NATION: u8 = 3;
/// The beastmen, as an owner.
pub const BEASTMEN: u8 = 3;
/// LandSandBoat's cap on a point balance (`AddPoints`: `INT32_MAX`).
pub const MAX_POINTS: u32 = i32::MAX as u32;
/// The longest Signet (rank 10): 14 hours of 60 Hz ticks.
pub const MAX_SIGNET_TICKS: u32 = 14 * 3600 * 60;
/// The Choice code of an outpost warp paid in points is this plus the
/// outpost's region (`warp_network::Choice::Conquest`); a lower code is a
/// row of the guard's stock.
pub const WARP: u8 = 0xe0;
/// A guard's donation rows: every crystal held, or as many as the next
/// mission still needs.
pub const DONATE_ALL: u8 = 0xff;
pub const DONATE_NEED: u8 = 0xfe;

/// The experience bands and the points one charge of theirs costs
/// (LandSandBoat's `expRings`).
pub const BANDS: [(u16, u32); 3] = [(15761, 50), (15762, 100), (15763, 200)];

/// The points a band's charge costs; `None` for another item.
pub fn band(item: u16) -> Option<u32> {
    BANDS.iter().find(|(i, _)| *i == item).map(|(_, cp)| *cp)
}

/// Engine text.
pub mod text {
    pub const BAND_HELD: &str =
        "You already have an experience band; trade it to a conquest guard to recharge it.";
    pub const BAND_WEEK: &str =
        "One experience band is bought or recharged in a Vana'diel week. Come back next week.";
    pub const BAND_FULL: &str = "The band is fully charged.";
    pub const SIGNET_OFF: &str = "Your Signet wears off.";
    pub const DECLINED: &str = "You do not take the Signet.";
    pub const HOME_POINT: &str =
        "The engine sets the home point at a Home Point crystal, not at a guard.";
    pub const NO_POINTS: &str = "You do not have enough conquest points.";
    pub const LOW_RANK: &str = "Your rank is too low to buy that.";
    pub const NOT_CARRIED: &str = "The engine does not have that item yet. No points are taken.";
    pub const NO_GEAR_RULES: &str = "Upgrade campaign equipment rules first.";
    pub const BAG_FULL: &str = "Your inventory is full.";
    pub const RANK_ONE: &str = "The guard takes no crystals from someone of rank 1.";
    pub const RANK_FULL: &str = "Your rank points are full; keep your crystals.";
    pub const DONATE: &str =
        "Trade crystals to a guard, or donate them here, to raise your rank points.";
    pub const OVERSEER: &str =
        "Under Signet, defeats in the conquest regions earn conquest points. Spend them here.";
}

/// One row of a guard's stock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    /// `None` for the common rows, else the nation (0-2).
    pub nation: Option<u8>,
    /// LandSandBoat's menu option (its order).
    pub option: u16,
    /// Retail item id (an `inventory::Item`).
    pub item: u16,
    /// Price in conquest points.
    pub cp: u32,
    /// The level LandSandBoat's menu marks it for (shown, not enforced).
    pub level: u8,
    /// The mission rank it needs.
    pub rank: Option<u8>,
    /// The nation's conquest standing it needs (1 first, 2 second or
    /// better).
    pub place: Option<u8>,
}

impl Offer {
    pub fn label(&self) -> String {
        name(self.item)
    }
    /// Whether it goes into the bag (an item of the catalog, or a piece of
    /// kept gear: `kept_gear`) rather than the crafting satchel.
    pub fn bag(&self) -> bool {
        crate::inventory::Item::decode(u32::from(self.item)).is_ok_and(|i| {
            i.kept_beside() || crate::crafting::item(self.item).is_none_or(|c| c.catalog)
        })
    }
}

/// Whether the engine has item `item`: an item of its catalog or a crafting
/// item (`crafting`, held in the crafting satchel).
pub fn carried(item: u16) -> bool {
    crate::inventory::Item::decode(u32::from(item)).is_ok() || crate::crafting::item(item).is_some()
}

/// An item's name: the catalog's, else the crafting table's.
pub fn name(item: u16) -> String {
    match crate::inventory::Item::decode(u32::from(item)) {
        Ok(i) => i.label().to_owned(),
        Err(_) => crate::crafting::item_name(item),
    }
}

fn opt(s: &str) -> Result<Option<u8>, String> {
    if s == "-" {
        return Ok(None);
    }
    s.parse()
        .map(Some)
        .map_err(|_| format!("conquest-stock value {s:?}"))
}

pub fn parse_stock(source: &str) -> Result<Vec<Offer>, String> {
    let mut out: Vec<Offer> = Vec::new();
    for line in source
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        let f: Vec<&str> = line.split('\t').collect();
        let [nation, option, item, cp, level, rank, place] = f[..] else {
            return Err(format!("conquest-stock row needs 7 columns: {line}"));
        };
        let bad = || format!("conquest-stock row: {line}");
        let offer = Offer {
            nation: match nation {
                "common" => None,
                n => Some(n.parse().map_err(|_| bad())?).filter(|n| *n <= 2),
            },
            option: option.parse().map_err(|_| bad())?,
            item: item.parse().map_err(|_| bad())?,
            cp: cp.parse().map_err(|_| bad())?,
            level: level.parse().map_err(|_| bad())?,
            rank: opt(rank)?,
            place: opt(place)?,
        };
        if nation != "common" && offer.nation.is_none() {
            return Err(bad());
        }
        if !STOCK_OPTIONS.contains(&i32::from(offer.option))
            || offer.cp == 0
            || offer.cp > MAX_POINTS
            || offer.level == 0
            || offer.level > 99
            || offer.rank.is_some_and(|r| r == 0 || r > 10)
            || offer.place.is_some_and(|p| p == 0 || p > 2)
            || !carried(offer.item)
        {
            return Err(bad());
        }
        if out
            .iter()
            .any(|o| o.nation == offer.nation && (o.option == offer.option || o.item == offer.item))
        {
            return Err(format!("conquest-stock duplicate row: {line}"));
        }
        out.push(offer);
    }
    for n in 0..3u8 {
        if out
            .iter()
            .filter(|o| o.nation.is_none_or(|x| x == n))
            .count()
            >= usize::from(WARP)
        {
            return Err("conquest-stock: too many rows for one guard".into());
        }
    }
    Ok(out)
}

/// The chair sets the guards' event lists by itself: named, never sold.
const CHAIR_SETS: std::ops::RangeInclusive<u32> = 6377..=6380;

/// The items the guards' event names in its rows and questions (the events
/// cache keeps their owned names).
pub fn message_items() -> Vec<u32> {
    let stock = stock().iter().map(|o| u32::from(o.item));
    let mut out: Vec<u32> = stock.chain(CHAIR_SETS).collect();
    out.sort_unstable();
    out.dedup();
    out
}

pub fn stock() -> &'static [Offer] {
    static T: OnceLock<Vec<Offer>> = OnceLock::new();
    T.get_or_init(|| parse_stock(STOCK_SOURCE).expect("LandSandBoat conquest-stock.tsv"))
}

/// What a guard of `nation` sells: the common rows, then the nation's, in
/// LandSandBoat's menu order. A row's place in this list is its Choice code.
pub fn offers(nation: u8) -> Vec<&'static Offer> {
    let mut v: Vec<&Offer> = stock()
        .iter()
        .filter(|o| o.nation.is_none_or(|n| n == nation))
        .collect();
    v.sort_by_key(|o| (o.nation.is_some(), o.option));
    v
}

/// The row of code `code` of a guard of `nation`.
pub fn offer(nation: u8, code: u8) -> Option<&'static Offer> {
    offers(nation).get(usize::from(code)).copied()
}

/// The guards' menu options that name a row of the stock.
pub const STOCK_OPTIONS: std::ops::Range<i32> = 32768..32945;

/// The parameters of a guard's conquest event (LandSandBoat's
/// `overseerOnTrigger`): whose guard it is, the three nations' standing (all
/// first: the engine keeps none), no supply run on offer (the engine has
/// none), and the character's rank, nation and points, from which the event
/// lists what it can buy. With all of them zero the event offers Signet and
/// a home point only.
pub fn event_params(guard: u8, nation: u8, rank: u8, points: u32) -> [i32; 8] {
    const NO_SUPPLIES: i32 = i32::MAX;
    let (n, own) = (i32::from(nation), guard == nation);
    let whose = match guard {
        EVERY_NATION => 65537 + 3 * 256 + 16 * n,
        g => [1, 17, 33][usize::from(g.min(2))] + if own { 0 } else { 7 * 256 },
    };
    // Both Alter Ego Extravaganzas (LandSandBoat's `getArg1`: twenty a
    // campaign in the third byte): the event hides its cipher rows without.
    const EXTRAVAGANZAS: i32 = 3 * 20 * 65536;
    [
        whose + EXTRAVAGANZAS,
        0,
        1 + 4 + 16,
        if guard == EVERY_NATION {
            0
        } else {
            NO_SUPPLIES
        },
        0,
        i32::from(rank) + 32 * n,
        points.min(i32::MAX as u32) as i32,
        0,
    ]
}

/// The server's word on row `option` of the guard's menu, asked before the
/// purchase is confirmed (LandSandBoat's `overseerOnEventUpdate`): whether
/// it can be equipped (ENGINE: always said to be), whether the points do not
/// reach, and the item. `params`: the event's own ([`event_params`]).
pub fn event_reply(params: [i32; 8], option: i32) -> Option<[i32; 8]> {
    if !STOCK_OPTIONS.contains(&option) {
        return None;
    }
    let nation = u8::try_from(params[5] / 32).ok()?;
    let (short, item) = by_option(nation, option).map_or((1, 0), |o| {
        (
            i32::from(params[6] < o.cp.min(i32::MAX as u32) as i32),
            i32::from(o.item),
        )
    });
    Some([2, short, item, 0, 0, 0, 0, 0])
}

/// The conquest event of an outpost's overseer of `nation` (0-2), the same
/// in every outpost (LandSandBoat's outpost guards).
pub fn outpost_event(nation: u8) -> u16 {
    [32763, 32761, 32759][usize::from(nation.min(2))]
}

/// Its parameters for a citizen of its own nation: a gate guard's, marked as
/// an outpost's (Signet and a home point, no stock).
pub fn outpost_params(nation: u8, rank: u8, points: u32) -> [i32; 8] {
    let mut params = event_params(nation, nation, rank, points);
    params[0] = 16 * i32::from(nation.min(2));
    params
}

/// Whether `zone`'s event `event` is a conquest guard's or an outpost
/// overseer's.
pub fn guard_event(zone: u16, event: u16) -> bool {
    crate::field_drops::guards()
        .iter()
        .any(|g| (g.zone, g.event) == (zone, event))
        || crate::warp_network::area_sites(zone).any(|s| {
            matches!(s.role, crate::warp_network::Role::Overseer(_, n)
                if outpost_event(n as u8) == event)
        })
}

/// The row a guard of `nation` sells under menu option `option`.
pub fn by_option(nation: u8, option: i32) -> Option<&'static Offer> {
    stock()
        .iter()
        .find(|o| i32::from(o.option) == option && o.nation.is_none_or(|n| n == nation))
}

pub fn parse_control(source: &str) -> Result<[u8; LAST_CONTROLLED as usize + 1], String> {
    let mut out = [u8::MAX; LAST_CONTROLLED as usize + 1];
    for line in source
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        let f: Vec<&str> = line.split('\t').collect();
        let [region, _name, owner] = f[..] else {
            return Err(format!("conquest-control row needs 3 columns: {line}"));
        };
        let bad = || format!("conquest-control row: {line}");
        let region: usize = region.parse().map_err(|_| bad())?;
        let owner: u8 = owner.parse().map_err(|_| bad())?;
        let slot = out.get_mut(region).ok_or_else(bad)?;
        if *slot != u8::MAX || owner > BEASTMEN {
            return Err(bad());
        }
        *slot = owner;
    }
    if out.contains(&u8::MAX) {
        return Err("conquest-control: every region 0-18 needs a row".into());
    }
    Ok(out)
}

/// ENGINE-AUTHORED: the fixed controlling nation of conquest region
/// `region` (0-2 a nation, [`BEASTMEN`]); the cities, Jeuno and the regions
/// outside the conquest are no nation's (`None`).
pub fn owner(region: u8) -> Option<u8> {
    static T: OnceLock<[u8; LAST_CONTROLLED as usize + 1]> = OnceLock::new();
    T.get_or_init(|| parse_control(CONTROL_SOURCE).expect("LandSandBoat conquest-control.tsv"))
        .get(usize::from(region))
        .copied()
}

/// The conquest points a defeat giving `exp` experience earns a character of
/// `nation` under Signet in `zone` (0 outside regions 0-22).
pub fn points(exp: u32, nation: u8, zone: u16) -> u32 {
    let region = crate::field_drops::region(zone);
    if region > LAST_REGION {
        return 0;
    }
    let percent = if owner(region) == Some(nation) {
        OWN_PERCENT
    } else {
        OTHER_PERCENT
    };
    (u64::from(exp) * u64::from(percent) / 100) as u32
}

/// The points an outpost warp costs: a tenth of its gil fee.
pub fn warp_points(gil_fee: u32) -> u32 {
    gil_fee / 10
}

/// What a conquest guard row is refused for, if it is: the rank it needs,
/// the points it costs (`rank`: the character's mission rank).
pub fn purchase_blocker(record: Record, nation: u8, rank: u8, offer: &Offer) -> Option<String> {
    if let Some(r) = offer.rank.filter(|r| rank < *r) {
        return Some(format!("Requires rank {r}"));
    }
    (record.points(nation) < offer.cp).then(|| format!("Requires {} conquest points", offer.cp))
}

/// A conquest line for the battle log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A defeat under Signet earned points (and the balance after).
    Earned { points: u32, total: u32 },
    /// A guard's row was bought (the item, its price).
    Bought { item: u16, cp: u32 },
    /// An outpost warp's points were spent.
    Warped { points: u32 },
    /// A purchase was refused.
    Refused(&'static str),
    /// A band's spent charges were given back.
    Recharged { item: u16, charges: u8, cp: u32 },
    /// Signet wore off.
    SignetOff,
    /// The Signet event ended with another answer: Signet not taken.
    Declined,
    /// The guard's home point answer (not modelled).
    HomePoint,
    /// Crystals were donated: how many, the rank points after, and the
    /// conquest points for what was over.
    Donated {
        crystals: u16,
        bar: u16,
        excess: u32,
    },
    /// The next mission needs more rank points.
    RankWanting { bar: u16, need: u16 },
}

impl Event {
    pub fn line(self) -> String {
        match self {
            Self::Earned { points, total } => {
                format!("You earn {points} conquest points ({total} in all).")
            }
            Self::Bought { item, cp } => {
                format!("Obtained: {} ({cp} conquest points).", name(item))
            }
            Self::Warped { points } => format!("You spend {points} conquest points on the warp."),
            Self::Refused(why) => why.into(),
            Self::Recharged { item, charges, cp } => format!(
                "{} is fully charged again: {charges} charges for {cp} conquest points.",
                name(item)
            ),
            Self::SignetOff => text::SIGNET_OFF.into(),
            Self::Declined => text::DECLINED.into(),
            Self::HomePoint => text::HOME_POINT.into(),
            Self::Donated {
                crystals,
                bar,
                excess,
            } => {
                let mut line = format!(
                    "You donate {crystals} crystals. Rank points {} {bar}/{}.",
                    crate::rank_points::bar(bar),
                    crate::rank_points::CAP
                );
                if excess > 0 {
                    line.push_str(&format!(" The rest becomes {excess} conquest points."));
                }
                line
            }
            Self::RankWanting { bar, need } => format!(
                "The next mission needs {need} rank points; you have {bar}. Donate crystals to a conquest guard of your nation."
            ),
        }
    }
}

/// Magic, rules identity, points, Signet, rank points, missions counted
/// ([`NO_RANK`]: no bar yet) and the week of the last band (0: none; a
/// build without bands wrote 0).
pub const RECORD_SIZE: usize = 32;
const MAGIC: &[u8; 4] = b"CNQ2";
/// The record of a build before rank points: the first 28 bytes.
pub const OLD_RECORD_SIZE: usize = 28;
const OLD_MAGIC: &[u8; 4] = b"CNQ1";
const NO_RANK: u8 = 0xff;

/// The character's conquest record: each nation's points and the Signet's
/// ticks left. Kept beside the save (`world_host::conquest`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    points: [u32; 3],
    signet: u32,
    /// The rank points and how many missions they count
    /// (`crate::rank_points`); `None` before the first one, and in a save
    /// from a build without them.
    rank: Option<(u16, u8)>,
    /// The Vana'diel week a band was last bought or recharged in, as
    /// [`week_mark`] writes it; 0 none.
    band: u8,
}

/// A Vana'diel week in one byte that is never 0.
fn week_mark(week: u32) -> u8 {
    (week % 255) as u8 + 1
}

impl Record {
    pub fn rank(self) -> Option<(u16, u8)> {
        self.rank
    }
    pub fn set_rank(&mut self, points: u16, counted: u8) {
        self.rank = Some((points.min(crate::rank_points::CAP), counted));
    }
    /// Whether a band was bought or recharged in Vana'diel week `week`.
    pub fn band_taken(self, week: u32) -> bool {
        self.band == week_mark(week)
    }
    pub fn take_band(&mut self, week: u32) {
        self.band = week_mark(week);
    }
    pub fn is_default(self) -> bool {
        self == Self::default()
    }
    /// `nation`'s points (0 for an unknown nation).
    pub fn points(self, nation: u8) -> u32 {
        self.points.get(usize::from(nation)).copied().unwrap_or(0)
    }
    /// Add `amount` to `nation`'s points (up to the cap); what was added.
    pub fn credit(&mut self, nation: u8, amount: u32) -> u32 {
        let Some(p) = self.points.get_mut(usize::from(nation)) else {
            return 0;
        };
        let next = p.saturating_add(amount).min(MAX_POINTS);
        let added = next - *p;
        *p = next;
        added
    }
    /// Spend `amount` of `nation`'s points: all or nothing.
    pub fn debit(&mut self, nation: u8, amount: u32) -> bool {
        let Some(p) = self.points.get_mut(usize::from(nation)) else {
            return false;
        };
        let Some(next) = p.checked_sub(amount) else {
            return false;
        };
        *p = next;
        true
    }
    pub fn signet(self) -> bool {
        self.signet > 0
    }
    /// The Signet's 60 Hz ticks left.
    pub fn signet_left(self) -> u32 {
        self.signet
    }
    /// Bestow Signet for `ticks` (a new Signet replaces the old).
    pub fn bestow(&mut self, ticks: u64) {
        self.signet = ticks.min(u64::from(MAX_SIGNET_TICKS)) as u32;
    }
    /// Take back a Signet just bestowed: the Signet `before` held (its
    /// ticks), the points left as they are.
    pub fn restore_signet(&mut self, before: Record) {
        self.signet = before.signet;
    }
    /// One 60 Hz tick; `true` when Signet wears off on it.
    pub fn tick(&mut self) -> bool {
        if self.signet == 0 {
            return false;
        }
        self.signet -= 1;
        self.signet == 0
    }
    pub fn validate(self) -> Result<(), String> {
        if self.points.iter().any(|p| *p > MAX_POINTS) || self.signet > MAX_SIGNET_TICKS {
            return Err("Invalid conquest record".into());
        }
        if self.rank.is_some_and(|(points, counted)| {
            points > crate::rank_points::CAP
                || usize::from(counted) > crate::rank_points::MISSIONS.len()
        }) {
            return Err("Invalid rank points".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(MAGIC);
        b[4..12].copy_from_slice(&identity().to_le_bytes());
        for (i, p) in self.points.iter().enumerate() {
            b[12 + 4 * i..16 + 4 * i].copy_from_slice(&p.to_le_bytes());
        }
        b[24..28].copy_from_slice(&self.signet.to_le_bytes());
        let (points, counted) = self.rank.unwrap_or((0, NO_RANK));
        b[28..30].copy_from_slice(&points.to_le_bytes());
        b[30] = counted;
        b[31] = self.band;
        b
    }
    /// A record of this build, or of one before rank points.
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let (magic, rules) = match b.len() {
            RECORD_SIZE => (MAGIC, identity()),
            OLD_RECORD_SIZE => (OLD_MAGIC, old_identity()),
            _ => return Err("Invalid conquest record extent".into()),
        };
        if &b[..4] != magic || u64::from_le_bytes(b[4..12].try_into().unwrap()) != rules {
            return Err("Invalid conquest record rules/header".into());
        }
        let u32_at = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let rank = match b.get(28..32) {
            None => None,
            Some([0, 0, NO_RANK, _]) => None,
            Some([low, high, counted, _]) => Some((u16::from_le_bytes([*low, *high]), *counted)),
            Some(_) => return Err("Invalid rank points".into()),
        };
        let r = Self {
            points: [u32_at(12), u32_at(16), u32_at(20)],
            signet: u32_at(24),
            rank,
            band: b.get(31).copied().unwrap_or(0),
        };
        r.validate()?;
        Ok(r)
    }
}

/// The record's rules: its layout and limits.
pub fn identity() -> u64 {
    crate::area::fingerprint(
        b"conquest-v2:points-per-nation:cap2147483647:signet-ticks-left:max14h:rank-points4000",
    )
}

/// The rules of a record from before rank points.
fn old_identity() -> u64 {
    crate::area::fingerprint(
        b"conquest-v1:points-per-nation:cap2147483647:signet-ticks-left:max14h",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stock_parses_and_every_item_is_carried() {
        let s = stock();
        assert_eq!(s.len(), 179);
        // The Trust ciphers of Rahal, Kukki-Chebukki and Makki-Chebukki:
        // every guard, 1000 points, into the bag; each teaches its alter
        // ego when traded (`crate::trust::CIPHERS`).
        for item in [10139, 10146, 10180] {
            let o = s.iter().find(|o| o.item == item).unwrap();
            assert!(o.nation.is_none() && o.bag() && o.cp == 1000);
            let i = crate::inventory::Item::decode(u32::from(item)).unwrap();
            assert!(crate::trust::cipher(i).is_some());
        }
        // The Scroll of Instant Warp and Royal Archer's Longbow (kept gear,
        // though its id is also a satchel material) go into the bag;
        // only the Scroll of Instant Reraise goes into the satchel.
        assert!(s
            .iter()
            .any(|o| o.item == 4181 && o.nation.is_none() && o.bag()));
        assert!(s
            .iter()
            .any(|o| o.item == 17167 && o.nation == Some(0) && o.bag()));
        assert!(crate::crafting::satchel_item(17167));
        assert!(s.iter().all(|o| o.bag() == (o.item != 4182)));
        for shield in [12336, 12312, 12313, 12337] {
            assert!(s.iter().any(|o| o.item == shield));
        }
        // Every piece of gear is kept gear with LandSandBoat's level.
        let gear = s
            .iter()
            .filter_map(|o| crate::inventory::Item::decode(u32::from(o.item)).ok())
            .filter(|i| crate::kept_gear::is_gear(*i))
            .count();
        assert_eq!(gear, 172);
        for n in 0..3 {
            let o = offers(n);
            assert!(o.len() < usize::from(WARP));
            for (code, row) in o.iter().enumerate() {
                assert_eq!(offer(n, code as u8), Some(*row));
                assert!(row.nation.is_none_or(|x| x == n));
                assert!(!row.label().starts_with("item "), "{}", row.item);
            }
        }
        // A malformed row, a duplicate, an item the engine lacks: refused.
        assert!(parse_stock("common\t32928\t4182\t7\t1\t-").is_err());
        assert!(parse_stock("0\t32768\t4182\t7\t1\t11\t-").is_err());
        assert!(parse_stock("4\t32768\t4182\t7\t1\t-\t-").is_err());
        assert!(parse_stock("0\t32768\t6380\t7\t1\t-\t-").is_err());
        let one = "common\t32929\t4181\t10\t1\t-\t-";
        assert!(parse_stock(one).is_ok());
        assert!(parse_stock(&format!("{one}\n{one}")).is_err());
    }

    /// The guards' event is told whose guard it is, the character's rank,
    /// nation and points, and answers each row with its item and whether the
    /// points reach (LandSandBoat's `overseerOnTrigger` and
    /// `overseerOnEventUpdate` values).
    #[test]
    fn the_guards_event_lists_the_stock() {
        const CIPHERS: i32 = 60 << 16;
        let own = event_params(1, 1, 5, 5000);
        assert_eq!(own, [17 + CIPHERS, 0, 21, i32::MAX, 0, 37, 5000, 0]);
        assert_eq!(event_params(1, 0, 5, 5000)[0], 17 + 7 * 256 + CIPHERS);
        assert_eq!(event_params(EVERY_NATION, 1, 5, 5000)[0], 66321 + CIPHERS);
        for n in 0..3 {
            let p = event_params(n, n, 10, i32::MAX as u32);
            for o in offers(n) {
                let r = event_reply(p, i32::from(o.option)).unwrap();
                assert_eq!(r[..3], [2, 0, i32::from(o.item)]);
            }
        }
        // 5000 points do not buy the 8000-point rows; a chair set the engine
        // lacks is out of reach; Signet is not a row.
        let row = stock()
            .iter()
            .find(|o| o.nation == Some(1) && o.cp == 8000)
            .unwrap();
        assert_eq!(event_reply(own, i32::from(row.option)).unwrap()[1], 1);
        assert_eq!(event_reply(own, 32940).unwrap()[..3], [2, 1, 0]);
        assert_eq!(event_reply(own, 1), None);
        assert!(guard_event(234, 32761) && !guard_event(234, 32760));
    }

    #[test]
    fn control_is_landsandboats_starting_owners() {
        assert_eq!(owner(0), Some(0)); // Ronfaure: San d'Oria
        assert_eq!(owner(3), Some(1)); // Gustaberg: Bastok
        assert_eq!(owner(5), Some(2)); // Sarutabaruta: Windurst
        assert_eq!(owner(10), Some(2)); // Qufim Island: Windurst
        assert_eq!(owner(8), Some(BEASTMEN)); // Fauregandi
        assert_eq!(owner(19), None); // San d'Oria itself
        assert!(parse_control("0\tRONFAURE\t0").is_err());
        assert!(parse_control("0\tRONFAURE\t4").is_err());
        let full = CONTROL_SOURCE.to_string();
        assert!(parse_control(&format!("{full}\n0\tRONFAURE\t0")).is_err());
    }

    #[test]
    fn a_defeat_earns_ten_percent_at_home_and_fifteen_elsewhere() {
        // West Ronfaure (region 0, San d'Oria's).
        assert_eq!(points(200, 0, 100), 20);
        assert_eq!(points(200, 1, 100), 30);
        // North Gustaberg (region 3, Bastok's).
        assert_eq!(points(200, 1, 106), 20);
        // Beaucedine Glacier (region 8, the beastmen's).
        assert_eq!(points(200, 0, 111), 30);
        // Southern San d'Oria (region 19, a city): no nation's.
        assert_eq!(points(200, 0, 230), 30);
        // Wajaom Woodlands (Aht Urhgan) and Abyssea: none.
        assert_eq!(points(200, 0, 51), 0);
        assert_eq!(points(200, 0, 15), 0);
        assert_eq!(warp_points(350), 35);
    }

    #[test]
    fn the_record_keeps_points_and_signet_and_refuses_damage() {
        let mut r = Record::default();
        assert!(r.is_default());
        assert_eq!(r.credit(1, 500), 500);
        assert_eq!(r.credit(3, 500), 0);
        assert!(!r.debit(1, 501));
        assert!(r.debit(1, 200));
        assert_eq!(r.points(1), 300);
        assert_eq!(r.points(0), 0);
        r.bestow(3);
        assert!(r.signet());
        assert!(!r.tick());
        assert!(!r.tick());
        assert!(r.tick());
        assert!(!r.signet());
        assert!(!r.tick());
        r.bestow(u64::MAX);
        assert_eq!(r.signet_left(), MAX_SIGNET_TICKS);
        let mut capped = Record::default();
        capped.credit(0, MAX_POINTS);
        assert_eq!(capped.credit(0, 1), 0);
        let b = r.encode();
        assert_eq!(Record::decode(&b).unwrap(), r);
        // The week of the last band is kept; a record without one reads 0.
        assert_eq!(b[31], 0);
        let mut banded = r;
        banded.take_band(254);
        assert!(banded.band_taken(254) && !banded.band_taken(255) && !r.band_taken(0));
        assert_eq!(Record::decode(&banded.encode()).unwrap(), banded);
        let mut only = Record::default();
        only.take_band(0);
        assert!(!only.is_default() && Record::decode(&only.encode()).unwrap() == only);
        for i in 0..12 {
            let mut bad = b;
            bad[i] ^= 1;
            assert!(Record::decode(&bad).is_err(), "byte {i}");
        }
        let mut over = b;
        over[24..28].copy_from_slice(&(MAX_SIGNET_TICKS + 1).to_le_bytes());
        assert!(Record::decode(&over).is_err());
        assert!(Record::decode(&b[..27]).is_err());
    }

    #[test]
    fn purchases_need_the_rank_and_the_points() {
        let row = Offer {
            nation: Some(0),
            option: 32800,
            item: 4182,
            cp: 4000,
            level: 30,
            rank: Some(3),
            place: None,
        };
        let mut r = Record::default();
        r.credit(0, 3999);
        assert_eq!(
            purchase_blocker(r, 0, 2, &row).as_deref(),
            Some("Requires rank 3")
        );
        assert_eq!(
            purchase_blocker(r, 0, 3, &row).as_deref(),
            Some("Requires 4000 conquest points")
        );
        r.credit(0, 1);
        assert_eq!(purchase_blocker(r, 0, 3, &row), None);
        assert!(purchase_blocker(r, 1, 3, &row).is_some());
    }
}
