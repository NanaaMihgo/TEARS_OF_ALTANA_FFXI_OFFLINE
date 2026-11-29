//! Talk-triggered host teleports (27N): examining a teleport device carries
//! the player one way to a typed destination arrival point.
//!
//! The content module that owns a device decides, when it is examined,
//! whether it answers (mission gates and the like). If it does, it leaves a
//! [`Request`] on the authority naming the device and the exact
//! `FFXI_CONNECTIONS_V1/V2` row of the typed passage to take. The row's
//! arrival is the destination point. The host then carries the player
//! through that passage itself, as it does for a battlefield's arena
//! passage: only once the dialogue is closed and the player could cross a
//! boundary, and only if its route graph carries exactly that row. The same
//! row is refused on foot, so the device is the only way across.
//!
//! A request lives only in the session. It is never saved, a restore clears
//! it, and it lapses once the player stands more than [`REACH`] from the
//! device or leaves its scene. A cold Continue therefore never carries
//! anyone: the player stands where the save put them and examines the device
//! again. Devices are session actors, so no population identity changes.
use glam::Vec3;

/// How far from its device a request still holds: the talk range (2.5 m)
/// with half a metre of slack.
pub const REACH: f32 = 3.;

/// One live teleport request.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    /// The scene the device stands in (the passage's source).
    pub scene: u64,
    /// The device's actor identity.
    pub device: u32,
    /// Where the device stands.
    pub home: Vec3,
    /// The destination scene of the passage.
    pub destination: u64,
    /// The exact typed passage row; its arrival is the destination point.
    pub row: String,
}
impl Request {
    /// Whether the request still holds for a player at `position` in `scene`.
    pub fn holds(&self, scene: u64, position: Vec3) -> bool {
        self.scene == scene && position.distance(self.home) <= REACH
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_holds_only_by_its_device_in_its_scene() {
        let r = Request {
            scene: 7,
            device: 1,
            home: Vec3::new(10., 0., 10.),
            destination: 8,
            row: String::new(),
        };
        assert!(r.holds(7, Vec3::new(10., 0., 10.)));
        assert!(r.holds(7, Vec3::new(12.9, 0., 10.)));
        assert!(!r.holds(7, Vec3::new(13.1, 0., 10.)));
        assert!(!r.holds(8, Vec3::new(10., 0., 10.)));
    }
}
