//! Effect and ranged endgame equipment modifiers (docs/LEVEL75_LEDGER.md, JAB8
//! batch 2). Every identity is an authored placeholder in the reserved own-item
//! block `40036..40042`; no row claims a retail item name or id, and the only
//! acquisition is the authored level 70-75 vendor stock in `endgame_gear`.
//!
//! A row applies only while its authored item is equipped in the row's ordinary
//! equipment slot, and only through an existing engine term: haste scales the
//! existing hasted cast completion and melee cadence, refresh/regain add to the
//! existing support resource pulse, enmity scales the existing actual
//! damage/heal enmity, and the ranged rows are ordinary launcher/ammunition
//! records on the existing ranged shot path. The fixed [`Active`] record reports
//! which rows the current loadout activates; it is in memory only, so no save
//! revision, journal line or frozen extent widens.
use crate::{
    inventory::{Bag, Item},
    loadout::{Armor, Slot},
    ranged_gear::{Gear, Kind as RangedKind},
};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/equipment-mods.txt");
pub const RECORD_SIZE: usize = 32;
/// Reserved own-item block, directly above the artifact-chain placeholders.
pub const ITEM_BASE: u32 = 40_036;
pub const ROWS: usize = 6;
pub const LEVEL_MIN: u8 = 70;
pub const LEVEL_MAX: u8 = 75;
/// The six starting jobs; authored policy, not a retail job mask claim.
pub const JOBS: u32 = 0x7f_fffe;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Haste = 1,
    Refresh = 2,
    Regain = 3,
    Enmity = 4,
    RangedAmmo = 5,
    RangedWeapon = 6,
}

impl Kind {
    pub const EVERY: [Self; ROWS] = [
        Self::Haste,
        Self::Refresh,
        Self::Regain,
        Self::Enmity,
        Self::RangedAmmo,
        Self::RangedWeapon,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Haste => "haste",
            Self::Refresh => "refresh",
            Self::Regain => "regain",
            Self::Enmity => "enmity",
            Self::RangedAmmo => "ranged.ammo",
            Self::RangedWeapon => "ranged.weapon",
        }
    }

    pub const fn slot(self) -> Slot {
        match self {
            Self::Haste => Slot::Back,
            Self::Refresh => Slot::Waist,
            Self::Regain => Slot::Neck,
            Self::Enmity => Slot::EarLeft,
            Self::RangedAmmo => Slot::Ammo,
            Self::RangedWeapon => Slot::Range,
        }
    }

    pub fn ranged_kind(self) -> Option<RangedKind> {
        match self {
            Self::RangedAmmo => Some(RangedKind::Arrow),
            Self::RangedWeapon => Some(RangedKind::Bow),
            _ => None,
        }
    }

    pub fn is_ranged(self) -> bool {
        self.ranged_kind().is_some()
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::EVERY.into_iter().find(|kind| kind.key() == key)
    }

    fn magnitude_bounds(self) -> (u16, u16) {
        match self {
            Self::Haste | Self::Enmity => (1, 30),
            Self::Refresh | Self::Regain => (1, 9),
            Self::RangedAmmo | Self::RangedWeapon => (0, 0),
        }
    }
}

/// One authored modifier row. Armor rows carry an effect magnitude and no
/// DMG/delay; ranged rows carry an ordinary ranged DMG/delay/stack kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: Kind,
    pub slot: Slot,
    pub item: Item,
    pub level: u8,
    pub jobs: u32,
    pub magnitude: u16,
    pub damage: u16,
    pub delay: u16,
    pub stack: u16,
    pub ranged_kind: Option<RangedKind>,
}

impl Row {
    pub fn is_ranged(self) -> bool {
        self.ranged_kind.is_some()
    }

    /// The row's authored effect amount: the armor magnitude, or the ranged
    /// row's DMG on the existing shot path.
    pub fn effect_magnitude(self) -> u16 {
        if self.is_ranged() {
            self.damage
        } else {
            self.magnitude
        }
    }
}

