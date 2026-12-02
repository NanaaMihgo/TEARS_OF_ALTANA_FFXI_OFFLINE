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
//! - **Not served (documented gaps, `docs/STATUS.md`):** the sectors
//!   themselves (Temenos's towers and central floors at its Matter
//!   Diffusion Module, Apollyon's quarters at its inner Swirling Vortexes).
//!   LandSandBoat registers each as a battlefield that asks the Cosmo-Cleanse
//!   and a card key item (White, Red or Black Card; both consumed on entry)
//!   and, for the central ones, chips. The cards drop only from Al'Taieu's
//!   Aw'euvhi, which no field spawn revision places yet, so no sector can
//!   be entered; where a sector's entry places a
//!   character is the client's event, which neither LandSandBoat's data
//!   nor the engine holds; and the sector monsters, crates and their drops
//!   (the chips, Ancient Beastcoins and units) are spawned and rolled by the
//!   battlefield scripts.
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
/// vortex's and the exit's events).
pub mod text {
    pub const VORTEX: &str = "A swirling vortex of light. It leads into Apollyon.";
    pub const AUREOLE: &str = "A radiant aureole. It leads back to Al'Taieu.";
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

fn parse(text: &'static str) -> Result<Vec<Passage>, String> {
    let mut out = Vec::new();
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
            _ => return Err(format!("limbus row: {line}")),
        }
    }
    let inward = out.iter().filter(|p| p.inward()).count();
    if out.len() != 4 || inward != 2 {
        return Err("limbus table shape".into());
    }
    Ok(out)
}

/// The passages, in table order (the index of `warp_network::Network::Limbus`).
pub fn passages() -> &'static [Passage] {
    static T: OnceLock<Vec<Passage>> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("limbus table"))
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

    #[test]
    fn a_malformed_row_is_refused() {
        assert!(
            parse("passage\t33\t0102120c\tSwirling Vortex\t0\t0\t0\t0\t38\t0\t0\t0\t0\n").is_err()
        );
        assert!(
            parse("passage\t33\t0102620c\tSwirling Vortex\t0\t0\t0\t0\t38\t0\t0\t0\t0\n").is_err()
        );
        assert!(parse("door\t33\n").is_err());
    }
}
