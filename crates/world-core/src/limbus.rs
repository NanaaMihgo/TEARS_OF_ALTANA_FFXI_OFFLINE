//! Limbus: Temenos (37) and Apollyon (38), and the ways in and out.
//!
//! The data is LandSandBoat's (`content/lsb/limbus.tsv`, GPL-3.0-or-later
//! data); its legacy Limbus scripts (`documentation/limbus/`, which
//! LandSandBoat keeps for reference and no longer runs, and
//! `zones/AlTaieu/npcs/Swirling_Vortex.lua` before it was disabled) were
//! read as a behaviour reference; no code is copied. The rules:
//!
//! - **Temenos** is walked into from Al'Taieu and back through the owned
//!   zone lines (`zone_line_passages::Passage::AltaieuToTemenos`;
//!   LandSandBoat's `zonelines.sql` holds the same pair), an open walk as
//!   LandSandBoat's.
//! - **Apollyon.** Al'Taieu's two Swirling Vortexes carry a character into
//!   Apollyon (the west one to the west entrance, the east one to the east,
//!   LandSandBoat's `xi.limbus.enter`), asking nothing, as LandSandBoat's
//!   vortex did. Its two Radiant Aureoles carry a character back to the
//!   Al'Taieu landing beside the vortex (LandSandBoat's exit events 100 and
//!   101). ENGINE-AUTHORED: LandSandBoat's exits are trigger boxes round
//!   the aureoles (`registerCuboidTriggerArea` 1 and 2) that play a
//!   yes/no event; here the aureole is examined and its passage chosen
//!   from the warp menu, as Dynamis's Somnial Threshold is.
//! - **The cards.** Al'Taieu's nine Aw'euvhi (field spawn revision 28) give
//!   the White, Red or Black Card as they fall, three of them each, when the
//!   card is not held (LandSandBoat's `Aweuvhi.lua`; [`card`]). The cards
//!   are key items of the quest ledger (`crate::quest_log`), as the other
//!   LandSandBoat key items the engine carries outside its own story.
//! - **The Cosmo-Cleanse.** Sagheera (Port Jeuno) sells it (LandSandBoat's
//!   `Sagheera.lua`, option 3 of its menu): only once Chains of Promathia has
//!   reached 8-1 Garden of Antiquity, only while it is not held, for 15,000
//!   gil (LandSandBoat's `COSMO_CLEANSE_BASE_COST`; 1,000 with the
//!   Rhapsody in Mauve). LandSandBoat also waits twenty hours (one with the
//!   Rhapsody in Mauve) after the last entry into a sector; as Dynamis's
//!   wait between entries, that wait is not carried (the rules hold no
//!   trusted real-time clock). ENGINE-AUTHORED: her owned
//!   menu event (310) is not played; she is a menu site
//!   (`warp_network::Role::LimbusVendor`) whose one row buys it.
//! - **The sectors** are `crate::limbus_sectors` (NW, SE, NE and Central
//!   Apollyon and Temenos's Northern Tower). Not served (documented gaps,
//!   `docs/STATUS.md`): the other sectors, whose scripts hold rules that
//!   module's table does not (race checks, mimics, shuffled crate kinds,
//!   bosses' scripted spawns).
use crate::warp_network::{server_point, Point};
use glam::Vec3;
use std::sync::OnceLock;

/// The data table's source.
pub const SOURCE: &str = include_str!("../content/lsb/limbus.tsv");

/// The engine's Limbus area ordinals.
pub const TEMENOS: u16 = crate::landscapes::TEMENOS;
pub const APOLLYON: u16 = crate::landscapes::APOLLYON;
/// Al'Taieu, where the ways in stand.
pub const AL_TAIEU: u16 = crate::landscapes::AL_TAIEU;

