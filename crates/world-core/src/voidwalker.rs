//! The Voidwalkers: notorious monsters lurking unseen in the old fields,
//! sensed with an abyssite.
//!
//! Behaviour reference: LandSandBoat's `scripts/globals/voidwalker.lua`,
//! GPL-3.0-or-later, read as a reference; no code is copied. The data
//! (monsters, abyssites, spots) is `content/lsb/voidwalkers.tsv`; the spawn
//! rows are `content/lsb/quest-spawns.tsv` (caller `voidwalker`).
//!
//! - Assai Nybaem of Ru'Lude Gardens sells the Clear Abyssite.
//! - Resting (`/heal`) with an abyssite in an area of theirs tells how far
//!   and which way the nearest one lurks; resting beside it brings it out.
//! - A defeat may turn the abyssite into the next. Those above the Colorful
//!   one shatter as they call.
//!
//! ENGINE readings: the seller hands the abyssite over as she is spoken to
//! (no menu); the distance is measured on the level; a defeat may give the
//! next abyssite though the last one shattered (LandSandBoat's own check
//! then fails, so its Black Abyssite is never given to the one who called);
//! levels are at most 75 and the monsters' special moves are not carried.
//! The lines are engine text after the client's.
use glam::Vec3;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/voidwalkers.tsv");

/// The Clear Abyssite, its seller and her price in gil.
pub const CLEAR: u16 = 1253;
pub const COLORFUL: u16 = 1254;
pub const SELLER: u32 = 0x010f_30e8;
pub const PRICE: u32 = 1000;
/// Resting this near one brings it out (metres).
pub const REACH: f32 = 5.;
/// Past this the abyssite only glows faintly (metres).
pub const SENSED: f32 = 300.;
/// A defeat turns the abyssite one time in this many.
pub const TURN_ODDS: u64 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Walker {
    pub zone: u16,
    pub id: u32,
    /// The abyssite (key item) that senses it.
    pub abyssite: u16,
    /// The one its defeat may give.
    pub next: Option<u16>,
}

struct Tables {
    walkers: Vec<Walker>,
    spots: Vec<(u16, Vec3)>,
}

fn parse(text: &str) -> Option<Tables> {
    let mut t = Tables {
        walkers: Vec::new(),
        spots: Vec::new(),
    };
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let f: Vec<&str> = line.split('\t').collect();
        match f[..] {
            ["mob", zone, id, abyssite, next] => t.walkers.push(Walker {
                zone: zone.parse().ok()?,
                id: id.parse().ok()?,
                abyssite: abyssite.parse().ok()?,
                next: if next == "-" {
                    None
                } else {
                    Some(next.parse().ok()?)
                },
            }),
            ["spot", zone, x, y, z] => t.spots.push((
                zone.parse().ok()?,
                Vec3::new(
                    x.parse().ok()?,
                    -y.parse::<f32>().ok()?,
                    z.parse::<f32>().ok()?,
                ),
            )),
            _ => return None,
        }
    }
    Some(t)
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("voidwalkers.tsv"))
}

pub fn walkers() -> &'static [Walker] {
    &tables().walkers
}

pub fn walker(id: u32) -> Option<&'static Walker> {
    walkers().iter().find(|w| w.id == id)
}

