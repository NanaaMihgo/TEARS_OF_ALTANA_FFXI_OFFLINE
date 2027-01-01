//! re775: the Mog House and its Mog Safe.
//!
//! In the original game each nation's towns (and Jeuno, Aht Urhgan and the
//! [S] cities) have a residential zone line (`zmr*` triggers) that takes the
//! player into their own Mog House: a small room the client draws from its
//! own room model (file-table slot 100 + model id), with the room's moogle,
//! the Mog Safe and the job change. Leaving puts the player back outside the
//! entrance of the zone they came from.
//!
//! What is data here:
//! - `content/lsb/mog-house.tsv` (LandSandBoat, GPL): each town's exit
//!   point, the zone-line tags that lead in, which nation's room the town
//!   shows and the room model for a citizen / anyone else, and the room
//!   moogle's npc_list row ([`exits`]).
//! - The owned entrance triggers and their arrival markers (the `zmr*`
//!   records of the town's own zone file), baked by
//!   `asset_cache::mog_house` into the private `mog.houses` list the viewer
//!   hands to the host as trusted session configuration ([`Catalog`],
//!   `FFXI_MOG_HOUSES`). Without it no entrance is configured and the Mog
//!   House is simply not entered.
//!
//! What is engine policy:
//! - The room is presentation. The host keeps the player at the entrance's
//!   arrival point in the town while they are inside ([`Visit`]); no host
//!   movement, combat or encounter runs in the room, and the room's drawn
//!   walk is the viewer's own. Entering needs the player at an owned entrance
//!   (within [`ENTRANCE_REACH`] of its trigger box), out of combat, with no
//!   event, shop or dialogue open.
//! - Inside, the moogle offers the Mog Safe, the home storage and the job
//!   change (the original's Mog House job change; the town's home job
//!   station still works as before).
//! - The Mog Safe holds [`SAFE_SLOTS`] stacks (LandSandBoat's default safe
//!   size, no expansions) with the home storage's stacking rules; rare items
//!   ([`safe_refuses`]) stay out so a unique item is never held twice.
//!
//! Persistence: the Mog Safe and an open visit are the MOG1 record of
//! save156 (`world_host::save`), written only when either is used.
use crate::{inventory::Item, storage::Storage};
use glam::Vec3;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/mog-house.tsv");

/// The Mog Safe's stacks (LandSandBoat's `char_storage.safe` default).
pub const SAFE_SLOTS: usize = crate::storage::CAPACITY;
/// Engine policy: entering needs the player's feet within this distance of
/// the owned entrance trigger box (the client enters on touching it).
pub const ENTRANCE_REACH: f32 = 2.0;

/// One town's Mog House exit (`content/lsb/mog-house.tsv`).
#[derive(Clone, Debug, PartialEq)]
pub struct Exit {
    pub zone: u16,
    pub entrance: u8,
    /// Where leaving puts the player (engine frame, feet).
    pub position: Vec3,
    pub heading: f32,
    /// The owned entrance triggers' tags (little-endian u32 of the four bytes).
    pub lines: Vec<u32>,
    /// The nation whose own room this town shows (`None`: one room for all).
    pub nation: Option<crate::campaign::Campaign>,
    pub own_model: u16,
    pub other_model: u16,
    /// The room moogle's npc_list (LandSandBoat) id.
    pub moogle: Option<u32>,
}

impl Exit {
    /// The room model the player sees: the nation's own room for its
    /// citizens, the other room for everyone else.
    pub fn model(&self, home: Option<crate::campaign::Campaign>) -> u16 {
        if self.nation.is_none() || self.nation == home {
            self.own_model
        } else {
            self.other_model
        }
    }
}

fn parse(source: &str) -> Result<Vec<Exit>, String> {
    let mut out: Vec<Exit> = Vec::new();
    for line in source
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        let f: Vec<&str> = line.split('\t').collect();
        let [zone, entrance, x, y, z, rot, axis, spread, lines, nation, own, other, moogle] = f[..]
        else {
            return Err(format!("mog-house row needs 13 columns: {line}"));
        };
        let n = |s: &str| {
            s.parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or(format!("number: {line}"))
        };
        if !matches!(axis, "x" | "z" | "r") || n(spread)? < 0. {
            return Err(format!("axis: {line}"));
        }
        let exit = Exit {
            zone: zone.parse().map_err(|_| format!("zone: {line}"))?,
            entrance: entrance.parse().map_err(|_| format!("entrance: {line}"))?,
            position: Vec3::new(n(x)?, -n(y)?, n(z)?),
            heading: crate::lsb_npcs::heading(rot.parse().map_err(|_| format!("rot: {line}"))?),
            lines: if lines == "-" {
                Vec::new()
            } else {
                lines
                    .split(',')
                    .map(|v| v.parse::<u32>().map_err(|_| format!("line: {line}")))
                    .collect::<Result<_, _>>()?
            },
            nation: match nation {
                "-" => None,
                k => Some(crate::campaign::Campaign::parse(k)?),
            },
            own_model: own.parse().map_err(|_| format!("model: {line}"))?,
            other_model: other.parse().map_err(|_| format!("model: {line}"))?,
            moogle: match moogle {
                "-" => None,
                m => Some(u32::from_str_radix(m, 16).map_err(|_| format!("moogle: {line}"))?),
            },
        };
        if out
            .iter()
            .any(|e| e.zone == exit.zone && e.entrance == exit.entrance)
            || exit.entrance == 0
        {
            return Err(format!("duplicate Mog House exit: {line}"));
        }
        out.push(exit);
    }
    Ok(out)
}

