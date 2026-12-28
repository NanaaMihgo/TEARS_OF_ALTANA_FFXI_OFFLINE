//! The level-99 areas: Escha - Zi'Tah (288), Escha - Ru'Aun (289),
//! Reisenjima (291) and the Walk of Echoes (182), and the ways into and out
//! of them.
//!
//! The data is LandSandBoat's (`content/lsb/level99-areas.tsv`,
//! GPL-3.0-or-later data); its Confluence and Veridical Conflux scripts and
//! `globals/teleports.lua` were read as a behaviour reference; no code is
//! copied. The rules:
//!
//! - **Escha.** Qufim Island's Undulating Confluence plays its event 65 once
//!   Rhapsodies of Vana'diel has reached Set Free (LandSandBoat's
//!   `getCurrentMission(ROV) >= SET_FREE`), and the answer 1 carries the
//!   character to Escha - Zi'Tah; Escha - Zi'Tah's Confluence (4) carries it
//!   back. Misareaux Coast's Confluence (14) leads to Escha - Ru'Aun and
//!   Escha - Ru'Aun's (1) back, asking nothing. Qufim Island's Confluence is
//!   the Rhapsodies' marker (`crate::rov`); its mission steps take it first.
//! - **The Walk of Echoes.** Its Veridical Conflux by the Grauberg [S] exit
//!   plays its event 3, and the answer 99 carries the character to Grauberg
//!   [S] beside that area's Veridical Conflux.
//!
//! ENGINE-AUTHORED (LandSandBoat scripts no way into these two areas
//! outside missions the engine does not reach, or none at all):
//! - Grauberg [S]'s Veridical Conflux carries a character into the Walk of
//!   Echoes at once, at the point LandSandBoat's missions place one there.
//!   (The Walk's other Veridical Conflux, toward Xarcabard [S], stands in a
//!   part of the area that point does not walk to, and is not placed.)
//! - A Shattered Telepoint (Konschtat Highlands, La Theine Plateau, Tahrongi
//!   Canyon) carries a character into Reisenjima once Rhapsodies of
//!   Vana'diel's A Land After Time is done, at the point Reisenjima's
//!   `Zone.lua` gives a character without one; Reisenjima's Ethereal Ingress
//!   #1, beside that point, carries it back to La Theine Plateau's
//!   telepoint. LandSandBoat's Ethereal Ingresses and Eschan Portals are a
//!   portal network whose destinations are the client event's own (event
//!   9100), not LandSandBoat's data, so they are not served.
//! - A way with no event is taken at once with an engine line.
use crate::warp_network::{server_point, Point};
use glam::Vec3;
use std::sync::OnceLock;

/// The data table's source.
pub const SOURCE: &str = include_str!("../content/lsb/level99-areas.tsv");

pub use crate::landscapes::{ESCHA_RUAUN, ESCHA_ZITAH, REISENJIMA, WALK_OF_ECHOES};
/// The areas the ways start from.
pub const MISAREAUX_COAST: u16 = 25;
pub const GRAUBERG_S: u16 = 89;
pub const LA_THEINE_PLATEAU: u16 = 102;
pub const KONSCHTAT_HIGHLANDS: u16 = 108;
pub const TAHRONGI_CANYON: u16 = 117;
pub const QUFIM_ISLAND: u16 = 126;

/// What a way says (ENGINE-AUTHORED).
pub mod text {
    pub const TELEPOINT: &str = "The Shattered Telepoint flares. Its light carries you away.";
    pub const INGRESS: &str = "The Ethereal Ingress carries you back to La Theine Plateau.";
    pub const CONFLUX: &str = "The Veridical Conflux draws you into the Walk of Echoes.";
    pub const CLOSED: &str = "You find nothing out of the ordinary.";
}

/// Who may take a way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    /// Anyone.
    Open,
    /// Rhapsodies of Vana'diel at Set Free or later (Qufim Island's
    /// Confluence, LandSandBoat's).
    SetFree,
    /// Rhapsodies of Vana'diel's A Land After Time done (the telepoints,
    /// ENGINE-AUTHORED).
    LandAfterTime,
}

/// One way: a site and where it carries a character.
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    pub zone: u16,
    /// Owned entity id.
    pub id: u32,
    pub name: &'static str,
    pub position: Vec3,
    pub heading: f32,
    /// The owned event it plays and the answer that takes the way; `None`:
    /// the way is taken at once.
    pub event: Option<(u16, i32)>,
    pub arrival: Point,
    pub gate: Gate,
}

impl Way {
    /// The engine line of a way taken without an event.
    pub fn page(&self) -> &'static str {
        match self.arrival.zone {
            REISENJIMA => text::TELEPOINT,
            WALK_OF_ECHOES => text::CONFLUX,
            _ => text::INGRESS,
        }
    }
}

