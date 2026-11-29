//! re772: the actor extension record (AXT1) of save155.
//!
//! Until re772 an area held at most 128 actors and the per-actor save
//! records (the encounter population APC1/APC2, the pursuit poses
//! AMO1/AMO2 and the Steal claims SCL1) are fixed at 128 rows inside the
//! save body, whose later fields sit at frozen offsets. The area bound is
//! now [`crate::area::MAX_ACTORS`]; those records keep their inline extent
//! and their first [`crate::area::LEGACY_ACTORS`] rows (the header counts
//! every row), and the rows beyond go here, in the same row layouts. The
//! record is written (save155) only when one of the three holds more rows
//! than the inline bound, so every save of a smaller population keeps its
//! exact version and bytes.
//!
//! Layout (fixed, little endian): `AXT1`, u32 schema 1, u16 bound (384),
//! u16 inline bound (128), 4 zero bytes; then the population overflow
//! ([`crate::area_combat::OVERFLOW_SIZE`]), the pose overflow
//! ([`crate::area_motion::OVERFLOW_SIZE`]) and the Steal claim overflow
//! ([`crate::steal::CLAIMS_OVERFLOW_SIZE`]), each zero beyond its rows.
use crate::{area_combat, area_motion, steal};

const HEADER: usize = 16;
const COMBAT_AT: usize = HEADER;
const MOTION_AT: usize = COMBAT_AT + area_combat::OVERFLOW_SIZE;
const CLAIMS_AT: usize = MOTION_AT + area_motion::OVERFLOW_SIZE;
pub const RECORD_SIZE: usize = CLAIMS_AT + steal::CLAIMS_OVERFLOW_SIZE;

/// Whether any of the three records needs the extension.
pub fn used(
    combat: &area_combat::Population,
    motion: &area_motion::Motion,
    claims: &steal::Claims,
) -> bool {
    combat.extended() || motion.extended() || claims.extended()
}

fn header() -> [u8; HEADER] {
    let mut out = [0; HEADER];
    out[..4].copy_from_slice(b"AXT1");
    out[4..8].copy_from_slice(&1u32.to_le_bytes());
    out[8..10].copy_from_slice(&(crate::area::MAX_ACTORS as u16).to_le_bytes());
    out[10..12].copy_from_slice(&(crate::area::LEGACY_ACTORS as u16).to_le_bytes());
    out
}

pub fn encode(
    combat: &area_combat::Population,
    motion: &area_motion::Motion,
    claims: &steal::Claims,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(RECORD_SIZE);
    out.extend_from_slice(&header());
    out.extend_from_slice(&combat.encode_overflow());
    out.extend_from_slice(&motion.encode_overflow());
    out.extend_from_slice(&claims.encode_overflow());
    out
}

/// The three overflow extents of an encoded record, header checked. The
/// records themselves are checked by their own `decode_extended`.
#[derive(Clone, Copy, Debug)]
pub struct Overflow<'a> {
    pub combat: &'a [u8],
    pub motion: &'a [u8],
    pub claims: &'a [u8],
}
impl<'a> Overflow<'a> {
    pub fn split(bytes: &'a [u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE || bytes[..HEADER] != header() {
            return Err("Invalid actor extension record (AXT1).".into());
        }
        if bytes[HEADER..].iter().all(|b| *b == 0) {
            return Err("Unused actor extension record (AXT1).".into());
        }
        Ok(Self {
            combat: &bytes[COMBAT_AT..MOTION_AT],
            motion: &bytes[MOTION_AT..CLAIMS_AT],
            claims: &bytes[CLAIMS_AT..],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area::{Actor, Binding, Definition, Role};
    use glam::Vec3;

    fn area(n: usize) -> Definition {
        let actors = (0..n)
            .map(|i| Actor {
                id: 0x0100_0000 + i as u32,
                source_row: i as u32 + 1,
                name: format!("Hare {i}"),
                home: Vec3::new(i as f32 * 3., 0., 0.),
                radius: 0.4,
                height: 1.,
                role: Role::Hostile,
            })
            .collect();
        Definition::new(
            Binding {
                scene: 7,
                area_ordinal: 100,
                entity_source: 1,
                area_source: 2,
                entity_slot: 3,
            },
            actors,
        )
        .unwrap()
    }

    #[test]
    fn records_above_the_inline_bound_round_trip_through_the_extension() {
        for n in [1, 128, 129, 300, crate::area::MAX_ACTORS] {
            let area = area(n);
            let mut combat = area_combat::Population::new(&area);
            combat.resolve(Some({
                let mut r = crate::practice::Round::for_opponent(
                    crate::practice::Opponent::Area(0x0100_0000 + n as u32 - 1),
                    100,
                );
                r.finish(crate::practice::Outcome::Won);
                r
            }));
            let motion = area_motion::Motion::from_population(&area, &combat, None);
            let mut claims = steal::Claims::new(&area);
            assert!(claims.mark(0x0100_0000 + n as u32 - 1));
            assert_eq!(used(&combat, &motion, &claims), n > 128);
            let inline = (combat.encode(), motion.encode(), claims.encode());
            if n <= 128 {
                assert_eq!(area_combat::Population::decode(&inline.0).unwrap(), combat);
                assert_eq!(area_motion::Motion::decode(&inline.1).unwrap(), motion);
                assert_eq!(steal::Claims::decode(&inline.2).unwrap(), claims);
                continue;
            }
            // The inline records alone are refused above the bound.
            assert!(area_combat::Population::decode(&inline.0).is_err());
            assert!(area_motion::Motion::decode(&inline.1).is_err());
            assert!(steal::Claims::decode(&inline.2).is_err());
            let record = encode(&combat, &motion, &claims);
            assert_eq!(record.len(), RECORD_SIZE);
            let o = Overflow::split(&record).unwrap();
            let c = area_combat::Population::decode_extended(&inline.0, Some(o.combat)).unwrap();
            assert_eq!(c, combat);
            assert_eq!(
                c.remaining(0x0100_0000 + n as u32 - 1),
                combat.remaining(0x0100_0000 + n as u32 - 1)
            );
            assert!(c.remaining(0x0100_0000 + n as u32 - 1).unwrap() > 0);
            assert_eq!(
                area_motion::Motion::decode_extended(&inline.1, Some(o.motion)).unwrap(),
                motion
            );
            let k = steal::Claims::decode_extended(&inline.2, Some(o.claims)).unwrap();
            assert_eq!(k, claims);
            assert!(k.spent(0x0100_0000 + n as u32 - 1));
            // Tampering with the header or an overflow row is refused.
            let mut bad = record.clone();
            bad[8] ^= 1;
            assert!(Overflow::split(&bad).is_err());
            let mut bad = record.clone();
            bad[CLAIMS_AT + (n - 1 - 128) * 8 + 4] = 9;
            let o = Overflow::split(&bad).unwrap();
            assert!(steal::Claims::decode_extended(&inline.2, Some(o.claims)).is_err());
        }
        // An overflow given to a small record must be all zero.
        let small = area(4);
        let combat = area_combat::Population::new(&small);
        let big = area(200);
        let big_combat = area_combat::Population::new(&big);
        assert!(area_combat::Population::decode_extended(
            &combat.encode(),
            Some(&big_combat.encode_overflow())
        )
        .is_err());
        assert!(area_combat::Population::decode_extended(
            &combat.encode(),
            Some(&combat.encode_overflow())
        )
        .is_ok());
    }
}
