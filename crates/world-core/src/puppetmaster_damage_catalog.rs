//! Explicit PDM authored numbers/forms; unknown producer forms stay unknown.
use crate::{
    beastmaster::{MoveEffect, MOVES},
    pets::Kind,
    puppetmaster::Frame,
    puppetmaster_damage::{DamageFlavor, PhysicalForm},
    skillchains::{self, Element},
    spellbook::Spell,
};
pub const SOURCE: &str = include_str!("../content/campaign/puppetmaster_damage.txt");
pub fn volt_chance(thunder: u8) -> u8 {
    [10, 20, 35, 50][usize::from(thunder.min(3))]
}
pub fn volt_raw(level: u8, thunder: u8, optic: u8) -> u16 {
    (1 + u16::from(level) / 10 + 3 * u16::from(thunder.min(3))) * u16::from(optic.clamp(1, 2))
}
pub fn smoke_penalty(dark: u8) -> u16 {
    5 * u16::from(dark.min(3))
}
pub fn smoke_evasion(dark: u8, optic: u8) -> u16 {
    5 * u16::from(dark.min(3)) * u16::from(optic.clamp(1, 2))
}
/// The sole explicitly authored native NPC form: the existing Rojgnoj Monk row.
pub fn npc_melee(id: u32) -> DamageFlavor {
    match id {
        0x010ce016 => DamageFlavor::Physical(PhysicalForm::Blunt),
        _ => DamageFlavor::Unknown,
    }
}
/// Generic Kind does not establish a particular native creature's weapon form.
pub fn pet_melee(_kind: Kind) -> DamageFlavor {
    DamageFlavor::Unknown
}
/// Actual equipped weapon category, never a guessed NPC job or creature form.
pub fn weapon_family(skill: crate::melee_skills::Skill) -> DamageFlavor {
    use crate::melee_skills::Skill;
    match skill {
        Skill::HandToHand | Skill::Club | Skill::Staff => {
            DamageFlavor::Physical(PhysicalForm::Blunt)
        }
        Skill::Dagger | Skill::Polearm | Skill::Archery | Skill::Marksmanship => {
            DamageFlavor::Physical(PhysicalForm::Piercing)
        }
        Skill::Sword
        | Skill::GreatSword
        | Skill::Axe
        | Skill::GreatAxe
        | Skill::Scythe
        | Skill::Katana
        | Skill::GreatKatana => DamageFlavor::Physical(PhysicalForm::Slashing),
        Skill::Throwing | Skill::Guard | Skill::Evasion | Skill::Shield | Skill::Parry => {
            DamageFlavor::Unknown
        }
    }
}
/// Explicit authored PUP frame packet forms, not inferred from frame names.
pub fn pup_melee(frame: Frame) -> DamageFlavor {
    DamageFlavor::Physical(match frame {
        Frame::Valoredge => PhysicalForm::Slashing,
        Frame::Harlequin | Frame::Sharpshot | Frame::Stormwaker => PhysicalForm::Blunt,
    })
}
/// Authored forms for this engine's actual ten WS rows plus physical Bash469.
pub fn pup_ws(action: u16) -> DamageFlavor {
    match action {
        402 | 403 | 468 | 469 => DamageFlavor::Physical(PhysicalForm::Blunt),
        404 => DamageFlavor::Magical(Some(Element::Light)),
        405..=407 => DamageFlavor::Physical(PhysicalForm::Slashing),
        408..=410 => DamageFlavor::Physical(PhysicalForm::Piercing),
        _ => DamageFlavor::Unknown,
    }
}
/// Declared magic effect establishes magic, but does not prove its element.
pub fn ready_move(action: u16) -> DamageFlavor {
    if MOVES
        .iter()
        .any(|r| r.id as u16 == action && r.effect == MoveEffect::MagicDamage)
    {
        DamageFlavor::Magical(None)
    } else {
        DamageFlavor::Unknown
    }
}
/// Existing typed damage metadata, without assigning an element by spell name.
pub fn spell(spell: Spell) -> DamageFlavor {
    let element = skillchains::spell_element(spell).or(match spell {
        Spell::Enfire | Spell::EnfireII | Spell::BlazeSpikes => Some(Element::Fire),
        Spell::Enblizzard | Spell::EnblizzardII | Spell::IceSpikes => Some(Element::Ice),
        Spell::Enaero | Spell::EnaeroII => Some(Element::Wind),
        Spell::Enstone | Spell::EnstoneII => Some(Element::Earth),
        Spell::Enthunder | Spell::EnthunderII | Spell::ShockSpikes | Spell::Stun => {
            Some(Element::Lightning)
        }
        Spell::Enwater | Spell::EnwaterII => Some(Element::Water),
        Spell::Bio | Spell::BioII | Spell::BioIII | Spell::Drain | Spell::Aspir => {
            Some(Element::Darkness)
        }
        Spell::Dia | Spell::DiaII | Spell::DiaIII | Spell::Diaga => Some(Element::Light),
        _ => None,
    });
    DamageFlavor::Magical(element)
}
fn flavor_bytes(flavor: DamageFlavor) -> [u8; 2] {
    match flavor {
        DamageFlavor::Unknown => [0, 0],
        DamageFlavor::Physical(form) => [1, form as u8],
        DamageFlavor::Magical(element) => [2, element.map_or(0, |e| e as u8)],
        DamageFlavor::Breath(element) => [3, element.map_or(0, |e| e as u8)],
        DamageFlavor::Fixed => [4, 0],
    }
}
pub fn identity() -> u64 {
    let mut b = SOURCE.as_bytes().to_vec();
    for t in 0..=3 {
        b.push(volt_chance(t));
        b.extend(smoke_penalty(t).to_le_bytes());
        for o in 1..=2 {
            b.extend(smoke_evasion(t, o).to_le_bytes());
            for l in 1..=75 {
                b.extend(volt_raw(l, t, o).to_le_bytes());
            }
        }
    }
    for skill in crate::melee_skills::Skill::EVERY {
        b.push(skill as u8);
        b.extend(flavor_bytes(weapon_family(skill)));
    }
    for frame in Frame::ALL {
        b.push(frame as u8);
        b.extend(flavor_bytes(pup_melee(frame)));
    }
    b.extend(0x010ce016u32.to_le_bytes());
    b.extend(flavor_bytes(npc_melee(0x010ce016)));
    for action in [402u16, 403, 404, 405, 406, 407, 408, 409, 410, 468, 469] {
        b.extend(action.to_le_bytes());
        b.extend(flavor_bytes(pup_ws(action)));
    }
    for row in MOVES {
        b.extend((row.id as u16).to_le_bytes());
        b.extend(flavor_bytes(ready_move(row.id as u16)));
    }
    for row in Spell::ALL.into_iter().chain(Spell::EXTENDED) {
        b.extend((row as u16).to_le_bytes());
        b.extend(flavor_bytes(spell(row)));
    }
    use crate::puppetmaster_damage::{steam_percent, SteamFamily, SteamMemory};
    for family in [
        SteamFamily::Slashing,
        SteamFamily::Piercing,
        SteamFamily::Blunt,
        SteamFamily::Magic,
    ] {
        for count in 1..=3 {
            for water in 0..=3 {
                for optic in 1..=2 {
                    b.extend(
                        steam_percent(Some(SteamMemory { family, count }), family, water, optic)
                            .to_le_bytes(),
                    );
                }
            }
        }
    }
    crate::area::fingerprint(&b)
}
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.starts_with("FFXI_PUPPETMASTER_DAMAGE 1\n")
        || !SOURCE.contains("authored-coefficients-not-preJune2010-formula-proof")
        || !SOURCE.contains("PDM-Volt-1")
        || !SOURCE.contains("unknown-producer-coverage-open")
        || (0..=3).any(|n| {
            volt_chance(n) > 100
                || smoke_penalty(n) > 100
                || smoke_evasion(n, 2) > 30
                || volt_raw(75, n, 2) > 34
        })
    {
        return Err("PDM policy/catalog mismatch".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn puppetmaster_damage_catalog_qualifies_only_declared_forms_and_authored_numbers() {
        validate_definition().unwrap();
        assert_eq!(
            (0..=3).map(volt_chance).collect::<Vec<_>>(),
            [10, 20, 35, 50]
        );
        assert_eq!(volt_raw(75, 3, 2), 34);
        assert_eq!(smoke_penalty(3), 15);
        assert_eq!(smoke_evasion(3, 2), 30);
        assert_eq!(
            npc_melee(0x010ce016),
            DamageFlavor::Physical(PhysicalForm::Blunt)
        );
        for id in [0, 1, 0x010ce015, u32::MAX] {
            assert_eq!(npc_melee(id), DamageFlavor::Unknown);
        }
        assert_eq!(pup_ws(404), DamageFlavor::Magical(Some(Element::Light)));
        assert_eq!(pup_ws(468), DamageFlavor::Physical(PhysicalForm::Blunt));
        assert_eq!(pup_ws(411), DamageFlavor::Unknown);
        assert_eq!(ready_move(107), DamageFlavor::Magical(None));
        assert_eq!(ready_move(100), DamageFlavor::Unknown);
        assert_eq!(
            spell(Spell::Thunder),
            DamageFlavor::Magical(Some(Element::Lightning))
        );
        assert_eq!(
            spell(Spell::BioIII),
            DamageFlavor::Magical(Some(Element::Darkness))
        );
        assert_eq!(
            spell(Spell::EnwaterII),
            DamageFlavor::Magical(Some(Element::Water))
        );
        assert_eq!(
            weapon_family(crate::melee_skills::Skill::Katana),
            DamageFlavor::Physical(PhysicalForm::Slashing)
        );
        assert_eq!(
            weapon_family(crate::melee_skills::Skill::Throwing),
            DamageFlavor::Unknown
        );
        assert_eq!(pet_melee(Kind::Avatar), DamageFlavor::Unknown);
    }
}
