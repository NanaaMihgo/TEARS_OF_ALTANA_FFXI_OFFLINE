//! The lettered squares of the original's area maps (`content/map-grids.tsv`):
//! which square of its map a place lies in ("H-10"), as guides and the
//! game's own texts name it.
//!
//! A zone with several maps (floors, or halves of a town) says which map a
//! place is on in data the engine does not read. There a square is known
//! only where every map that reaches the place agrees.
use glam::{Vec2, Vec3};
use std::sync::OnceLock;

const SOURCE: &str = include_str!("../content/map-grids.tsv");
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

fn parse(source: &str) -> Result<Vec<(u16, Grid)>, String> {
    source
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
        .map(|(n, line)| {
            let bad = || format!("map-grids.tsv line {}: unreadable", n + 1);
            let f: Vec<i32> = line
                .split('\t')
                .map(|v| v.parse().map_err(|_| bad()))
                .collect::<Result<_, _>>()?;
            let &[zone, _, scale @ 1..=4, left, top] = f.as_slice() else {
                return Err(bad());
            };
            // Metres to a unit of the map.
            let unit = 5. / scale as f32;
            Ok((
                u16::try_from(zone).map_err(|_| bad())?,
                Grid {
                    corner: Vec2::new((left + 16) as f32, -(top + 16) as f32) * unit,
                    side: 32. * unit,
                },
            ))
        })
        .collect()
}

/// The squares at `at` in `zone`: `None` off the original's maps, and
/// where its maps do not agree.
pub fn grid(zone: u16, at: Vec3) -> Option<Grid> {
    static GRIDS: OnceLock<Vec<(u16, Grid)>> = OnceLock::new();
    let mut here = GRIDS
        .get_or_init(|| parse(SOURCE).expect("content/map-grids.tsv"))
        .iter()
        .filter(|(z, g)| *z == zone && g.index(at).is_some())
        .map(|(_, g)| *g);
    let first = here.next()?;
    here.all(|g| g == first).then_some(first)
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
    fn a_place_off_the_maps_or_on_two_has_no_square() {
        assert_eq!(grid(235, Vec3::new(9000., 0., 0.)), None);
        assert_eq!(grid(9999, Vec3::ZERO), None);
        assert!(parse("1\t0\t9\t0\t0").is_err());
        assert!(parse("1\t0\t4\t0").is_err());
    }
}
