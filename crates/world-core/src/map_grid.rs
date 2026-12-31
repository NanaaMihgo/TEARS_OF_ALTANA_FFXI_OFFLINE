//! The original's area maps (`content/map-grids.tsv`): which map of its zone
//! a place lies on, and in which lettered square of it ("H-10"), as guides
//! and the game's own texts name it.
//!
//! A zone may have several maps (floors, wings, halves of a town). Which one
//! a place is on is said by the area's own collision pieces;
//! `content/map-sections.tsv` holds the regions made of them
//! (`asset_cache::map_sections`), so it is known without the install.
use glam::{Vec2, Vec3};
use std::collections::BTreeMap;
use std::sync::OnceLock;

const SOURCE: &str = include_str!("../content/map-grids.tsv");
const SECTIONS: &str = include_str!("../content/map-sections.tsv");
/// Squares across and down, `A-1` to `P-16`.
pub const SQUARES: usize = 16;

/// The squares of one map: the north-west corner of `A-1` (x, z) and a
/// square's side in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub corner: Vec2,
    pub side: f32,
}
impl Grid {
    /// The middle of all its squares, and how far they reach across.
    pub fn frame(&self) -> (Vec2, f32) {
        let span = self.side * SQUARES as f32;
        (self.corner + Vec2::new(span, -span) / 2., span)
    }
    fn index(&self, at: Vec3) -> Option<(usize, usize)> {
        let f = |v: f32| (v >= 0. && v < SQUARES as f32).then_some(v as usize);
        Some((
            f((at.x - self.corner.x) / self.side)?,
            f((self.corner.y - at.z) / self.side)?,
        ))
    }
    pub fn square(&self, at: Vec3) -> Option<String> {
        let (x, y) = self.index(at)?;
        Some(format!("{}-{}", char::from(b'A' + x as u8), y + 1))
    }
}

/// One of a zone's area maps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Map {
    /// The number the zone's collision pieces name it by.
    pub section: u8,
    /// The number players know it by ("map 5").
    pub number: u8,
    pub grid: Grid,
}

/// A box of a zone (engine frame, `lo` in and `hi` out) and the section of
/// the map its floor lies on (`None`: on none).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub section: Option<u8>,
    pub lo: [f32; 3],
    pub hi: [f32; 3],
}
impl Region {
    pub fn holds(&self, at: Vec3) -> bool {
        let p = at.to_array();
        (0..3).all(|i| p[i] >= self.lo[i] && p[i] < self.hi[i])
    }
}
/// As a row of `content/map-sections.tsv`, less its zone.
impl std::fmt::Display for Region {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.section {
            Some(s) => write!(f, "{s}")?,
            None => write!(f, "-")?,
        }
        for v in (0..3).flat_map(|i| [self.lo[i], self.hi[i]]) {
            if v.is_finite() {
                write!(f, "\t{v}")?;
            } else {
                write!(f, "\t-")?;
            }
        }
        Ok(())
    }
}
/// The section `regions` give `at`.
pub fn section_in(regions: &[Region], at: Vec3) -> Option<u8> {
    regions.iter().find(|r| r.holds(at))?.section
}

fn lines(source: &str) -> impl Iterator<Item = (usize, Vec<&str>)> {
    source
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
        .map(|(n, l)| (n + 1, l.split('\t').collect()))
}

fn parse(source: &str) -> Result<Vec<(u16, Map)>, String> {
    lines(source)
        .map(|(n, row)| {
            let bad = || format!("map-grids.tsv line {n}: unreadable");
            let f: Vec<i32> = row
                .iter()
                .map(|v| v.parse().map_err(|_| bad()))
                .collect::<Result<_, _>>()?;
            let &[zone, section @ 0..=30, number @ 0..=31, scale @ 1..=4, left, top] = f.as_slice()
            else {
                return Err(bad());
            };
            // Metres to a unit of the map.
            let unit = 5. / scale as f32;
            Ok((
                u16::try_from(zone).map_err(|_| bad())?,
                Map {
                    section: section as u8,
                    number: number as u8,
                    grid: Grid {
                        corner: Vec2::new((left + 16) as f32, -(top + 16) as f32) * unit,
                        side: 32. * unit,
                    },
                },
            ))
        })
        .collect()
}

