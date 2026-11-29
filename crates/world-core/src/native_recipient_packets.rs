//! Additive native receipt grammar and transient typed packets. Aim/action tags
//! are authored identifiers, not claims about native ability ordinals.
use crate::{
    pets::{Field, Recipient},
    puppetmaster_damage::{DamageFlavor, PacketRole},
    puppetmaster_effects::AttackKind,
};
pub const SOURCE: &str = include_str!("../content/campaign/native-recipient-packets.txt");
pub const FIRST_VERSION: u32 = 141;
pub const TAG_RANGED_NORMAL: u16 = 0xf201;
pub const TAG_RANGED_EAGLE_EYE: u16 = 0xf202;
pub const TAG_SAMURAI_ONE: u16 = 0xf211;
pub const TAG_SAMURAI_TWO: u16 = 0xf212;
pub const TAG_SAMURAI_THREE: u16 = 0xf213;
pub const ACTION_SECRET_CONE: u16 = 0xf140;
pub const ACTION_SECRET_EAGLE: u16 = 0xf141;
pub const ACTION_PLAYER_EAGLE: u16 = 0xf150;
pub const FOUNTAIN_SILENCEGA: u16 = 359;
pub const FOUNTAIN_PARALYGA: u16 = 356;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aim {
    Ranged { eagle_eye: bool },
    Samurai { strike: u8 },
}
impl Aim {
    pub fn tag(self) -> u16 {
        match self {
            Self::Ranged { eagle_eye: false } => TAG_RANGED_NORMAL,
            Self::Ranged { eagle_eye: true } => TAG_RANGED_EAGLE_EYE,
            Self::Samurai { strike: 1 } => TAG_SAMURAI_ONE,
            Self::Samurai { strike: 2 } => TAG_SAMURAI_TWO,
            Self::Samurai { strike: 3 } => TAG_SAMURAI_THREE,
            Self::Samurai { .. } => 0,
        }
    }
    pub fn decode(tag: u16) -> Result<Self, String> {
        match tag {
            TAG_RANGED_NORMAL => Ok(Self::Ranged { eagle_eye: false }),
            TAG_RANGED_EAGLE_EYE => Ok(Self::Ranged { eagle_eye: true }),
            TAG_SAMURAI_ONE => Ok(Self::Samurai { strike: 1 }),
            TAG_SAMURAI_TWO => Ok(Self::Samurai { strike: 2 }),
            TAG_SAMURAI_THREE => Ok(Self::Samurai { strike: 3 }),
            _ => Err("Unknown native paid aim tag".into()),
        }
    }
    pub fn action(self) -> u16 {
        match self {
            Self::Ranged { eagle_eye: false } => 0xf120,
            Self::Ranged { eagle_eye: true } => 0xf121,
            Self::Samurai { strike: 1 } => 0xf131,
            Self::Samurai { strike: 2 } => 0xf132,
            Self::Samurai { strike: 3 } => 0xf133,
            Self::Samurai { .. } => 0,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueuedNativeHit {
    pub enemy: u32,
    pub recipient: Recipient,
    pub action: u16,
    pub attack: AttackKind,
    pub flavor: DamageFlavor,
    pub role: PacketRole,
    pub amount: u16,
    pub area: bool,
}
pub fn technique_action(technique: crate::maat::Technique) -> u16 {
    0xf110 + technique as u16
}
pub fn is_aim_tag(tag: u16) -> bool {
    (0xf200..=0xf2ff).contains(&tag)
}
pub fn uses_extended_receipts(field: Field) -> bool {
    field.cast_bindings().any(|row| {
        is_aim_tag(row.spell) || row.caster == crate::nation_mission::finale::SEA_MONKS[1]
    })
}
pub fn validate_saved_grammar(field: Field, version: u32) -> Result<(), String> {
    validate_definition()?;
    if version < FIRST_VERSION && uses_extended_receipts(field) {
        return Err("Native aim/Fountain recipient receipts require save141 grammar".into());
    }
    for row in field.cast_bindings() {
        if is_aim_tag(row.spell) {
            let aim = Aim::decode(row.spell)?;
            let job = match aim {
                Aim::Ranged { .. } => crate::jobs::Job::Ranger,
                Aim::Samurai { .. } => crate::jobs::Job::Samurai,
            };
            if row.caster != crate::limit_break::stars::maat_actor(job) {
                return Err("Native aim tag belongs to another caster".into());
            }
        } else if row.caster == crate::nation_mission::finale::SEA_MONKS[1]
            && !matches!(row.spell, FOUNTAIN_SILENCEGA | FOUNTAIN_PARALYGA)
        {
            return Err("Honor recipient receipt lacks its actual native spell".into());
        }
    }
    Ok(())
}
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.lines().eq([
        "NATIVE_RECIPIENT_PACKETS 1",
        "policy additive-recipient-grammar save141 journal125 same-payload-extent no-new-policy-grant preserve-PET-PCR-MAAT-Fountain-identities",
        "aim 0xf201 ranger-normal 0xf120",
        "aim 0xf202 ranger-eagle-eye 0xf121",
        "aim 0xf211 samurai1 0xf131",
        "aim 0xf212 samurai2 0xf132",
        "aim 0xf213 samurai3 0xf133",
        "grammar reserved-aim-namespace0xf200-0xf2ff exact-Maat-Ranger-or-Samurai-caster exact-actual-paid-clock Player-or-own-exact-generation-PET no-legacy-retarget",
        "fountain Honor0x010d0002 Silencega359 Paralyga356 actual-paid-primary-PCR Player-Companion-ownPET native-target-byte0-6 unchanged-costs240tick-cast range20 radius10 duration7200-10800",
        "secret cone0xf140 Special Unknown area radius8 height3 half-angle45 raw250 real-pose-LOS no-hate-gate",
        "secret eagle0xf141 Ranged Unknown single raw800 range25 original-impact-time-hate-selection no-new-lock-record",
        "technique 0xf111 WAR-heavy 0xf112 MNK-flurry 0xf113 THF-piercing Special existing-multiplier-once Unknown",
        "player-eagle 0xf150 Ranged original-special-channel500percent spent-ammo-recast no-TP-return",
        "pet-fixed-physical actual-modified-PET-defense original-loadout-physical-damage function then-existing-typed-mitigation-once no-weapon-form-guess",
        "target living-placed-active-friendly same-scene-population exact-PET-generation snapshot-then-revalidate no-hostilePET no-last-known-center no-Hero-fallback",
        "history source-event-before-consume captured-recipient-and-action-tag ordinary-action1-Melee preserved legitimate-zero-target-Hero preserved",
    ]) {
        return Err("Unknown native recipient packet policy".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_recipient_aim_tags_and_actions_preserve_semantic_classes() {
        validate_definition().unwrap();
        for (tag, action) in [
            (0xf201, 0xf120),
            (0xf202, 0xf121),
            (0xf211, 0xf131),
            (0xf212, 0xf132),
            (0xf213, 0xf133),
        ] {
            let aim = Aim::decode(tag).unwrap();
            assert_eq!(aim.tag(), tag);
            assert_eq!(aim.action(), action);
        }
        for tag in [0, 1, 356, 359, 0xf203, 0xf210, 0xf214, 0xffff] {
            assert!(Aim::decode(tag).is_err());
        }
        assert_eq!(Aim::Samurai { strike: 0 }.tag(), 0);
        assert_eq!(technique_action(crate::maat::Technique::MonkFlurry), 0xf112);
    }
    #[test]
    fn native_recipient_grammar_is_conditional_strict_and_old_field_exact() {
        let mut field = Field::default();
        let old = field.encode();
        assert!(!uses_extended_receipts(field));
        validate_saved_grammar(field, 140).unwrap();
        field
            .bind_cast(
                crate::limit_break::stars::maat_actor(crate::jobs::Job::Ranger),
                TAG_RANGED_EAGLE_EYE,
                0,
                Recipient::Player,
            )
            .unwrap();
        assert!(uses_extended_receipts(field));
        assert!(validate_saved_grammar(field, 140).is_err());
        validate_saved_grammar(field, 141).unwrap();
        field.clear_cast(crate::limit_break::stars::maat_actor(
            crate::jobs::Job::Ranger,
        ));
        assert_eq!(field.encode(), old);
        field
            .bind_cast(
                crate::nation_mission::finale::SEA_MONKS[1],
                FOUNTAIN_SILENCEGA,
                17,
                Recipient::Player,
            )
            .unwrap();
        assert!(uses_extended_receipts(field));
        validate_saved_grammar(field, 141).unwrap();
        assert!(validate_saved_grammar(field, 140).is_err());
        field.clear_cast(crate::nation_mission::finale::SEA_MONKS[1]);
        field.bind_cast(77, 0xf205, 0, Recipient::Player).unwrap();
        assert!(uses_extended_receipts(field));
        assert!(validate_saved_grammar(field, 141).is_err());
    }
}
