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
//!
//! Field spawn revision 28: the area bound is 512. AXT1's extent stays
//! frozen at [`crate::area::EXTENSION_ACTORS`] (384 rows; later save
//! records sit after it at fixed offsets), and the rows beyond go to the
//! second record, AXT2 (save167, appended after the complete save166 tail),
//! written only when one of the three records holds more than 384 rows.
//! Layout: `AXT2`, u32 schema 1, u16 bound (512), u16 first row (384), 4
//! zero bytes; then [`crate::area_combat::OVERFLOW2_SIZE`],
//! [`crate::area_motion::OVERFLOW2_SIZE`] and
//! [`crate::steal::CLAIMS_OVERFLOW2_SIZE`], each zero beyond its rows.
use crate::{area_combat, area_motion, steal};

const HEADER: usize = 16;
const COMBAT_AT: usize = HEADER;
const MOTION_AT: usize = COMBAT_AT + area_combat::OVERFLOW_SIZE;
const CLAIMS_AT: usize = MOTION_AT + area_motion::OVERFLOW_SIZE;
pub const RECORD_SIZE: usize = CLAIMS_AT + steal::CLAIMS_OVERFLOW_SIZE;
const COMBAT2_AT: usize = HEADER;
const MOTION2_AT: usize = COMBAT2_AT + area_combat::OVERFLOW2_SIZE;
const CLAIMS2_AT: usize = MOTION2_AT + area_motion::OVERFLOW2_SIZE;
/// Revision 28: the extent of AXT2.
pub const RECORD2_SIZE: usize = CLAIMS2_AT + steal::CLAIMS_OVERFLOW2_SIZE;

/// Whether any of the three records needs the extension.
pub fn used(
    combat: &area_combat::Population,
    motion: &area_motion::Motion,
    claims: &steal::Claims,
) -> bool {
    combat.extended() || motion.extended() || claims.extended()
}

/// Revision 28: whether any of the three records needs AXT2 (more than
/// [`crate::area::EXTENSION_ACTORS`] rows).
pub fn used2(
    combat: &area_combat::Population,
    motion: &area_motion::Motion,
    claims: &steal::Claims,
) -> bool {
    combat.extended2() || motion.extended2() || claims.extended2()
}

fn header() -> [u8; HEADER] {
    let mut out = [0; HEADER];
    out[..4].copy_from_slice(b"AXT1");
    out[4..8].copy_from_slice(&1u32.to_le_bytes());
    out[8..10].copy_from_slice(&(crate::area::EXTENSION_ACTORS as u16).to_le_bytes());
    out[10..12].copy_from_slice(&(crate::area::LEGACY_ACTORS as u16).to_le_bytes());
    out
}