fn parse_regions(source: &str) -> Result<Vec<(u16, Region)>, String> {
    lines(source)
        .map(|(n, f)| {
            let bad = || format!("map-sections.tsv line {n}: unreadable");
            if f.len() != 8 {
                return Err(bad());
            }
            let end = |i: usize, open: f32| match f[i] {
                "-" => Ok(open),
                v => v.parse::<f32>().map_err(|_| bad()),
            };
            let section = match f[1] {
                "-" => None,
                v => Some(v.parse().map_err(|_| bad())?),
            };
            let (mut lo, mut hi) = ([0.; 3], [0.; 3]);
            for i in 0..3 {
                lo[i] = end(2 + 2 * i, f32::NEG_INFINITY)?;
                hi[i] = end(3 + 2 * i, f32::INFINITY)?;
                if lo[i].is_nan() || hi[i].is_nan() || lo[i] >= hi[i] {
                    return Err(bad());
                }
            }
            let zone = f[0].parse().map_err(|_| bad())?;
            Ok((zone, Region { section, lo, hi }))
        })
        .collect()
}

#[derive(Default)]
struct Zone {
    maps: Vec<Map>,
    regions: Vec<Region>,
}

fn table() -> &'static BTreeMap<u16, Zone> {
    static TABLE: OnceLock<BTreeMap<u16, Zone>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut zones = BTreeMap::<u16, Zone>::new();
        for (zone, map) in parse(SOURCE).expect("content/map-grids.tsv") {
            zones.entry(zone).or_default().maps.push(map);
        }
        for (zone, region) in parse_regions(SECTIONS).expect("content/map-sections.tsv") {
            zones.entry(zone).or_default().regions.push(region);
        }
        zones
    })
}

/// The zones the original has maps of.
pub fn zones() -> impl Iterator<Item = u16> {
    table().keys().copied()
}

/// The maps of `zone`, in their order.
pub fn maps(zone: u16) -> &'static [Map] {
    table().get(&zone).map_or(&[], |z| &z.maps)
}

/// The map of `zone` the floor at `at` lies on.
pub fn map_at(zone: u16, at: Vec3) -> Option<&'static Map> {
    let z = table().get(&zone)?;
    if let [only] = z.maps.as_slice() {
        return Some(only);
    }
    let section = section_in(&z.regions, at)?;
    z.maps.iter().find(|m| m.section == section)
}

/// The squares at `at` in `zone`: `None` off the original's maps.
pub fn grid(zone: u16, at: Vec3) -> Option<Grid> {
    map_at(zone, at)
        .map(|m| m.grid)
        .filter(|g| g.index(at).is_some())
}

/// The highest walkable floor of `zone` at `xz` under `ceiling` that lies on
/// the map of `section`, whatever stands over or under it.
pub fn floor_on(
    world: &crate::collision::CollisionWorld,
    zone: u16,
    section: u8,
    xz: Vec2,
    ceiling: f32,
) -> Option<f32> {
    /// Storeys looked through.
    const STOREYS: usize = 12;
    let mut under = ceiling;
    for _ in 0..STOREYS {
        let y = world.ground(xz, under)?.height;
        if map_at(zone, Vec3::new(xz.x, y, xz.y)).is_some_and(|m| m.section == section) {
            return Some(y);
        }
        under = y - 0.5;
    }
    None
}

/// [`place`], with both letters or numbers where `at` is within a few metres
/// of the line between two squares ("map 5, K/L-8"): hand-drawn guides give
/// either. ENGINE.
pub fn about(zone: u16, at: Vec3) -> Option<String> {
    /// Metres to the line.
    const NEAR: f32 = 4.;
    let map = map_at(zone, at)?;
    let squares = |step: Vec3| -> Vec<String> {
        let mut out: Vec<String> = [at - step, at, at + step]
            .into_iter()
            .filter_map(|p| map.grid.square(p))
            .collect();
        out.dedup();
        out
    };
    let parts = |squares: Vec<String>, column: bool| -> Vec<String> {
        let mut out: Vec<String> = squares
            .iter()
            .filter_map(|s| s.split_once('-'))
            .map(|(c, r)| if column { c } else { r }.to_owned())
            .collect();
        out.dedup();
        out
    };
    map.grid.square(at)?;
    let column = parts(squares(Vec3::X * NEAR), true).join("/");
    let row = parts(squares(Vec3::Z * NEAR), false);
    // Rows are numbered southward.
    let row = row.into_iter().rev().collect::<Vec<_>>().join("/");
    Some(if maps(zone).len() > 1 {
        format!("map {}, {column}-{row}", map.number)
    } else {
        format!("{column}-{row}")
    })
}

