//! re905: Xarcabard [S]'s (137) examinable spots that LandSandBoat's
//! `scripts/zones/Xarcabard_[S]/DefaultActions.lua` answers with one message
//! only (`messageSpecial`), placed as undrawn talk targets at their
//! `npcs.yaml` spots on their owned rows (this client's entity names: each
//! one row below LandSandBoat's id, as the zone's Home Point). Their text is
//! the line LandSandBoat's `IDs.lua` names (`NOTHING_OUT_OF_ORDINARY` 6409,
//! `NO_RESPONSE` 8236). The Animal Spoor, Wheel Rut and Forbidding Portal
//! are Crystal War markers (`crate::crystal_war`); the Zvahl Portcullis is a
//! gate passage (`crate::gate_passages`). Later missions' steps at these
//! spots (WotG 31 onward) are not served.

pub const XARCABARD_S: u16 = 137;
/// `IDs.lua`: `NO_RESPONSE = 8236`.
pub const NO_RESPONSE: &str = "There is no response...";
/// `IDs.lua`: `NOTHING_OUT_OF_ORDINARY = 6409`.
pub const NOTHING_OUT_OF_ORDINARY: &str = crate::crystal_war::NOTHING;

/// One examinable spot: owned entity id, name, LandSandBoat's spot (server
/// x, y, z) and its page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub id: u32,
    pub name: &'static str,
    pub at: [f32; 3],
    pub page: &'static str,
}

pub const SPOTS: [Spot; 5] = [
    Spot {
        id: 0x0108_9296,
        name: "Spell-worked Snow",
        at: [75.990, -24.249, -248.090],
        page: NO_RESPONSE,
    },
    Spot {
        id: 0x0108_9297,
        name: "Excavated Snow",
        at: [147.791, -17.644, -14.919],
        page: NO_RESPONSE,
    },
    Spot {
        id: 0x0108_92c7,
        name: "Backfilled Pit",
        at: [-172.000, -2.818, -85.000],
        page: NOTHING_OUT_OF_ORDINARY,
    },
    Spot {
        id: 0x0108_92c8,
        name: "Compact Footprint",
        at: [242.145, -15.420, -147.417],
        page: NOTHING_OUT_OF_ORDINARY,
    },
    Spot {
        id: 0x0108_92c9,
        name: "Sunken Footprint",
        at: [188.429, -27.623, 163.764],
        page: NOTHING_OUT_OF_ORDINARY,
    },
];

/// The spots of `zone`.
pub fn spots(zone: u16) -> impl Iterator<Item = &'static Spot> {
    SPOTS.iter().filter(move |_| zone == XARCABARD_S)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spots_are_xarcabard_s_rows_with_landsandboat_texts() {
        assert_eq!(spots(XARCABARD_S).count(), 5);
        assert_eq!(spots(136).count(), 0);
        for s in &SPOTS {
            assert_eq!(s.id >> 12, (0x0100_0000 >> 12) | u32::from(XARCABARD_S));
            assert!(s.page == NO_RESPONSE || s.page == NOTHING_OUT_OF_ORDINARY);
        }
        assert_eq!(
            crate::crystal_war::idle_page(crate::crystal_war::Actor::ForbiddingPortal),
            NO_RESPONSE
        );
    }
}