/// The table: the ways, then the mission points.
#[derive(Debug)]
pub struct Table {
    pub ways: Vec<Way>,
    pub points: Vec<(&'static str, Point)>,
}

/// Whether `zone` is one of the level-99 areas.
pub fn is_level99(zone: u16) -> bool {
    matches!(
        zone,
        ESCHA_ZITAH | ESCHA_RUAUN | REISENJIMA | WALK_OF_ECHOES
    )
}

fn parse(text: &'static str) -> Result<Table, String> {
    let mut ways = Vec::new();
    let mut points = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let f: Vec<&'static str> = line.split('\t').collect();
        let float = |s: &str| {
            s.parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("level99 number: {line}"))
        };
        let n = |s: &str| {
            s.parse::<u32>()
                .map_err(|_| format!("level99 integer: {line}"))
        };
        let zone = |s: &str| u16::try_from(n(s)?).map_err(|_| format!("level99 zone: {line}"));
        let rot = |s: &str| u8::try_from(n(s)?).map_err(|_| format!("level99 rot: {line}"));
        match f[..] {
            ["way", z, owned, name, x, y, w, r, event, answer, d, dx, dy, dz, dr] => {
                let z = zone(z)?;
                let d = zone(d)?;
                let id =
                    u32::from_str_radix(owned, 16).map_err(|_| format!("level99 id: {line}"))?;
                if id >> 24 != 1 || (id >> 12) & 0xfff != u32::from(z) || id & 0xfff == 0 {
                    return Err(format!("level99 entity of another zone: {line}"));
                }
                let event = match (event, answer) {
                    ("-", "-") => None,
                    (e, a) => Some((
                        u16::try_from(n(e)?).map_err(|_| format!("level99 event: {line}"))?,
                        a.parse::<i32>()
                            .map_err(|_| format!("level99 answer: {line}"))?,
                    )),
                };
                // Every way leads into or out of a level-99 area, and only
                // the ways of the table's sites.
                let gate = match (z, d, name) {
                    (QUFIM_ISLAND, ESCHA_ZITAH, "Undulating Confluence") => Gate::SetFree,
                    (ESCHA_ZITAH, QUFIM_ISLAND, "Undulating Confluence")
                    | (MISAREAUX_COAST, ESCHA_RUAUN, "Undulating Confluence")
                    | (ESCHA_RUAUN, MISAREAUX_COAST, "Undulating Confluence")
                    | (GRAUBERG_S, WALK_OF_ECHOES, "Veridical Conflux")
                    | (WALK_OF_ECHOES, GRAUBERG_S, "Veridical Conflux")
                    | (REISENJIMA, LA_THEINE_PLATEAU, "Ethereal Ingress #1") => Gate::Open,
                    (
                        KONSCHTAT_HIGHLANDS | LA_THEINE_PLATEAU | TAHRONGI_CANYON,
                        REISENJIMA,
                        "Shattered Telepoint",
                    ) => Gate::LandAfterTime,
                    _ => return Err(format!("level99 way: {line}")),
                };
                // The Confluences ask; the engine's own ways do not.
                if event.is_some() != (name == "Undulating Confluence" || z == WALK_OF_ECHOES) {
                    return Err(format!("level99 event: {line}"));
                }
                let at = server_point(z, float(x)?, float(y)?, float(w)?, rot(r)?);
                ways.push(Way {
                    zone: z,
                    id,
                    name,
                    position: at.position,
                    heading: at.heading,
                    event,
                    arrival: server_point(d, float(dx)?, float(dy)?, float(dz)?, rot(dr)?),
                    gate,
                });
            }
            ["point", name, z, x, y, w, r] => {
                let z = zone(z)?;
                if (name == "sacrifice") != points.is_empty()
                    || points.iter().any(|(n, _)| *n == name)
                    || crate::warp_network::scene(z).is_none()
                {
                    return Err(format!("level99 point: {line}"));
                }
                points.push((
                    name,
                    server_point(z, float(x)?, float(y)?, float(w)?, rot(r)?),
                ));
            }
            _ => return Err(format!("level99 row: {line}")),
        }
    }
    if ways.len() != 10 || points.is_empty() || ways.len() + points.len() > 255 {
        return Err("level99 table shape".into());
    }
    Ok(Table { ways, points })
}

fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("level99 table"))
}

/// The ways, in table order (the first indices of
/// `warp_network::Network::Level99`).
pub fn ways() -> &'static [Way] {
    &table().ways
}

/// The mission points, after the ways in `Network::Level99`'s indices.
pub fn points() -> &'static [(&'static str, Point)] {
    &table().points
}

/// The way of site `id` of `zone`, with its index.
pub fn way(zone: u16, id: u32) -> Option<(u8, &'static Way)> {
    ways()
        .iter()
        .enumerate()
        .find(|(_, w)| w.zone == zone && w.id == id)
        .map(|(i, w)| (i as u8, w))
}

/// The index of the way from `zone` into `dest` (the first such).
pub fn way_into(zone: u16, dest: u16) -> Option<u8> {
    ways()
        .iter()
        .position(|w| w.zone == zone && w.arrival.zone == dest)
        .map(|i| i as u8)
}