/// Where `at` is as guides write it: "K-8", or with the map's number in a
/// zone of several ("map 5, K-8").
pub fn place(zone: u16, at: Vec3) -> Option<String> {
    let map = map_at(zone, at)?;
    let square = map.grid.square(at)?;
    Some(if maps(zone).len() > 1 {
        format!("map {}, {square}", map.number)
    } else {
        square
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// People and the square BG-Wiki gives for each, standing where the
    /// NPC table has them.
    const PEOPLE: &[(u16, &str)] = &[
        (230, "Alaune G-10;Ailevia I-9;Alivatand D-8;Aveline F-7;Benaige F-7;Capucine E-9;Ostalie E-9;Carautia K-8;Victoire K-8;Ashene K-7;Thadiene K-7;Corua G-9;Violitte G-10;Valeriano I-9;Shilah K-6;Simmie I-9;Camereine I-11;Gondebaud L-6;Balasiel F-7"),
        (231, "Abeaule F-8;Justi G-8;Kuu Mohzolhi F-7;Pirvidiauce D-8;Boncort F-8;Arlenne E-4;Tavourine E-4;Arachagnon F-3;Elesca I-8;Jeanvirgaud L-10;Pursuivant K-9;Mevreauche E-6;Macuillie E-6;Andreas E-3;Cheupirudaux F-3"),
        (234, "Abd-al-Raziq L-7;Titus L-7;Azima L-6;Aulavia G-7;Arva J-8;Azette J-9;Eulaphe J-9;Boytz H-7;Gelzerio H-7;Deegis H-6;Griselda H-5;Zemedars H-6;Neigepance J-9;Leonie K-9;Gumbah J-7;Tami J-8;Rashid H-10"),
        (235, "Olwyn E-11;Mjoll E-11;Brunhilde F-10;Charging Chocobo F-10;Ciqala F-10;Peritrage F-10;Zhikkom F-10;Harmodios K-10;Hortense K-10;Sororo H-5;Zaira H-5;Carmelide I-8;Raghd J-8;Reinberta I-8;Teerth H-8;Karine H-9;Sinon H-9;Oggodett I-9;Somn-Paemn H-9;Yafafa I-5;Belizieg E-8;Khonzon E-9;Cleades D-11"),
        (241, "Apururu H-9;Kororo H-9;Nanaa Mihgo J-3;Illu Bohjaa I-6;Baha Mannohl K-7;Perih Vashai K-7;Kuoh Rhel K-12;Orlaine K-12;Gioh Ajihri K-5;Tapoh Lihzeh I-8;Wetata G-10;Kopuro-Popuro H-10;Soni-Muni H-10;Ibwam G-11"),
        (240, "Ada E-5;Calixte E-5;Josef E-5;Kucha Malkobhi E-7;Kunchichi E-7;Lebondur E-7;Sigismund E-7;Hakkuru-Rinkuru E-7;Ohruru E-7;Kuroido-Moido E-7;Pygmalion M-7;Newlyn M-7;Zoreen M-7;Willis L-6;Mimble-Pimble L-5;Pakku-Shakku K-6;Chipmy-Popmy C-8;Tokaka C-8;Kohlo-Lakolo G-5;Dehn Harzhapan G-6"),
        (100, "Adalefont I-5;Colmaie I-6;Gachemage I-5;Laillera I-6;Vilatroire H-5;Laette H-5;Cerite H-5;Chatarre H-5;Diadonour H-5;Ramaufont H-5;Esca F-6;Aaveleon G-6;Phairet I-11;Harvetour G-9;Doladepaiton G-9;Kyanta-Pakyanta G-9"),
    ];

    #[test]
    fn people_stand_in_the_squares_the_wiki_names() {
        let table = include_str!("../content/lsb/npc-list.tsv");
        let mut wrong = Vec::new();
        let mut checked = 0;
        for (zone, people) in PEOPLE {
            for entry in people.split(';') {
                let (name, square) = entry.rsplit_once(' ').unwrap();
                let place = table.lines().find_map(|l| {
                    let f: Vec<_> = l.split('\t').collect();
                    (f.len() > 6 && f[1] == zone.to_string() && f[3] == name).then(|| {
                        let v = |i: usize| f[i].parse::<f32>().unwrap();
                        Vec3::new(v(4), -v(5), v(6))
                    })
                });
                let Some(at) = place.filter(|p| *p != Vec3::ZERO) else {
                    continue;
                };
                checked += 1;
                let ours = grid(*zone, at).and_then(|g| g.square(at));
                if ours.as_deref() != Some(square) {
                    wrong.push(format!("{zone} {name}: {ours:?}, wiki {square}"));
                }
            }
        }
        // The wiki's squares are read off by hand: people near a line are
        // often given the next square.
        assert!(checked > 100, "{checked}");
        assert!(wrong.len() * 9 <= checked, "{checked}: {wrong:#?}");
        // The tester's two places: Cleades and the gate guards of the Mines.
        let at = |zone, x, z| {
            let at = Vec3::new(x, 0., z);
            grid(zone, at).and_then(|g| g.square(at)).unwrap()
        };
        assert_eq!(at(235, -361.9, -169.1), "D-11");
        assert_eq!(at(234, -8.4, -123.6), "H-10");
        // The other people of Bastok's first mission.
        for (id, square) in [
            (crate::nation_events::ARGUS.id, "L-7"),
            (crate::nation_events::MALDUC.id, "J-8"),
            (crate::nation_events::NAJI.id, "J-8"),
        ] {
            let r = crate::lsb_npcs::row(id).unwrap();
            let ours = grid(r.zone, r.position).and_then(|g| g.square(r.position));
            assert_eq!(ours.as_deref(), Some(square), "{}", r.name);
        }
        let makarim = crate::nation_events::MAKARIM.home.unwrap();
        assert_eq!(at(172, makarim[0], makarim[2]), "H-11");
    }

    #[test]
    fn a_place_off_the_maps_has_no_square() {
        assert_eq!(grid(235, Vec3::new(9000., 0., 0.)), None);
        assert_eq!(grid(9999, Vec3::ZERO), None);
        assert!(parse("1\t0\t1\t9\t0\t0").is_err());
        assert!(parse("1\t0\t1\t4\t0").is_err());
        assert!(parse_regions("1\t0\t-\t-\t-\t-\t-\t-").is_ok());
        assert!(parse_regions("1\t0\t5\t5\t-\t-\t-\t-").is_err());
        assert!(parse_regions("1\t0\t-\t-\t-\t-\t-").is_err());
    }

    #[test]
    fn a_zone_of_several_maps_tells_which_a_place_is_on() {
        // Korroloka Tunnel's ??? of Ayame and Kaede: guides say map 5, K-8;
        // it lies two metres past the line, in the next column.
        let coral = Vec3::new(-206.8, 9.9, 176.2);
        assert_eq!(maps(173).len(), 5);
        assert_eq!(map_at(173, coral).unwrap().number, 5);
        assert_eq!(place(173, coral).as_deref(), Some("map 5, L-8"));
        assert_eq!(about(173, coral).as_deref(), Some("map 5, K/L-8"));
        assert_eq!(place(230, Vec3::ZERO).unwrap().matches("map").count(), 0);
        // Every zone of several maps has regions, and each names its maps.
        for (zone, z) in table() {
            let several = z.maps.len() > 1;
            assert_eq!(several, !z.regions.is_empty(), "zone {zone}");
            for r in &z.regions {
                let known = |s| z.maps.iter().any(|m| m.section == s);
                assert!(r.section.is_none_or(known), "zone {zone}: {r}");
            }
            let mut numbers: Vec<u8> = z.maps.iter().map(|m| m.number).collect();
            numbers.sort_unstable();
            numbers.dedup();
            assert_eq!(numbers.len(), z.maps.len(), "zone {zone}");
        }
    }

    #[test]
    fn a_map_draws_its_own_storey() {
        // Two floors, one over the other, in a zone whose maps part by
        // height: each map finds its own.
        let (zone, low, high) = table()
            .iter()
            .find_map(|(zone, z)| {
                let hit = z.regions.iter().find_map(|a| {
                    let b = z.regions.iter().find(|b| {
                        a.section.is_some()
                            && b.section.is_some()
                            && a.section != b.section
                            && a.hi[1].is_finite()
                            && a.hi[1] <= b.lo[1]
                            && (0..3).step_by(2).all(|i| {
                                a.lo[i].max(b.lo[i]) + 4. < a.hi[i].min(b.hi[i])
                                    && a.lo[i].max(b.lo[i]).is_finite()
                            })
                            && b.hi[1] - b.lo[1] > 2.
                            && a.hi[1] - a.lo[1] > 2.
                    })?;
                    Some((*a, *b))
                })?;
                Some((*zone, hit.0, hit.1))
            })
            .expect("a zone of storeys");
        let xz = Vec2::new(
            low.lo[0].max(high.lo[0]) + 2.,
            low.lo[2].max(high.lo[2]) + 2.,
        );
        let (y0, y1) = (low.hi[1] - 1., high.lo[1] + 1.);
        let floor = |y: f32| {
            let c = |x: f32, z: f32| [xz.x + x, y, xz.y + z];
            [
                [c(-9., -9.), c(9., 9.), c(9., -9.)],
                [c(-9., -9.), c(-9., 9.), c(9., 9.)],
            ]
        };
        let world = crate::collision::CollisionWorld::new(floor(y0).into_iter().chain(floor(y1)));
        let on = |r: Region| floor_on(&world, zone, r.section.unwrap(), xz, f32::INFINITY);
        assert!((on(low).unwrap() - y0).abs() < 0.1);
        assert!((on(high).unwrap() - y1).abs() < 0.1);
        assert_eq!(floor_on(&world, zone, 99, xz, f32::INFINITY), None);
    }
}
