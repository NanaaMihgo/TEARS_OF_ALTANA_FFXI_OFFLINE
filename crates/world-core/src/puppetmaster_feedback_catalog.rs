//! PFD-only reference properties and explicit authored combat selections.
//! Static Windower metadata is a current reference, not pre2010 formula proof.
use crate::{
    puppetmaster_feedback::{Properties, WsToken},
    skillchains::Chain,
    weapon_skills::Id,
};

pub const SOURCE: &str = include_str!("../content/campaign/puppetmaster_feedback.txt");
pub const BONE_CRUSHER: u16 = 468;
pub const CLOSE_WINDOW: u16 = 600;
pub const MIN_CLOSE_AGE: u16 = 180;
pub const BURST_WINDOW: u16 = 180;
pub const DECISION_CLOCK: u16 = 120;
pub const OBSERVATION_CAP: u16 = 3600;
pub const MASTER_RESOURCE: &str = "https://raw.githubusercontent.com/Windower/Resources/41511d02af285acb76aa3ce74e2fae21d1cbb4e0/resources_data/weapon_skills.lua";
pub const MASTER_SHA256: &str = "832362968936678b01a1f32e0d59c12ec4a9568230b88c7bcea67dddd6c40f8d";
pub const PET_RESOURCE: &str = "https://raw.githubusercontent.com/Windower/Resources/5f22f380618a15b9895d3151f8be62539a2a20ed/resources_data/monster_abilities.lua";
pub const PET_SHA256: &str = "7a71a08be6f5e78a2ebf98cec5ea049e1917d8583c6e77b202eebdcb26b99d95";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ws {
    pub action: u16,
    pub native: u16,
    pub name: &'static str,
    /// Frame bits: Harlequin1, Valoredge2, Sharpshot4, Stormwaker8.
    pub frames: u8,
    pub skill: u16,
    /// Authored maneuver preference, using frozen PUP elemental indices.
    pub element: u8,
    pub properties: Properties,
    pub hits: u8,
    pub magical: bool,
    pub windup: u16,
    pub recovery: u16,
}
const fn pair(a: Chain, b: Chain) -> Properties {
    Properties([Some(a), Some(b), None])
}
macro_rules! row {
    ($action:expr,$native:expr,$name:expr,$frames:expr,$skill:expr,$element:expr,$properties:expr,$hits:expr,$magic:expr) => {
        Ws {
            action: $action,
            native: $native,
            name: $name,
            frames: $frames,
            skill: $skill,
            element: $element,
            properties: $properties,
            hits: $hits,
            magical: $magic,
            windup: 60,
            recovery: 240,
        }
    };
}
pub const WEAPON_SKILLS: [Ws; 10] = [
    row!(
        402,
        1943,
        "Slapstick",
        9,
        0,
        4,
        pair(Chain::Reverberation, Chain::Impaction),
        3,
        false
    ),
    row!(
        403,
        2067,
        "Knockout",
        9,
        145,
        2,
        pair(Chain::Scission, Chain::Detonation),
        1,
        false
    ),
    row!(
        404,
        2301,
        "Magic Mortar",
        9,
        225,
        6,
        pair(Chain::Fusion, Chain::Liquefaction),
        1,
        true
    ),
    row!(
        405,
        1940,
        "Chimera Ripper",
        2,
        0,
        0,
        pair(Chain::Induration, Chain::Detonation),
        1,
        false
    ),
    row!(
        406,
        1941,
        "String Clipper",
        2,
        0,
        4,
        pair(Chain::Scission, Chain::Impaction),
        1,
        false
    ),
    row!(
        407,
        2065,
        "Cannibal Blade",
        2,
        150,
        7,
        pair(Chain::Compression, Chain::Reverberation),
        1,
        false
    ),
    row!(
        408,
        1942,
        "Arcuballista",
        4,
        0,
        0,
        pair(Chain::Liquefaction, Chain::Transfixion),
        1,
        false
    ),
    row!(
        409,
        2066,
        "Daze",
        4,
        150,
        4,
        pair(Chain::Impaction, Chain::Transfixion),
        3,
        false
    ),
    row!(
        410,
        2300,
        "Armor Piercer",
        4,
        245,
        7,
        Properties::one(Chain::Gravitation),
        1,
        false
    ),
    row!(
        BONE_CRUSHER,
        2299,
        "Bone Crusher",
        2,
        245,
        6,
        Properties::one(Chain::Fragmentation),
        3,
        false
    ),
];
pub fn ws(action: u16) -> Option<&'static Ws> {
    WEAPON_SKILLS.iter().find(|row| row.action == action)
}
/// The complete enabled master census, including explicitly empty authored rows.
pub fn master_ids() -> impl Iterator<Item = Id> {
    Id::ALL.into_iter().chain(
        (42000..42020)
            .chain(42030..42036)
            .chain(42040..42044)
            .chain(42050..42077)
            .map(|n| Id::from_id(n).expect("PFD explicit authored master row")),
    )
}
pub fn known_master(id: Id) -> bool {
    if crate::puppetmaster_auxiliary::requires_policy(id) {
        return true;
    }
    if crate::puppetmaster_toolkit_master::native_row(id).is_some() {
        return true;
    }
    census_master(id) || retail_master(id)
}
/// The frozen 65-row master census (the PFD identity binds exactly these).
fn census_master(id: Id) -> bool {
    matches!(id.id(), 5|23|48|64|80|96|112|166|42000..=42019|42030..=42035|42040..=42043|42050..=42076)
}
/// re784: a retail row outside the frozen census takes its own LandSandBoat
/// skillchain properties; the census and its identity are unchanged.
fn retail_master(id: Id) -> bool {
    !census_master(id) && crate::retail_weapon_skills::row(id).is_some()
}
pub fn master_properties(id: Id) -> Properties {
    if let Some(row) = crate::puppetmaster_auxiliary::row(id) {
        return row.properties;
    }
    if let Some(row) = crate::puppetmaster_toolkit_master::native_row(id) {
        return row.properties;
    }
    if retail_master(id) {
        let chains = &crate::retail_weapon_skills::row(id)
            .expect("retail row")
            .chains;
        let mut p = [None; 3];
        for (slot, chain) in p.iter_mut().zip(chains) {
            *slot = Some(*chain);
        }
        return Properties::new(p);
    }
    match id.id() {
        5 | 80 | 42040 | 42043 => Properties::one(Chain::Impaction),
        23 => pair(Chain::Scission, Chain::Detonation),
        48 | 96 | 42041 | 42042 => Properties::one(Chain::Scission),
        64 | 166 => pair(Chain::Detonation, Chain::Impaction),
        112 => Properties::one(Chain::Transfixion),
        // Explicitly empty authored rows; these are not native WS aliases.
        42000..=42019 | 42030..=42035 | 42050..=42076 => Properties::default(),
        _ => panic!("Uncatalogued master weapon skill"),
    }
}
pub fn properties(token: WsToken) -> Result<Properties, String> {
    match token {
        WsToken::Master(id) if known_master(id) => Ok(master_properties(id)),
        WsToken::Automaton(action) => ws(action)
            .map(|r| r.properties)
            .ok_or_else(|| "Unknown PFD automaton WS".into()),
        WsToken::Chain(chain) => Ok(Properties::one(chain)),
        _ => Err("Unknown PFD master WS".into()),
    }
}
/// Pure canonical property relation, independent of actor identity and clocks.
pub fn transition(a: Chain, b: Chain) -> Option<Chain> {
    use Chain::*;
    Some(match (a, b) {
        (Transfixion, Compression) | (Induration, Compression) => Compression,
        (Transfixion, Scission) => Distortion,
        (Transfixion, Reverberation) | (Scission, Reverberation) => Reverberation,
        (Liquefaction, Scission) | (Detonation, Scission) => Scission,
        (Liquefaction, Impaction) | (Distortion, Fusion) => Fusion,
        (Impaction, Liquefaction) | (Scission, Liquefaction) => Liquefaction,
        (Impaction, Detonation) | (Compression, Detonation) | (Scission, Detonation) => Detonation,
        (Detonation, Compression) | (Fusion, Gravitation) => Gravitation,
        (Compression, Transfixion) => Transfixion,
        (Reverberation, Impaction) | (Induration, Impaction) => Impaction,
        (Reverberation, Induration) => Induration,
        (Induration, Reverberation) | (Gravitation, Fragmentation) => Fragmentation,
        (Fusion, Fragmentation) | (Fragmentation, Fusion) => Light,
        (Fragmentation, Distortion) => Distortion,
        (Distortion, Gravitation) | (Gravitation, Distortion) => Darkness,
        _ => return None,
    })
}
pub fn predict(previous: Properties, next: Properties) -> Option<Chain> {
    previous
        .iter()
        .find_map(|a| next.iter().find_map(|b| transition(a, b)))
}
/// Element bits use PUP indices Fire0, Ice1, Wind2, Earth3, Thunder4, Water5,
/// Light6, Dark7, rather than the unrelated legacy skillchain Element ordinal.
pub fn elements(chain: Chain) -> u8 {
    use Chain::*;
    match chain {
        Transfixion => 64,
        Scission => 8,
        Liquefaction => 1,
        Impaction => 16,
        Detonation => 4,
        Compression => 128,
        Reverberation => 32,
        Induration => 2,
        Distortion => 34,
        Fusion => 65,
        Fragmentation => 20,
        Gravitation => 136,
        Light => 85,
        Darkness => 170,
    }
}
pub fn burst_percent(chain: Chain) -> u16 {
    match chain {
        Chain::Light | Chain::Darkness => 170,
        Chain::Distortion | Chain::Fusion | Chain::Fragmentation | Chain::Gravitation => 150,
        _ => 130,
    }
}
pub fn chain_percent(chain: Chain) -> u16 {
    match chain {
        Chain::Light | Chain::Darkness => 100,
        Chain::Distortion | Chain::Fusion | Chain::Fragmentation | Chain::Gravitation => 75,
        _ => 50,
    }
}
pub fn identity() -> u64 {
    let mut b = SOURCE.as_bytes().to_vec();
    for w in WEAPON_SKILLS {
        b.extend(w.action.to_le_bytes());
        b.extend(w.native.to_le_bytes());
        b.extend(w.skill.to_le_bytes());
        b.extend([w.frames, w.element, w.hits, u8::from(w.magical)]);
        b.extend(w.properties.0.map(|p| p.map_or(0, |c| c as u8)));
        b.extend(w.windup.to_le_bytes());
        b.extend(w.recovery.to_le_bytes());
        b.extend(w.name.as_bytes());
        b.push(0);
    }
    for id in master_ids() {
        b.extend(id.id().to_le_bytes());
        b.extend(master_properties(id).0.map(|p| p.map_or(0, |c| c as u8)));
    }
    for a in Chain::EVERY {
        b.push(elements(a));
        b.extend(burst_percent(a).to_le_bytes());
        b.extend(chain_percent(a).to_le_bytes());
        for c in Chain::EVERY {
            b.push(transition(a, c).map_or(0, |v| v as u8));
        }
    }
    crate::area::fingerprint(&b)
}
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.starts_with("FFXI_PUPPETMASTER_FEEDBACK 1\n")
        || !SOURCE.contains(MASTER_RESOURCE)
        || !SOURCE.contains(MASTER_SHA256)
        || !SOURCE.contains(PET_RESOURCE)
        || !SOURCE.contains(PET_SHA256)
        || !SOURCE.contains("current-reference-not-pre2010-property-proof")
    {
        return Err("Invalid PFD policy provenance".into());
    }
    let mut count = 0;
    for n in 0..=u16::MAX {
        if let Ok(id) = Id::from_id(n) {
            // Independent policies validate their added rows; old census stays65.
            if crate::puppetmaster_toolkit_master::native_row(id).is_some()
                || crate::puppetmaster_auxiliary::requires_policy(id)
                || retail_master(id)
            {
                continue;
            }
            if !known_master(id) {
                return Err("PFD master catalog coverage gap".into());
            }
            master_properties(id).validate()?;
            count += 1;
        }
    }
    if count != 65
        || Chain::EVERY
            .into_iter()
            .flat_map(|a| Chain::EVERY.into_iter().map(move |b| (a, b)))
            .filter(|(a, b)| transition(*a, *b).is_some())
            .count()
            != 27
    {
        return Err("PFD property coverage differs from policy".into());
    }
    for (i, w) in WEAPON_SKILLS.iter().enumerate() {
        w.properties.validate()?;
        if w.frames == 0
            || w.frames > 15
            || w.element > 7
            || w.hits == 0
            || w.windup != 60
            || w.recovery != 240
            || WEAPON_SKILLS[..i]
                .iter()
                .any(|p| p.action == w.action || p.native == w.native)
        {
            return Err("Invalid PFD WS catalog".into());
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn puppetmaster_feedback_catalog_canonical_properties_and_known_empty() {
        validate_definition().unwrap();
        assert_eq!(
            properties(WsToken::Automaton(468)).unwrap(),
            Properties::one(Chain::Fragmentation)
        );
        assert!(properties(WsToken::Automaton(1)).is_err());
        assert!(properties(WsToken::Master(Id::SecondHandToHand))
            .unwrap()
            .is_empty());
        assert!(Id::from_id(42020).is_err());
        assert_eq!(elements(Chain::Compression), 128);
        assert_eq!(elements(Chain::Darkness).count_ones(), 4);
        assert_eq!(
            transition(Chain::Transfixion, Chain::Scission),
            Some(Chain::Distortion)
        );
        assert_eq!(transition(Chain::Scission, Chain::Transfixion), None);
        assert_eq!(
            transition(Chain::Detonation, Chain::Scission),
            Some(Chain::Scission)
        );
        assert_eq!(
            predict(
                pair(Chain::Reverberation, Chain::Impaction),
                pair(Chain::Induration, Chain::Detonation)
            ),
            Some(Chain::Induration)
        );
        assert!(transition(Chain::Light, Chain::Light).is_none());
    }
}
