//! re813: a same-area re-entry (retail's `setPos` into the zone the
//! character already stands in).
//!
//! Retail ends some events by moving the character to a point of the same
//! zone with `setPos(x, y, z, rot, zone)`: the client leaves the zone and
//! enters it again, and the zone-in runs as for any arrival (the zone's
//! `onZoneIn`, which may name the next event; WotG mission 4's arrival
//! chain 70 -> 152 -> 153). The zone itself stays up on the server: its
//! monsters keep their places and health, while the character's own
//! zone-bound state does not cross (a monster an event called up leaves,
//! the fights end, effects that cannot cross a zone line are retired).
//!
//! In the engine a step that ends that way leaves a session request
//! (`State::reentry`); once its event and dialogue have closed the host
//! turns it into a service permit, the viewer prepares the same area again
//! and the host commits the departure and the arrival at the request's
//! point in one character journal transaction, then runs the area's
//! arrival hooks with the area itself as the one left. The population is
//! the departing checkpoint's (kept, as retail keeps the zone), and the
//! request is never saved: a save or a restore drops it, and the step that
//! asked for it can be taken again.
use crate::warp_network::Point;

/// A pending same-area re-entry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Request {
    /// Where the character enters again (server frame converted:
    /// `warp_network::server_point`).
    pub at: Point,
    /// Counts the requests of a session, so a host takes each one once.
    pub serial: u64,
}

/// A request's point is built from finite table constants (never NaN), so
/// equality is total (the host's permits compare by equality).
impl Eq for Request {}

impl Request {
    /// A request to enter `zone` again at server point `(x, y, z)`
    /// facing `rot` (LandSandBoat's `setPos` arguments).
    pub fn new(zone: u16, server: [f32; 3], rot: u8, previous: Option<Self>) -> Self {
        Self {
            at: crate::warp_network::server_point(zone, server[0], server[1], server[2], rot),
            serial: previous.map_or(1, |p| p.serial + 1),
        }
    }
    pub fn zone(self) -> u16 {
        self.at.zone
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_converts_the_server_point_and_counts() {
        let r = Request::new(80, [100.801, 1.0, 103.211], 31, None);
        assert_eq!(r.zone(), 80);
        assert_eq!(r.serial, 1);
        assert_eq!(r.at.position, glam::Vec3::new(100.801, -1.0, 103.211));
        assert_eq!(r.at.heading, crate::warp_network::server_heading(31));
        let next = Request::new(80, [100.801, 1.0, 103.211], 31, Some(r));
        assert_eq!(next.serial, 2);
    }
}
