//! Monsters' pets: which monster is whose pet, when a master calls its
//! pet, and what becomes of a pet when its master falls.
//!
//! `content/lsb/mob-pets.tsv` names each master and its pet by their owned
//! monster ids (LandSandBoat's `mob_pets` rows, and the pets its scripts
//! call: Jailer of Justice's Qn'xzomit, the Detectors' Caretakers), the
//! pet's fate, from the master's main job as LandSandBoat runs it, and the
//! master's call (read as a behaviour reference; no code copied):
//!
//! - [`Fate::Falls`]: a summoner's pet falls with its master, at once, as
//!   the master falls (also a fall that raises the master,
//!   `crate::monster_reraise`, since the master did fall). A pet that was
//!   fighting the character ends its fight fallen; its fall pays nothing
//!   (no EXP, no drop, no defeat rule: LandSandBoat gives a Limbus pet no
//!   EXP, as every monster of a battlefield, and its drop rate is nil). A
//!   Detector's Caretaker, which LandSandBoat despawns with it, falls so.
//! - [`Fate::Stays`]: any other master's pet fights on; once it is out of
//!   its fight while its master is down, it leaves without a fall
//!   (LandSandBoat despawns a disengaged pet whose master is dead).
//! - [`Call`]: a Limbus sector's pets are called by the sector's own fight
//!   rules (`crate::limbus_sectors`); any other master calls its pets by
//!   its call rule: a first call so many seconds into its fight with the
//!   character, then again so many seconds after its last call while one
//!   of its pets is not up, at most so many calls a fight, and (a
//!   dragoon's Call Wyvern) only at or below a percent of its HP. Each
//!   call stands the master's first pet (table order) that is not up. Such
//!   a pet is a quest monster (`crate::quest_spawns`, caller `pet`): it
//!   joins the area unseen while its master stands there and stands beside
//!   its master as it is called, set on the character (a master that
//!   joins the area brings its pets with it: a Limbus master a crate
//!   rouses, Central Temenos 4th Floor's Koo Buzu). Head Wind's two pets
//!   are instead opponents of their masters' battlefield ([`opponent`]):
//!   staged with it, hidden until called, woken afresh at each call, and
//!   no condition of its win (`battlefield::Battlefield::must_fall`).
//! - Waves ([`Call::wave`]): a wave call stands several pets at each call,
//!   the master's next wave of its call rows (table order), whether or not
//!   its earlier pets stand; its rows are exactly its most calls' waves.
//!   A follow-up call ([`Then`], `then` rows after the master's call rows,
//!   which may name their pets again) comes once the call rule has made
//!   its most calls, so many seconds after the last and then every so many
//!   seconds, and stands so many of its pets not up by how many of them
//!   stand. Jailer of Love (LandSandBoat's `Jailer_of_Love.lua`, a
//!   behaviour reference) calls his 27 minions so: eight waves of three
//!   every 150 seconds from 150 seconds into his fight, then his Ru'phuabo
//!   300 seconds after the last wave and every 150 seconds, three while
//!   none or three stand, one to three while one does, one while two do.
//!   Not carried: his regen and its cut after nine Qn'xzomit and nine
//!   Qn'hpemde fall (the engine's monsters have no regen nor magic damage
//!   mods); ENGINE-AUTHORED: the minions stand beside him at once
//!   (LandSandBoat: 4 m from him after a 3-second cast, the follow-up's
//!   beside the character) and the one-to-three draw is the engine's.
//!
//! The field masters the engine places (LandSandBoat's `mob_pets` rows of
//! its Goblin, Gigas, Vanguard and Kindred beastmasters, its Yagudo,
//! Tonberry, Demon, Vanguard and Kindred summoners, its Kindred, Vanguard,
//! Sahagin and Orc dragoons with LandSandBoat's job special, and the Sea's
//! Aerns) are a generated block of the table (`scripts/field-pets.py`):
//! a beastmaster's Call Beast and a summoner's summoning spell as it
//! engages and again 70 seconds after while its pet is not up, a dragoon's
//! Call Wyvern once a fight at half its HP or below; a summoner's pet falls
//! with it.
//!
//! An Assault mission's `pet` rows (`crate::assault`: its monsters' pets,
//! in this table's words) are read after the table's own, as one table.
//!
//! The table is read at start-up and refuses a row it does not understand,
//! a repeated pet (but a follow-up row's pet among its master's call rows,
//! with their fate), a master that is its own pet, an id that names no
//! monster, a master with two calls or two follow-up calls, a follow-up
//! call of no bounded call rule, a call row after its master's follow-up
//! rows, a wave call whose rows are not its waves, a content-called pet
//! that is no Limbus monster and a called pet that is no `pet` quest
//! monster. The link
//! is general: the authority (`authority::monster_pet_actions`) answers any
//! master's fall and call, whatever content stands it. [`Session`] holds
//! the falls not yet answered, the pets left behind, the masters' calls in
//! their fights and the pets they called; it is never saved (a restore or
//! an arrival clears it, and a save sends the called pets away with every
//! quest monster).
//!
//! ENGINE-AUTHORED: the pet falls one authority tick after its master (the
//! fall is answered at the start of the next tick, when no fight is being
//! resolved); a pet that stands but is not fighting the character leaves
//! at once without a fall (as a Limbus struck monster does). A master calls
//! only in a fight with the character, its seconds counted from its
//! engagement (a beastmaster's Call Beast, which LandSandBoat also uses
//! while it roams, first as it engages); its next call counts from its
//! last call (LandSandBoat's Call Wyvern from its last use too, Jailer of
//! Justice's from his last call). Once a master stands out of its fight,
//! its call ends: a falling pet leaves at once, a staying one once out of
//! its own fight (LandSandBoat despawns a Detector's Caretaker at once and
//! lets other pets follow their master). The field masters: a beastmaster
//! and a summoner call as they engage (LandSandBoat's call also while they
//! roam, so their pets stand before the fight there), again 70 seconds
//! after their last call; a dragoon calls once a fight at half its HP or
//! below (LandSandBoat's job special: once at a random 40 to 60 percent,
//! its two-hour cool-down carrying over to its next fight); their pets
//! take the ordinary field level profile whole (LandSandBoat gives a
//! monster's pet 30 percent of the HP it computes) at the top of
//! LandSandBoat's pet level range.
use std::sync::OnceLock;

/// The table (`content/lsb/mob-pets.tsv`).
pub const SOURCE: &str = include_str!("../content/lsb/mob-pets.tsv");

const MAGIC: &str = "FFXI_MOB_PETS 2";

/// Authority ticks a second.
const SECOND: u64 = 60;

/// The longest a call rule may wait, in seconds (ten minutes).
pub const MAX_SECONDS: u16 = 600;

/// What becomes of a pet when its master falls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    /// It falls with its master (a summoner's).
    Falls,
    /// It fights on, and leaves once out of its fight while its master is
    /// down.
    Stays,
}

/// When a master calls its pets in its fight with the character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Call {
    /// Seconds into the fight of the first call (0: as it engages).
    pub first: u16,
    /// Seconds after a call before the next; `None`: no other call.
    pub again: Option<u16>,
    /// The most calls a fight; `None`: no bound.
    pub most: Option<u8>,
    /// The master calls only at or below this percent of its HP; `None`:
    /// at any HP.
    pub hp: Option<u8>,
    /// A wave call: each call stands this many pets at once, the master's
    /// next wave (its call rows' pets in table order, so many a wave),
    /// whether or not its earlier pets stand; `None`: each call stands its
    /// first pet that is not up.
    pub wave: Option<u8>,
}

/// The most pets one wave or follow-up call stands.
pub const MAX_WAVE: u8 = 8;

/// The longest survivors' list of a follow-up call.
const MAX_COUNTS: usize = 8;