const fn spec(
    kind: Kind,
    item: Item,
    magnitude: u16,
    damage: u16,
    delay: u16,
    stack: u16,
    ranged_kind: Option<RangedKind>,
) -> Row {
    Row {
        kind,
        slot: kind.slot(),
        item,
        level: LEVEL_MIN,
        jobs: JOBS,
        magnitude,
        damage,
        delay,
        stack,
        ranged_kind,
    }
}

const TABLES: [Row; ROWS] = [
    spec(Kind::Haste, Item::AuthoredHasteGear, 15, 0, 0, 1, None),
    spec(Kind::Refresh, Item::AuthoredRefreshGear, 3, 0, 0, 1, None),
    spec(Kind::Regain, Item::AuthoredRegainGear, 3, 0, 0, 1, None),
    spec(Kind::Enmity, Item::AuthoredEnmityGear, 10, 0, 0, 1, None),
    spec(
        Kind::RangedAmmo,
        Item::AuthoredRangedAmmo,
        0,
        40,
        120,
        99,
        Some(RangedKind::Arrow),
    ),
    spec(
        Kind::RangedWeapon,
        Item::AuthoredRangedWeapon,
        0,
        60,
        360,
        1,
        Some(RangedKind::Bow),
    ),
];

fn index(kind: Kind) -> usize {
    kind as usize - 1
}

/// The parsed authored rows. The source is authoritative; [`TABLES`] is the
/// compile-time expectation the strict parser cross-checks it against.
pub fn tables() -> &'static [Row] {
    static DATA: OnceLock<Vec<Row>> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE).expect("validated equipment modifiers"))
}

pub fn row(kind: Kind) -> &'static Row {
    &tables()[index(kind)]
}

/// The authored haste magnitude. `weapon_timing` uses it to recognise a saved
/// hasted cadence without needing the loadout that produced it.
pub const HASTE_CAP: u16 = TABLES[0].magnitude;

pub fn validate_definition() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

pub fn identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"ffxi-equipment-mods-v1\0".as_slice(),
            SOURCE.as_bytes(),
            crate::ranged_gear::SOURCE.as_bytes(),
            &crate::loadout::identity().to_le_bytes(),
            &crate::enmity::identity().to_le_bytes(),
        ]
        .concat(),
    )
}

pub fn armor_catalog() -> &'static [Armor] {
    static DATA: OnceLock<Vec<Armor>> = OnceLock::new();
    DATA.get_or_init(|| {
        tables()
            .iter()
            .filter(|row| !row.is_ranged())
            .map(|row| Armor {
                item: row.item,
                revision: 1,
                key: format!("gear.equip.{}", row.kind.key()),
                level: row.level,
                slots: 1u16 << row.slot as u8,
                jobs: row.jobs,
                defense: 0,
                modifiers: [0; 7],
                buy: 0,
                sell: 0,
            })
            .collect()
    })
}

pub fn armor_definition(item: Item) -> Option<&'static Armor> {
    armor_catalog().iter().find(|armor| armor.item == item)
}

pub fn ranged_catalog() -> &'static [Gear] {
    static DATA: OnceLock<Vec<Gear>> = OnceLock::new();
    DATA.get_or_init(|| {
        tables()
            .iter()
            .filter(|row| row.is_ranged())
            .map(|row| Gear {
                item: row.item,
                level: row.level,
                jobs: row.jobs,
                damage: row.damage,
                delay: row.delay,
                stack: row.stack,
                kind: row.ranged_kind.expect("validated ranged kind"),
                buy: 0,
            })
            .collect()
    })
}

pub fn ranged_definition(item: Item) -> Option<&'static Gear> {
    ranged_catalog().iter().find(|gear| gear.item == item)
}

/// True only while the row's authored item is the equipped item in its slot.
pub fn equipped(bag: Bag, kind: Kind) -> bool {
    let row = row(kind);
    bag.count(row.item) > 0 && bag.equipped(row.slot) == Some(row.item)
}

pub fn magnitude(bag: Bag, kind: Kind) -> u16 {
    if equipped(bag, kind) {
        row(kind).effect_magnitude()
    } else {
        0
    }
}

pub fn haste_percent(bag: Bag) -> u16 {
    magnitude(bag, Kind::Haste)
}

/// The existing cast completion percentage after the equipped haste row.
pub fn cast_percent(bag: Bag) -> u16 {
    100u16.saturating_sub(haste_percent(bag)).max(1)
}