/// What examining a passage says (ENGINE-AUTHORED: LandSandBoat plays the
/// vortex's and the exit's events), and Sagheera's page (ENGINE-AUTHORED:
/// her owned menu event is not played).
pub mod text {
    pub const VORTEX: &str = "A swirling vortex of light. It leads into Apollyon.";
    pub const AUREOLE: &str = "A radiant aureole. It leads back to Al'Taieu.";
    pub const SAGHEERA: &str =
        "Sagheera: Those who would enter Limbus must first be cleansed. I can see to that, for a price.";
    pub const NOT_YET: &str = "Sagheera has nothing for you yet.";
    /// A sector's entry vortex (`crate::limbus_sectors`).
    pub const ENTRY: &str =
        "A swirling vortex. A thin slot waits for a card polished with the Cosmo-Cleanse.";
    /// Temenos's entry, its Matter Diffusion Module.
    pub const MODULE: &str =
        "A Matter Diffusion Module. A thin slot waits for a card polished with the Cosmo-Cleanse.";
    /// The page of the entry named `name`.
    pub fn entry(name: &str) -> &'static str {
        if name == "Matter Diffusion Module" {
            MODULE
        } else {
            ENTRY
        }
    }
    /// An Armoury Crate not shown yet, and one opened.
    pub const SEALED: &str = "An Armoury Crate. It will not open.";
    pub const EMPTY: &str = "The Armoury Crate is empty.";
    /// A crate locked until a monster falls (Temenos's Eastern Tower).
    pub const LOCKED: &str = "The Armoury Crate is locked. It cannot be opened now.";
}

/// Limbus's key items (LandSandBoat's `xi.ki` numbers, the quest ledger's
/// key items): the three cards and the Cosmo-Cleanse.
pub const WHITE_CARD: u16 = 349;
pub const RED_CARD: u16 = 350;
pub const BLACK_CARD: u16 = 351;
pub const COSMO_CLEANSE: u16 = 734;
/// Rhapsodies of Vana'diel's key item that cheapens the Cosmo-Cleanse.
pub const RHAPSODY_IN_MAUVE: u16 = 2889;
/// Port Jeuno, and Sagheera there (a resident, `lsb_npcs`).
pub const PORT_JEUNO: u16 = 246;
pub const SAGHEERA: u32 = 0x010f_6082;
/// The Cosmo-Cleanse's price (LandSandBoat's `COSMO_CLEANSE_BASE_COST`), and
/// with the Rhapsody in Mauve.
pub const COSMO_CLEANSE_PRICE: u32 = 15_000;
pub const COSMO_CLEANSE_MAUVE_PRICE: u32 = 1_000;
/// Sagheera's menu action (`warp_network::Choice::Limbus`).
pub const BUY_COSMO_CLEANSE: u8 = 1;
pub const ACTIONS: [u8; 1] = [BUY_COSMO_CLEANSE];

/// The Cosmo-Cleanse's price, with or without the Rhapsody in Mauve.
pub fn cosmo_cleanse_price(mauve: bool) -> u32 {
    if mauve {
        COSMO_CLEANSE_MAUVE_PRICE
    } else {
        COSMO_CLEANSE_PRICE
    }
}

/// Why Sagheera does not sell the Cosmo-Cleanse now: `promathia` is how
/// many Chains of Promathia missions are complete, `held` whether it is
/// held, `gil` the gil on hand, `mauve` whether the Rhapsody in Mauve is.
pub fn cosmo_cleanse_blocker(promathia: u8, held: bool, gil: u32, mauve: bool) -> Option<String> {
    if promathia < crate::mission_line::GARDEN_OF_ANTIQUITY {
        Some("Requires Chains of Promathia 8-1, Garden of Antiquity".into())
    } else if held {
        Some("You already hold the Cosmo-Cleanse".into())
    } else if gil < cosmo_cleanse_price(mauve) {
        Some(format!("Requires {} gil", cosmo_cleanse_price(mauve)))
    } else {
        None
    }
}

