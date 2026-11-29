//! Shadow Lord's documented two forms; swap cadence, damage and ranges authored.
//! Native actors/geometry are separate from this independently authored policy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Barrier {
    #[default]
    None = 0,
    Magic = 1,
    Physical = 2,
}
impl Barrier {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Vulnerable",
            Self::Magic => "Immune to magic",
            Self::Physical => "Immune to physical damage",
        }
    }
    pub fn decode(v: u16) -> Result<Self, String> {
        match v {
            0 => Ok(Self::None),
            1 => Ok(Self::Magic),
            2 => Ok(Self::Physical),
            _ => Err("Unknown boss immunity".into()),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    DarkNova,
    GigaSlash,
    Implosion,
}
impl Move {
    pub fn label(self) -> &'static str {
        match self {
            Self::DarkNova => "Dark Nova",
            Self::GigaSlash => "Giga Slash",
            Self::Implosion => "Implosion",
        }
    }
    pub fn damage(self) -> u16 {
        match self {
            Self::DarkNova => 80,
            Self::GigaSlash => 70,
            Self::Implosion => 120,
        }
    }
    pub fn radius(self) -> f32 {
        match self {
            Self::DarkNova => 15.,
            Self::GigaSlash => 10.,
            Self::Implosion => 100.,
        }
    }
}
/// Gate N4 (engine-authored balance, docs/CAMPAIGN.md "Battlefield
/// balance"): the level the Shadow Lord's two forms fight at (melee hit
/// rate, attack/defense ratio, natural hide and their level corrections).
/// The catalog row keeps its authored level 65 (EXP, display, saved
/// identities); at 65 the 10,000 + 4,000 HP forms out-levelled every party
/// the campaign can field at rank 5: probed with the five companions, a
/// level-55 party took the first form to 9,399 and a level-70 party to 2,314
/// before Dark Nova wore it down. At `COMBAT_LEVEL` a party of about level
/// 55 out-damages it while its fixed moves keep it a long fight.
pub const COMBAT_LEVEL: u8 = 52;
/// Gate N4: the share of the authored HP (10,000 / 4,000) each form fights
/// with; see [`COMBAT_LEVEL`].
pub const HP_PERCENT: u32 = 40;
fn shadow_lord(npc: u32) -> bool {
    [
        crate::nation_mission::shadow_lord::FIRST,
        crate::nation_mission::shadow_lord::SECOND,
    ]
    .contains(&npc)
}
/// Gate N4: the share of each move's authored damage (Dark Nova 80, Giga
/// Slash 70, Implosion 120) that lands. At full strength the area moves
/// (every 20 s in the first form, every 10 s in the second, the whole party in
/// range) outlasted any companion healer's MP well before either form fell.
pub const MOVE_PERCENT: u32 = 50;
pub fn move_damage(m: Move) -> u16 {
    ((u32::from(m.damage()) * MOVE_PERCENT + 50) / 100).max(1) as u16
}
/// Gate N4: a form's fighting HP from its authored catalog HP.
pub fn scaled_hp(npc: u32, authored: u16) -> u16 {
    if shadow_lord(npc) {
        ((u32::from(authored) * HP_PERCENT / 100).max(1)) as u16
    } else {
        authored
    }
}
pub fn combat_level(npc: u32, authored: u8) -> u8 {
    if shadow_lord(npc) {
        COMBAT_LEVEL.min(authored)
    } else {
        authored
    }
}
pub fn identity() -> u64 {
    crate::area::fingerprint(b"shadow-battle-v1:30min-deadline:u32;initial-magic-immunity;swap1800;phase1-darknova-gigaslash-every1200;damage80/70;radius15/10;gigaslash-cone60degrees;phase2-every600;implosion120/radius100;no-phase2-melee;phase1-no-reward;carry-HP-MP-TP-cooldowns;no-phase-reset-clock")
}
#[cfg(test)]
mod n4_balance_tests {
    use super::*;
    use crate::nation_mission::shadow_lord::{FIRST, SECOND};
    #[test]
    fn shadow_lord_profile_scales_only_its_two_forms() {
        assert_eq!(scaled_hp(FIRST, 10_000), 4_000);
        assert_eq!(scaled_hp(SECOND, 4_000), 1_600);
        assert_eq!(scaled_hp(0x010c_e001, 4_000), 4_000);
        assert_eq!(combat_level(FIRST, 65), COMBAT_LEVEL);
        assert_eq!(combat_level(SECOND, 65), COMBAT_LEVEL);
        assert_eq!(combat_level(0x010c_e001, 50), 50);
        assert_eq!(move_damage(Move::DarkNova), 40);
        assert_eq!(move_damage(Move::GigaSlash), 35);
        assert_eq!(move_damage(Move::Implosion), 60);
    }
}