/// Scale an existing cast completion percentage by the equipped haste row.
pub fn apply_cast_percent(base: u16, bag: Bag) -> u16 {
    let scaled = u32::from(base.clamp(1, 100)) * u32::from(cast_percent(bag)) / 100;
    scaled.clamp(1, 100) as u16
}

/// Shorten a registered cadence by an authored haste percentage.
pub fn hasted_cycle_value(base: u16, percent: u16) -> u16 {
    if percent == 0 {
        base
    } else {
        (u32::from(base) * 100 / (100 + u32::from(percent))).max(1) as u16
    }
}

pub fn hasted_cycle(base: u16, bag: Bag) -> u16 {
    hasted_cycle_value(base, haste_percent(bag))
}

/// The existing support resource pulse cadence: HP regain and MP refresh apply
/// on the same 180-tick boundary as Regen/Refresh.
pub fn resource_pulse(bag: Bag, tick: u64) -> (u16, u16) {
    if !tick.is_multiple_of(180) {
        return (0, 0);
    }
    (magnitude(bag, Kind::Regain), magnitude(bag, Kind::Refresh))
}

pub fn enmity_percent(bag: Bag) -> u16 {
    magnitude(bag, Kind::Enmity)
}

/// re848: with the kept story reward gear's Enmity (Sattva +3, Tamas -3;
/// `kept_gear::enmity_percent`), the total clamped to -50..100 as
/// LandSandBoat's enmity bonus.
pub fn scale_enmity(amount: u16, bag: Bag) -> u16 {
    scale_enmity_with(amount, bag, 0)
}
/// The same with the latent enmity percent that counts now.
pub(crate) fn scale_enmity_with(amount: u16, bag: Bag, latent: i32) -> u16 {
    let percent = (i32::from(enmity_percent(bag))
        + latent
        + i32::from(crate::kept_gear::enmity_percent(bag)))
    .clamp(-50, 100);
    (i64::from(amount) * i64::from(100 + percent) / 100).clamp(0, i64::from(u16::MAX)) as u16
}

pub fn describe(item: Item) -> Option<String> {
    let row = tables().iter().find(|row| row.item == item)?;
    Some(match row.kind {
        Kind::Haste => format!("Haste +{}%", row.magnitude),
        Kind::Refresh => format!("Refresh +{} MP/3s", row.magnitude),
        Kind::Regain => format!("Regain +{} HP/3s", row.magnitude),
        Kind::Enmity => format!("Enmity +{}%", row.magnitude),
        Kind::RangedAmmo => format!("DMG {} | Delay {} | Ammo", row.damage, row.delay),
        Kind::RangedWeapon => format!("DMG {} | Delay {} | Ranged weapon", row.damage, row.delay),
    })
}

fn slot_from_key(key: &str) -> Option<Slot> {
    Some(match key {
        "back" => Slot::Back,
        "waist" => Slot::Waist,
        "neck" => Slot::Neck,
        "earleft" => Slot::EarLeft,
        "ammo" => Slot::Ammo,
        "range" => Slot::Range,
        _ => return None,
    })
}

fn ranged_kind_from_key(key: &str) -> Option<Option<RangedKind>> {
    Some(match key {
        "none" => None,
        "arrow" => Some(RangedKind::Arrow),
        "bow" => Some(RangedKind::Bow),
        _ => return None,
    })
}