fn header2() -> [u8; HEADER] {
    let mut out = [0; HEADER];
    out[..4].copy_from_slice(b"AXT2");
    out[4..8].copy_from_slice(&1u32.to_le_bytes());
    out[8..10].copy_from_slice(&(crate::area::MAX_ACTORS as u16).to_le_bytes());
    out[10..12].copy_from_slice(&(crate::area::EXTENSION_ACTORS as u16).to_le_bytes());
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

/// Revision 28: AXT2, the rows beyond AXT1.
pub fn encode2(
    combat: &area_combat::Population,
    motion: &area_motion::Motion,
    claims: &steal::Claims,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(RECORD2_SIZE);
    out.extend_from_slice(&header2());
    out.extend_from_slice(&combat.encode_overflow2());
    out.extend_from_slice(&motion.encode_overflow2());
    out.extend_from_slice(&claims.encode_overflow2());
    out
}

/// The overflow rows of each record, header checked: AXT1's extents, and
/// (revision 28) AXT2's after them when the save carries AXT2. The records
/// themselves are checked by their own `decode_extended`.
#[derive(Clone, Debug)]
pub struct Overflow {
    pub combat: Vec<u8>,
    pub motion: Vec<u8>,
    pub claims: Vec<u8>,
}
impl Overflow {
    pub fn split(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE || bytes[..HEADER] != header() {
            return Err("Invalid actor extension record (AXT1).".into());
        }
        if bytes[HEADER..].iter().all(|b| *b == 0) {
            return Err("Unused actor extension record (AXT1).".into());
        }
        Ok(Self {
            combat: bytes[COMBAT_AT..MOTION_AT].to_vec(),
            motion: bytes[MOTION_AT..CLAIMS_AT].to_vec(),
            claims: bytes[CLAIMS_AT..].to_vec(),
        })
    }
    /// Revision 28: AXT1 and AXT2 together (AXT2 is never unused).
    pub fn split2(first: &[u8], second: &[u8]) -> Result<Self, String> {
        let mut value = Self::split(first)?;
        if second.len() != RECORD2_SIZE || second[..HEADER] != header2() {
            return Err("Invalid actor extension record (AXT2).".into());
        }
        if second[HEADER..].iter().all(|b| *b == 0) {
            return Err("Unused actor extension record (AXT2).".into());
        }
        value
            .combat
            .extend_from_slice(&second[COMBAT2_AT..MOTION2_AT]);
        value
            .motion
            .extend_from_slice(&second[MOTION2_AT..CLAIMS2_AT]);
        value.claims.extend_from_slice(&second[CLAIMS2_AT..]);
        Ok(value)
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
        for n in [1, 128, 129, 300, 384] {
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
            let c = area_combat::Population::decode_extended(&inline.0, Some(&o.combat)).unwrap();
            assert_eq!(c, combat);
            assert_eq!(
                c.remaining(0x0100_0000 + n as u32 - 1),
                combat.remaining(0x0100_0000 + n as u32 - 1)
            );
            assert!(c.remaining(0x0100_0000 + n as u32 - 1).unwrap() > 0);
            assert_eq!(
                area_motion::Motion::decode_extended(&inline.1, Some(&o.motion)).unwrap(),
                motion
            );
            let k = steal::Claims::decode_extended(&inline.2, Some(&o.claims)).unwrap();
            assert_eq!(k, claims);
            assert!(k.spent(0x0100_0000 + n as u32 - 1));
            // Tampering with the header or an overflow row is refused.
            let mut bad = record.clone();
            bad[8] ^= 1;
            assert!(Overflow::split(&bad).is_err());
            let mut bad = record.clone();
            bad[CLAIMS_AT + (n - 1 - 128) * 8 + 4] = 9;
            let o = Overflow::split(&bad).unwrap();
            assert!(steal::Claims::decode_extended(&inline.2, Some(&o.claims)).is_err());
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

    /// Revision 28: a population above AXT1's 384 rows needs AXT2 too; the
    /// three records round trip through both, and are refused with AXT1
    /// alone.
    #[test]
    fn records_above_axt1_round_trip_through_axt2() {
        for n in [385, 450, crate::area::MAX_ACTORS] {
            let area = area(n);
            let last = 0x0100_0000 + n as u32 - 1;
            let mut combat = area_combat::Population::new(&area);
            combat.resolve(Some({
                let mut r = crate::practice::Round::for_opponent(
                    crate::practice::Opponent::Area(last),
                    100,
                );
                r.finish(crate::practice::Outcome::Won);
                r
            }));
            let motion = area_motion::Motion::from_population(&area, &combat, None);
            let mut claims = steal::Claims::new(&area);
            assert!(claims.mark(last));
            assert!(used(&combat, &motion, &claims) && used2(&combat, &motion, &claims));
            let inline = (combat.encode(), motion.encode(), claims.encode());
            let first = encode(&combat, &motion, &claims);
            let second = encode2(&combat, &motion, &claims);
            assert_eq!((first.len(), second.len()), (RECORD_SIZE, RECORD2_SIZE));
            // AXT1 alone is refused above its bound.
            let o = Overflow::split(&first).unwrap();
            assert!(area_combat::Population::decode_extended(&inline.0, Some(&o.combat)).is_err());
            assert!(area_motion::Motion::decode_extended(&inline.1, Some(&o.motion)).is_err());
            assert!(steal::Claims::decode_extended(&inline.2, Some(&o.claims)).is_err());
            let o = Overflow::split2(&first, &second).unwrap();
            let c = area_combat::Population::decode_extended(&inline.0, Some(&o.combat)).unwrap();
            assert_eq!(c, combat);
            assert!(c.remaining(last).unwrap() > 0);
            assert_eq!(
                area_motion::Motion::decode_extended(&inline.1, Some(&o.motion)).unwrap(),
                motion
            );
            let k = steal::Claims::decode_extended(&inline.2, Some(&o.claims)).unwrap();
            assert_eq!(k, claims);
            assert!(k.spent(last));
            let mut bad = second.clone();
            bad[9] ^= 1;
            assert!(Overflow::split2(&first, &bad).is_err());
            let mut bad = second.clone();
            bad[CLAIMS2_AT + (n - 1 - 384) * 8 + 4] = 9;
            let o = Overflow::split2(&first, &bad).unwrap();
            assert!(steal::Claims::decode_extended(&inline.2, Some(&o.claims)).is_err());
        }
        // A population within AXT1 never needs AXT2.
        let area = area(384);
        let combat = area_combat::Population::new(&area);
        let motion = area_motion::Motion::from_population(&area, &combat, None);
        let claims = steal::Claims::new(&area);
        assert!(used(&combat, &motion, &claims) && !used2(&combat, &motion, &claims));
    }
}
