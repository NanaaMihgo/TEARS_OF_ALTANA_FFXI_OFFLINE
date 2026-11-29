//! Downward motion and bounded missing-geometry recovery. The player's fall
//! uses the original client's gravity (see `collision::Rules::ORIGINAL`).
use glam::Vec3;

pub const RECORD_SIZE: usize = 40;
/// Engine-authored gravity (units/s²) kept for non-player bodies.
pub const GRAVITY: f32 = 18.;
/// Largest fall speed any rule produces: the original client caps fall speed
/// at 1 unit per 1/60 s tick (60 u/s). Saved falls are validated against it.
pub const TERMINAL_SPEED: f32 = 60.;
pub const MAX_DROP: f32 = 64.;
pub const MAX_TICKS: u32 = 600;
const IDENTITY: u64 = 0x3151_8fe6_6342_cdd9;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Motion {
    #[default]
    Grounded,
    Falling {
        origin: Vec3,
        velocity: f32,
        ticks: u32,
    },
    /// Supported recovery pose; held movement cannot immediately repeat the fall.
    Recovering,
}
impl Motion {
    pub fn airborne(self) -> bool {
        matches!(self, Self::Falling { .. })
    }
    pub fn extended(self) -> bool {
        self != Self::Grounded
    }
    pub fn validate(self, position: Vec3) -> Result<(), String> {
        if !position.is_finite() {
            return Err("Nonfinite movement position".into());
        }
        if let Self::Falling {
            origin,
            velocity,
            ticks,
        } = self
        {
            if !origin.is_finite()
                || !velocity.is_finite()
                || !(-TERMINAL_SPEED..=0.).contains(&velocity)
                || ticks > MAX_TICKS
                || position.y > origin.y + 0.02
                || origin.y - position.y > MAX_DROP + 0.1
            {
                return Err("Invalid falling state".into());
            }
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut bytes = [0; RECORD_SIZE];
        if self == Self::Grounded {
            return bytes;
        }
        bytes[..4].copy_from_slice(b"FAL1");
        bytes[4..12].copy_from_slice(&IDENTITY.to_le_bytes());
        bytes[12..16].copy_from_slice(&if self.airborne() { 1u32 } else { 2 }.to_le_bytes());
        if let Self::Falling {
            origin,
            velocity,
            ticks,
        } = self
        {
            for (i, v) in [velocity, origin.x, origin.y, origin.z]
                .into_iter()
                .enumerate()
            {
                bytes[16 + i * 4..20 + i * 4].copy_from_slice(&v.to_le_bytes());
            }
            bytes[32..36].copy_from_slice(&ticks.to_le_bytes());
        }
        bytes
    }
    pub fn decode(bytes: &[u8], position: Vec3) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid falling record size".into());
        }
        if bytes == [0; RECORD_SIZE] {
            return Ok(Self::Grounded);
        }
        if &bytes[..4] != b"FAL1" || bytes[4..12] != IDENTITY.to_le_bytes() || bytes[36..] != [0; 4]
        {
            return Err("Invalid falling record identity/reserved bytes".into());
        }
        let motion = match u32::from_le_bytes(bytes[12..16].try_into().unwrap()) {
            1 => {
                let v: [f32; 4] = std::array::from_fn(|i| {
                    f32::from_le_bytes(bytes[16 + i * 4..20 + i * 4].try_into().unwrap())
                });
                Self::Falling {
                    origin: Vec3::new(v[1], v[2], v[3]),
                    velocity: v[0],
                    ticks: u32::from_le_bytes(bytes[32..36].try_into().unwrap()),
                }
            }
            2 if bytes[16..36] == [0; 20] => Self::Recovering,
            _ => return Err("Invalid falling record mode".into()),
        };
        motion.validate(position)?;
        Ok(motion)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn codec_rejects_unknown_identity_modes_nonfinite_upward_and_unbounded_falls() {
        let position = Vec3::new(1., -2., 0.);
        let motion = Motion::Falling {
            origin: Vec3::ZERO,
            velocity: -9.,
            ticks: 30,
        };
        let bytes = motion.encode();
        assert_eq!(Motion::decode(&bytes, position).unwrap(), motion);
        for at in [0, 4, 12, 36] {
            let mut bad = bytes;
            bad[at] ^= 4;
            assert!(Motion::decode(&bad, position).is_err());
        }
        // The original's cap is 1 unit/tick = 60 u/s.
        for velocity in [f32::NAN, 1., -61.] {
            let bad = Motion::Falling {
                origin: Vec3::ZERO,
                velocity,
                ticks: 30,
            };
            assert!(Motion::decode(&bad.encode(), position).is_err());
        }
        assert!(motion.validate(Vec3::Y).is_err());
        assert!(motion.validate(-Vec3::Y * 65.).is_err());
        assert!(Motion::Falling {
            origin: Vec3::ZERO,
            velocity: -9.,
            ticks: 601
        }
        .validate(position)
        .is_err());
        assert_eq!(
            Motion::decode(&Motion::Recovering.encode(), Vec3::ZERO).unwrap(),
            Motion::Recovering
        );
        let mut bad = Motion::Recovering.encode();
        bad[16] = 1;
        assert!(Motion::decode(&bad, Vec3::ZERO).is_err());
    }
}
