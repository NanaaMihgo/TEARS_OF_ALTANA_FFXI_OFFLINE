//! Residents whose talk event takes the character to another area: the
//! Chateau d'Oraguille's Faurie out into Northern San d'Oria, Windurst's
//! ferrying residents, the Campaign guards of the past towns, Shihu-Danhu's
//! warp, Lamaron's ship, Tarnotik's way to Mine Shaft #2716.
//!
//! The rows are LandSandBoat's (`content/lsb/event-exits.tsv`: the `setPos`
//! its scripts call as the event finishes). The resident plays its owned
//! event on the resident channel as any other ([`crate::lsb_talk`]); its
//! answer waits as [`crate::event_answer::Otherwise::Exit`], and the answer
//! that leaves asks for a warp of `warp_network::Network::Level99` (no fee)
//! to the row's place, numbered after that network's own ways and points.
use crate::warp_network::{server_point, Point};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/event-exits.tsv");

/// One place a resident's event leads to.
#[derive(Clone, Debug, PartialEq)]
pub struct Exit {
    pub zone: u16,
    /// The resident's name (`npc-list.tsv`).
    pub name: &'static str,
    pub event: u16,
    /// The answer that leaves (`None`: any).
    pub answer: Option<i32>,
    pub arrival: Point,
    /// An item the resident keeps for it.
    pub fare: Option<u16>,
}

fn parse(text: &'static str) -> Result<Vec<Exit>, String> {
    let mut out = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let bad = || format!("event-exits.tsv: {line}");
        let f: Vec<&'static str> = line.split('\t').collect();
        let (row, fare) = f.split_at(f.len().min(9));
        let &[zone, name, event, answer, dest, x, y, z, rot] = row else {
            return Err(bad());
        };
        if fare.len() > 1 {
            return Err(bad());
        }
        let float = |s: &str| {
            s.parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(bad)
        };
        let word = |s: &str| s.parse::<u16>().map_err(|_| bad());
        let exit = Exit {
            zone: word(zone)?,
            name,
            event: word(event)?,
            answer: match answer {
                "any" => None,
                n => Some(n.parse().map_err(|_| bad())?),
            },
            arrival: server_point(
                word(dest)?,
                float(x)?,
                float(y)?,
                float(z)?,
                rot.parse().map_err(|_| bad())?,
            ),
            fare: fare.first().map(|n| word(n)).transpose()?,
        };
        if name.is_empty() || exit.arrival.zone == exit.zone {
            return Err(bad());
        }
        out.push(exit);
    }
    if out.is_empty() {
        return Err("event-exits.tsv is empty".into());
    }
    Ok(out)
}

pub fn table() -> &'static [Exit] {
    static T: OnceLock<Vec<Exit>> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("event exits"))
}

/// The `Network::Level99` index of the table's first row.
fn first() -> usize {
    crate::level99_areas::ways().len() + crate::level99_areas::points().len()
}

/// The item the resident keeps for the way to destination `index`.
pub fn fare(index: u8) -> Option<u16> {
    table().get(usize::from(index).checked_sub(first())?)?.fare
}

/// Where `event` of the resident `name` of `zone` leads: the answer that
/// leaves and the destination's index; one of its rows by `roll`.
pub fn exit(zone: u16, name: &str, event: u16, roll: u64) -> Option<(Option<i32>, u8)> {
    let rows: Vec<usize> = (0..table().len())
        .filter(|i| {
            let e = &table()[*i];
            (e.zone, e.name, e.event) == (zone, name, event)
        })
        .collect();
    let at = *rows.get((roll % rows.len().max(1) as u64) as usize)?;
    Some((table()[at].answer, u8::try_from(first() + at).ok()?))
}

/// The area pairs the exits join.
pub fn reach() -> impl Iterator<Item = (u16, u16)> {
    table().iter().map(|e| (e.zone, e.arrival.zone))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every exit stands on a resident the talk table gives that event to,
    /// leads to an area of the engine, and has a destination of its own.
    #[test]
    fn every_exit_is_a_residents_event_and_leads_somewhere() {
        for (i, e) in table().iter().enumerate() {
            let row = crate::lsb_npcs::rows()
                .iter()
                .find(|r| (r.zone, r.name) == (e.zone, e.name))
                .unwrap_or_else(|| panic!("{} is no resident", e.name));
            let script = crate::lsb_talk::talk(row.id).unwrap_or_else(|| panic!("{}", e.name));
            assert!(
                format!("{script:?}").contains(&e.event.to_string()),
                "{} plays no {}",
                e.name,
                e.event
            );
            assert!(
                crate::warp_network::scene(e.arrival.zone).is_some(),
                "{e:?}"
            );
            let key = crate::warp_network::Key {
                network: crate::warp_network::Network::Level99,
                index: u8::try_from(first() + i).unwrap(),
            };
            assert_eq!(
                crate::warp_network::destination(key).map(|d| d.arrival),
                Some(e.arrival)
            );
        }
        assert_eq!(exit(233, "Faurie", 506, 9).map(|e| e.0), Some(Some(0)));
        let (answer, to) = exit(11, "Tarnotik", 32, 0).unwrap();
        assert_eq!((answer, fare(to)), (None, Some(1725)));
        assert_eq!(exit(233, "Faurie", 507, 9), None);
        let warps: std::collections::HashSet<_> =
            (0..5).map(|r| exit(48, "Shihu-Danhu", 103, r)).collect();
        assert_eq!(warps.len(), 5);
    }
}