/// What the Limbus lines of the battle log say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Log {
    /// A key item obtained (a card, the Cosmo-Cleanse).
    Obtained(u16),
    /// The Cosmo-Cleanse bought for this much gil.
    Paid(u32),
    /// A sector's line (`crate::limbus_sectors`).
    Sector(crate::limbus_sectors::Event),
}

impl Log {
    pub fn text(self) -> String {
        match self {
            Self::Obtained(key) => format!(
                "Obtained key item: {}.",
                crate::quest_log::key_item_name(key)
            ),
            Self::Paid(gil) => format!("You pay {gil} gil."),
            Self::Sector(e) => e.line(),
        }
    }
}

/// The key item a fall of monster `id` of `zone` gives (Al'Taieu's
/// Aw'euvhi and their cards).
pub fn card(zone: u16, id: u32) -> Option<u16> {
    table()
        .cards
        .iter()
        .find(|c| c.0 == zone && c.1 == id)
        .map(|c| c.2)
}

/// Sagheera's site: where she stands (her resident row, `lsb_npcs`).
pub fn vendor() -> Option<(u32, &'static str, Point)> {
    let r = crate::lsb_npcs::row(SAGHEERA)?;
    (r.zone == PORT_JEUNO).then_some((
        SAGHEERA,
        "Sagheera",
        Point {
            zone: r.zone,
            position: r.position,
            heading: r.heading,
        },
    ))
}

/// One passage: a site and where it carries a character.
#[derive(Clone, Debug, PartialEq)]
pub struct Passage {
    pub zone: u16,
    /// Owned entity id.
    pub id: u32,
    pub name: &'static str,
    pub position: Vec3,
    pub heading: f32,
    pub arrival: Point,
}

impl Passage {
    /// Whether it leads into Apollyon (else out of it).
    pub fn inward(&self) -> bool {
        self.arrival.zone == APOLLYON
    }
    /// What examining it says.
    pub fn page(&self) -> &'static str {
        if self.inward() {
            text::VORTEX
        } else {
            text::AUREOLE
        }
    }
}

/// Whether `zone` is one of Limbus's areas.
pub fn is_limbus(zone: u16) -> bool {
    zone == TEMENOS || zone == APOLLYON
}

struct Table {
    passages: Vec<Passage>,
    /// (zone, owned id, key item).
    cards: Vec<(u16, u32, u16)>,
}

fn parse(text: &'static str) -> Result<Table, String> {
    let mut out = Vec::new();
    let mut cards = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let f: Vec<&'static str> = line.split('\t').collect();
        let float = |s: &str| {
            s.parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("limbus number: {line}"))
        };
        let n = |s: &str| {
            s.parse::<u32>()
                .map_err(|_| format!("limbus integer: {line}"))
        };
        let zone = |s: &str| u16::try_from(n(s)?).map_err(|_| format!("limbus zone: {line}"));
        let rot = |s: &str| u8::try_from(n(s)?).map_err(|_| format!("limbus rot: {line}"));
        match f[..] {
            ["passage", z, owned, name, x, y, w, r, d, dx, dy, dz, dr] => {
                let z = zone(z)?;
                let d = zone(d)?;
                let id =
                    u32::from_str_radix(owned, 16).map_err(|_| format!("limbus id: {line}"))?;
                if id >> 24 != 1 || (id >> 12) & 0xfff != u32::from(z) || id & 0xfff == 0 {
                    return Err(format!("limbus entity of another zone: {line}"));
                }
                let ways = (z == AL_TAIEU && d == APOLLYON && name == "Swirling Vortex")
                    || (z == APOLLYON && d == AL_TAIEU && name == "Radiant Aureole");
                if !ways {
                    return Err(format!("limbus passage: {line}"));
                }
                let at = server_point(z, float(x)?, float(y)?, float(w)?, rot(r)?);
                out.push(Passage {
                    zone: z,
                    id,
                    name,
                    position: at.position,
                    heading: at.heading,
                    arrival: server_point(d, float(dx)?, float(dy)?, float(dz)?, rot(dr)?),
                });
            }
            ["card", z, owned, key] => {
                let z = zone(z)?;
                let id =
                    u32::from_str_radix(owned, 16).map_err(|_| format!("limbus id: {line}"))?;
                let key = u16::try_from(n(key)?).map_err(|_| format!("limbus key: {line}"))?;
                if z != AL_TAIEU
                    || id >> 12 != 0x01000 | u32::from(z)
                    || ![WHITE_CARD, RED_CARD, BLACK_CARD].contains(&key)
                    || cards.iter().any(|c: &(u16, u32, u16)| c.1 == id)
                {
                    return Err(format!("limbus card: {line}"));
                }
                cards.push((z, id, key));
            }
            _ => return Err(format!("limbus row: {line}")),
        }
    }
    let inward = out.iter().filter(|p| p.inward()).count();
    if out.len() != 4 || inward != 2 {
        return Err("limbus table shape".into());
    }
    for key in [WHITE_CARD, RED_CARD, BLACK_CARD] {
        if cards.iter().filter(|c| c.2 == key).count() != 3 {
            return Err("limbus cards: three monsters give each card".into());
        }
    }
    Ok(Table {
        passages: out,
        cards,
    })
}

fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("limbus table"))
}

/// The passages, in table order (the index of `warp_network::Network::Limbus`).
pub fn passages() -> &'static [Passage] {
    &table().passages
}

/// The warp links of the passages, (from, to) area ordinals, which a
/// catalog's reach check takes as links (`world_host::connections`).
pub fn reach() -> impl Iterator<Item = (u16, u16)> {
    passages().iter().map(|p| (p.zone, p.arrival.zone))
}

/// Validate the table (start-up).
pub fn validate() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_holds_two_ways_in_and_two_ways_out() {
        validate().unwrap();
        let p = passages();
        assert_eq!(p.len(), 4);
        // The west vortex leads to the west entrance, the east one to the
        // east (LandSandBoat's entrances 0 and 1).
        let west = &p[0];
        assert_eq!((west.zone, west.id), (AL_TAIEU, 0x0102_120c));
        assert_eq!(west.arrival.zone, APOLLYON);
        assert_eq!(west.arrival.position, Vec3::new(-668., -0.1, -666.));
        let east = &p[1];
        assert_eq!(east.id, 0x0102_120d);
        assert_eq!(east.arrival.position, Vec3::new(643., -0.1, -600.));
        // Each aureole returns to the Al'Taieu landing beside the vortex
        // that leads to its side.
        for (out, way_in) in [(&p[2], west), (&p[3], east)] {
            assert_eq!(out.zone, APOLLYON);
            assert_eq!(out.arrival.zone, AL_TAIEU);
            assert!(!out.inward());
            assert!(out.arrival.position.distance(way_in.position) < 5.);
            assert!(way_in.arrival.position.distance(out.position) < 50.);
        }
        assert!(is_limbus(TEMENOS) && is_limbus(APOLLYON) && !is_limbus(AL_TAIEU));
        // The reach check links Apollyon both ways.
        assert_eq!(reach().filter(|r| *r == (AL_TAIEU, APOLLYON)).count(), 2);
        assert_eq!(reach().filter(|r| *r == (APOLLYON, AL_TAIEU)).count(), 2);
        assert_eq!(west.page(), text::VORTEX);
        assert_eq!(p[2].page(), text::AUREOLE);
    }

    #[test]
    fn each_passage_offers_its_own_way_free_and_unregistered() {
        use crate::warp_network as wn;
        let gate = |_: u16| None;
        let maw = |_: u8| false;
        let ctx = wn::Context {
            book: wn::Book::default(),
            gil: 0,
            white: false,
            level: 1,
            gate: &gate,
            maw_open: &maw,
        };
        for (i, p) in passages().iter().enumerate() {
            let site = wn::site_for(p.zone, p.id).expect("a passage is a warp site");
            assert_eq!(site.role, wn::Role::LimbusPassage(i as u8));
            assert_eq!(site.name, p.name);
            assert!(wn::registers(site).is_none());
            let menu = wn::menu(site, &ctx);
            let ways: Vec<_> = menu
                .entries
                .iter()
                .filter(|e| matches!(e.choice, wn::Choice::Go(_)))
                .collect();
            assert_eq!(ways.len(), 1, "{}", p.name);
            let wn::Choice::Go(key) = ways[0].choice else {
                unreachable!()
            };
            assert_eq!(key.network, wn::Network::Limbus);
            assert_eq!(usize::from(key.index), i);
            assert_eq!(ways[0].fee, 0);
            assert_eq!(ways[0].blocker, None);
            assert_eq!(wn::destination(key).unwrap().arrival, p.arrival);
            assert_eq!(wn::pages(site, false), vec![p.page().to_owned()]);
        }
    }

    /// Al'Taieu's nine Aw'euvhi give the cards, three each, every one a
    /// field spawn of the table; Sagheera stands in Port Jeuno.
    #[test]
    fn the_aweuvhi_give_the_cards_and_sagheera_sells_the_cosmo_cleanse() {
        let ids: Vec<u32> = (0..9).map(|k| 0x0102_11ab + 2 * k).collect();
        for (k, id) in ids.iter().enumerate() {
            let key = [WHITE_CARD, RED_CARD, BLACK_CARD][k / 3];
            assert_eq!(card(AL_TAIEU, *id), Some(key), "{id:#x}");
            assert!(card(TEMENOS, *id).is_none());
            let s = crate::field_spawns::spawn(*id).expect("a field spawn");
            assert_eq!((s.zone, s.name.as_str()), (AL_TAIEU, "Aw'euvhi"));
        }
        // The odd ids between them are no Aw'euvhi of the table's.
        assert!(card(AL_TAIEU, 0x0102_11ac).is_none());
        let (id, name, at) = vendor().unwrap();
        assert_eq!((id, name, at.zone), (SAGHEERA, "Sagheera", PORT_JEUNO));
        // The price and the gate.
        let late = crate::mission_line::GARDEN_OF_ANTIQUITY;
        assert!(cosmo_cleanse_blocker(late - 1, false, 99_999, false).is_some());
        assert!(cosmo_cleanse_blocker(late, true, 99_999, false).is_some());
        assert!(cosmo_cleanse_blocker(late, false, 14_999, false).is_some());
        assert!(cosmo_cleanse_blocker(late, false, 15_000, false).is_none());
        assert!(cosmo_cleanse_blocker(late, false, 1_000, true).is_none());
        assert_eq!(cosmo_cleanse_price(false), 15_000);
        for key in [WHITE_CARD, RED_CARD, BLACK_CARD, COSMO_CLEANSE] {
            assert!(!crate::quest_log::key_item_name(key).starts_with("key item"));
        }
        assert_eq!(
            Log::Obtained(WHITE_CARD).text(),
            "Obtained key item: White Card."
        );
    }

    #[test]
    fn a_malformed_row_is_refused() {
        assert!(
            parse("passage\t33\t0102120c\tSwirling Vortex\t0\t0\t0\t0\t38\t0\t0\t0\t0\n").is_err()
        );
        assert!(
            parse("passage\t33\t0102620c\tSwirling Vortex\t0\t0\t0\t0\t38\t0\t0\t0\t0\n").is_err()
        );
        assert!(parse("door\t33\n").is_err());
        // A card of another zone's monster, an unknown key item, or a
        // monster given twice.
        let with = |row: &str| -> &'static str { format!("{SOURCE}{row}\n").leak() };
        assert!(parse(with("card\t33\t0102f1ab\t349")).is_err());
        assert!(parse(with("card\t33\t010211ac\t734")).is_err());
        assert!(parse(with("card\t33\t010211ab\t349")).is_err());
    }
}
