//! Domain points: the price of the abjurations of the latest cursed armor.
//!
//! **Behaviour** (LandSandBoat's Zurim read as a behaviour reference): each
//! of the 55 costs 400 Domain points.
//!
//! **ENGINE-AUTHORED**: the original pays the points for Domain Invasion, a
//! battle of many parties which neither LandSandBoat nor the engine has.
//! Here a monster felled in Escha - Zi'Tah, Escha - Ru'Aun or Reisenjima
//! pays [`EACH`]. Zurim of Norg belongs to The Voracious Resurgence, whose
//! people the engine does not serve, so Alphollon C Meriard, who lifts the
//! curses, sells them; the rest of Zurim's list is left out.
pub const COST: u32 = 400;
pub const EACH: u32 = 5;
pub const MOST: u32 = 50_000;

pub fn pays(zone: u16) -> bool {
    use crate::landscapes::{ESCHA_RUAUN, ESCHA_ZITAH, REISENJIMA};
    [ESCHA_ZITAH, ESCHA_RUAUN, REISENJIMA].contains(&zone)
}

/// The abjurations sold: Triton to Venerian, by item.
pub fn wares() -> impl Iterator<Item = u16> {
    (8762..=8791).chain(9105..=9129)
}

pub fn encode(points: u32) -> Vec<u8> {
    points.to_le_bytes().to_vec()
}
pub fn decode(b: &[u8]) -> Result<u32, String> {
    let points = u32::from_le_bytes(b.try_into().map_err(|_| "domain points extent")?);
    (points <= MOST)
        .then_some(points)
        .ok_or_else(|| "domain points".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ware_lifts_a_curse() {
        let trades = &crate::side_systems::armor_trades::table().abjurations;
        assert_eq!(wares().count(), 55);
        for i in wares() {
            assert!(crate::helm::known_item(i), "{i}");
            assert!(trades.iter().any(|t| t.takes[1].0 == i), "{i}");
        }
        assert_eq!(decode(&encode(7)), Ok(7));
        assert!(decode(&encode(MOST + 1)).is_err());
    }
}
