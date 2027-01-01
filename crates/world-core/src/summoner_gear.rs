//! Summoner source-bound earned equipment and paid consumable pacts.
//! Item identity/levels/slots are observed; routes, prices and plain DEF are authored.
use crate::{
    area::Role,
    artifact_chains::{Live, Piece, Route},
    equipment::Weapon,
    inventory::{Bag, Item},
    jobs::{Career, Job},
    loadout::Armor,
    melee_skills::Skill,
    practice::{Opponent, Outcome},
    storage::Storage,
    summoner_rewards::Book,
};
use std::sync::OnceLock;
pub const ARTIFACT_SOURCE: &str = include_str!("../content/campaign/summoner-rewards.txt");
pub const GEAR_SOURCE: &str = include_str!("../content/campaign/summoner-gear.txt");
pub const SUPPLY_SOURCE: &str = include_str!("../content/campaign/summoner-supply.txt");
pub const ITEM_BASE: u32 = 40_153;
pub const JOB_MASK: u32 = 1 << Job::Summoner as u8;
pub const SUPPLIER: u32 = 0x010e6080;
pub const SUPPLIER_AREA: u16 = 230;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub piece: Piece,
    pub item: Item,
    pub level: u8,
    pub route: Route,
    pub area: u16,
    pub actor: u32,
    pub source: String,
    pub key: Option<Item>,
    pub family: Option<Skill>,
    pub defense: u16,
    pub damage: u16,
    pub delay: u16,
}

fn normalized(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn parse_artifacts(text: &str) -> Result<Vec<Step>, String> {
    let mut lines = text
        .lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty())
        .take_while(|line| !line.starts_with("acquire ") && !line.starts_with("policy acquire"));
    if lines.next() != Some("FFXI_SUMMONER_ARTIFACTS 1")
        || lines.next()
            != Some("record SNW1 revision1 fixed64 independent-of-ART1 earned-not-granted")
    {
        return Err("Unknown Summoner artifact source".into());
    }
    let mut rows = Vec::new();
    for line in lines {
        let f: Vec<_> = line.split_whitespace().collect();
        if f.len() != 13 || f[0] != "piece" {
            return Err("Malformed Summoner artifact row".into());
        }
        let piece = Piece::EVERY
            .into_iter()
            .find(|piece| piece.key() == f[1])
            .ok_or("Unknown Summoner artifact piece")?;
        let number = |s: &str| {
            s.parse::<u16>()
                .map_err(|_| "Invalid Summoner artifact number".to_owned())
        };
        let item = Item::decode(f[2].parse().map_err(|_| "Invalid Summoner artifact item")?)?;
        let route = Route::EVERY
            .into_iter()
            .find(|route| route.key() == f[4])
            .ok_or("Unknown Summoner artifact route")?;
        let row = Step {
            piece,
            item,
            level: f[3]
                .parse()
                .map_err(|_| "Invalid Summoner artifact level")?,
            route,
            area: number(f[5])?,
            actor: u32::from_str_radix(
                f[6].strip_prefix("0x")
                    .ok_or("Invalid Summoner source actor")?,
                16,
            )
            .map_err(|_| "Invalid Summoner source actor")?,
            source: f[7].replace('_', " "),
            key: match f[8] {
                "none" => None,
                "palborough" => Some(Item::PalboroughChestKey),
                "giddeus" => Some(Item::GiddeusChestKey),
                _ => return Err("Unknown Summoner coffer key".into()),
            },
            family: match f[9] {
                "none" => None,
                "staff" => Some(Skill::Staff),
                _ => return Err("Unknown Summoner artifact weapon family".into()),
            },
            defense: number(f[10])?,
            damage: number(f[11])?,
            delay: number(f[12])?,
        };
        if row.level != [41, 60, 58, 54, 52, 56][piece as usize - 1]
            || crate::artifact_gear::former_id(item) != ITEM_BASE + u32::from(piece as u8 - 1)
            || row.route != crate::artifact_chains::route_for(piece)
            || !(40..=60).contains(&row.level)
            || piece.is_armor() && row.level < 50
            || piece == Piece::Weapon && row.level != 41
            || rows.iter().any(|old: &Step| old.piece == piece)
            || (piece == Piece::Weapon
                && (row.family != Some(Skill::Staff)
                    || row.damage != 22
                    || row.delay != 366
                    || row.defense != 0))
            || (piece.is_armor()
                && (row.family.is_some() || row.damage != 0 || row.delay != 0 || row.defense == 0))
            || (route == Route::Coffer) != row.key.is_some()
        {
            return Err("Inconsistent Summoner artifact row".into());
        }
        rows.push(row);
    }
    rows.sort_by_key(|row| row.piece);
    if rows.len() != Piece::EVERY.len() {
        return Err("Incomplete Summoner artifact chain".into());
    }
    Ok(rows)
}