/// A follow-up call (`then:AFTER/AGAIN:COUNTS`): once its call rule has
/// made its last call (the rule's most), the master calls from its
/// follow-up pets, AFTER seconds after that last call and again every
/// AGAIN seconds, how many by how many of them stand (Jailer of Love's
/// Ru'phuabo after his waves).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Then {
    /// Seconds after the master's last call of its rule of the first
    /// follow-up call.
    pub after: u16,
    /// Seconds after a follow-up call of the next.
    pub again: u16,
    /// By how many follow-up pets stand (the index), the least and most
    /// it calls (drawn between them); past the list it calls none.
    counts: [(u8, u8); MAX_COUNTS],
    len: u8,
}

impl Then {
    fn parse(s: &str) -> Option<Self> {
        let (timing, list) = s.strip_prefix("then:")?.split_once(':')?;
        let (after, again) = timing.split_once('/')?;
        let seconds = |s: &str| {
            (!s.starts_with('+'))
                .then(|| s.parse::<u16>().ok())
                .flatten()
                .filter(|n| (1..=MAX_SECONDS).contains(n))
        };
        let (after, again) = (seconds(after)?, seconds(again)?);
        let n = |s: &str| {
            (!s.starts_with('+'))
                .then(|| s.parse::<u8>().ok())
                .flatten()
                .filter(|n| *n <= MAX_WAVE)
        };
        let mut counts = [(0, 0); MAX_COUNTS];
        let mut len = 0u8;
        for c in list.split(',') {
            let (least, most) = match c.split_once('-') {
                Some((a, b)) => (n(a)?, n(b)?),
                None => (n(c)?, n(c)?),
            };
            if least > most || usize::from(len) >= MAX_COUNTS {
                return None;
            }
            counts[usize::from(len)] = (least, most);
            len += 1;
        }
        Some(Self {
            after,
            again,
            counts,
            len,
        })
    }
    /// The least and most pets a follow-up call stands while `up` of the
    /// follow-up pets stand (none past the list).
    pub fn count(&self, up: usize) -> (u8, u8) {
        self.counts[..usize::from(self.len)]
            .get(up)
            .copied()
            .unwrap_or((0, 0))
    }
}

impl Call {
    fn parse(s: &str) -> Option<Self> {
        let (s, hp) = match s.split_once('@') {
            Some((rule, hp)) => (
                rule,
                Some(
                    (!hp.starts_with('+'))
                        .then(|| hp.parse::<u8>().ok())
                        .flatten()
                        .filter(|h| (1..=100).contains(h))?,
                ),
            ),
            None => (s, None),
        };
        let (rule, most, wave) = match s.split_once('x') {
            Some((rule, most)) => {
                let (most, wave) = match most.split_once('w') {
                    Some((most, w)) => (
                        most,
                        Some(
                            (!w.starts_with('+'))
                                .then(|| w.parse::<u8>().ok())
                                .flatten()
                                .filter(|w| (2..=MAX_WAVE).contains(w))?,
                        ),
                    ),
                    None => (most, None),
                };
                let most = (!most.starts_with('+'))
                    .then(|| most.parse::<u8>().ok())
                    .flatten()
                    .filter(|m| *m > 0)?;
                (rule, Some(most), wave)
            }
            None => (s, None, None),
        };
        let (first, again) = rule.split_once('/')?;
        let seconds = |s: &str| {
            (!s.starts_with('+'))
                .then(|| s.parse::<u16>().ok())
                .flatten()
                .filter(|n| *n <= MAX_SECONDS)
        };
        let first = seconds(first)?;
        let again = match again {
            "-" => None,
            a => Some(seconds(a).filter(|a| *a > 0)?),
        };
        Some(Self {
            first,
            again,
            most,
            hp,
            wave,
        })
    }
    /// Whether the rule lets a master at `percent` of its HP call.
    pub fn allows(&self, percent: u8) -> bool {
        self.hp.is_none_or(|h| percent <= h)
    }
}

/// One row: a master, its pet, the pet's fate and the master's call
/// (`None`: its content calls it). A follow-up row (`then`) names a pet of
/// the master's follow-up call; its `call` is the master's call rule, which
/// its follow-up call comes after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub master: u32,
    pub pet: u32,
    pub fate: Fate,
    pub call: Option<Call>,
    pub then: Option<Then>,
}

fn hex(s: &str) -> Option<u32> {
    (s.len() == 8 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| u32::from_str_radix(s, 16).ok())
        .flatten()
        .filter(|id| *id != 0)
}

/// What the parser asks of an id.
struct Known {
    /// Whether an id names a monster.
    monster: fn(u32) -> bool,
    /// Whether an id names a `pet` quest monster.
    called: fn(u32) -> bool,
    /// Whether an id names a Limbus sector's monster.
    limbus: fn(u32) -> bool,
    /// Whether a pet and its master are opponents of one battlefield
    /// (Head Wind's Shikaree and their pets).
    opponents: fn(u32, u32) -> bool,
}

/// The rows of `text`.
fn parse(text: &str, known: &Known) -> Result<Vec<Row>, String> {
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some(MAGIC) {
        return Err(format!("mob pets table: expected {MAGIC:?}"));
    }
    let mut rows: Vec<Row> = Vec::new();
    for line in lines {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("mob pets row {line:?}: {what}");
        let words: Vec<&str> = line.split('\t').collect();
        let [master, pet, fate, call] = words[..] else {
            return Err(bad("expected four columns"));
        };
        let master = hex(master).ok_or_else(|| bad("master"))?;
        let pet = hex(pet).ok_or_else(|| bad("pet"))?;
        let fate = match fate {
            "falls" => Fate::Falls,
            "stays" => Fate::Stays,
            _ => return Err(bad("fate")),
        };
        // A follow-up row comes after its master's call rows and takes
        // their call; its pet may also be one of those rows' (a wave's).
        let then = if call.starts_with("then:") {
            Some(Then::parse(call).ok_or_else(|| bad("follow-up call"))?)
        } else {
            None
        };
        let call = match (call, then) {
            (_, Some(t)) => {
                let Some(main) = rows.iter().find(|r| r.master == master && r.then.is_none())
                else {
                    return Err(bad("a follow-up call of no call rule"));
                };
                let c = main.call.filter(|c| c.most.is_some());
                if c.is_none() {
                    return Err(bad("a follow-up call after a call with no most"));
                }
                if rows
                    .iter()
                    .any(|r| r.master == master && r.then.is_some_and(|o| o != t))
                {
                    return Err(bad("a master with two follow-up calls"));
                }
                c
            }
            ("-", None) => None,
            (c, None) => Some(Call::parse(c).ok_or_else(|| bad("call"))?),
        };
        if master == pet {
            return Err(bad("a master is not its own pet"));
        }
        // A master and its pet stand in one zone (the id's zone bits).
        if master >> 12 != pet >> 12 {
            return Err(bad("master and pet in different zones"));
        }
        if rows.iter().any(|r| {
            r.pet == pet
                && !(then.is_some() && r.then.is_none() && r.master == master && r.fate == fate)
        }) {
            return Err(bad("repeated pet"));
        }
        if then.is_none() && rows.iter().any(|r| r.master == master && r.then.is_some()) {
            return Err(bad("a call row after its master's follow-up rows"));
        }
        if rows.iter().any(|r| r.pet == master || r.master == pet) {
            return Err(bad("a pet is no master"));
        }
        if rows.iter().any(|r| r.master == master && r.call != call) {
            return Err(bad("a master with two calls"));
        }
        if !(known.monster)(master) || !(known.monster)(pet) {
            return Err(bad("no monster of that id"));
        }
        // A content-called pet is a Limbus sector's; a called one a `pet`
        // quest monster, or an opponent of its master's battlefield.
        let opponent = (known.opponents)(pet, master);
        let fits = match call {
            None => (known.limbus)(pet) && !(known.called)(pet) && !opponent,
            Some(_) => ((known.called)(pet) != opponent) && !(known.limbus)(pet),
        };
        if !fits {
            return Err(bad("a pet its call does not stand"));
        }
        rows.push(Row {
            master,
            pet,
            fate,
            call,
            then,
        });
    }
    if rows.is_empty() {
        return Err("mob pets table: no rows".into());
    }
    // A wave call's rows are exactly its waves: its most times its wave.
    for r in &rows {
        let Some((most, wave)) = r.call.and_then(|c| Some((c.most?, c.wave?))) else {
            continue;
        };
        let mine = rows
            .iter()
            .filter(|o| o.master == r.master && o.then.is_none())
            .count();
        if mine != usize::from(most) * usize::from(wave) {
            return Err(format!(
                "mob pets master {:08x}: {mine} call rows are not {most} waves of {wave}",
                r.master
            ));
        }
    }
    Ok(rows)
}

