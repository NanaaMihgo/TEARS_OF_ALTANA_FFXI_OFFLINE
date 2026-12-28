//! Beastmen's Seals from field monsters, and Shami's seal service for the
//! orbs (`crate::bcnm`).
//!
//! **Drop** (LandSandBoat's mob death rule read as a behaviour reference;
//! no code copied): a monster that gives experience (above "too weak"),
//! outside a battlefield, drops a seal one time in five, at most one seal
//! every five minutes (the cooldown starts again on zoning). Below level 50
//! the seal is a Beastmen's Seal; from level 50 it is a Beastmen's or a
//! Kindred's Seal, one or the other at even odds.
//!
//! **The engine's reading** (ENGINE-AUTHORED):
//! - The engine already drops Kindred's Seals by its own limit-break rule
//!   (`limit_break::clouds::seal_drop_at`: levels 50 to 69, one in five),
//!   which stays as it is. So a Beastmen's Seal drops one time in five
//!   below level 50 and one time in ten from level 50 (LandSandBoat's half
//!   of its one in five), never on a kill that dropped a Kindred's Seal.
//! - The five-minute cooldown is the character's, kept for the area only;
//!   a Kindred's Seal starts it too. The Settings drop rate scales the
//!   chance, as for the Kindred's Seals.
//! - An orb battlefield's monsters drop none (LandSandBoat's battlefield
//!   monsters do not).
//!
//! **Shami** (LandSandBoat's Port Jeuno script, read as a behaviour
//! reference): his menu (event 322, the original; its exchange answers 1 to
//! 9) trades Beastmen's Seals for five orbs and Kindred's Seals for the four
//! orbs of the KSNMs at LandSandBoat's prices.
//! ENGINE-AUTHORED: there is no deposit; he counts and takes the seals the
//! character holds, and his menu opens while any seal or crest is held
//! (else his own line, event 23). The other orbs of his menu (those for the
//! crests) are not engine items, and taking seals back has nothing to return.

/// Port Jeuno.
pub const PORT_JEUNO: u16 = 246;
/// Shami's owned entity row in Port Jeuno.
pub const SHAMI: u32 = 0x010f_6049;
/// His menu (seals held) and his line (none held).
pub const SHAMI_MENU: u16 = 322;

/// The five-minute seal cooldown in 60 Hz ticks.
pub const COOLDOWN: u64 = 5 * 60 * 60;

/// What Shami takes for an orb.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seal {
    Beastmen,
    Kindred,
}
impl Seal {
    pub fn item(self) -> crate::inventory::Item {
        match self {
            Self::Beastmen => crate::inventory::Item::BeastmensSeal,
            Self::Kindred => crate::inventory::Item::KindredSeal,
        }
    }
}

/// The orbs Shami trades: (menu answer, orb item, seal, seals).
pub const ORBS: [(i32, u16, Seal, u16); 9] = [
    (1, 1551, Seal::Beastmen, 20),
    (2, 1552, Seal::Beastmen, 30),
    (3, 1131, Seal::Beastmen, 40),
    (4, 1177, Seal::Beastmen, 50),
    (5, 1130, Seal::Beastmen, 60),
    (6, 1175, Seal::Kindred, 30),
    (7, 1178, Seal::Kindred, 30),
    (8, 1180, Seal::Kindred, 30),
    (9, 1553, Seal::Kindred, 99),
];

/// The orb and its price for Shami's menu answer `option`.
pub fn orb(option: i32) -> Option<(u16, Seal, u16)> {
    ORBS.iter()
        .find(|(o, ..)| *o == option)
        .map(|(_, item, seal, cost)| (*item, *seal, *cost))
}

/// Shami's menu parameters for the seals and crests held (LandSandBoat's
/// 322 parameters: Kindred's and Beastmen's Seals packed, the crests, and
/// the menu flag).
pub fn shami_params(beastmen: u16, kindred: u16, crest: u16, high_crest: u16) -> [i32; 8] {
    [
        i32::from(kindred) * 65536 + i32::from(beastmen),
        i32::from(high_crest) * 65536 + i32::from(crest),
        0,
        0,
        1,
        0,
        0,
        0,
    ]
}

/// Whether a kill drops a Beastmen's Seal: `level` the monster's level,
/// `gives_exp` whether the kill gives experience, `kindred` whether it
/// dropped a Kindred's Seal, `cooling` whether the cooldown runs, `roll` a
/// random value.
pub fn beastmen_seal(
    rules: crate::session_rules::Rules,
    level: u8,
    gives_exp: bool,
    kindred: bool,
    cooling: bool,
    roll: u64,
) -> bool {
    if !gives_exp || kindred || cooling {
        return false;
    }
    rules.one_in(roll, if level < 50 { 5 } else { 10 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session_rules::Rules;

    fn rate(level: u8) -> usize {
        (0..10_000u64)
            .filter(|n| {
                beastmen_seal(
                    Rules::DEFAULT,
                    level,
                    true,
                    false,
                    false,
                    n.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 7,
                )
            })
            .count()
    }

    #[test]
    fn the_drop_follows_the_level_experience_and_cooldown() {
        // One in five below 50, one in ten from 50 (the other half of
        // LandSandBoat's pick is the engine's Kindred's Seal).
        assert!((1_800..2_200).contains(&rate(30)), "{}", rate(30));
        assert!((800..1_200).contains(&rate(60)), "{}", rate(60));
        let some = (0..100u64)
            .find(|r| beastmen_seal(Rules::DEFAULT, 30, true, false, false, *r))
            .unwrap();
        // No experience, a Kindred's Seal on the same kill, or the cooldown:
        // nothing.
        assert!(!beastmen_seal(
            Rules::DEFAULT,
            30,
            false,
            false,
            false,
            some
        ));
        assert!(!beastmen_seal(Rules::DEFAULT, 30, true, true, false, some));
        assert!(!beastmen_seal(Rules::DEFAULT, 30, true, false, true, some));
    }

    #[test]
    fn shami_sells_the_nine_orbs_at_landsandboats_prices() {
        assert_eq!(orb(1), Some((1551, Seal::Beastmen, 20)));
        assert_eq!(orb(5), Some((1130, Seal::Beastmen, 60)));
        assert_eq!(orb(9), Some((1553, Seal::Kindred, 99)));
        assert_eq!(orb(0), None);
        assert_eq!(orb(10), None);
        for (_, item, ..) in ORBS {
            assert!(crate::bcnm::ORBS.contains(&item));
        }
        assert_eq!(shami_params(30, 2, 0, 0)[0], 2 * 65536 + 30);
    }
}