pub fn tables() -> &'static [Step] {
    static DATA: OnceLock<Vec<Step>> = OnceLock::new();
    DATA.get_or_init(|| parse_artifacts(ARTIFACT_SOURCE).expect("immutable Summoner artifacts"))
}
pub fn step(piece: Piece) -> &'static Step {
    &tables()[piece as usize - 1]
}
// Independent observed source placements; this is not derived from the rows it
// validates. These actors are retained in the existing v63 population cache.
const PLACEMENTS: [(Piece, u16, u32, &str, Role); 6] = [
    (
        Piece::Weapon,
        230,
        0x010e6061,
        "Endracion",
        Role::Interactable,
    ),
    (
        Piece::Head,
        143,
        0x0108f190,
        "Mythril Seam",
        Role::Interactable,
    ),
    (Piece::Body, 162, 0x010a2007, "Demon Knight", Role::Hostile),
    (
        Piece::Hands,
        143,
        0x0108f199,
        "Refiner Lid",
        Role::Interactable,
    ),
    (Piece::Legs, 195, 0x010c3059, "Lich", Role::Hostile),
    (
        Piece::Feet,
        145,
        0x010911c7,
        "Uu Zhoumo",
        Role::Interactable,
    ),
];
pub fn validate_runtime() -> Result<(), String> {
    validate_definition()?;
    for row in tables() {
        let (_, area, actor, name, role) = PLACEMENTS
            .iter()
            .find(|entry| entry.0 == row.piece)
            .ok_or("Missing Summoner artifact source")?;
        if row.area != *area
            || row.actor != *actor
            || normalized(&row.source) != normalized(name)
            || row.route.role() != *role
            || !crate::landscapes::VERIFIED
                .iter()
                .any(|entry| entry.area == row.area)
            || row.key.is_some_and(|key| {
                (key == Item::PalboroughChestKey && row.area != 143)
                    || (key == Item::GiddeusChestKey && row.area != 145)
            })
        {
            return Err("Summoner artifact source is not independently placed".into());
        }
    }
    if crate::gear_extensions::identity() != crate::martial_gear_access::FROZEN_GEAR_IDENTITY {
        return Err("Summoner permissions require unchanged Wave B gear".into());
    }
    for (item, family, original) in PERMISSIONS {
        let source = crate::gear_extensions::rows()?
            .iter()
            .find(|r| r.item == item)
            .ok_or("Missing Summoner terminal source")?;
        if source.jobs != original || crate::melee_skills::cap(Job::Summoner, 75, family) == 0 {
            return Err(
                "Summoner permission requires its original source and positive native grade".into(),
            );
        }
    }
    for (item, kind, original) in RANGED_PERMISSIONS {
        let source = crate::gear_extensions::definition(item)
            .ok_or("Missing Summoner ranged terminal source")?;
        let registered =
            crate::ranged_gear::definition(item).ok_or("Missing Summoner ranged classifier")?;
        if source.jobs != original
            || source.kind != crate::gear_extensions::Kind::Ranged(kind)
            || registered.kind != kind
            || registered.jobs & JOB_MASK == 0
            || crate::ranged_skills::cap(Job::Summoner, 75, kind.skill()) == 0
        {
            return Err(
                "Summoner ranged permission lacks its original paid source and native ranged grade"
                    .into(),
            );
        }
    }
    Ok(())
}
pub fn weapon_catalog() -> &'static [Weapon] {
    static DATA: OnceLock<Vec<Weapon>> = OnceLock::new();
    DATA.get_or_init(|| {
        tables()
            .iter()
            .filter(|row| row.piece == Piece::Weapon)
            .map(|row| Weapon {
                item: row.item,
                level: row.level,
                jobs: JOB_MASK,
                damage: row.damage,
                client_delay: row.delay,
            })
            .map(crate::artifact_gear::weapon)
            .collect()
    })
}
pub fn weapon_definition(item: Item) -> Option<&'static Weapon> {
    weapon_catalog().iter().find(|row| row.item == item)
}
pub fn armor_catalog() -> &'static [Armor] {
    static DATA: OnceLock<Vec<Armor>> = OnceLock::new();
    DATA.get_or_init(|| {
        tables()
            .iter()
            .filter(|row| row.piece.is_armor())
            .map(|row| Armor {
                item: row.item,
                revision: 1,
                key: format!("gear.artifact.smn.{}", row.piece.key()),
                level: row.level,
                slots: 1 << row.piece.slot() as u8,
                jobs: JOB_MASK,
                defense: row.defense,
                modifiers: [0; 7],
                buy: 0,
                sell: 0,
            })
            .map(crate::artifact_gear::armor)
            .collect()
    })
}
pub fn armor_definition(item: Item) -> Option<&'static Armor> {
    armor_catalog().iter().find(|row| row.item == item)
}
pub fn family(item: Item) -> Option<Skill> {
    tables()
        .iter()
        .find(|row| row.item == item)
        .and_then(|row| row.family)
}