/// Every Mog House exit of the table, in table order.
pub fn exits() -> &'static [Exit] {
    static TABLE: OnceLock<Vec<Exit>> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("LandSandBoat mog-house.tsv"))
}

/// The exit `entrance` of `zone`.
pub fn exit(zone: u16, entrance: u8) -> Option<&'static Exit> {
    exits()
        .iter()
        .find(|e| e.zone == zone && e.entrance == entrance)
}

/// The exit whose entrance line is this owned trigger tag.
pub fn exit_for_line(zone: u16, tag: [u8; 4]) -> Option<&'static Exit> {
    let tag = u32::from_le_bytes(tag);
    exits()
        .iter()
        .find(|e| e.zone == zone && e.lines.contains(&tag))
}

/// The room moogle's identity in `zone`, as an owned/LandSandBoat row id.
pub fn moogle(zone: u16) -> Option<u32> {
    let lsb = exits().iter().find(|e| e.zone == zone)?.moogle?;
    Some(
        crate::lsb_npcs::rows()
            .iter()
            .find(|r| r.lsb_id == lsb)
            .map_or(lsb, |r| r.id),
    )
}

/// One owned entrance trigger and its arrival marker (trusted session
/// configuration baked from the owned zone files).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entrance {
    pub zone: u16,
    pub entrance: u8,
    pub tag: [u8; 4],
    /// Trigger box centre (engine frame), turn about +Y, full extents.
    pub centre: Vec3,
    pub yaw: f32,
    pub scale: Vec3,
    /// The owned arrival marker the trigger names (the street outside the
    /// door, engine frame feet) and its heading into the zone.
    pub arrival: Vec3,
    pub arrival_heading: f32,
}

impl Entrance {
    /// The box coordinates (each in [-0.5, 0.5] inside) of an engine-frame
    /// point, as `formats::zone_line` reads the client's box.
    fn local(&self, p: Vec3) -> Vec3 {
        let d = p - self.centre;
        // The client frame has y down: its turn about its vertical axis
        // reads the same on x/z.
        let (s, c) = self.yaw.sin_cos();
        Vec3::new(
            (d.x * c - d.z * s) / self.scale.x.max(1e-3),
            -d.y / self.scale.y.max(1e-3),
            (d.x * s + d.z * c) / self.scale.z.max(1e-3),
        )
    }
    /// Whether the player's feet are within `reach` of the box (its ground
    /// footprint widened by `reach`, any height within 3 m of the box).
    pub fn near(&self, feet: Vec3, reach: f32) -> bool {
        let l = self.local(feet);
        let wx = 0.5 + reach / self.scale.x.max(1e-3);
        let wz = 0.5 + reach / self.scale.z.max(1e-3);
        l.x.abs() <= wx
            && l.z.abs() <= wz
            && (feet.y - self.centre.y).abs() <= 0.5 * self.scale.y + 3.
    }
    /// Whether the engine-frame segment `a`→`b` touches the box.
    pub fn crossed(&self, a: Vec3, b: Vec3) -> bool {
        let (la, lb) = (self.local(a), self.local(b));
        let inside = |l: Vec3| l.abs().max_element() <= 0.5;
        if inside(la) || inside(lb) {
            return true;
        }
        (1..=8).any(|k| inside(la.lerp(lb, k as f32 / 8.)))
    }
}

/// The trusted entrance list of a session.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Catalog {
    pub entrances: Vec<Entrance>,
}