/// The abyssites, the Clear one first.
pub fn abyssites() -> Vec<u16> {
    let mut out: Vec<u16> = walkers().iter().map(|w| w.abyssite).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Where `w` lurks after `moves` changes of place (`field_pops::Session`).
pub fn spot(w: &Walker, moves: u32) -> Option<Vec3> {
    let spots: Vec<Vec3> = tables()
        .spots
        .iter()
        .filter(|(z, _)| *z == w.zone)
        .map(|(_, p)| *p)
        .collect();
    let mix = (u64::from(w.id) << 32 | u64::from(moves)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let n = spots.len();
    (n > 0).then(|| spots[((mix ^ (mix >> 31)) % n as u64) as usize])
}

/// The nearest of the area's Voidwalkers the held abyssites sense, not yet
/// called: it, its spot and how far it is (on the level).
pub fn nearest(
    zone: u16,
    from: Vec3,
    moves: u32,
    held: impl Fn(u16) -> bool,
    up: impl Fn(u32) -> bool,
) -> Option<(&'static Walker, Vec3, f32)> {
    walkers()
        .iter()
        .filter(|w| w.zone == zone && held(w.abyssite) && !up(w.id))
        .filter_map(|w| {
            let at = spot(w, moves)?;
            Some((w, at, (at.x - from.x).hypot(at.z - from.z)))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
}

/// The eight bearings of `to` from `from`, 0 north, clockwise (north +z).
pub fn bearing(from: Vec3, to: Vec3) -> u8 {
    let a = (to.x - from.x).atan2(to.z - from.z) / std::f32::consts::FRAC_PI_4;
    (a.round() as i32).rem_euclid(8) as u8
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Log {
    Bought,
    /// Nothing is near (the abyssite).
    Faint(u16),
    /// Abyssite, metres, bearing.
    Sensed(u16, u16, u8),
    Appears,
    Shatters(u16),
    Turns(u16, u16),
    Obtained(u16),
}

impl Log {
    pub fn text(self) -> String {
        let key = crate::quest_log::key_item_name;
        match self {
            Self::Bought => format!("You pay {PRICE} gil. Obtained key item: {}.", key(CLEAR)),
            Self::Faint(k) => format!(
                "The {} quivers ever so slightly. There seem to be no monsters in the immediate vicinity.",
                key(k)
            ),
            Self::Sensed(k, metres, bearing) => format!(
                "The {} resonates, sending a beam of light towards a spot roughly {metres} metres {} of here.",
                key(k),
                [
                    "north", "northeast", "east", "southeast", "south", "southwest", "west",
                    "northwest"
                ][usize::from(bearing % 8)]
            ),
            Self::Appears => "A monster materializes out of nowhere!".into(),
            Self::Shatters(k) => format!("The {} shatters into tiny fragments.", key(k)),
            Self::Turns(a, b) => format!(
                "The {} takes on a deeper hue and becomes the {}!",
                key(a),
                key(b)
            ),
            Self::Obtained(k) => format!("Obtained key item: {}.", key(k)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_walker_is_a_called_monster_with_a_place_and_a_named_abyssite() {
        assert!(walkers().len() > 140);
        for w in walkers() {
            let s = crate::quest_spawns::spawn(w.id).unwrap();
            assert_eq!(
                (s.zone, s.caller),
                (w.zone, crate::quest_spawns::Caller::Voidwalker)
            );
            assert!(spot(w, 0).is_some());
            for k in std::iter::once(w.abyssite).chain(w.next) {
                assert!(crate::quest_log::key_item_name(k).ends_with("Abyssite"));
            }
        }
        assert_eq!(abyssites().first(), Some(&CLEAR));
        // Every abyssite can be come by.
        for k in abyssites() {
            assert!(
                k == CLEAR || walkers().iter().any(|w| w.next == Some(k)),
                "{k}"
            );
        }
    }

    #[test]
    fn an_abyssite_senses_only_its_own_and_they_move() {
        let zone = 117;
        let none = nearest(zone, Vec3::ZERO, 0, |_| false, |_| false);
        assert!(none.is_none());
        let (w, at, far) = nearest(zone, Vec3::ZERO, 0, |k| k == CLEAR, |_| false).unwrap();
        assert_eq!(w.abyssite, CLEAR);
        assert!((at.x.hypot(at.z) - far).abs() < 0.01);
        let (other, ..) = nearest(zone, Vec3::ZERO, 0, |k| k == CLEAR, |i| i == w.id).unwrap();
        assert_ne!(other.id, w.id);
        assert!((1..20).any(|m| spot(w, m) != Some(at)));
        assert_eq!(bearing(Vec3::ZERO, Vec3::new(5., 0., 5.)), 1);
        assert_eq!(bearing(Vec3::ZERO, Vec3::new(-5., 0., 0.)), 6);
    }
}