pub fn blocker(career: Career, bag: Bag, book: Book, piece: Piece) -> Option<&'static str> {
    let row = step(piece);
    if book.claimed(piece) {
        return Some("This Summoner artifact is already earned");
    }
    if !crate::campaign::nation_play(career.campaign())
        || career.main() != Some(Job::Summoner)
        || !career.equipment_enabled()
    {
        return Some("Summoner artifacts require their own campaign main job");
    }
    if crate::melee_skills::career_level(career) < row.level {
        return Some("Main job level is below this Summoner artifact");
    }
    if !bag.expanded() {
        return Some("Summoner artifacts require the expanded campaign inventory");
    }
    if piece.is_armor() && !book.claimed(Piece::Weapon) {
        return Some("Earn the Summoner artifact staff first");
    }
    if bag.count(row.item) != 0 {
        return Some("This Summoner artifact is already owned");
    }
    if row.key.is_some_and(|key| bag.count(key) == 0) {
        return Some("Bring the authored coffer's chest key");
    }
    None
}
pub fn live_blocker(row: &Step, live: Live<'_>) -> Option<&'static str> {
    if live.route() != row.route {
        return Some("This Summoner artifact requires a different route");
    }
    let (area, actor) = match live {
        Live::Coffer { area, actor } | Live::Quest { area, actor } => (area, actor),
        Live::Encounter { area, round } => match round.opponent {
            Opponent::Area(actor) if round.outcome == Outcome::Won && round.enemy_hp == 0 => {
                (area, actor)
            }
            _ => return Some("Win the authored Summoner artifact encounter first"),
        },
    };
    if crate::landscapes::validate(area).is_err() || area.binding().area_ordinal != row.area {
        return Some("This is not the Summoner artifact's verified area");
    }
    match area.actor(actor) {
        Some(source)
            if source.id == row.actor
                && source.role == row.route.role()
                && normalized(&source.name) == normalized(&row.source) =>
        {
            None
        }
        _ => Some("The authored Summoner artifact source is absent"),
    }
}
pub fn claim(
    career: Career,
    bag: &mut Bag,
    book: &mut Book,
    piece: Piece,
    live: Live<'_>,
) -> Result<Option<Item>, String> {
    validate_runtime()?;
    if book.claimed(piece) {
        return Ok(None);
    }
    if let Some(reason) =
        blocker(career, *bag, *book, piece).or_else(|| live_blocker(step(piece), live))
    {
        return Err(reason.into());
    }
    let mut next_bag = *bag;
    if step(piece).key.is_some_and(|key| !next_bag.remove(key, 1)) {
        return Err("Bring the authored coffer's chest key".into());
    }
    if !next_bag.add(step(piece).item, 1) {
        return Err("No inventory space for this Summoner artifact".into());
    }
    let mut next_book = *book;
    if !next_book.claim(piece) {
        return Ok(None);
    }
    next_book.validate()?;
    *bag = next_bag;
    *book = next_book;
    Ok(Some(step(piece).item))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Supply {
    pub item: Item,
    pub level: u8,
    pub jobs: u32,
    pub price: u32,
    pub stack: u16,
}
fn parse_supplies(source: &str) -> Result<Vec<Supply>, String> {
    let mut lines = source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some("FFXI_SUMMONER_SUPPLY 1")
        || lines.next() != Some("supplier 230 0x010e6080 Valeriano")
        || lines.next()
            != Some("policy consumable-pact no-resale no-equipment stack1 no-free-items")
    {
        return Err("Unknown Summoner supply policy".into());
    }
    let expected = [
        (4896, 1, 2500),
        (4897, 1, 2500),
        (4898, 1, 2500),
        (4899, 1, 2500),
        (4900, 1, 2500),
        (4901, 1, 2500),
        (4902, 1, 25000),
        (4903, 1, 25000),
    ];
    let mut rows = Vec::new();
    for (index, line) in lines.enumerate() {
        let f: Vec<_> = line.split_whitespace().collect();
        let Some(&(id, level, price)) = expected.get(index) else {
            return Err("Unexpected Summoner supply row".into());
        };
        let jobs = JOB_MASK;
        if line != format!("supply {id} {level} {jobs:08x} {price} 1 pact") || f.len() != 7 {
            return Err("Summoner supply disagrees with its bounded source".into());
        }
        rows.push(Supply {
            item: Item::decode(id)?,
            level,
            jobs,
            price,
            stack: 1,
        });
    }
    if rows.len() != expected.len() {
        return Err("Incomplete Summoner supply".into());
    }
    Ok(rows)
}
pub fn supplies() -> &'static [Supply] {
    static DATA: OnceLock<Vec<Supply>> = OnceLock::new();
    DATA.get_or_init(|| parse_supplies(SUPPLY_SOURCE).expect("immutable Summoner supply"))
}
pub fn supply(item: Item) -> Option<&'static Supply> {
    supplies().iter().find(|s| s.item == item)
}
pub fn allowed_supply(career: Career, item: Item) -> bool {
    supply(item).is_some_and(|s| {
        career.main().is_some_and(|job| {
            s.jobs & (1 << job as u8) != 0
                && crate::job_content::rules_for(career)
                    .and_then(|r| career.progress(job, r))
                    .is_ok_and(|p| p.level >= s.level)
        })
    })
}
pub fn next(book: Book) -> Option<&'static Step> {
    tables()
        .iter()
        .filter(|s| !book.claimed(s.piece))
        .min_by_key(|s| s.level)
}
pub fn owned(bag: Bag, storage: Storage) -> bool {
    tables()
        .iter()
        .map(|s| s.item)
        .chain(supplies().iter().map(|s| s.item))
        .chain(std::iter::once(Item::SummonerTestimony))
        .any(|item| bag.count(item) > 0 || storage.count(item) > 0)
}
/// New positive-grade terminal permissions; the earlier overlay bytes stay exact.
pub const PERMISSIONS: [(Item, Skill, u32); 3] = [
    (Item::TerminalDagger, Skill::Dagger, 0xf2),
    (Item::TerminalClub, Skill::Club, 0xfe),
    (Item::TerminalStaff, Skill::Staff, 0x9e),
];
pub const RANGED_PERMISSIONS: [(Item, crate::ranged_gear::Kind, u32); 2] = [
    (
        Item::TerminalReturning,
        crate::ranged_gear::Kind::Returning,
        0xfe,
    ),
    (Item::TerminalThrown, crate::ranged_gear::Kind::Thrown, 0xfe),
];
pub fn registered_jobs(item: Item, original: u32) -> u32 {
    original
        | if PERMISSIONS
            .iter()
            .any(|(i, _, mask)| *i == item && *mask == original)
            || RANGED_PERMISSIONS
                .iter()
                .any(|(i, _, mask)| *i == item && *mask == original)
        {
            JOB_MASK
        } else {
            0
        }
}
pub fn identity() -> u64 {
    crate::area::fingerprint(
        &[
            ARTIFACT_SOURCE.as_bytes(),
            GEAR_SOURCE.as_bytes(),
            SUPPLY_SOURCE.as_bytes(),
        ]
        .concat(),
    )
}
pub fn validate_definition() -> Result<(), String> {
    let rows = parse_artifacts(ARTIFACT_SOURCE)?;
    parse_supplies(SUPPLY_SOURCE)?;
    validate_acquisitions()?;
    let gear: Vec<_> = GEAR_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    if gear.len() != 8 + PERMISSIONS.len() + RANGED_PERMISSIONS.len()
        || gear[0] != "FFXI_SUMMONER_GEAR 1"
        || gear[1] != "policy items40153-40158 smn-only-mask00008000 no-resale no-hidden-effects"
    {
        return Err("Unknown Summoner gear policy".into());
    }
    for (row, line) in rows.iter().zip(&gear[2..8]) {
        let expected = if row.piece == Piece::Weapon {
            format!(
                "weapon {} {} {JOB_MASK:08x} {} {}",
                crate::artifact_gear::former_id(row.item),
                row.level,
                row.damage,
                row.delay
            )
        } else {
            format!(
                "armor {} {} {:04x} {JOB_MASK:08x} {}",
                crate::artifact_gear::former_id(row.item),
                row.level,
                1u16 << row.piece.slot() as u8,
                row.defense
            )
        };
        if *line != expected {
            return Err("Summoner artifacts and gear disagree".into());
        }
    }
    for ((item, family, original), line) in PERMISSIONS.iter().zip(&gear[8..8 + PERMISSIONS.len()])
    {
        let family = match family {
            Skill::Dagger => "dagger",
            Skill::Sword => "sword",
            Skill::Polearm => "polearm",
            Skill::Club => "club",
            Skill::Staff => "staff",
            _ => unreachable!("closed positive SMN families"),
        };
        if *line != format!("allow {} {family} {original:08x}", *item as u32) {
            return Err("Unknown Summoner terminal permission".into());
        }
    }
    for ((item, kind, original), line) in RANGED_PERMISSIONS
        .iter()
        .zip(&gear[8 + PERMISSIONS.len()..])
    {
        let family = match kind {
            crate::ranged_gear::Kind::Returning => "returning",
            crate::ranged_gear::Kind::Thrown => "thrown",
            _ => return Err("Unexpected Summoner ranged family".into()),
        };
        if *line != format!("allow {} {} {original:08x}", *item as u32, family) {
            return Err(
                "Summoner ranged additive permission differs from its frozen source".into(),
            );
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Acquisition {
    pub summon: crate::summoner::Summon,
    pub level: u8,
    pub price: u32,
    pub area: u16,
    pub actor: u32,
    pub label: &'static str,
    pub ruby: bool,
}
use crate::summoner::Summon;
pub const RUBY_AREA: u16 = 166;
pub const RUBY_ACTOR: u32 = 0x010a6003;
pub const ACQUISITIONS: [Acquisition; 11] = [
    Acquisition {
        summon: Summon::Carbuncle,
        level: 1,
        price: 1000,
        area: 230,
        actor: 0x010e6061,
        label: "Endracion",
        ruby: true,
    },
    Acquisition {
        summon: Summon::Fenrir,
        level: 60,
        price: 20000,
        area: 112,
        actor: 0x010700ea,
        label: "Boreal Hound",
        ruby: false,
    },
    Acquisition {
        summon: Summon::Ifrit,
        level: 20,
        price: 5000,
        area: 101,
        actor: 0x01065143,
        label: "Bomb",
        ruby: false,
    },
    Acquisition {
        summon: Summon::Titan,
        level: 20,
        price: 5000,
        area: 120,
        actor: 0x01078021,
        label: "Yagudo Priest",
        ruby: false,
    },
    Acquisition {
        summon: Summon::Leviathan,
        level: 20,
        price: 5000,
        area: 126,
        actor: 0x0107e013,
        label: "Clipper",
        ruby: false,
    },
    Acquisition {
        summon: Summon::Garuda,
        level: 20,
        price: 5000,
        area: 118,
        actor: 0x0107600e,
        label: "Zu",
        ruby: false,
    },
    Acquisition {
        summon: Summon::Shiva,
        level: 20,
        price: 5000,
        area: 111,
        actor: 0x0106f006,
        label: "Tundra Tiger",
        ruby: false,
    },
    Acquisition {
        summon: Summon::Ramuh,
        level: 20,
        price: 5000,
        area: 120,
        actor: 0x0107801d,
        label: "Yagudo Theologist",
        ruby: false,
    },
    Acquisition {
        summon: Summon::Diabolos,
        level: 65,
        price: 20000,
        area: 162,
        actor: 0x010a20bf,
        label: "Demon Knight",
        ruby: false,
    },
    Acquisition {
        summon: Summon::Odin,
        level: 75,
        price: 40000,
        area: 150,
        actor: 0x01096036,
        label: "Orcish Dreadnought",
        ruby: false,
    },
    Acquisition {
        summon: Summon::Alexander,
        level: 75,
        price: 40000,
        area: 151,
        actor: 0x0109719f,
        label: "Yagudo High Priest",
        ruby: false,
    },
];
pub fn acquisition(summon: Summon) -> Option<&'static Acquisition> {
    ACQUISITIONS.iter().find(|row| row.summon == summon)
}
pub fn validate_acquisitions() -> Result<(), String> {
    let source: Vec<_> = ARTIFACT_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    if source.len()!=21 || source[19..]!=["policy acquire authored-routes-and-fees not-retail-prime-arena-certification actual-resolved-victory-or-ruby no-free-learning", "policy acquire-ruby actual-BladeBat166-0x010a6003 one-in-five earned-once-across-bag-and-storage not-retail-leech-drop-claim"]{return Err("Unknown Summoner acquisition source policy".into());}
    let lines: Vec<_> = ARTIFACT_SOURCE
        .lines()
        .filter(|l| l.starts_with("acquire "))
        .collect();
    if lines.len() != ACQUISITIONS.len() {
        return Err("Incomplete Summoner source acquisitions".into());
    }
    let enemies = crate::enemies::builtin()?;
    for (row, line) in ACQUISITIONS.iter().zip(lines) {
        let expected = format!(
            "acquire {} {} {} {} 0x{:08x} {} {}",
            row.summon.spell(),
            row.level,
            row.price,
            row.area,
            row.actor,
            row.label.replace(' ', "_"),
            if row.ruby { "ruby" } else { "victory" }
        );
        if line != expected
            || row.summon.spirit()
            || !crate::landscapes::VERIFIED
                .iter()
                .any(|a| a.area == row.area)
            || !row.ruby && enemies.actor(row.actor).is_err()
        {
            return Err("Summoner acquisition differs from its real source".into());
        }
    }
    enemies.actor(RUBY_ACTOR)?;
    Ok(())
}
pub fn acquisition_blocker(
    career: Career,
    bag: Bag,
    book: Book,
    summon: Summon,
) -> Option<&'static str> {
    let Some(row) = acquisition(summon) else {
        return Some("Learn spirits from their actual pact items");
    };
    if book.learned(summon) {
        return Some("This summon is already learned");
    }
    if !crate::campaign::nation_play(career.campaign()) || career.main() != Some(Job::Summoner) {
        return Some("Summon rewards require your campaign main Summoner");
    }
    if crate::melee_skills::career_level(career) < row.level {
        return Some("Main Summoner level is below this summon reward");
    }
    if !row.ruby && !book.learned(Summon::Carbuncle) {
        return Some("Earn Carbuncle's pact first");
    }
    if row.ruby && bag.count(Item::CarbuncleRuby) == 0 {
        return Some("Bring Carbuncle's Ruby");
    }
    None
}
/// World/round evidence must be authoritative, as for the artifact claims.
pub fn acquisition_live_blocker(row: &Acquisition, live: Live<'_>) -> Option<&'static str> {
    let (area, actor) = match live {
        Live::Quest { area, actor } if row.ruby => (area, actor),
        Live::Encounter { area, round }
            if !row.ruby && round.outcome == Outcome::Won && round.enemy_hp == 0 =>
        {
            match round.opponent {
                Opponent::Area(actor) => (area, actor),
                _ => return Some("Win the summon reward's field encounter first"),
            }
        }
        _ => return Some("Use the summon reward's actual quest or victory"),
    };
    if crate::landscapes::validate(area).is_err()
        || area.binding().area_ordinal != row.area
        || actor != row.actor
        || area.actor(actor).is_none_or(|a| {
            a.role
                != if row.ruby {
                    Role::Interactable
                } else {
                    Role::Hostile
                }
        })
    {
        return Some("This is not the summon reward's verified source");
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn summoner_source_catalog_covers_nineteen_distinct_earned_summons_and_native_plain_gear() {
        validate_runtime().unwrap();
        assert_eq!(tables().len(), 6);
        assert_eq!(supplies().len(), 8);
        assert_eq!(ACQUISITIONS.len(), 11);
        for summon in Summon::ALL {
            assert_eq!(acquisition(summon).is_some(), !summon.spirit());
        }
        for s in supplies() {
            assert_eq!(s.stack, 1);
            assert!((4896..=4903).contains(&(s.item as u32)));
            assert!(crate::equipment::definition(s.item).is_none());
            assert!(crate::ranged_gear::definition(s.item).is_none());
        }
        let weapon = step(Piece::Weapon);
        assert_eq!(
            (
                crate::artifact_gear::former_id(weapon.item),
                weapon.level,
                weapon.damage,
                weapon.delay
            ),
            (40153, 41, 22, 366)
        );
        for (item, family, original) in PERMISSIONS {
            assert!(crate::melee_skills::cap(Job::Summoner, 75, family) > 0);
            assert!(registered_jobs(item, original) & JOB_MASK != 0);
        }
        assert_eq!(Item::SummonerTestimony.testimony_job(), Some(Job::Summoner));
        let keys: std::collections::BTreeSet<_> = armor_catalog()
            .iter()
            .map(|armor| armor.key.as_str())
            .collect();
        assert_eq!(keys.len(), 5);
        assert!(keys.iter().all(|key| key.starts_with("gear.artifact.smn.")));
        assert!(crate::dragoon_gear::armor_catalog()
            .iter()
            .all(|armor| !keys.contains(armor.key.as_str())));
    }
    #[test]
    fn summoner_acquisition_sources_and_contract_definitions_refuse_corruption() {
        let changed = SUPPLY_SOURCE.replacen("4896", "4895", 1);
        assert!(parse_supplies(&changed).is_err());
        let changed = ARTIFACT_SOURCE.replacen("40153 41", "40153 40", 1);
        assert!(parse_artifacts(&changed).is_err());
        assert_eq!((RUBY_AREA, RUBY_ACTOR), (166, 0x010a6003));
    }
}