impl Catalog {
    /// The configured entrances of `zone` that the LandSandBoat table knows.
    pub fn zone(&self, zone: u16) -> impl Iterator<Item = &Entrance> {
        self.entrances
            .iter()
            .filter(move |e| e.zone == zone && exit(e.zone, e.entrance).is_some())
    }
    /// Check a baked list: every entrance a known exit's own line, finite,
    /// no duplicate.
    pub fn validate(&self) -> Result<(), String> {
        for (i, e) in self.entrances.iter().enumerate() {
            let known = exit(e.zone, e.entrance)
                .is_some_and(|x| x.lines.contains(&u32::from_le_bytes(e.tag)));
            if !known
                || !e.centre.is_finite()
                || !e.scale.is_finite()
                || e.scale.min_element() <= 0.
                || !e.arrival.is_finite()
                || !e.yaw.is_finite()
                || !e.arrival_heading.is_finite()
                || self.entrances[..i]
                    .iter()
                    .any(|o| o.tag == e.tag && o.zone == e.zone)
            {
                return Err(format!(
                    "Mog House entrance {} {} is not a LandSandBoat Mog House line",
                    e.zone,
                    String::from_utf8_lossy(&e.tag)
                ));
            }
        }
        Ok(())
    }
}

/// The open visit: which room the player is in and where leaving puts
/// them (the entrance's arrival point in the town).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visit {
    pub zone: u16,
    pub entrance: u8,
    pub model: u16,
    pub back: Vec3,
    pub back_heading: f32,
}

/// The saved Mog House state (MOG1): the Mog Safe and an open visit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Record {
    pub visit: Option<Visit>,
    pub safe: Storage,
}

const HEADER: usize = 40;
pub const RECORD_SIZE: usize = HEADER + crate::storage::RECORD_SIZE;

/// Items the Mog Safe never holds: unique (rare) items, the home storage's
/// one-of quest items and anything the home storage refuses.
pub fn safe_refuses(item: Item) -> bool {
    item.stars_rare()
        || crate::drop_gear::rare(item)
        || !item.treasure_key() && crate::lsb_shops::value(item).is_some_and(|v| v.rare())
        || quest_counted(item)
}
/// The one-of items a quest counts in the inventory and the home storage.
pub(crate) fn quest_counted(item: Item) -> bool {
    crate::limit_break::ITEMS.contains(&item)
        || matches!(
            item,
            Item::MineGravel
                | Item::MythrilSand
                | Item::OrcishAxe
                | Item::OrcishMailScales
                | Item::DamselflyWorm
                | Item::MagickedSkull
                | Item::CrabApron
                | Item::DelkfuttKey
                | Item::QuadavCharm
                | Item::QuadavAuguryShell
                | Item::TenshodoInvite
        )
}