/// The `Network::Level99` index of the Ornate Door's `setPos` into
/// Grauberg [S] (Rhapsodies of Vana'diel 2-17).
pub fn sacrifice_index() -> u8 {
    (ways().len()) as u8
}

/// The `Network::Level99` index of the scene point `name`: where a scene's
/// end carries the character (LandSandBoat's `setPos`).
pub fn scene_point(name: &str) -> Option<u8> {
    points()
        .iter()
        .position(|(n, _)| *n == name)
        .map(|i| (ways().len() + i) as u8)
}

/// The spot of scene point `index` (`None`: a way's index).
pub fn scene_spot(index: u8) -> Option<Point> {
    points()
        .get(usize::from(index).checked_sub(ways().len())?)
        .map(|(_, p)| *p)
}

/// The sites placed as undrawn talk targets in `zone` (name, spot in the
/// engine frame).
pub fn markers(zone: u16) -> impl Iterator<Item = (u32, &'static str, Vec3)> {
    ways()
        .iter()
        .filter(move |w| w.zone == zone)
        .map(|w| (w.id, w.name, w.position))
}

/// Whether `id` is a way's site in `zone`.
pub fn marker(zone: u16, id: u32) -> bool {
    way(zone, id).is_some()
}

/// The warp links of the ways, (from, to) area ordinals, which a catalog's
/// reach check takes as links (`world_host::connections`).
pub fn reach() -> impl Iterator<Item = (u16, u16)> {
    ways().iter().map(|w| (w.zone, w.arrival.zone))
}

/// Validate the table (start-up).
pub fn validate() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_level99_area_has_a_way_in_and_out() {
        validate().unwrap();
        for area in [ESCHA_ZITAH, ESCHA_RUAUN, REISENJIMA, WALK_OF_ECHOES] {
            assert!(is_level99(area));
            assert!(reach().any(|(_, to)| to == area), "{area}");
            assert!(reach().any(|(from, _)| from == area), "{area}");
        }
        // The Confluences come in pairs and land beside each other.
        let into = &ways()[usize::from(way_into(QUFIM_ISLAND, ESCHA_ZITAH).unwrap())];
        let back = &ways()[usize::from(way_into(ESCHA_ZITAH, QUFIM_ISLAND).unwrap())];
        assert_eq!(into.event, Some((65, 1)));
        assert_eq!(into.gate, Gate::SetFree);
        assert_eq!(back.event, Some((4, 1)));
        assert!(back.arrival.position.distance(into.position) < 10.);
        assert!(into.arrival.position.distance(back.position) < 50.);
        let ruaun = &ways()[usize::from(way_into(MISAREAUX_COAST, ESCHA_RUAUN).unwrap())];
        assert_eq!((ruaun.event, ruaun.gate), (Some((14, 1)), Gate::Open));
        // The Walk of Echoes' conflux asks 99; Grauberg [S]'s is the
        // engine's and asks nothing.
        let (_, woe) = way(WALK_OF_ECHOES, 0x010b_6276).unwrap();
        assert_eq!(woe.event, Some((3, 99)));
        assert_eq!(woe.arrival.zone, GRAUBERG_S);
        let (_, gr) = way(GRAUBERG_S, 0x0105_9366).unwrap();
        assert_eq!(gr.event, None);
        assert_eq!(gr.page(), text::CONFLUX);
        // The three telepoints are Rhapsodies of Vana'diel's own markers.
        for t in crate::rov::TELEPOINTS {
            let (_, w) = way(t.zone, t.id).expect("a telepoint is a way");
            assert_eq!((w.gate, w.event), (Gate::LandAfterTime, None));
            assert!(w.position.distance(t.at) < 0.01);
            assert_eq!(w.page(), text::TELEPOINT);
        }
        let (_, q) = way(QUFIM_ISLAND, crate::rov::UNDULATING_CONFLUENCE).unwrap();
        assert!(q.position.distance(crate::rov::UNDULATING_CONFLUENCE_AT) < 0.01);
        assert_eq!(points()[0].1.zone, GRAUBERG_S);
        assert_eq!(usize::from(sacrifice_index()), ways().len());
        assert_eq!(markers(REISENJIMA).count(), 1);
        assert!(marker(ESCHA_RUAUN, 0x0112_12e2));
    }

    #[test]
    fn a_malformed_row_is_refused() {
        let way = |s: &str| parse(Box::leak(s.to_owned().into_boxed_str()));
        assert!(way(
            "way\t126\t0107e201\tUndulating Confluence\t0\t0\t0\t0\t65\t1\t289\t0\t0\t0\t0\n"
        )
        .is_err());
        assert!(way(
            "way\t126\t0107f201\tUndulating Confluence\t0\t0\t0\t0\t65\t1\t288\t0\t0\t0\t0\n"
        )
        .is_err());
        assert!(way("door\t33\n").is_err());
    }
}