/// Whether `id` names a monster: a quest or field monster, or an opponent
/// the engine stages itself ([`staged`]).
fn monster(id: u32) -> bool {
    crate::quest_spawns::spawn(id).is_some()
        || crate::field_spawns::spawn(id).is_some()
        || staged(id)
}

/// Whether `id` is an opponent the engine stages itself in its zone (the
/// id's zone bits): a Zilart or Promathia battlefield's opponent, or a
/// Zilart, Promathia or Aht Urhgan chapter one field hostile.
pub fn staged(id: u32) -> bool {
    staged_name(id).is_some()
}

/// The name of staged opponent `id` ([`staged`]).
pub fn staged_name(id: u32) -> Option<&'static str> {
    let zone = ((id >> 12) & 0xfff) as u16;
    crate::zilart_zones::battlefield_foes(zone)
        .iter()
        .chain(crate::zilart_zones::hostiles(zone))
        .chain(crate::promathia_zones::arena_opponents(zone))
        .chain(crate::promathia_zones::field_hostiles(zone))
        .chain(crate::aht_urhgan_zones::field_hostiles(zone))
        .find(|h| h.id == id)
        .map(|h| h.name)
}

fn called_pet(id: u32) -> bool {
    crate::quest_spawns::spawn(id).is_some_and(|s| s.caller == crate::quest_spawns::Caller::Pet)
}

fn limbus(id: u32) -> bool {
    crate::limbus_sectors::mob(id).is_some()
}

/// Whether `pet` and `master` are opponents of one Promathia battlefield.
fn opponents(pet: u32, master: u32) -> bool {
    crate::battlefield::PROMATHIA
        .iter()
        .any(|b| b.opponent(pet).is_some() && b.opponent(master).is_some())
}

fn owned() -> Known {
    Known {
        monster,
        called: called_pet,
        limbus,
        opponents,
    }
}

/// Whether called pet `id` is an opponent of its master's battlefield (it
/// stands in its area's population, hidden until its master calls it),
/// not a `pet` quest monster.
pub fn opponent(id: u32) -> bool {
    called(id) && crate::quest_spawns::spawn(id).is_none()
}

/// The table's text, and after it the Assault missions' `pet` rows in
/// its words (`crate::assault`: their monsters' pets, fates and calls).
fn text() -> String {
    let mut t = SOURCE.to_owned();
    if !t.ends_with('\n') {
        t.push('\n');
    }
    for p in crate::assault::pets() {
        t.push_str(&format!(
            "{:08x}\t{:08x}\t{}\t{}\n",
            p.master, p.pet, p.fate, p.call
        ));
    }
    t
}

/// Every row, in table order (the Assault missions' last).
pub fn rows() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| {
        parse(&text(), &owned()).expect("content/lsb/mob-pets.tsv and assault.tsv's pets")
    })
}

/// Validate the table (start-up): its rows, and every `pet` quest monster
/// is a called pet of a row.
pub fn validate() -> Result<(), String> {
    let rows = parse(&text(), &owned())?;
    let table = crate::quest_spawns::table()?;
    for s in table
        .iter()
        .filter(|s| s.caller == crate::quest_spawns::Caller::Pet)
    {
        if !rows.iter().any(|r| r.pet == s.id && r.call.is_some()) {
            return Err(format!("pet quest monster {:#010x} has no master", s.id));
        }
    }
    Ok(())
}

/// The rows of each master and of each pet (indices into [`rows`]), so the
/// authority's per-tick lookups stay cheap with the field masters' rows.
struct Index {
    /// Each master's pets, each once (its first row), table order.
    masters: std::collections::HashMap<u32, Vec<usize>>,
    /// Each master's call rows (not its follow-up rows), table order.
    calls: std::collections::HashMap<u32, Vec<usize>>,
    /// Each master's follow-up rows, table order.
    thens: std::collections::HashMap<u32, Vec<usize>>,
    pets: std::collections::HashMap<u32, usize>,
}

fn index() -> &'static Index {
    static INDEX: OnceLock<Index> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut index = Index {
            masters: Default::default(),
            calls: Default::default(),
            thens: Default::default(),
            pets: Default::default(),
        };
        for (i, r) in rows().iter().enumerate() {
            let rows = if r.then.is_some() {
                &mut index.thens
            } else {
                &mut index.calls
            };
            rows.entry(r.master).or_default().push(i);
            if let std::collections::hash_map::Entry::Vacant(e) = index.pets.entry(r.pet) {
                e.insert(i);
                index.masters.entry(r.master).or_default().push(i);
            }
        }
        index
    })
}

/// Pet `id`'s row (its first).
fn pet_row(id: u32) -> Option<&'static Row> {
    index().pets.get(&id).map(|&i| &rows()[i])
}

fn pets_in(
    rows_of: &'static std::collections::HashMap<u32, Vec<usize>>,
    id: u32,
) -> impl Iterator<Item = (u32, Fate)> {
    rows_of
        .get(&id)
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|&i| (rows()[i].pet, rows()[i].fate))
}

/// Master `id`'s pets, each once with its fate (table order).
pub fn pets_of(id: u32) -> impl Iterator<Item = (u32, Fate)> {
    pets_in(&index().masters, id)
}

/// The pets master `id`'s call rule stands (its call rows, table order:
/// a wave call's waves in turn).
pub fn called_by(id: u32) -> impl Iterator<Item = u32> {
    pets_in(&index().calls, id).map(|(p, _)| p)
}

/// Master `id`'s follow-up call and its follow-up pets (table order).
pub fn then_of(id: u32) -> Option<(Then, impl Iterator<Item = u32>)> {
    let first = *index().thens.get(&id)?.first()?;
    Some((
        rows()[first].then?,
        pets_in(&index().thens, id).map(|(p, _)| p),
    ))
}

/// Pet `id`'s master.
pub fn master_of(id: u32) -> Option<u32> {
    pet_row(id).map(|r| r.master)
}

/// Master `id`'s call, if it calls its pets itself.
pub fn call_of(id: u32) -> Option<Call> {
    let first = *index().calls.get(&id)?.first()?;
    rows()[first].call
}

/// Pet `id`'s fate, if it is a pet.
pub fn fate_of(id: u32) -> Option<Fate> {
    pet_row(id).map(|r| r.fate)
}

/// Whether `id` is a pet its master calls itself (a `pet` quest monster).
pub fn called(id: u32) -> bool {
    pet_row(id).is_some_and(|r| r.call.is_some())
}

/// The most masters' falls, pets left behind, masters' fights and called
/// pets the session holds at once (an area holds at most
/// `area::MAX_ACTORS` actors).
pub const MAX_HELD: usize = crate::area::MAX_ACTORS;