/// Strict authored parser: one row per kind in fixed order, own IDs only, and
/// every value cross-checked against the runtime row at its ordinal.
fn check_row(fields: &[&str], ordinal: usize) -> Result<Row, String> {
    if fields.len() != 11 {
        return Err("Malformed equipment modifier row".into());
    }
    let kind = Kind::from_key(fields[1]).ok_or("Unknown equipment modifier kind")?;
    if ordinal >= ROWS || kind != TABLES[ordinal].kind {
        return Err("Equipment modifier kind is out of order or gapped".into());
    }
    let expected = TABLES[ordinal];
    let slot = slot_from_key(fields[2]).ok_or("Unknown equipment modifier slot")?;
    if slot != expected.slot {
        return Err("Equipment modifier slot differs from its kind".into());
    }
    let number = |at: usize| -> Result<u32, String> {
        fields[at]
            .parse::<u32>()
            .map_err(|_| "Invalid equipment modifier number".to_string())
    };
    let item = number(3)?;
    if item != ITEM_BASE + ordinal as u32 || item != expected.item as u32 {
        return Err("Equipment modifier item is outside its reserved ordinal".into());
    }
    let level: u8 = number(4)?
        .try_into()
        .map_err(|_| "Invalid equipment modifier level")?;
    if !(LEVEL_MIN..=LEVEL_MAX).contains(&level) || level != expected.level {
        return Err("Equipment modifier level out of range".into());
    }
    let jobs = u32::from_str_radix(fields[5], 16).map_err(|_| "Invalid equipment modifier jobs")?;
    if jobs == 0 || jobs & !JOBS != 0 || jobs != expected.jobs {
        return Err("Equipment modifier job mask out of range".into());
    }
    let magnitude: u16 = number(6)?
        .try_into()
        .map_err(|_| "Invalid equipment modifier magnitude")?;
    let (low, high) = kind.magnitude_bounds();
    if !(low..=high).contains(&magnitude) || magnitude != expected.magnitude {
        return Err("Equipment modifier magnitude out of range".into());
    }
    let damage: u16 = number(7)?
        .try_into()
        .map_err(|_| "Invalid equipment modifier damage")?;
    let delay: u16 = number(8)?
        .try_into()
        .map_err(|_| "Invalid equipment modifier delay")?;
    let stack: u16 = number(9)?
        .try_into()
        .map_err(|_| "Invalid equipment modifier stack")?;
    if damage > 200 || damage != expected.damage || delay > 600 || delay != expected.delay {
        return Err("Equipment modifier damage/delay out of range".into());
    }
    if !(1..=99).contains(&stack) || stack != expected.stack {
        return Err("Equipment modifier stack out of range".into());
    }
    let ranged_kind =
        ranged_kind_from_key(fields[10]).ok_or("Unknown equipment modifier ranged kind")?;
    if ranged_kind != expected.ranged_kind {
        return Err("Equipment modifier ranged kind mismatch".into());
    }
    if kind.is_ranged() {
        if damage == 0 || delay == 0 {
            return Err("Equipment modifier ranged damage/delay out of range".into());
        }
    } else if damage != 0 || delay != 0 || stack != 1 || ranged_kind.is_some() {
        return Err("Equipment modifier armor row carries ranged fields".into());
    }
    Ok(expected)
}

fn parse(text: &str) -> Result<Vec<Row>, String> {
    if text.len() > 8192 {
        return Err("Equipment modifier source exceeds bound".into());
    }
    let mut lines = text.lines().filter(|line| !line.starts_with('#'));
    if lines.next() != Some("FFXI_EQUIPMENT_MODS 1") {
        return Err("Unknown equipment modifier header".into());
    }
    let mut rows = Vec::<Row>::new();
    let mut record = false;
    for line in lines.filter(|line| !line.is_empty()) {
        let fields = line.split_whitespace().collect::<Vec<_>>();
        match fields.first().copied() {
            Some("record") => {
                if fields
                    != [
                        "record",
                        "EQG1",
                        "revision1",
                        "fixed32",
                        "six-authored-modifiers",
                        "in-memory-only",
                        "no-save-extent",
                    ]
                    || record
                {
                    return Err("Unknown equipment modifier record line".into());
                }
                record = true;
            }
            Some("policy") => {
                if fields.len() < 2 {
                    return Err("Empty equipment modifier policy".into());
                }
            }
            Some("mod") if record => {
                let row = check_row(&fields, rows.len())?;
                if rows
                    .iter()
                    .any(|old| old.kind == row.kind || old.item == row.item)
                {
                    return Err("Duplicate equipment modifier row".into());
                }
                rows.push(row);
            }
            _ => return Err("Unknown equipment modifier line".into()),
        }
    }
    if !record {
        return Err("Equipment modifier record line is missing".into());
    }
    if rows.len() < ROWS {
        return Err("Equipment modifier table has a gap".into());
    }
    if rows.len() > ROWS {
        return Err("Equipment modifier table has a surplus row".into());
    }
    if rows.as_slice() != TABLES {
        return Err("Equipment modifier rows differ from their authored order".into());
    }
    Ok(rows)
}

