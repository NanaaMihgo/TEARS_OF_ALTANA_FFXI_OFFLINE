//! Beastmaster source-bound earned equipment and paid Ammo supplies.
//! Item identity/levels/slots are observed; routes, prices and plain DEF are authored.
use crate::{
    area::Role,
    artifact_chains::{Live, Piece, Route},
    beastmaster_rewards::Book,
    equipment::Weapon,
    inventory::{Bag, Item},
    jobs::{Career, Job},
    loadout::Armor,
    melee_skills::Skill,
    practice::{Opponent, Outcome},
    storage::Storage,
};
use std::sync::OnceLock;
pub const ARTIFACT_SOURCE: &str = include_str!("../content/campaign/beastmaster-rewards.txt");
pub const GEAR_SOURCE: &str = include_str!("../content/campaign/beastmaster-gear.txt");
pub const SUPPLY_SOURCE: &str = include_str!("../content/campaign/beastmaster-supply.txt");
pub const ITEM_BASE: u32 = 40_141;
pub const JOB_MASK: u32 = 1 << Job::Beastmaster as u8;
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
        .filter(|line| !line.starts_with('#') && !line.is_empty());
    if lines.next() != Some("FFXI_BEASTMASTER_ARTIFACTS 1")
        || lines.next()
            != Some("record BSW1 revision1 fixed64 independent-of-ART1 earned-not-granted")
    {
        return Err("Unknown Beastmaster artifact source".into());
    }
    let mut rows = Vec::new();
    for line in lines {
        let f: Vec<_> = line.split_whitespace().collect();
        if f.len() != 13 || f[0] != "piece" {
            return Err("Malformed Beastmaster artifact row".into());
        }
        let piece = Piece::EVERY
            .into_iter()
            .find(|piece| piece.key() == f[1])
            .ok_or("Unknown Beastmaster artifact piece")?;
        let number = |s: &str| {
            s.parse::<u16>()
                .map_err(|_| "Invalid Beastmaster artifact number".to_owned())
        };
        let item = Item::decode(
            f[2].parse()
                .map_err(|_| "Invalid Beastmaster artifact item")?,
        )?;
        let route = Route::EVERY
            .into_iter()
            .find(|route| route.key() == f[4])
            .ok_or("Unknown Beastmaster artifact route")?;
        let row = Step {
            piece,
            item,
            level: f[3]
                .parse()
                .map_err(|_| "Invalid Beastmaster artifact level")?,
            route,
            area: number(f[5])?,
            actor: u32::from_str_radix(
                f[6].strip_prefix("0x")
                    .ok_or("Invalid Beastmaster source actor")?,
                16,
            )
            .map_err(|_| "Invalid Beastmaster source actor")?,
            source: f[7].replace('_', " "),
            key: match f[8] {
                "none" => None,
                "palborough" => Some(Item::PalboroughChestKey),
                "giddeus" => Some(Item::GiddeusChestKey),
                _ => return Err("Unknown Beastmaster coffer key".into()),
            },
            family: match f[9] {
                "none" => None,
                "axe" => Some(Skill::Axe),
                _ => return Err("Unknown Beastmaster artifact weapon family".into()),
            },
            defense: number(f[10])?,
            damage: number(f[11])?,
            delay: number(f[12])?,
        };
        if row.level != [40, 56, 58, 54, 60, 52][piece as usize - 1]
            || crate::artifact_gear::former_id(item) != ITEM_BASE + u32::from(piece as u8 - 1)
            || row.route != crate::artifact_chains::route_for(piece)
            || !(40..=60).contains(&row.level)
            || piece.is_armor() && row.level < 50
            || piece == Piece::Weapon && row.level != 40
            || rows.iter().any(|old: &Step| old.piece == piece)
            || (piece == Piece::Weapon
                && (row.family != Some(Skill::Axe)
                    || row.damage != 32
                    || row.delay != 288
                    || row.defense != 0))
            || (piece.is_armor()
                && (row.family.is_some() || row.damage != 0 || row.delay != 0 || row.defense == 0))
            || (route == Route::Coffer) != row.key.is_some()
        {
            return Err("Inconsistent Beastmaster artifact row".into());
        }
        rows.push(row);
    }
    rows.sort_by_key(|row| row.piece);
    if rows.len() != Piece::EVERY.len() {
        return Err("Incomplete Beastmaster artifact chain".into());
    }
    Ok(rows)
}