/// A master's call in its fight with the character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Fight {
    master: u32,
    /// The tick it engaged.
    since: u64,
    /// The tick of its last call.
    last: Option<u64>,
    /// Its calls this fight (a wave call's waves).
    calls: u8,
    /// The tick of its last follow-up call.
    then: Option<u64>,
}

/// The session's masters' falls not yet answered, the pets left behind,
/// the masters' calls in their fights and the pets they called (never
/// saved).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Session {
    fallen: Vec<u32>,
    orphans: Vec<u32>,
    fights: Vec<Fight>,
    up: Vec<u32>,
    /// A join of this area's called pets failed.
    stranded: bool,
    /// The pets no floor beside their masters bore as they joined: they
    /// stay out of this area.
    unplaced: Vec<u32>,
}

impl Session {
    /// Monster `id` fell: when it is a master, its fall waits to be
    /// answered (and its call ends); when it is a called pet, it is no
    /// longer up. `true` when a master's fall was held.
    pub fn fell(&mut self, id: u32) -> bool {
        self.dismiss(id);
        self.fights.retain(|f| f.master != id);
        if pets_of(id).next().is_none() || self.fallen.contains(&id) {
            return false;
        }
        if self.fallen.len() >= MAX_HELD {
            return false;
        }
        self.fallen.push(id);
        true
    }
    /// The masters' falls to answer now (taken off the list).
    pub fn take_fallen(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.fallen)
    }
    /// Pet `id` is left behind fighting (its master fell; it stays).
    pub fn leave_behind(&mut self, id: u32) {
        if !self.orphans.contains(&id) && self.orphans.len() < MAX_HELD {
            self.orphans.push(id);
        }
    }
    /// The pets left behind.
    pub fn orphans(&self) -> &[u32] {
        &self.orphans
    }
    /// Pet `id` is no longer left behind (it left, fell or its master
    /// stands again).
    pub fn settle(&mut self, id: u32) {
        self.orphans.retain(|p| *p != id);
    }
    /// Whether called pet `id` is up (its master's call holds).
    pub fn up(&self, id: u32) -> bool {
        self.up.contains(&id)
    }
    /// The called pets up.
    pub fn called(&self) -> &[u32] {
        &self.up
    }
    /// Whether a join of this area's called pets failed.
    pub fn stranded(&self) -> bool {
        self.stranded
    }
    /// A join of this area's called pets failed: it is not tried again
    /// until the next arrival.
    pub fn strand(&mut self) {
        self.stranded = true;
    }
    /// No floor beside its master bore called pet `id`: it stays out of
    /// this area until the next arrival.
    pub fn unplace(&mut self, id: u32) {
        if !self.unplaced.contains(&id) && self.unplaced.len() < MAX_HELD {
            self.unplaced.push(id);
        }
    }
    /// Whether called pet `id` stays out of this area.
    pub fn unplaced(&self, id: u32) -> bool {
        self.unplaced.contains(&id)
    }
    /// Called pet `id` is no longer up (it fell or left).
    pub fn dismiss(&mut self, id: u32) {
        self.up.retain(|p| *p != id);
        self.settle(id);
    }
    /// Master `id` fights the character at tick `now` (its fight is
    /// counted from the first such tick). `false` when it calls nothing
    /// itself.
    pub fn fights(&mut self, id: u32, now: u64) -> bool {
        if call_of(id).is_none() {
            return false;
        }
        if !self.fights.iter().any(|f| f.master == id) && self.fights.len() < MAX_HELD {
            self.fights.push(Fight {
                master: id,
                since: now,
                last: None,
                calls: 0,
                then: None,
            });
        }
        true
    }
    /// Master `id` is out of its fight: its call ends.
    pub fn quiet(&mut self, id: u32) {
        self.fights.retain(|f| f.master != id);
    }
    /// Whether master `id`'s call is due at tick `now` (in its fight, by
    /// its rule).
    pub fn due(&self, id: u32, now: u64) -> bool {
        let (Some(call), Some(f)) = (call_of(id), self.fights.iter().find(|f| f.master == id))
        else {
            return false;
        };
        if call.most.is_some_and(|m| f.calls >= m) {
            return false;
        }
        match f.last {
            None => now.saturating_sub(f.since) >= u64::from(call.first) * SECOND,
            Some(last) => call
                .again
                .is_some_and(|a| now.saturating_sub(last) >= u64::from(a) * SECOND),
        }
    }
    /// Master `id` calls pet `pet` at tick `now`: the pet is up and the
    /// call counted. `false` when nothing was called (not a pet of its, or
    /// already up).
    pub fn call(&mut self, id: u32, pet: u32, now: u64) -> bool {
        self.stand(id, pet) && self.count(id, now)
    }
    /// Master `id`, in its fight, stands its pet `pet` (a wave's or a
    /// follow-up call's, the call counted apart): the pet is up. `false`
    /// when nothing stood (not a pet of its, already up, no fight).
    pub fn stand(&mut self, id: u32, pet: u32) -> bool {
        if master_of(pet) != Some(id) || !called(pet) || self.up(pet) {
            return false;
        }
        if !self.fights.iter().any(|f| f.master == id) || self.up.len() >= MAX_HELD {
            return false;
        }
        self.up.push(pet);
        true
    }
    /// Master `id` made a call of its rule at tick `now` (a wave counts
    /// once, whatever stood). `false` when it is in no fight.
    pub fn count(&mut self, id: u32, now: u64) -> bool {
        let Some(f) = self.fights.iter_mut().find(|f| f.master == id) else {
            return false;
        };
        f.last = Some(now);
        f.calls = f.calls.saturating_add(1);
        true
    }
    /// The pets master `id`'s next wave stands (its wave call rows, the
    /// wave after the waves it called this fight); empty for a master of
    /// no wave call or out of its fight.
    pub fn wave(&self, id: u32) -> Vec<u32> {
        let (Some(size), Some(f)) = (
            call_of(id).and_then(|c| c.wave),
            self.fights.iter().find(|f| f.master == id),
        ) else {
            return Vec::new();
        };
        let size = usize::from(size);
        called_by(id)
            .skip(usize::from(f.calls) * size)
            .take(size)
            .collect()
    }
    /// Whether master `id`'s follow-up call is due at tick `now`: in its
    /// fight, its call rule's calls made (its most), so many seconds after
    /// the last of them, then after its last follow-up call.
    pub fn then_due(&self, id: u32, now: u64) -> bool {
        let (Some(call), Some((then, _)), Some(f)) = (
            call_of(id),
            then_of(id),
            self.fights.iter().find(|f| f.master == id),
        ) else {
            return false;
        };
        if call.most.is_none_or(|m| f.calls < m) {
            return false;
        }
        match (f.then, f.last) {
            (Some(t), _) => now.saturating_sub(t) >= u64::from(then.again) * SECOND,
            (None, Some(last)) => now.saturating_sub(last) >= u64::from(then.after) * SECOND,
            (None, None) => false,
        }
    }
    /// Master `id` made its follow-up call at tick `now`.
    pub fn followed(&mut self, id: u32, now: u64) {
        if let Some(f) = self.fights.iter_mut().find(|f| f.master == id) {
            f.then = Some(now);
        }
    }
    /// Test only: master `id`'s fight and its calls began `ticks` earlier.
    #[cfg(test)]
    pub(crate) fn rewind(&mut self, id: u32, ticks: u64) {
        if let Some(f) = self.fights.iter_mut().find(|f| f.master == id) {
            f.since = f.since.saturating_sub(ticks);
            f.last = f.last.map(|t| t.saturating_sub(ticks));
            f.then = f.then.map(|t| t.saturating_sub(ticks));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "FFXI_MOB_PETS 2\n# a comment\n";

    fn monster(id: u32) -> bool {
        (0x0102_5000..0x0102_5100).contains(&id) || id == 0x0102_6001
    }
    /// The test ids: 0x01025000.. are monsters, those from 0x010250c0 are
    /// `pet` quest monsters, the others Limbus monsters.
    fn known() -> Known {
        Known {
            monster,
            called: |id| (0x0102_50c0..0x0102_5100).contains(&id),
            limbus: |id| {
                monster(id) && !(0x0102_50c0..0x0102_5100).contains(&id) && id != 0x0102_5090
            },
            // 0x01025090 is a battlefield opponent beside 0x01025001.
            opponents: |pet, master| pet == 0x0102_5090 && master == 0x0102_5001,
        }
    }

    #[test]
    fn the_table_reads_the_masters() {
        validate().unwrap();
        // And the field masters' generated block.
        // Limbus's 13 and CS Apollyon's two, Koo Buzu's, the Ark Angels',
        // Jailer of Justice's, Jailer of Love's 24 wave and 9 follow-up
        // rows, the Detectors', the staged opponents', Head Wind's and
        // Kirin's; and the Assault missions' 19 (`crate::assault`: the
        // Trainees' five lizards, Black Shuck's six Nocuous Infernos, King
        // Goldemar's five weapons and the Warders' three lizards).
        assert_eq!(
            rows().len(),
            13 + 2 + 1 + 2 + 6 + 24 + 9 + 64 + STAGED + 2 + 4 + FIELD_MASTERS + 19
        );
        // Kirin's four gods, one every three minutes of his fight, four
        // calls at most, falling with him.
        let kirin = 0x010b_216e;
        assert_eq!(
            pets_of(kirin).collect::<Vec<_>>(),
            (1..=4)
                .map(|i| (kirin + i, Fate::Falls))
                .collect::<Vec<_>>()
        );
        assert_eq!(call_of(kirin), Call::parse("180/180x4"));
        // Summoners' pets fall; dragoons' and beastmasters' stay.
        assert_eq!(
            pets_of(0x0102_50ef).collect::<Vec<_>>(),
            [(0x0102_50f0, Fate::Falls)]
        );
        assert_eq!(
            pets_of(0x0102_50f7).collect::<Vec<_>>(),
            [(0x0102_50f8, Fate::Stays)]
        );
        assert_eq!(master_of(0x0102_5120), Some(0x0102_511f));
        assert_eq!(master_of(0x0102_511f), None);
        assert_eq!(pets_of(0x0102_5121).count(), 0);
        // Limbus's pets: their sectors call them.
        let limbus: Vec<&Row> = rows().iter().filter(|r| r.call.is_none()).collect();
        assert_eq!(limbus.len(), 15);
        let falls = limbus.iter().filter(|r| r.fate == Fate::Falls).count();
        assert_eq!(falls, 8);
        // CS Apollyon: Grognard Impaler's wyvern stays, Dee Wapa's
        // elemental falls with him.
        assert_eq!(
            pets_of(0x0102_610f).collect::<Vec<_>>(),
            [(0x0102_6110, Fate::Stays)]
        );
        assert_eq!(
            pets_of(0x0102_6118).collect::<Vec<_>>(),
            [(0x0102_6119, Fate::Falls)]
        );
        // The 4th Floor's Koo Buzu (a Limbus monster a crate rouses) calls
        // his elemental himself, as a field summoner.
        let koo_buzu = 0x0102_50dc;
        assert!(crate::limbus_sectors::mob(koo_buzu).is_some());
        assert_eq!(
            pets_of(koo_buzu).collect::<Vec<_>>(),
            [(koo_buzu + 1, Fate::Falls)]
        );
        assert_eq!(call_of(koo_buzu), Call::parse("0/70"));
        assert!(crate::limbus_sectors::mob(koo_buzu + 1).is_none());
        // Every Limbus pet is a monster of its master's sector.
        for r in limbus {
            let (sm, _) = crate::limbus_sectors::mob(r.master).unwrap();
            let (sp, _) = crate::limbus_sectors::mob(r.pet).unwrap();
            assert_eq!(sm, sp, "{:#010x}", r.pet);
        }
        // Ark Angel MR's Tiger (Call Beast, 70 s) and GK's Wyvern (Call
        // Wyvern, 60 s), both staying.
        let every = |again| Call {
            first: 0,
            again: Some(again),
            most: None,
            hp: None,
            wave: None,
        };
        assert_eq!(call_of(0x010b_4004), Some(every(70)));
        assert_eq!(call_of(0x010b_4013), Some(every(60)));
        assert_eq!(
            pets_of(0x010b_4013).collect::<Vec<_>>(),
            [(0x010b_4016, Fate::Stays)]
        );
        // Jailer of Justice's six Qn'xzomit, one a minute.
        let jailer = crate::sea::JAILER_OF_JUSTICE;
        assert_eq!(call_of(jailer), Some(every(60)));
        assert_eq!(
            pets_of(jailer).map(|(p, _)| p).collect::<Vec<_>>(),
            (jailer + 1..=jailer + 6).collect::<Vec<_>>()
        );
        assert!(pets_of(jailer).all(|(_, f)| f == Fate::Stays));
        // Every Detector the engine places, its Caretaker the next id: 15
        // seconds into the fight, again 15 after, five in all; it goes
        // with its Detector.
        let detectors: Vec<&crate::field_spawns::Spawn> = crate::field_spawns::zone_spawns(177)
            .filter(|s| s.name == "Detector")
            .collect();
        assert_eq!(detectors.len(), 64);
        for d in detectors {
            assert_eq!(pets_of(d.id).collect::<Vec<_>>(), [(d.id + 1, Fate::Falls)]);
            assert_eq!(
                call_of(d.id),
                Some(Call {
                    first: 15,
                    again: Some(15),
                    most: Some(5),
                    hp: None,
                    wave: None,
                })
            );
            let s = crate::quest_spawns::spawn(d.id + 1).unwrap();
            assert_eq!((s.name.as_str(), s.model), ("Caretaker", 304));
        }
        // Head Wind's two pets are opponents of their masters' battlefield,
        // called by their masters: no condition of its win.
        let head_wind = &crate::battlefield::PROMATHIA[crate::cop_missions::HEAD_WIND_BATTLEFIELD];
        let foes = crate::promathia_zones::HEAD_WIND_FOES;
        for (master, pet, call) in [
            (foes[0].id, foes[3].id, "0/-"),
            (foes[2].id, foes[4].id, "0/15"),
        ] {
            assert_eq!(pets_of(master).collect::<Vec<_>>(), [(pet, Fate::Stays)]);
            assert_eq!(call_of(master), Call::parse(call));
            assert!(opponent(pet) && head_wind.opponent(pet).is_some());
        }
        assert_eq!(head_wind.must_fall(), 0b111);
        // Every other battlefield's opponents all must fall.
        for b in crate::battlefield::PROMATHIA
            .iter()
            .chain(&crate::battlefield::ZILART)
            .chain(&crate::battlefield::AHT_URHGAN)
            .filter(|b| b.name != head_wind.name)
        {
            assert_eq!(b.must_fall(), (1 << b.opponents.len()) - 1, "{}", b.name);
        }
        // Each other called pet is a `pet` quest monster of its master's
        // zone.
        for r in rows()
            .iter()
            .filter(|r| r.call.is_some() && !opponent(r.pet))
        {
            let s = crate::quest_spawns::spawn(r.pet).unwrap();
            assert_eq!(s.caller, crate::quest_spawns::Caller::Pet);
            assert_eq!(u32::from(s.zone), (r.master >> 12) & 0xfff);
            assert!(called(r.pet));
            assert_eq!(fate_of(r.pet), Some(r.fate));
        }
    }

    /// The staged opponents' rows: masters the engine stages itself.
    const STAGED: usize = 4;

    /// The opponents the engine stages itself whose LandSandBoat pets it
    /// carries call them by their main jobs' rules (a summoner's pet falls
    /// with it); each master is a staged opponent, no field spawn.
    #[test]
    fn the_staged_opponents_call_their_pets() {
        let every = Some(Call {
            first: 0,
            again: Some(70),
            most: None,
            hp: None,
            wave: None,
        });
        for (master, pet, name, fate) in [
            (
                0x0100_2131,
                0x0100_2132,
                "Tonberry's Elemental",
                Fate::Falls,
            ),
            (0x0100_c001, 0x0100_c002, "Goblin's Bat", Fate::Stays),
            (0x0103_40b2, 0x0103_40b3, "Mamool Ja's Raptor", Fate::Stays),
            (
                0x010a_0038,
                0x010a_0039,
                "Tonberry's Elemental",
                Fate::Falls,
            ),
        ] {
            assert!(staged(master), "{master:#010x}");
            assert!(crate::field_spawns::spawn(master).is_none());
            assert_eq!(pets_of(master).collect::<Vec<_>>(), [(pet, fate)]);
            assert_eq!(call_of(master), every);
            let s = crate::quest_spawns::spawn(pet).unwrap();
            assert_eq!((s.name.as_str(), s.troop), (name, true));
        }
        // The staged Mamool Ja Pikeman (a dragoon without the job special)
        // calls nothing, as the field ones.
        assert!(staged(0x0103_40bc) && call_of(0x0103_40bc).is_none());
        // The Saintly Invitation's Chaa Paqa (a battle group's member, no
        // staged opponent) calls nothing.
        assert!(!staged(0x0109_200a) && call_of(0x0109_200a).is_none());
    }

    /// Each pet a Limbus fight rule calls is the pet of the rule's monster,
    /// unless the group is an Astral Flow avatar (no pet) or a support set.
    #[test]
    fn the_sectors_called_pets_are_their_callers_pets() {
        use crate::limbus_sectors::{sectors, FightAction};
        for s in sectors() {
            for f in &s.fights {
                let groups = match f.action {
                    FightAction::Call(g) => vec![g],
                    FightAction::Relay(a, b) => vec![a, b],
                    FightAction::Empty(_) => continue,
                };
                for g in groups {
                    for i in s.members(g) {
                        let m = &s.mobs[i];
                        if let Some(master) = master_of(m.id) {
                            assert_eq!(master, f.mob, "{}", m.name);
                        } else {
                            assert!(
                                !m.name.ends_with("Elemental")
                                    && !m.name.ends_with("Wyvern")
                                    && !m.name.ends_with("Wynav")
                                    && !m.name.ends_with("Euvhi"),
                                "{} has no master",
                                m.name
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_row_parses() {
        let rows = parse(&format!("{HEAD}01025016\t01025017\tstays\t-\n"), &known()).unwrap();
        assert_eq!(
            rows,
            [Row {
                master: 0x0102_5016,
                pet: 0x0102_5017,
                fate: Fate::Stays,
                call: None,
                then: None,
            }]
        );
        let rows = parse(
            &format!("{HEAD}01025016\t010250c0\tfalls\t15/15x5\n01025017\t010250c1\tstays\t0/-\n"),
            &known(),
        )
        .unwrap();
        assert_eq!(
            rows[0].call,
            Some(Call {
                first: 15,
                again: Some(15),
                most: Some(5),
                hp: None,
                wave: None,
            })
        );
        assert_eq!(
            rows[1].call,
            Some(Call {
                first: 0,
                again: None,
                most: None,
                hp: None,
                wave: None,
            })
        );
    }

    #[test]
    fn a_malformed_table_is_refused() {
        let k = known();
        assert!(parse("01025016\t01025017\tstays\t-\n", &k).is_err());
        assert!(parse("FFXI_MOB_PETS 1\n01025016\t01025017\tstays\t-\n", &k).is_err());
        assert!(parse(HEAD, &k).is_err());
        for row in [
            "01025016\t01025017\tstays",
            "01025016\t01025017\tstays\t-\t1",
            "01025016 01025017 stays -",
            "1025016\t01025017\tstays\t-",
            "0x025016\t01025017\tstays\t-",
            "01025016\t0102501g\tstays\t-",
            "00000000\t01025017\tstays\t-",
            "01025016\t01025017\tdies\t-",
            "01025016\t01025017\tFalls\t-",
            "01025016\t01025016\tfalls\t-",
            // Another zone, an unknown monster.
            "01025016\t01026001\tfalls\t-",
            "01025016\t01025ff0\tfalls\t-",
            // Malformed calls.
            "01025016\t010250c0\tstays\t",
            "01025016\t010250c0\tstays\t15",
            "01025016\t010250c0\tstays\t15/0",
            "01025016\t010250c0\tstays\t15/601",
            "01025016\t010250c0\tstays\t-/15",
            "01025016\t010250c0\tstays\t15/15x0",
            "01025016\t010250c0\tstays\t15/15x",
            "01025016\t010250c0\tstays\t+1/15",
            // A called pet that is no `pet` quest monster, a Limbus pet
            // that is no Limbus monster.
            "01025016\t01025017\tstays\t0/60",
            "01025016\t010250c0\tstays\t-",
            // A battlefield opponent called by a master of no battlefield of
            // its, or left to content.
            "01025016\t01025090\tstays\t0/60",
            "01025001\t01025090\tstays\t-",
        ] {
            assert!(parse(&format!("{HEAD}{row}\n"), &k).is_err(), "{row}");
        }
        // A repeated pet; a pet that is a master; a master that is a pet.
        let row = "01025016\t01025017\tstays\t-\n";
        assert!(parse(&format!("{HEAD}{row}{row}"), &k).is_err());
        assert!(parse(&format!("{HEAD}{row}01025017\t01025018\tstays\t-\n"), &k).is_err());
        assert!(parse(&format!("{HEAD}{row}01025015\t01025016\tstays\t-\n"), &k).is_err());
        // Two pets of one master are allowed, with one call.
        assert_eq!(
            parse(&format!("{HEAD}{row}01025016\t01025018\tfalls\t-\n"), &k)
                .unwrap()
                .len(),
            2
        );
        // A battlefield opponent its master calls.
        assert_eq!(
            parse(&format!("{HEAD}01025001\t01025090\tstays\t0/-\n"), &k)
                .unwrap()
                .len(),
            1
        );
        let called = "01025010\t010250c0\tstays\t0/60\n";
        assert!(parse(
            &format!("{HEAD}{called}01025010\t010250c1\tstays\t0/70\n"),
            &k
        )
        .is_err());
        assert!(parse(&format!("{HEAD}{called}01025010\t01025018\tstays\t-\n"), &k).is_err());
        assert_eq!(
            parse(
                &format!("{HEAD}{called}01025010\t010250c1\tfalls\t0/60\n"),
                &k
            )
            .unwrap()
            .len(),
            2
        );
    }

    #[test]
    fn the_session_holds_masters_and_pets_left_behind() {
        let mut s = Session::default();
        // Not a master: nothing held.
        assert!(!s.fell(0x0102_5017));
        assert!(s.fell(0x0102_5016));
        assert!(!s.fell(0x0102_5016));
        assert!(s.fell(0x0102_50ef));
        assert_eq!(s.take_fallen(), [0x0102_5016, 0x0102_50ef]);
        assert!(s.take_fallen().is_empty());
        s.leave_behind(0x0102_5017);
        s.leave_behind(0x0102_5017);
        assert_eq!(s.orphans(), [0x0102_5017]);
        s.settle(0x0102_5017);
        assert_eq!(s, Session::default());
        // A pet no floor bore stays out (once listed).
        s.unplace(0x010b_1004);
        s.unplace(0x010b_1004);
        assert!(s.unplaced(0x010b_1004) && !s.unplaced(0x010b_100e));
        assert_eq!(s.unplaced.len(), 1);
    }

    /// Jailer of Justice calls a Qn'xzomit as he engages and one a minute
    /// after while one is not up; a Detector its Caretaker 15 seconds in,
    /// again 15 after, five times a fight; a call ends with the fight and
    /// with the master's fall.
    #[test]
    fn a_master_calls_by_its_rule() {
        let jailer = crate::sea::JAILER_OF_JUSTICE;
        let mut s = Session::default();
        assert!(!s.due(jailer, 100));
        // A Limbus master calls nothing itself.
        assert!(!s.fights(0x0102_5016, 100));
        assert!(s.fights(jailer, 100));
        assert!(s.due(jailer, 100));
        assert!(!s.call(jailer, 0x0102_5017, 100));
        assert!(s.call(jailer, jailer + 1, 100));
        assert!(s.up(jailer + 1));
        assert!(!s.call(jailer, jailer + 1, 100));
        // Counted from the first tick of the fight, again a minute after.
        assert!(s.fights(jailer, 200));
        assert!(!s.due(jailer, 100 + 60 * SECOND - 1));
        assert!(s.due(jailer, 100 + 60 * SECOND));
        assert!(s.call(jailer, jailer + 2, 100 + 60 * SECOND));
        assert_eq!(s.called(), [jailer + 1, jailer + 2]);
        // A pet's fall: no longer up.
        assert!(!s.fell(jailer + 1));
        assert_eq!(s.called(), [jailer + 2]);
        // Out of the fight: the call ends; a new fight counts anew.
        s.quiet(jailer);
        assert!(!s.due(jailer, 10_000));
        assert!(s.fights(jailer, 10_000));
        assert!(s.due(jailer, 10_000));
        // His fall ends his call and is held for his pets.
        assert!(s.fell(jailer));
        assert!(!s.due(jailer, 20_000));
        assert_eq!(s.take_fallen(), [jailer]);

        let detector = crate::field_spawns::zone_spawns(177)
            .find(|s| s.name == "Detector")
            .unwrap()
            .id;
        let caretaker = detector + 1;
        let mut s = Session::default();
        assert!(s.fights(detector, 0));
        assert!(!s.due(detector, 15 * SECOND - 1));
        let mut at = 15 * SECOND;
        for n in 0..5 {
            assert!(s.due(detector, at), "call {n}");
            assert!(s.call(detector, caretaker, at));
            s.dismiss(caretaker);
            assert!(!s.due(detector, at + 15 * SECOND - 1));
            at += 15 * SECOND;
        }
        // Five in all.
        assert!(!s.due(detector, at + 600 * SECOND));
    }

    /// The field masters `scripts/field-pets.py` writes.
    const FIELD_MASTERS: usize = 728;

    /// The generated rows of `text` (between the block's markers).
    fn field_block(text: &str) -> Vec<&str> {
        text.lines()
            .skip_while(|l| !l.starts_with("# BEGIN field-pets"))
            .skip(1)
            .take_while(|l| *l != "# END field-pets")
            .filter(|l| !l.starts_with('#'))
            .collect()
    }

    /// The field masters' block (`scripts/field-pets.py`): each master is a
    /// field spawn the engine places, with one pet, a `pet` quest monster
    /// of its zone on the field level profile (a troop), and the call and
    /// fate of its main job: a beastmaster's Call Beast or a summoner's
    /// summoning spell as it engages and 70 seconds after (a summoner's pet
    /// falls with it), a dragoon's Call Wyvern once at half its HP. The
    /// quest monsters' block holds exactly these pets.
    #[test]
    fn the_field_masters_call_by_their_jobs() {
        let block = field_block(SOURCE);
        assert_eq!(block.len(), FIELD_MASTERS);
        let every = Call {
            first: 0,
            again: Some(70),
            most: None,
            hp: None,
            wave: None,
        };
        let wyvern = Call {
            first: 2,
            again: None,
            most: None,
            hp: Some(50),
            wave: None,
        };
        let mut jobs = [0usize; 3];
        let mut pets = std::collections::BTreeSet::new();
        for line in &block {
            let master = u32::from_str_radix(&line[..8], 16).unwrap();
            let m = crate::field_spawns::spawn(master).unwrap();
            let mine: Vec<(u32, Fate)> = pets_of(master).collect();
            assert_eq!(mine.len(), 1, "{master:#010x}");
            let (pet, fate) = mine[0];
            let s = crate::quest_spawns::spawn(pet).unwrap();
            assert_eq!(s.caller, crate::quest_spawns::Caller::Pet);
            assert!(s.troop, "{pet:#010x}");
            assert_eq!(s.zone, m.zone);
            assert!(crate::field_spawns::spawn(pet).is_none());
            match (call_of(master).unwrap(), fate) {
                (c, Fate::Stays) if c == every => jobs[0] += 1,
                (c, Fate::Falls) if c == every => jobs[1] += 1,
                (c, Fate::Stays) if c == wyvern => jobs[2] += 1,
                other => panic!("{master:#010x}: {other:?}"),
            }
            assert!(pets.insert(pet));
        }
        // Beastmasters, summoners, dragoons.
        assert_eq!(jobs, [373, 283, 72]);
        let quest = field_block(crate::quest_spawns::SOURCE);
        assert_eq!(quest.len(), FIELD_MASTERS);
        for line in quest {
            let id: u32 = line.split('\t').nth(1).unwrap().parse().unwrap();
            assert!(pets.contains(&id), "{id:#010x}");
        }
        // The dragoons' Call Wyvern: only at half the master's HP or below.
        assert!(wyvern.allows(50) && wyvern.allows(1) && !wyvern.allows(51));
        assert!(every.allows(100));
    }

    #[test]
    fn a_call_rule_parses() {
        assert_eq!(
            Call::parse("2/-@50"),
            Some(Call {
                first: 2,
                again: None,
                most: None,
                hp: Some(50),
                wave: None,
            })
        );
        assert_eq!(Call::parse("15/15x5@100").unwrap().most, Some(5));
        assert_eq!(
            Call::parse("0/70"),
            Some(Call {
                first: 0,
                again: Some(70),
                most: None,
                hp: None,
                wave: None,
            })
        );
        for bad in [
            "",
            "0",
            "0/",
            "/0",
            "x5",
            "0/0",
            "0/60x",
            "0/60x256",
            "601/-",
            "0/60@",
            "0/60@0",
            "0/60@101",
            "0/60@+5",
            "@50",
            "0/60@50x5",
            // Malformed waves: one pet a wave, past the bound, no most.
            "150/150x8w1",
            "150/150x8w9",
            "150/150x8w",
            "150/150x8w+3",
            "150/150w3",
            "150/150xw3",
            "150/150x+8w3",
        ] {
            assert_eq!(Call::parse(bad), None, "{bad}");
        }
        assert_eq!(
            Call::parse("150/150x8w3@90"),
            Some(Call {
                first: 150,
                again: Some(150),
                most: Some(8),
                hp: Some(90),
                wave: Some(3),
            })
        );
    }

    #[test]
    fn a_follow_up_rule_parses() {
        let t = Then::parse("then:300/150:3,1-3,1,3").unwrap();
        assert_eq!((t.after, t.again), (300, 150));
        assert_eq!(
            [0, 1, 2, 3, 4, 200].map(|n| t.count(n)),
            [(3, 3), (1, 3), (1, 1), (3, 3), (0, 0), (0, 0)]
        );
        assert_eq!(Then::parse("then:1/600:0").unwrap().count(0), (0, 0));
        for bad in [
            "",
            "then:",
            "then300/150:3",
            "then:300:3",
            "then:300/150",
            "then:300/150:",
            "then:0/150:3",
            "then:300/0:3",
            "then:601/150:3",
            "then:+3/150:3",
            "then:300/150:3-1",
            "then:300/150:9",
            "then:300/150:1-9",
            "then:300/150:+1",
            "then:300/150:1,,2",
            "then:300/150:1,2,3,4,5,6,7,8,1",
            "Then:300/150:3",
        ] {
            assert_eq!(Then::parse(bad), None, "{bad}");
        }
    }

    /// A wave call's rows are exactly its waves; a follow-up row follows
    /// its master's call rows and may name one of their pets again.
    #[test]
    fn a_wave_table_parses_and_its_malformed_forms_are_refused() {
        let k = known();
        let wave = "01025010\t010250c0\tfalls\t60/60x2w2\n\
                    01025010\t010250c1\tfalls\t60/60x2w2\n\
                    01025010\t010250c2\tfalls\t60/60x2w2\n\
                    01025010\t010250c3\tfalls\t60/60x2w2\n";
        let then = "01025010\t010250c0\tfalls\tthen:120/60:2,1\n\
                    01025010\t010250c4\tfalls\tthen:120/60:2,1\n";
        let rows = parse(&format!("{HEAD}{wave}{then}"), &k).unwrap();
        assert_eq!(rows.len(), 6);
        assert!(rows[..4].iter().all(|r| r.then.is_none()
            && r.call
                .is_some_and(|c| c.wave == Some(2) && c.most == Some(2))));
        // A follow-up row takes its master's call.
        assert!(rows[4..]
            .iter()
            .all(|r| r.then.is_some() && r.call == rows[0].call));
        for bad in [
            // Three call rows are not two waves of two.
            format!(
                "{HEAD}{}",
                wave.lines()
                    .take(3)
                    .map(|l| format!("{l}\n"))
                    .collect::<String>()
            ),
            // A follow-up row of no call rule, of a content-called master,
            // after a call with no most.
            format!("{HEAD}{then}"),
            format!("{HEAD}01025016\t01025017\tstays\t-\n01025016\t010250c4\tstays\tthen:120/60:1\n"),
            format!("{HEAD}01025010\t010250c0\tfalls\t0/60\n01025010\t010250c4\tfalls\tthen:120/60:1\n"),
            // Two follow-up calls; a call row after the follow-up rows.
            format!("{HEAD}{wave}{then}01025010\t010250c5\tfalls\tthen:120/30:2,1\n"),
            format!("{HEAD}{wave}{then}01025010\t010250c5\tfalls\t60/60x2w2\n"),
            // A follow-up pet twice, or with another fate than its wave
            // row's, or another master's pet.
            format!("{HEAD}{wave}{then}01025010\t010250c4\tfalls\tthen:120/60:2,1\n"),
            format!("{HEAD}{wave}01025010\t010250c0\tstays\tthen:120/60:2,1\n"),
            format!("{HEAD}{wave}01025011\t010250c5\tfalls\t0/60x1\n01025011\t010250c0\tfalls\tthen:120/60:1\n"),
            // A malformed follow-up call.
            format!("{HEAD}{wave}01025010\t010250c4\tfalls\tthen:120/60:9\n"),
        ] {
            assert!(parse(&bad, &k).is_err(), "{bad}");
        }
    }

    /// Jailer of Love: eight waves of three of his 27 minions, 150 seconds
    /// apart from 150 seconds into his fight, in his script's order; then,
    /// 300 seconds after the last wave and every 150 seconds, his
    /// Ru'phuabo by how many of the nine stand. All fall with him.
    #[test]
    fn jailer_of_love_calls_his_minions_in_waves() {
        let jol = crate::sea::JAILER_OF_LOVE;
        assert_eq!(call_of(jol), Call::parse("150/150x8w3"));
        let waves: Vec<u32> = called_by(jol).collect();
        assert_eq!(waves.len(), 24);
        // LandSandBoat's minionGroup offsets: Qn'xzomit, Qn'hpemde,
        // Ru'phuabo, twice, then Qn'xzomit and Qn'hpemde.
        for (k, off) in [10, 19, 1, 13, 22, 4, 16, 25].into_iter().enumerate() {
            assert_eq!(
                waves[k * 3..k * 3 + 3],
                [jol + off, jol + off + 1, jol + off + 2]
            );
        }
        let (then, pool) = then_of(jol).unwrap();
        assert_eq!(
            pool.collect::<Vec<_>>(),
            (jol + 1..=jol + 9).collect::<Vec<_>>()
        );
        assert_eq!((then.after, then.again), (300, 150));
        assert_eq!(
            [0, 1, 2, 3, 4].map(|n| then.count(n)),
            [(3, 3), (1, 3), (1, 1), (3, 3), (0, 0)]
        );
        // Each minion once, falling with him; Ru'phuabo, Qn'xzomit and
        // Qn'hpemde, `pet` quest monsters of Al'Taieu.
        let mut all: Vec<(u32, Fate)> = pets_of(jol).collect();
        all.sort_unstable_by_key(|(p, _)| *p);
        assert_eq!(
            all,
            (jol + 1..=jol + 27)
                .map(|p| (p, Fate::Falls))
                .collect::<Vec<_>>()
        );
        for p in jol + 1..=jol + 27 {
            let s = crate::quest_spawns::spawn(p).unwrap();
            let name = match p - jol {
                1..=9 => "Ru'phuabo",
                10..=18 => "Qn'xzomit",
                _ => "Qn'hpemde",
            };
            assert_eq!((s.name.as_str(), s.zone), (name, crate::sea::AL_TAIEU));
            assert_eq!(master_of(p), Some(jol));
        }

        let mut s = Session::default();
        assert!(s.wave(jol).is_empty());
        assert!(s.fights(jol, 0));
        assert!(!s.due(jol, 150 * SECOND - 1));
        let mut at = 150 * SECOND;
        for k in 0..8 {
            assert!(s.due(jol, at), "wave {k}");
            assert!(!s.then_due(jol, at));
            let wave = s.wave(jol);
            assert_eq!(wave, waves[k * 3..k * 3 + 3]);
            // The second stands; the wave counts whatever stood.
            assert!(s.stand(jol, wave[1]));
            assert!(!s.stand(jol, wave[1]));
            assert!(s.count(jol, at));
            assert!(!s.due(jol, at + 150 * SECOND - 1));
            at += 150 * SECOND;
        }
        // Eight waves, no more; the follow-up 300 seconds after the last.
        assert!(s.wave(jol).is_empty());
        assert!(!s.due(jol, at + 3600 * SECOND));
        let last = at - 150 * SECOND;
        assert!(!s.then_due(jol, last + 300 * SECOND - 1));
        assert!(s.then_due(jol, last + 300 * SECOND));
        // A follow-up pet stands (one up as a wave's may stand again only
        // once it is not up).
        assert!(!s.stand(jol, jol + 2));
        assert!(s.stand(jol, jol + 7));
        s.followed(jol, last + 300 * SECOND);
        assert!(!s.then_due(jol, last + 450 * SECOND - 1));
        assert!(s.then_due(jol, last + 450 * SECOND));
        // Out of his fight his calls end; a new fight counts anew.
        s.quiet(jol);
        assert!(!s.then_due(jol, last + 900 * SECOND));
        assert!(s.fights(jol, 100_000));
        assert_eq!(s.wave(jol), waves[..3]);
        assert!(!s.then_due(jol, 200_000));
        // His fall ends his calls and is held for his minions.
        assert!(s.fell(jol));
        assert!(s.wave(jol).is_empty());
    }
}