impl Record {
    pub fn used(&self) -> bool {
        self.visit.is_some() || self.safe != Storage::default()
    }
    pub fn inside(&self) -> bool {
        self.visit.is_some()
    }
    /// The Mog Safe's own refusals before the storage rules.
    pub fn safe_blocker(
        &self,
        bag: crate::inventory::Bag,
        item: Item,
        count: u16,
        expected: u16,
        deposit: bool,
    ) -> Option<&'static str> {
        if deposit && safe_refuses(item) {
            return Some("The Mog Safe does not hold rare items");
        }
        self.safe.blocker(bag, item, count, expected, deposit)
    }
    pub fn validate(&self, career: crate::jobs::Career) -> Result<(), String> {
        self.safe.validate(career)?;
        if self
            .safe
            .slots()
            .iter()
            .filter_map(|s| s.item)
            .any(safe_refuses)
        {
            return Err("The Mog Safe holds a rare item.".into());
        }
        if let Some(v) = self.visit {
            let known = exit(v.zone, v.entrance)
                .is_some_and(|e| v.model == e.own_model || v.model == e.other_model);
            if !known || !v.back.is_finite() || !v.back_heading.is_finite() {
                return Err("Invalid Mog House visit.".into());
            }
        }
        Ok(())
    }
    pub fn encode(&self) -> [u8; RECORD_SIZE] {
        let mut out = [0; RECORD_SIZE];
        out[..4].copy_from_slice(b"MOG1");
        out[4..8].copy_from_slice(&1u32.to_le_bytes());
        out[8..10].copy_from_slice(&(SAFE_SLOTS as u16).to_le_bytes());
        if let Some(v) = self.visit {
            out[10] = 1;
            out[11] = v.entrance;
            out[12..14].copy_from_slice(&v.zone.to_le_bytes());
            out[14..16].copy_from_slice(&v.model.to_le_bytes());
            for (i, f) in [v.back.x, v.back.y, v.back.z, v.back_heading]
                .into_iter()
                .enumerate()
            {
                out[16 + 4 * i..20 + 4 * i].copy_from_slice(&f.to_le_bytes());
            }
        }
        out[HEADER..].copy_from_slice(&self.safe.encode());
        out
    }
    pub fn decode(bytes: &[u8], career: crate::jobs::Career) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE
            || &bytes[..4] != b"MOG1"
            || bytes[4..8] != 1u32.to_le_bytes()
            || bytes[8..10] != (SAFE_SLOTS as u16).to_le_bytes()
            || bytes[10] > 1
            || bytes[32..HEADER] != [0; HEADER - 32]
        {
            return Err("Unknown Mog House record (MOG1); retain the save.".into());
        }
        let f = |i: usize| f32::from_le_bytes(bytes[16 + 4 * i..20 + 4 * i].try_into().unwrap());
        let visit = if bytes[10] == 1 {
            Some(Visit {
                zone: u16::from_le_bytes(bytes[12..14].try_into().unwrap()),
                entrance: bytes[11],
                model: u16::from_le_bytes(bytes[14..16].try_into().unwrap()),
                back: Vec3::new(f(0), f(1), f(2)),
                back_heading: f(3),
            })
        } else {
            if bytes[11..32].iter().any(|b| *b != 0) {
                return Err("Noncanonical Mog House record (MOG1).".into());
            }
            None
        };
        let (safe, former) =
            crate::inventory::noting_former(|| Storage::decode(&bytes[HEADER..], career));
        let record = Self { visit, safe: safe? };
        record.validate(career)?;
        if !former && record.encode() != bytes {
            return Err("Noncanonical Mog House record (MOG1).".into());
        }
        Ok(record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_holds_every_nation_and_jeuno_with_their_lines() {
        let e = exits();
        assert_eq!(e.len(), 21);
        let southern = exit(230, 1).unwrap();
        assert_eq!(southern.lines, vec![u32::from_le_bytes(*b"zmr0")]);
        assert_eq!(southern.position, Vec3::new(159.5, 2., 160.));
        assert_eq!(
            southern.model(Some(crate::campaign::Campaign::SanDoria)),
            0x121
        );
        assert_eq!(
            southern.model(Some(crate::campaign::Campaign::Bastok)),
            0x101
        );
        assert_eq!(southern.model(None), 0x101);
        assert_eq!(exit(243, 1).unwrap().model(None), 0x100);
        // LandSandBoat's comment names Windurst Walls' line under 238.
        assert_eq!(exit_for_line(239, *b"zmr8").map(|e| e.zone), Some(239));
        assert_eq!(
            exit(235, 2).unwrap().lines,
            vec![u32::from_le_bytes(*b"zmra")]
        );
        assert!(moogle(230).is_some());
        assert!(e.iter().all(|x| x.moogle.is_some()));
    }

    #[test]
    fn entrance_box_reach_and_crossing() {
        let e = Entrance {
            zone: 230,
            entrance: 1,
            tag: *b"zmr0",
            centre: Vec3::new(10., 0., 10.),
            yaw: 0.,
            scale: Vec3::new(2., 4., 1.),
            arrival: Vec3::new(10., 0., 8.),
            arrival_heading: 0.,
        };
        assert!(e.near(Vec3::new(10., 0., 10.), 0.));
        assert!(e.near(Vec3::new(10., 0., 11.9), 2.));
        assert!(!e.near(Vec3::new(10., 0., 13.), 2.));
        assert!(e.crossed(Vec3::new(10., 0., 8.), Vec3::new(10., 0., 12.)));
        assert!(!e.crossed(Vec3::new(14., 0., 8.), Vec3::new(14., 0., 12.)));
        let mut c = Catalog { entrances: vec![e] };
        assert!(c.validate().is_ok());
        c.entrances[0].tag = *b"zmr9";
        assert!(c.validate().is_err());
    }

    #[test]
    fn record_round_trip_is_canonical_and_refuses_rare_items() {
        let career = crate::jobs::Career::start_campaign(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let empty = Record::default();
        assert!(!empty.used());
        let mut r = Record {
            visit: Some(Visit {
                zone: 230,
                entrance: 1,
                model: 0x121,
                back: Vec3::new(159.5, 2., 160.),
                back_heading: 1.,
            }),
            safe: Storage::default(),
        };
        let mut bag = crate::inventory::Bag::default();
        assert!(bag.add(Item::Antidote, 3));
        assert!(r.safe_blocker(bag, Item::Antidote, 2, 3, true).is_none());
        assert!(r.safe.transfer(&mut bag, Item::Antidote, 2, 3, true));
        assert!(r.used() && r.inside());
        let bytes = r.encode();
        assert_eq!(Record::decode(&bytes, career).unwrap(), r);
        let mut bad = bytes;
        bad[33] = 1;
        assert!(Record::decode(&bad, career).is_err());
        let mut unknown = bytes;
        unknown[13] = 0x7f;
        assert!(Record::decode(&unknown, career).is_err());
        assert!(safe_refuses(Item::DelkfuttKey));
    }
}