pub fn tables() -> &'static [Step] {
    static DATA: OnceLock<Vec<Step>> = OnceLock::new();
    DATA.get_or_init(|| parse_artifacts(ARTIFACT_SOURCE).expect("immutable Beastmaster artifacts"))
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
            .ok_or("Missing Beastmaster artifact source")?;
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
            return Err("Beastmaster artifact source is not independently placed".into());
        }
    }
    if crate::gear_extensions::identity() != crate::martial_gear_access::FROZEN_GEAR_IDENTITY {
        return Err("Beastmaster permissions require unchanged Wave B gear".into());
    }
    for (item, family, original) in PERMISSIONS {
        let source = crate::gear_extensions::rows()?
            .iter()
            .find(|r| r.item == item)
            .ok_or("Missing Beastmaster terminal source")?;
        if source.jobs != original || crate::melee_skills::cap(Job::Beastmaster, 75, family) == 0 {
            return Err(
                "Beastmaster permission requires its original source and positive native grade"
                    .into(),
            );
        }
    }
    for (item, kind, original) in RANGED_PERMISSIONS {
        let source = crate::gear_extensions::definition(item)
            .ok_or("Missing Beastmaster ranged terminal source")?;
        let registered =
            crate::ranged_gear::definition(item).ok_or("Missing Beastmaster ranged classifier")?;
        if source.jobs != original
            || source.kind != crate::gear_extensions::Kind::Ranged(kind)
            || registered.kind != kind
            || registered.jobs & JOB_MASK == 0
            || crate::ranged_skills::cap(Job::Beastmaster, 75, kind.skill()) == 0
        {
            return Err("Beastmaster ranged permission lacks its original paid source and native ranged grade".into());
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
                key: format!("gear.artifact.bst.{}", row.piece.key()),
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
        return Some("This Beastmaster artifact is already earned");
    }
    if !crate::campaign::nation_play(career.campaign())
        || career.main() != Some(Job::Beastmaster)
        || !career.equipment_enabled()
    {
        return Some("Beastmaster artifacts require their own campaign main job");
    }
    if crate::melee_skills::career_level(career) < row.level {
        return Some("Main job level is below this Beastmaster artifact");
    }
    if !bag.expanded() {
        return Some("Beastmaster artifacts require the expanded campaign inventory");
    }
    if piece.is_armor() && !book.claimed(Piece::Weapon) {
        return Some("Earn the Beastmaster artifact axe first");
    }
    if bag.count(row.item) != 0 {
        return Some("This Beastmaster artifact is already owned");
    }
    if row.key.is_some_and(|key| bag.count(key) == 0) {
        return Some("Bring the authored coffer's chest key");
    }
    None
}
pub fn live_blocker(row: &Step, live: Live<'_>) -> Option<&'static str> {
    if live.route() != row.route {
        return Some("This Beastmaster artifact requires a different route");
    }
    let (area, actor) = match live {
        Live::Coffer { area, actor } | Live::Quest { area, actor } => (area, actor),
        Live::Encounter { area, round } => match round.opponent {
            Opponent::Area(actor) if round.outcome == Outcome::Won && round.enemy_hp == 0 => {
                (area, actor)
            }
            _ => return Some("Win the authored Beastmaster artifact encounter first"),
        },
    };
    if crate::landscapes::validate(area).is_err() || area.binding().area_ordinal != row.area {
        return Some("This is not the Beastmaster artifact's verified area");
    }
    match area.actor(actor) {
        Some(source)
            if source.id == row.actor
                && source.role == row.route.role()
                && normalized(&source.name) == normalized(&row.source) =>
        {
            None
        }
        _ => Some("The authored Beastmaster artifact source is absent"),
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
        return Err("No inventory space for this Beastmaster artifact".into());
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
    pub jug: bool,
}
fn parse_supplies(source: &str) -> Result<Vec<Supply>, String> {
    let mut lines = source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some("FFXI_BEASTMASTER_SUPPLY 1")
        || lines.next() != Some("supplier 230 0x010e6080 Valeriano")
        || lines.next()
            != Some("policy paid-ammo-class no-resale no-damage-or-delay stack12 no-free-items")
    {
        return Err("Unknown Beastmaster supply policy".into());
    }
    let expected = [
        (17860, 23, 200),
        (17861, 43, 800),
        (17864, 23, 250),
        (17865, 43, 1000),
        (17876, 23, 400),
        (17877, 23, 1200),
        (17016, 12, 60),
        (17017, 24, 200),
        (17018, 36, 500),
        (17019, 48, 1000),
        (17020, 60, 1800),
        (17021, 72, 3000),
        (19251, 1, 1200),
        (19252, 1, 2000),
    ];
    let mut rows = Vec::new();
    for (index, line) in lines.enumerate() {
        let f: Vec<_> = line.split_whitespace().collect();
        let Some(&(id, level, price)) = expected.get(index) else {
            return Err("Unexpected Beastmaster supply row".into());
        };
        let jobs = if index < 6 { JOB_MASK } else { 0x7ffffe };
        if line
            != format!(
                "supply {id} {level} {jobs:08x} {price} 12 {}",
                if index < 6 { "jug" } else { "food" }
            )
            || f.len() != 7
        {
            return Err("Beastmaster supply disagrees with its bounded source".into());
        }
        rows.push(Supply {
            item: Item::decode(id)?,
            level,
            jobs,
            price,
            stack: 12,
            jug: index < 6,
        });
    }
    if rows.len() != expected.len() {
        return Err("Incomplete Beastmaster supply".into());
    }
    Ok(rows)
}
pub fn supplies() -> &'static [Supply] {
    static DATA: OnceLock<Vec<Supply>> = OnceLock::new();
    DATA.get_or_init(|| parse_supplies(SUPPLY_SOURCE).expect("immutable Beastmaster supply"))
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
        .chain(std::iter::once(Item::BeastmasterTestimony))
        .any(|item| bag.count(item) > 0 || storage.count(item) > 0)
}
/// New positive-grade terminal permissions; the earlier overlay bytes stay exact.
pub const PERMISSIONS: [(Item, Skill, u32); 6] = [
    (Item::TerminalDagger, Skill::Dagger, 0xf2),
    (Item::TerminalSword, Skill::Sword, 0xe2),
    (Item::TerminalAxe, Skill::Axe, 0x02),
    (Item::TerminalScythe, Skill::Scythe, 0x12),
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
    let gear: Vec<_> = GEAR_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    if gear.len() != 8 + PERMISSIONS.len() + RANGED_PERMISSIONS.len()
        || gear[0] != "FFXI_BEASTMASTER_GEAR 1"
        || gear[1] != "policy items40141-40146 bst-only-mask00000200 no-resale no-hidden-effects"
    {
        return Err("Unknown Beastmaster gear policy".into());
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
            return Err("Beastmaster artifacts and gear disagree".into());
        }
    }
    for ((item, family, original), line) in PERMISSIONS.iter().zip(&gear[8..8 + PERMISSIONS.len()])
    {
        let family = match family {
            Skill::Dagger => "dagger",
            Skill::Sword => "sword",
            Skill::Axe => "axe",
            Skill::Scythe => "scythe",
            Skill::Club => "club",
            Skill::Staff => "staff",
            _ => unreachable!("closed positive BST families"),
        };
        if *line != format!("allow {} {family} {original:08x}", *item as u32) {
            return Err("Unknown Beastmaster terminal permission".into());
        }
    }
    for ((item, kind, original), line) in RANGED_PERMISSIONS
        .iter()
        .zip(&gear[8 + PERMISSIONS.len()..])
    {
        let family = match kind {
            crate::ranged_gear::Kind::Returning => "returning",
            crate::ranged_gear::Kind::Thrown => "thrown",
            _ => return Err("Unexpected Beastmaster ranged family".into()),
        };
        if *line != format!("allow {} {} {original:08x}", *item as u32, family) {
            return Err(
                "Beastmaster ranged additive permission differs from its frozen source".into(),
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        area::{Actor, Binding, Definition},
        campaign::Campaign,
        jobs::Career,
        journey::Journey,
        loadout::Slot,
        practice::Round,
    };
    use glam::Vec3;
    fn career(job: Job, level: u8) -> Career {
        let mut c = Career::start_campaign_encounters(job, Campaign::SanDoria).unwrap();
        let rules = crate::job_content::rules_for(c).unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(15)
                .unwrap(),
            rules,
        )
        .unwrap();
        for unlock in [
            Career::unlock_first_limit_break,
            Career::unlock_mountains,
            Career::unlock_crests,
            Career::unlock_clouds,
            Career::unlock_stars,
        ] {
            unlock(&mut c).unwrap();
        }
        let rules = crate::job_content::rules_for(c).unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap()
                .saturating_sub(c.xp_of(job)),
            rules,
        )
        .unwrap();
        c
    }
    fn bag(c: Career) -> Bag {
        let mut b = Bag::default();
        b.enable_loadout(c, Journey::Available).unwrap();
        b
    }
    fn area(row: &Step) -> Definition {
        Definition::new_with_spawn(
            Binding {
                scene: crate::landscapes::VERIFIED
                    .iter()
                    .find(|entry| entry.area == row.area)
                    .unwrap()
                    .scene,
                area_ordinal: row.area,
                entity_slot: 21,
                entity_source: 31,
                area_source: 41,
            },
            vec![Actor {
                id: row.actor,
                source_row: 1,
                name: row.source.clone(),
                home: Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: row.route.role(),
            }],
            Vec3::ZERO,
        )
        .unwrap()
    }
    fn evidence<'a>(row: &Step, area: &'a Definition) -> Live<'a> {
        match row.route {
            Route::Quest => Live::Quest {
                area,
                actor: row.actor,
            },
            Route::Coffer => Live::Coffer {
                area,
                actor: row.actor,
            },
            Route::Encounter => {
                let mut round = Round::for_opponent(Opponent::Area(row.actor), 100);
                round.outcome = Outcome::Won;
                round.enemy_hp = 0;
                Live::Encounter { area, round }
            }
        }
    }

    #[test]
    fn native_af_identity_levels_slots_and_supply_class_keep_frozen_gear_exact() {
        validate_runtime().unwrap();
        assert_eq!(
            tables().iter().map(|s| s.level).collect::<Vec<_>>(),
            [40, 56, 58, 54, 60, 52]
        );
        let axe = weapon_definition(Item::BarbaroiAxe).unwrap();
        assert_eq!((axe.damage, axe.client_delay), (32, 288));
        assert_eq!(supplies().len(), 14);
        for s in supplies() {
            assert!(crate::equipment::definition(s.item).is_none());
            assert!(crate::ranged_gear::definition(s.item).is_none());
            assert!(crate::loadout::definition(s.item).is_none());
        }
        assert_eq!(
            Item::BeastmasterTestimony.testimony_job(),
            Some(Job::Beastmaster)
        );
        assert_eq!(
            crate::gear_extensions::identity(),
            crate::martial_gear_access::FROZEN_GEAR_IDENTITY
        );
        assert_eq!(registered_jobs(Item::TerminalGreatAxe, 0x02), 0x02);
        assert_eq!(registered_jobs(Item::TerminalAxe, 0x02), 0x202);
        assert_eq!(registered_jobs(Item::TerminalAxe, 0x04), 0x04);
        for (item, _, _) in PERMISSIONS {
            assert!(crate::equipment::definition(item).unwrap().jobs & JOB_MASK != 0);
        }
        for (item, kind, _) in RANGED_PERMISSIONS {
            let row = crate::ranged_gear::definition(item).unwrap();
            assert_eq!(row.kind, kind);
            assert!(row.jobs & JOB_MASK != 0);
            assert!(crate::equipment::definition(item).is_none());
        }
    }
    #[test]
    fn staff_and_throwing_terminal_permissions_keep_actual_paid_sources_and_native_slots() {
        use crate::{area::Role, area_shop::Definition as Shop, currency::Wallet};
        let source = Definition::new_with_spawn(
            Binding {
                scene: crate::landscapes::VERIFIED
                    .iter()
                    .find(|l| l.area == 244)
                    .unwrap()
                    .scene,
                area_ordinal: 244,
                entity_slot: 1,
                entity_source: 31,
                area_source: 41,
            },
            vec![Actor {
                id: crate::gear_extensions::WEAPON_SUPPLIER,
                source_row: 1,
                name: "Coumuna".into(),
                role: Role::Interactable,
                home: Vec3::new(0., 0., 2.),
                radius: 0.3,
                height: 1.8,
            }],
            Vec3::ZERO,
        )
        .unwrap();
        let shop = Shop::new(
            &source,
            crate::gear_extensions::WEAPON_SUPPLIER,
            crate::gear_extensions::offers_for(crate::gear_extensions::WEAPON_SUPPLIER).unwrap(),
        )
        .unwrap();
        for (item, slot) in [
            (Item::TerminalStaff, Slot::Main),
            (Item::TerminalReturning, Slot::Range),
            (Item::TerminalThrown, Slot::Ammo),
        ] {
            let row = crate::gear_extensions::definition(item).unwrap();
            let mut c = career(Job::Beastmaster, 75);
            let mut b = bag(c);
            let mut wallet = Wallet::default().prepare();
            let before = (c, b, wallet);
            assert!(shop
                .trade_character(&mut c, &mut b, &mut wallet, item, 1, false)
                .is_err());
            assert_eq!((c, b, wallet), before);
            assert!(!b.equip_slot(slot, Some(item), c));
            assert!(wallet.credit(row.buy));
            shop.trade_character(&mut c, &mut b, &mut wallet, item, 1, false)
                .unwrap();
            assert_eq!(wallet.gil(), 0);
            assert_eq!(b.count(item), 1);
            let before = b;
            assert!(!b.equip_slot(slot, Some(item), career(Job::Beastmaster, 74)));
            assert_eq!(b, before);
            assert!(b.equip_slot(slot, Some(item), c));
            b.loadout.validate(b, c).unwrap();
            let mut resumed = Bag::decode(&b.encode(), Journey::Available).unwrap();
            // The legacy Main weapon has its own native item-ID field beside
            // the complete BAG1/EQP1 records in character saves.
            let main = b.weapon.map_or(0, |item| item as u32).to_le_bytes();
            let main = u32::from_le_bytes(main);
            resumed.weapon = if main == 0 {
                None
            } else {
                Some(Item::decode(main).unwrap())
            };
            resumed.loadout.validate(resumed, c).unwrap();
            assert_eq!(resumed, b);
            assert_eq!(resumed.equipped(slot), Some(item));
            assert_eq!(row.supplier(), crate::gear_extensions::WEAPON_SUPPLIER);
        }
        assert_eq!(
            crate::gear_extensions::identity(),
            crate::martial_gear_access::FROZEN_GEAR_IDENTITY
        );
    }
    #[test]
    fn every_paid_pet_supply_roundtrips_its_real_ammo_intent_bag_and_last_unit() {
        use crate::authority::{item_use_command, Command, Request};
        let c = career(Job::Beastmaster, 75);
        for supply in supplies() {
            let command = Command::EquipSlot {
                slot: Slot::Ammo,
                item: Some(supply.item),
            };
            let request = Request {
                sequence: 17,
                command,
            };
            assert_eq!(
                Request::decode(&request.encode().unwrap()).unwrap(),
                request
            );
            assert_eq!(item_use_command(supply.item), Some(command));
            assert!(crate::loadout::supports_slot(Slot::Ammo, supply.item));
            for slot in Slot::ALL.into_iter().filter(|slot| *slot != Slot::Ammo) {
                assert!(!crate::loadout::supports_slot(slot, supply.item));
                assert!(
                    Request {
                        sequence: 18,
                        command: Command::EquipSlot {
                            slot,
                            item: Some(supply.item),
                        }
                    }
                    .encode()
                    .is_err(),
                    "pet supply cannot smuggle an ordinary weapon/armor slot"
                );
            }
            let mut original = bag(c);
            assert!(original.add(supply.item, 1));
            assert!(original.equip_slot(Slot::Ammo, Some(supply.item), c));
            original.validate(Journey::Available).unwrap();
            original.loadout.validate(original, c).unwrap();
            let decoded = Bag::decode(&original.encode(), Journey::Available).unwrap();
            assert_eq!(decoded, original);
            decoded.loadout.validate(decoded, c).unwrap();
            assert!(original.consume_equipped_ammo(supply.item));
            assert_eq!(original.count(supply.item), 0);
            assert_eq!(original.equipped(Slot::Ammo), None);
            original.loadout.validate(original, c).unwrap();
            assert_eq!(
                Bag::decode(&original.encode(), Journey::Available).unwrap(),
                original
            );
            assert!(crate::equipment::definition(supply.item).is_none());
            assert!(crate::ranged_gear::definition(supply.item).is_none());
            assert!(crate::loadout::definition(supply.item).is_none());
        }
    }
    #[test]
    fn artifacts_require_actual_source_key_native_main_weapon_receipt_and_once_only_claim() {
        let c = career(Job::Beastmaster, 60);
        let mut b = bag(c);
        let mut book = Book::default();
        let head = step(Piece::Head);
        let a = area(head);
        let before = (b, book);
        assert!(claim(c, &mut b, &mut book, Piece::Head, evidence(head, &a)).is_err());
        assert_eq!((b, book), before);
        for piece in Piece::EVERY {
            let row = step(piece);
            let a = area(row);
            if let Some(key) = row.key {
                assert!(b.add(key, 1));
            }
            assert_eq!(
                claim(c, &mut b, &mut book, piece, evidence(row, &a)).unwrap(),
                Some(row.item)
            );
            assert_eq!(
                claim(c, &mut b, &mut book, piece, evidence(row, &a)).unwrap(),
                None
            );
            assert_eq!(b.count(row.item), 1);
            if let Some(key) = row.key {
                assert_eq!(b.count(key), 0);
            }
        }
        let mut other = Book::default();
        let mut wrongbag = bag(c);
        let row = step(Piece::Weapon);
        let a = area(row);
        let before = (wrongbag, other);
        assert!(claim(
            career(Job::Warrior, 60),
            &mut wrongbag,
            &mut other,
            Piece::Weapon,
            evidence(row, &a)
        )
        .is_err());
        assert_eq!((wrongbag, other), before);
        let wrong = area(step(Piece::Head));
        assert!(claim(
            c,
            &mut wrongbag,
            &mut other,
            Piece::Weapon,
            Live::Quest {
                area: &wrong,
                actor: row.actor
            }
        )
        .is_err());
        assert_eq!((wrongbag, other), before);
    }
    #[test]
    fn equipped_pet_ammo_pays_exactly_one_and_last_unit_clears_only_its_slot() {
        let c = career(Job::Beastmaster, 75);
        let mut b = bag(c);
        let item = Item::FishOilBroth;
        assert!(b.add(item, 2));
        assert!(b.equip_slot(crate::loadout::Slot::Ammo, Some(item), c));
        assert!(!crate::loadout::allowed(
            c,
            crate::loadout::Slot::Main,
            item
        ));
        assert!(!crate::loadout::allowed(
            c,
            crate::loadout::Slot::Range,
            item
        ));
        assert!(!b.remove(item, 2));
        assert!(b.consume_equipped_ammo(item));
        assert_eq!(b.count(item), 1);
        assert_eq!(b.equipped(crate::loadout::Slot::Ammo), Some(item));
        assert!(b.consume_equipped_ammo(item));
        assert_eq!(b.count(item), 0);
        assert_eq!(b.equipped(crate::loadout::Slot::Ammo), None);
        let paid = b;
        assert!(!b.consume_equipped_ammo(item));
        assert_eq!(b, paid);
        assert!(b.add(item, 99));
        assert!(!b.add(item, 1));
        b.validate(Journey::Available).unwrap();
    }
}