fn bit(kind: Kind) -> u8 {
    1 << (kind as u8 - 1)
}

const MASK: u8 = (1 << ROWS) - 1;

/// Which authored rows the current loadout activates. In memory only: the
/// existing inventory/loadout save already carries the equipped items.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Active {
    mask: u8,
}

impl Active {
    pub fn of(bag: Bag) -> Self {
        let mut mask = 0;
        for kind in Kind::EVERY {
            if equipped(bag, kind) {
                mask |= bit(kind);
            }
        }
        Self { mask }
    }

    pub fn contains(self, kind: Kind) -> bool {
        self.mask & bit(kind) != 0
    }

    pub fn mask(self) -> u8 {
        self.mask
    }

    pub fn validate(self) -> Result<(), String> {
        validate_definition()?;
        if self.mask & !MASK != 0 {
            return Err("Invalid equipment modifier record; nothing to preserve".into());
        }
        Ok(())
    }

    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(b"EQG1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16] = self.mask;
        b
    }

    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown equipment modifier extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        validate_definition()?;
        if &b[..4] != b"EQG1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[17..].iter().any(|v| *v != 0)
        {
            return Err("Unknown equipment modifier revision/source/padding".into());
        }
        let active = Self { mask: b[16] };
        active.validate()?;
        if active.encode() != b {
            return Err("Noncanonical equipment modifier encoding".into());
        }
        Ok(active)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        campaign::Campaign,
        jobs::{Career, Job},
        journey::Journey,
    };

    fn career() -> Career {
        let mut career =
            Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        career.unlock_first_limit_break().unwrap();
        career.unlock_mountains().unwrap();
        career.unlock_crests().unwrap();
        career.unlock_clouds().unwrap();
        career.unlock_stars().unwrap();
        career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(LEVEL_MIN)
                    .unwrap(),
                crate::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        career
    }

    fn bag_with(kind: Kind) -> Bag {
        let career = career();
        let mut bag = Bag::default();
        bag.enable_loadout(career, Journey::Available).unwrap();
        assert!(bag.add(row(kind).item, 1));
        assert!(bag.equip_slot(row(kind).slot, Some(row(kind).item), career));
        bag
    }

    fn empty_bag() -> Bag {
        let career = career();
        let mut bag = Bag::default();
        bag.enable_loadout(career, Journey::Available).unwrap();
        bag
    }

    #[test]
    fn authored_rows_parse_and_each_consumer_applies_only_while_equipped() {
        validate_definition().unwrap();
        assert_eq!(armor_catalog().len(), 4);
        assert_eq!(ranged_catalog().len(), 2);
        let empty = empty_bag();
        assert_eq!(Active::of(empty), Active::default());
        for kind in Kind::EVERY {
            assert_eq!(magnitude(empty, kind), 0, "{:?} applied unequipped", kind);
            let bag = bag_with(kind);
            assert_eq!(magnitude(bag, kind), row(kind).effect_magnitude());
            assert!(Active::of(bag).contains(kind));
        }

        let bag = bag_with(Kind::Haste);
        assert_eq!(cast_percent(empty), 100);
        assert_eq!(cast_percent(bag), 85);
        assert_eq!(apply_cast_percent(50, bag), 42);
        assert_eq!(hasted_cycle(228, empty), 228);
        assert_eq!(hasted_cycle(228, bag), 198);
        assert!(crate::weapon_timing::valid_cycle(198));

        let bag = bag_with(Kind::Refresh);
        assert_eq!(resource_pulse(empty, 180), (0, 0));
        assert_eq!(resource_pulse(bag, 179), (0, 0));
        assert_eq!(resource_pulse(bag, 180), (0, 3));

        let bag = bag_with(Kind::Regain);
        assert_eq!(resource_pulse(bag, 180), (3, 0));
        assert_eq!(resource_pulse(empty, 180), (0, 0));

        let bag = bag_with(Kind::Enmity);
        assert_eq!(scale_enmity(100, empty), 100);
        assert_eq!(scale_enmity(100, bag), 110);
        let mut field = crate::enmity::Field::default();
        field.damage(20, 0, scale_enmity(100, bag), 7, 8).unwrap();
        assert_eq!(field.entry(20, 0), Some((220, 660)));

        let career = career();
        let ranged = bag_with(Kind::RangedWeapon);
        assert_eq!(
            crate::ranged_gear::shot(
                Some(Item::AuthoredRangedWeapon),
                Some(Item::AuthoredRangedAmmo),
                career
            )
            .unwrap()
            .damage,
            100
        );
        let deltas = crate::ranged_gear::shot(
            Some(Item::AuthoredRangedWeapon),
            Some(Item::AuthoredRangedAmmo),
            career,
        )
        .unwrap();
        assert_eq!((deltas.launcher_delay, deltas.ammo_delay), (360, 120));
        assert_eq!(magnitude(ranged, Kind::RangedWeapon), 60);
        assert_eq!(magnitude(empty, Kind::RangedWeapon), 0);
        let ammo = bag_with(Kind::RangedAmmo);
        assert_eq!(magnitude(ammo, Kind::RangedAmmo), 40);
        assert_eq!(magnitude(empty, Kind::RangedAmmo), 0);
    }

    #[test]
    fn fixed_active_record_is_strict_and_canonical() {
        let bag = bag_with(Kind::Haste);
        let active = Active::of(bag);
        assert_eq!(Active::decode(&active.encode()).unwrap(), active);
        assert_eq!(
            Active::decode(&[0; RECORD_SIZE]).unwrap(),
            Active::default()
        );
        let mut bad = active.encode();
        bad[4] ^= 1;
        assert!(Active::decode(&bad).is_err());
        let mut bad = active.encode();
        bad[8] ^= 1;
        assert!(Active::decode(&bad).is_err());
        let mut bad = active.encode();
        bad[17] = 1;
        assert!(Active::decode(&bad).is_err());
        let mut bad = active.encode();
        bad[16] |= 0x80;
        assert!(Active::decode(&bad).is_err());
        assert!(Active::decode(&active.encode()[..RECORD_SIZE - 1]).is_err());
        assert!(Active::default().validate().is_ok());
    }

    #[test]
    fn parser_rejects_malformed_unknown_out_of_range_duplicate_gap_and_kind_mismatch() {
        let haste = SOURCE
            .lines()
            .find(|line| line.starts_with("mod haste "))
            .unwrap();
        let ammo = SOURCE
            .lines()
            .find(|line| line.starts_with("mod ranged.ammo "))
            .unwrap();
        for bad in [
            SOURCE.replace(haste, ""),
            format!("{SOURCE}{haste}\n"),
            SOURCE.replace(haste, &haste.replace("haste", "temporal")),
            SOURCE.replace(haste, &haste.replace("40036", "40035")),
            SOURCE.replace(haste, &haste.replace(" 70 ", " 69 ")),
            SOURCE.replace(haste, &haste.replace("7ffffe", "800000")),
            SOURCE.replace(haste, &haste.replace(" 15 ", " 31 ")),
            SOURCE.replace(haste, &haste.replace("back", "waist")),
            SOURCE.replace(ammo, &ammo.replace("arrow", "bow")),
            SOURCE.replace(ammo, &ammo.replace("99", "0")),
            SOURCE.replace("FFXI_EQUIPMENT_MODS 1", "FFXI_EQUIPMENT_MODS 2"),
            SOURCE.replace(
                "record EQG1 revision1 fixed32 six-authored-modifiers in-memory-only no-save-extent",
                "",
            ),
            SOURCE.replace("mod haste", "modx haste"),
        ] {
            assert!(parse(&bad).is_err(), "accepted: {bad}");
        }
        let rows = SOURCE
            .lines()
            .filter(|line| line.starts_with("mod "))
            .collect::<Vec<_>>();
        let reordered = SOURCE
            .replace(rows[0], "")
            .replace(rows[1], rows[0])
            .replace(
                "FFXI_EQUIPMENT_MODS 1",
                &format!("FFXI_EQUIPMENT_MODS 1\n{}", rows[1]),
            );
        assert!(parse(&reordered).is_err());
    }
}
