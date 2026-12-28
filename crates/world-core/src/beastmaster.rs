//! Authored pre-June2010 Beastmaster. Authority owns actual supplies, geometry,
//! paid random draws and impacts. These records never grant a pet or resources.
use crate::post75_traits::{self, id};
use crate::{
    enemies::Reference,
    jobs::{Career, Job},
    pets::{self, Kind, Owner, Recipient, Status, Target},
};
pub const SOURCE: &str = include_str!("../content/campaign/beastmaster.txt");
pub const PET_SOURCE: &str = include_str!("../content/campaign/beastmaster-pets.txt");
pub const RECORD_SIZE: usize = 256;
pub const SPECIAL_RECAST: u32 = 7200 * 60;
pub const CHARGE_TICKS: u32 = 60 * 60;
pub const REGEN_PULSE: u16 = 180;
pub const CHARM_FAMILIAR_DURATION: u32 = 1800 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ability {
    Familiar = 1,
    Charm,
    Gauge,
    Reward,
    CallBeast,
    Sic,
    Tame,
    Snarl,
    FeralHowl,
    KillerInstinct,
}
impl Ability {
    pub const EVERY: [Self; 10] = [
        Self::Familiar,
        Self::Charm,
        Self::Gauge,
        Self::Reward,
        Self::CallBeast,
        Self::Sic,
        Self::Tame,
        Self::Snarl,
        Self::FeralHowl,
        Self::KillerInstinct,
    ];
    pub const ALL: [Self; 10] = Self::EVERY;
    pub fn decode(n: u8) -> Result<Self, String> {
        Self::EVERY
            .into_iter()
            .find(|a| *a as u8 == n)
            .ok_or("Unknown Beastmaster ability".into())
    }
    fn index(self) -> usize {
        self as usize - 1
    }
    pub fn definition(self) -> &'static Definition {
        &DEFINITIONS[self.index()]
    }
    pub fn label(self) -> &'static str {
        self.definition().label
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Definition {
    pub ability: Ability,
    pub label: &'static str,
    pub level: u8,
    pub duration: u32,
    pub recast: u32,
}
const fn def(
    ability: Ability,
    label: &'static str,
    level: u8,
    duration: u32,
    recast: u32,
) -> Definition {
    Definition {
        ability,
        label,
        level,
        duration: duration * 60,
        recast: recast * 60,
    }
}
pub const DEFINITIONS: [Definition; 10] = [
    def(Ability::Familiar, "Familiar", 1, 1800, 7200),
    def(Ability::Charm, "Charm", 1, 0, 15),
    def(Ability::Gauge, "Gauge", 10, 0, 30),
    def(Ability::Reward, "Reward", 12, 180, 90),
    def(Ability::CallBeast, "Call Beast", 23, 0, 300),
    def(Ability::Sic, "Sic", 25, 0, 120),
    def(Ability::Tame, "Tame", 30, 30, 600),
    def(Ability::Snarl, "Snarl", 45, 0, 30),
    def(Ability::FeralHowl, "Feral Howl", 75, 5, 900),
    def(Ability::KillerInstinct, "Killer Instinct", 75, 60, 900),
];
const POLICIES:[&str;10]=[
 "policy paid-start host60 pause-freeze no-offline-ticks death-job-change-clear-effects retain-paid-clocks",
 "policy Familiar-main-only shared7200seconds fixed-pet-HP110percent no-currentHP-grant charm-lifetime-max-current-or108000ticks area-clears-effect",
 "policy Charm-reviewed-native-reference actual-source-HP source-exclusive no-reward saved-roll chance-authored80-plus10levelgap-plus-CHRdifference-over4 clamp5-95",
 "policy CallBeast-main23 equipped-jug-one-paid unit no-existing-pet source-bound-cap-plus2Affinity-per-rank max75-and-owner no-free-respawn",
 "policy Ready-Nov2009 called-only three-initial-charges max3 one-per60seconds-present requires1000TP all-current-TP-paid snapshot-generation-target-scene no-refund",
 "policy Sic-charmed-only native-family-saved-choice requires1000TP all-current-TP-paid no-refund",
 "policy Fight1-recast10 Heel10-Stay15-Leave35-share-recast5 forced-lifecycle-release-independent",
 "policy Reward-current-main-level-equipped-food-once actual-heal-cleanse finite180second-regen pulse180 Stay-idle3percent Follow-idle1percent authored",
 "policy traits-authored killer5percent-plus-G1 ResistSlow15-35-55-75 tier20percent scan1-20-40-60 ranges50-75-100-125",
 "policy move-effects-generation-owned independent-Rage-attack125-defense50 ScissorGuard-defense150 BubbleCurtain-magic-incoming80 MetallicBody-pool100 finite60seconds area-clears no-free-HP",
];
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
pub fn validate_definition() -> Result<(), String> {
    let mut lines = SOURCE
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'));
    if lines.next() != Some("FFXI_BEASTMASTER 1")
        || lines.next() != Some("record BST1 revision1 fixed256 independent-PET1 no-free-pets")
    {
        return Err("Unknown Beastmaster policy".into());
    }
    for d in DEFINITIONS {
        let row = format!(
            "ability {} {} {} {} {}",
            d.ability as u8,
            d.label.replace(' ', "_"),
            d.level,
            d.duration / 60,
            d.recast / 60
        );
        if lines.next() != Some(row.as_str()) {
            return Err("Beastmaster ability differs from authored source".into());
        }
    }
    if !lines.eq(POLICIES) {
        return Err("Unknown Beastmaster policy rows".into());
    }
    validate_pet_catalog()
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Merits {
    pub killer_effects: u8,
    pub reward_recast: u8,
    pub call_beast_recast: u8,
    pub sic_recast: u8,
    pub tame_recast: u8,
    pub feral_howl: u8,
    pub killer_instinct: u8,
    pub beast_affinity: u8,
    pub beast_healer: u8,
}
impl Merits {
    pub fn group1(self) -> [u8; 5] {
        [
            self.killer_effects,
            self.reward_recast,
            self.call_beast_recast,
            self.sic_recast,
            self.tame_recast,
        ]
    }
    pub fn group2(self) -> [u8; 4] {
        [
            self.feral_howl,
            self.killer_instinct,
            self.beast_affinity,
            self.beast_healer,
        ]
    }
    pub fn validate(self) -> Result<(), String> {
        if self
            .group1()
            .into_iter()
            .chain(self.group2())
            .any(|n| n > 5)
            || self.group1().into_iter().sum::<u8>() > 10
            || self.group2().into_iter().sum::<u8>() > 10
        {
            Err("Invalid independent Beastmaster merit groups".into())
        } else {
            Ok(())
        }
    }
}
pub fn native_level(c: Career) -> u8 {
    let main = if c.main() == Some(Job::Beastmaster) {
        crate::melee_skills::career_level(c)
    } else {
        0
    };
    let sub = crate::job_content::rules_for(c)
        .ok()
        .and_then(|r| c.support_level_for_selected(r).ok())
        .flatten()
        .filter(|(j, _)| *j == Job::Beastmaster)
        .map_or(0, |(_, n)| n);
    main.max(sub)
}
pub fn charm_level(c: Career) -> u8 {
    if native_level(c) == 0 {
        return 0;
    }
    let main = crate::melee_skills::career_level(c);
    let learned = crate::job_content::rules_for(c)
        .ok()
        .and_then(|r| c.progress(Job::Beastmaster, r).ok())
        .map_or(0, |p| p.level);
    main.min(learned)
}
pub fn eligible(c: Career, a: Ability, m: Merits) -> bool {
    if m.validate().is_err() {
        return false;
    }
    let main = matches!(
        a,
        Ability::Familiar | Ability::CallBeast | Ability::FeralHowl | Ability::KillerInstinct
    );
    (!main || c.main() == Some(Job::Beastmaster))
        && native_level(c) >= a.definition().level
        && match a {
            Ability::FeralHowl => m.feral_howl > 0,
            Ability::KillerInstinct => m.killer_instinct > 0,
            _ => true,
        }
}
fn earned_merits(c: Career, m: Merits) -> Merits {
    if c.main() == Some(Job::Beastmaster) && native_level(c) >= 75 && m.validate().is_ok() {
        m
    } else {
        Merits::default()
    }
}
pub fn recast_ticks(c: Career, a: Ability, m: Merits) -> u32 {
    let m = earned_merits(c, m);
    a.definition().recast.saturating_sub(match a {
        Ability::Reward => u32::from(m.reward_recast) * 180,
        Ability::CallBeast => u32::from(m.call_beast_recast) * 600,
        Ability::Sic => u32::from(m.sic_recast) * 120,
        Ability::Tame => u32::from(m.tame_recast) * 1200,
        Ability::FeralHowl => u32::from(m.feral_howl.saturating_sub(1)) * 9000,
        Ability::KillerInstinct => u32::from(m.killer_instinct.saturating_sub(1)) * 9000,
        _ => 0,
    })
}
pub fn charge_ticks(c: Career, m: Merits) -> u32 {
    CHARGE_TICKS - u32::from(earned_merits(c, m).sic_recast) * 120
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Family {
    #[default]
    None = 0,
    Beast = 1,
    Plantoid,
    Aquan,
    Vermin,
    Lizard,
    Bird,
    Amorph,
}
impl Family {
    pub fn decode(n: u8) -> Result<Self, String> {
        match n {
            0 => Ok(Self::None),
            1 => Ok(Self::Beast),
            2 => Ok(Self::Plantoid),
            3 => Ok(Self::Aquan),
            4 => Ok(Self::Vermin),
            5 => Ok(Self::Lizard),
            6 => Ok(Self::Bird),
            7 => Ok(Self::Amorph),
            _ => Err("Unknown Beastmaster family".into()),
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Beast => "beast",
            Self::Plantoid => "plantoid",
            Self::Aquan => "aquan",
            Self::Vermin => "vermin",
            Self::Lizard => "lizard",
            Self::Bird => "bird",
            Self::Amorph => "amorph",
        }
    }
    pub fn prey(self) -> Self {
        match self {
            Self::Beast => Self::Lizard,
            Self::Lizard => Self::Vermin,
            Self::Vermin => Self::Plantoid,
            Self::Plantoid => Self::Beast,
            Self::Bird => Self::Aquan,
            Self::Aquan => Self::Amorph,
            Self::Amorph => Self::Bird,
            Self::None => Self::None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum JugId {
    CarrotBroth = 1,
    FamousCarrotBroth,
    HerbalBroth,
    SingingHerbalBroth,
    FishBroth,
    FishOilBroth,
    BugBroth,
    QuadavBugBroth,
    CarrionBroth,
    ColdCarrionBroth,
    Humus,
    RichHumus,
    MeatBroth,
    WarmMeatBroth,
    TreeSap,
    ScarletSap,
    SeedbedSoil,
    AlchemistWater,
    SunWater,
    GrasshopperBroth,
    NoisyGrasshopperBroth,
    MoleBroth,
    LivelyMoleBroth,
    BloodBroth,
    ClearBloodBroth,
    AnticaBroth,
    FragrantAnticaBroth,
    WormyBroth,
    AuroralBroth,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Jug {
    pub id: JugId,
    pub item: u32,
    pub label: &'static str,
    pub pet_label: &'static str,
    pub profile: u16,
    pub level: u8,
    pub cap: u8,
    pub lifetime: u32,
    pub family: Family,
}
pub const JUGS: [Jug; 29] = [
    Jug {
        id: JugId::CarrotBroth,
        item: 17860,
        label: "Carrot Broth",
        pet_label: "Hare Familiar",
        profile: 6,
        level: 23,
        cap: 35,
        lifetime: 5400 * 60,
        family: Family::Beast,
    },
    Jug {
        id: JugId::FamousCarrotBroth,
        item: 17861,
        label: "Famous Carrot Broth",
        pet_label: "Keeneared Steffi",
        profile: 7,
        level: 43,
        cap: 75,
        lifetime: 5400 * 60,
        family: Family::Beast,
    },
    Jug {
        id: JugId::HerbalBroth,
        item: 17864,
        label: "Herbal Broth",
        pet_label: "Sheep Familiar",
        profile: 8,
        level: 23,
        cap: 35,
        lifetime: 3600 * 60,
        family: Family::Beast,
    },
    Jug {
        id: JugId::SingingHerbalBroth,
        item: 17865,
        label: "Singing Herbal Broth",
        pet_label: "Lullaby Melodia",
        profile: 9,
        level: 43,
        cap: 75,
        lifetime: 3600 * 60,
        family: Family::Beast,
    },
    Jug {
        id: JugId::FishBroth,
        item: 17876,
        label: "Fish Broth",
        pet_label: "Crab Familiar",
        profile: 10,
        level: 23,
        cap: 55,
        lifetime: 1800 * 60,
        family: Family::Aquan,
    },
    Jug {
        id: JugId::FishOilBroth,
        item: 17877,
        label: "Fish Oil Broth",
        pet_label: "Courier Carrie",
        profile: 11,
        level: 23,
        cap: 75,
        lifetime: 1800 * 60,
        family: Family::Aquan,
    },
    Jug {
        id: JugId::BugBroth,
        item: 17862,
        label: "Bug Broth",
        pet_label: "Mayfly Familiar",
        profile: 62,
        level: 33,
        cap: 45,
        lifetime: 3600 * 60,
        family: Family::Vermin,
    },
    Jug {
        id: JugId::QuadavBugBroth,
        item: 17863,
        label: "Quadav Bug Broth",
        pet_label: "Shellbuster Orob",
        profile: 63,
        level: 53,
        cap: 65,
        lifetime: 3600 * 60,
        family: Family::Vermin,
    },
    Jug {
        id: JugId::CarrionBroth,
        item: 17866,
        label: "Carrion Broth",
        pet_label: "Lizard Familiar",
        profile: 64,
        level: 33,
        cap: 45,
        lifetime: 3600 * 60,
        family: Family::Lizard,
    },
    Jug {
        id: JugId::ColdCarrionBroth,
        item: 17867,
        label: "Cold Carrion Broth",
        pet_label: "Coldblood Como",
        profile: 65,
        level: 53,
        cap: 65,
        lifetime: 3600 * 60,
        family: Family::Lizard,
    },
    Jug {
        id: JugId::Humus,
        item: 17868,
        label: "Humus",
        pet_label: "Flowerpot Bill",
        profile: 66,
        level: 28,
        cap: 40,
        lifetime: 3600 * 60,
        family: Family::Plantoid,
    },
    Jug {
        id: JugId::RichHumus,
        item: 17869,
        label: "Rich Humus",
        pet_label: "Flowerpot Ben",
        profile: 67,
        level: 51,
        cap: 63,
        lifetime: 3600 * 60,
        family: Family::Plantoid,
    },
    Jug {
        id: JugId::MeatBroth,
        item: 17870,
        label: "Meat Broth",
        pet_label: "Tiger Familiar",
        profile: 68,
        level: 28,
        cap: 40,
        lifetime: 3600 * 60,
        family: Family::Beast,
    },
    Jug {
        id: JugId::WarmMeatBroth,
        item: 17871,
        label: "Warm Meat Broth",
        pet_label: "Saber Siravarde",
        profile: 69,
        level: 51,
        cap: 63,
        lifetime: 3600 * 60,
        family: Family::Beast,
    },
    Jug {
        id: JugId::TreeSap,
        item: 17872,
        label: "Tree Sap",
        pet_label: "Beetle Familiar",
        profile: 70,
        level: 38,
        cap: 45,
        lifetime: 3600 * 60,
        family: Family::Vermin,
    },
    Jug {
        id: JugId::ScarletSap,
        item: 17873,
        label: "Scarlet Sap",
        pet_label: "Panzer Galahad",
        profile: 71,
        level: 63,
        cap: 75,
        lifetime: 3600 * 60,
        family: Family::Vermin,
    },
    Jug {
        id: JugId::SeedbedSoil,
        item: 17880,
        label: "Seedbed Soil",
        pet_label: "Funguar Familiar",
        profile: 72,
        level: 33,
        cap: 65,
        lifetime: 3600 * 60,
        family: Family::Plantoid,
    },
    Jug {
        id: JugId::AlchemistWater,
        item: 17882,
        label: "Alchemist Water",
        pet_label: "Homunculus",
        profile: 73,
        level: 23,
        cap: 75,
        lifetime: 3600 * 60,
        family: Family::Plantoid,
    },
    Jug {
        id: JugId::SunWater,
        item: 17884,
        label: "Sun Water",
        pet_label: "Amigo Sabotender",
        profile: 74,
        level: 75,
        cap: 75,
        lifetime: 1800 * 60,
        family: Family::Plantoid,
    },
    Jug {
        id: JugId::GrasshopperBroth,
        item: 17885,
        label: "Grasshopper Broth",
        pet_label: "Flytrap Familiar",
        profile: 75,
        level: 28,
        cap: 40,
        lifetime: 3600 * 60,
        family: Family::Plantoid,
    },
    Jug {
        id: JugId::NoisyGrasshopperBroth,
        item: 17886,
        label: "Noisy Grasshopper Broth",
        pet_label: "Voracious Audrey",
        profile: 76,
        level: 53,
        cap: 75,
        lifetime: 3600 * 60,
        family: Family::Plantoid,
    },
    Jug {
        id: JugId::MoleBroth,
        item: 17887,
        label: "Mole Broth",
        pet_label: "Eft Familiar",
        profile: 77,
        level: 33,
        cap: 45,
        lifetime: 3600 * 60,
        family: Family::Lizard,
    },
    Jug {
        id: JugId::LivelyMoleBroth,
        item: 17888,
        label: "Lively Mole Broth",
        pet_label: "Ambusher Allie",
        profile: 78,
        level: 58,
        cap: 75,
        lifetime: 3600 * 60,
        family: Family::Lizard,
    },
    Jug {
        id: JugId::BloodBroth,
        item: 17889,
        label: "Blood Broth",
        pet_label: "Mite Familiar",
        profile: 79,
        level: 43,
        cap: 55,
        lifetime: 3600 * 60,
        family: Family::Vermin,
    },
    Jug {
        id: JugId::ClearBloodBroth,
        item: 17890,
        label: "Clear Blood Broth",
        pet_label: "Lifedrinker Lars",
        profile: 80,
        level: 63,
        cap: 75,
        lifetime: 3600 * 60,
        family: Family::Vermin,
    },
    Jug {
        id: JugId::AnticaBroth,
        item: 17891,
        label: "Antica Broth",
        pet_label: "Antlion Familiar",
        profile: 81,
        level: 38,
        cap: 50,
        lifetime: 3600 * 60,
        family: Family::Vermin,
    },
    Jug {
        id: JugId::FragrantAnticaBroth,
        item: 17892,
        label: "Fragrant Antica Broth",
        pet_label: "Chopsuey Chucky",
        profile: 82,
        level: 63,
        cap: 75,
        lifetime: 3600 * 60,
        family: Family::Vermin,
    },
    Jug {
        id: JugId::WormyBroth,
        item: 17905,
        label: "Wormy Broth",
        pet_label: "Slippery Silas",
        profile: 83,
        level: 23,
        cap: 75,
        lifetime: 1800 * 60,
        family: Family::Amorph,
    },
    Jug {
        id: JugId::AuroralBroth,
        item: 17906,
        label: "Auroral Broth",
        pet_label: "Turbid Toloi",
        profile: 84,
        level: 75,
        cap: 75,
        lifetime: 7200 * 60,
        family: Family::Bird,
    },
];
impl JugId {
    pub const EVERY: [Self; 29] = [
        Self::CarrotBroth,
        Self::FamousCarrotBroth,
        Self::HerbalBroth,
        Self::SingingHerbalBroth,
        Self::FishBroth,
        Self::FishOilBroth,
        Self::BugBroth,
        Self::QuadavBugBroth,
        Self::CarrionBroth,
        Self::ColdCarrionBroth,
        Self::Humus,
        Self::RichHumus,
        Self::MeatBroth,
        Self::WarmMeatBroth,
        Self::TreeSap,
        Self::ScarletSap,
        Self::SeedbedSoil,
        Self::AlchemistWater,
        Self::SunWater,
        Self::GrasshopperBroth,
        Self::NoisyGrasshopperBroth,
        Self::MoleBroth,
        Self::LivelyMoleBroth,
        Self::BloodBroth,
        Self::ClearBloodBroth,
        Self::AnticaBroth,
        Self::FragrantAnticaBroth,
        Self::WormyBroth,
        Self::AuroralBroth,
    ];
    pub fn decode(n: u8) -> Result<Self, String> {
        Self::EVERY
            .into_iter()
            .find(|a| *a as u8 == n)
            .ok_or("Unknown Beastmaster jug".into())
    }
    pub fn definition(self) -> &'static Jug {
        &JUGS[self as usize - 1]
    }
    pub fn native_id(self) -> u32 {
        self.definition().item
    }
    pub fn from_item(n: u32) -> Option<Self> {
        Self::EVERY.into_iter().find(|j| j.native_id() == n)
    }
    pub fn label(self) -> &'static str {
        self.definition().label
    }
    pub fn fingerprint(self) -> u64 {
        crate::area::fingerprint(jug_row(*self.definition()).as_bytes())
    }
    pub fn cap(self, c: Career, m: Merits) -> u8 {
        self.definition()
            .cap
            .saturating_add(earned_merits(c, m).beast_affinity * 2)
            .min(75)
            .min(native_level(c))
    }
    pub fn admission(
        self,
        c: Career,
        m: Merits,
        scene: u64,
        population: u64,
        roll: u8,
    ) -> Result<pets::Admission, String> {
        if c.main() != Some(Job::Beastmaster)
            || native_level(c) < self.definition().level
            || roll >= 100
            || m.validate().is_err()
            || scene == 0
            || population == 0
        {
            return Err("Cannot call this Beastmaster jug".into());
        }
        let level = self.cap(c, m).saturating_sub(roll % 3).max(1);
        let mut a = pets::Admission::called(
            Owner::Player,
            self.definition().profile,
            level,
            scene,
            population,
        )?;
        a.lifetime = self.definition().lifetime;
        Ok(a)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum FoodId {
    Alpha = 1,
    Beta,
    Gamma,
    Delta,
    Epsilon,
    Zeta,
    Roborant,
    Poultice,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Food {
    pub id: FoodId,
    pub item: u32,
    pub label: &'static str,
    pub level: u8,
    pub heal: u16,
    pub mnd: u8,
    pub cleanse: u16,
}
const fn mask(s: Status) -> u16 {
    1 << (s as u8)
}
pub const FOODS: [Food; 8] = [
    Food {
        id: FoodId::Alpha,
        item: 17016,
        label: "Pet Food Alpha",
        level: 12,
        heal: 50,
        mnd: 1,
        cleanse: 0,
    },
    Food {
        id: FoodId::Beta,
        item: 17017,
        label: "Pet Food Beta",
        level: 24,
        heal: 100,
        mnd: 1,
        cleanse: 0,
    },
    Food {
        id: FoodId::Gamma,
        item: 17018,
        label: "Pet Food Gamma",
        level: 36,
        heal: 200,
        mnd: 2,
        cleanse: 0,
    },
    Food {
        id: FoodId::Delta,
        item: 17019,
        label: "Pet Food Delta",
        level: 48,
        heal: 300,
        mnd: 2,
        cleanse: 0,
    },
    Food {
        id: FoodId::Epsilon,
        item: 17020,
        label: "Pet Food Epsilon",
        level: 60,
        heal: 450,
        mnd: 3,
        cleanse: 0,
    },
    Food {
        id: FoodId::Zeta,
        item: 17021,
        label: "Pet Food Zeta",
        level: 72,
        heal: 600,
        mnd: 3,
        cleanse: 0,
    },
    Food {
        id: FoodId::Roborant,
        item: 19251,
        label: "Pet Roborant",
        level: 1,
        heal: 0,
        mnd: 0,
        cleanse: mask(Status::Poison) | mask(Status::Paralyze) | mask(Status::Blind),
    },
    Food {
        id: FoodId::Poultice,
        item: 19252,
        label: "Pet Poultice",
        level: 1,
        heal: 0,
        mnd: 0,
        cleanse: mask(Status::Silence) | mask(Status::Slow) | mask(Status::Virus),
    },
];
impl FoodId {
    pub const EVERY: [Self; 8] = [
        Self::Alpha,
        Self::Beta,
        Self::Gamma,
        Self::Delta,
        Self::Epsilon,
        Self::Zeta,
        Self::Roborant,
        Self::Poultice,
    ];
    pub fn decode(n: u8) -> Result<Self, String> {
        Self::EVERY
            .into_iter()
            .find(|f| *f as u8 == n)
            .ok_or("Unknown Beastmaster pet food".into())
    }
    pub fn definition(self) -> &'static Food {
        &FOODS[self as usize - 1]
    }
    pub fn native_id(self) -> u32 {
        self.definition().item
    }
    pub fn from_item(n: u32) -> Option<Self> {
        Self::EVERY.into_iter().find(|f| f.native_id() == n)
    }
    pub fn label(self) -> &'static str {
        self.definition().label
    }
    pub fn healing(self, mnd: u16) -> u16 {
        self.definition()
            .heal
            .saturating_add(mnd.saturating_mul(u16::from(self.definition().mnd)))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum MoveId {
    FootKick = 100,
    DustCloud,
    WhirlClaws,
    LambChop,
    Rage,
    SheepCharge,
    SheepSong,
    BubbleShower,
    BubbleCurtain,
    BigScissors,
    ScissorGuard,
    MetallicBody,
    Helldive,
    Spore,
    TailBlow,
    CursedSphere,
    JetStream,
    ClawCyclone,
    Venom,
    Fireball,
    Blockhead,
    BrainCrush,
    HeadButt,
    DreamFlower,
    WildOats,
    LeafDagger,
    Roar,
    RazorFang,
    PowerAttack,
    RhinoAttack,
    Frogkick,
    Queasyshroom,
    Numbshroom,
    SilenceGas,
    DarkSpore,
    Needleshot,
    RandomNeedles,
    Soporific,
    Gloeosuccus,
    PalsyPollen,
    NumbingNoise,
    NimbleSnap,
    Cyclotail,
    ToxicSpit,
    DoubleClaw,
    Grapple,
    SpinningTop,
    FilamentedHold,
    Sandblast,
    Sandpit,
    VenomSpray,
    MandibularBite,
    Intimidate,
    RecoilDive,
    WaterWall,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveEffect {
    Damage,
    MagicDamage,
    Blind,
    Attack,
    Stun,
    Sleep,
    Defense,
    Stoneskin,
    Paralyze,
    Poison,
    Silence,
    Slow,
    Bind,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub id: MoveId,
    pub label: &'static str,
    pub charges: u8,
    pub family: Family,
    pub effect: MoveEffect,
    pub friendly: bool,
    pub area: bool,
    pub power: u16,
    pub duration: u32,
    pub windup: u16,
    pub recovery: u16,
}
#[allow(clippy::too_many_arguments)]
const fn movement(
    id: MoveId,
    label: &'static str,
    charges: u8,
    family: Family,
    effect: MoveEffect,
    friendly: bool,
    area: bool,
    power: u16,
    duration: u32,
) -> Move {
    Move {
        id,
        label,
        charges,
        family,
        effect,
        friendly,
        area,
        power,
        duration: duration * 60,
        windup: 30,
        recovery: 120,
    }
}
pub const MOVES: [Move; 55] = [
    movement(
        MoveId::FootKick,
        "Foot Kick",
        1,
        Family::Beast,
        MoveEffect::Damage,
        false,
        false,
        150,
        0,
    ),
    movement(
        MoveId::DustCloud,
        "Dust Cloud",
        1,
        Family::Beast,
        MoveEffect::Blind,
        false,
        false,
        20,
        60,
    ),
    movement(
        MoveId::WhirlClaws,
        "Whirl Claws",
        3,
        Family::Beast,
        MoveEffect::Damage,
        false,
        true,
        200,
        0,
    ),
    movement(
        MoveId::LambChop,
        "Lamb Chop",
        1,
        Family::Beast,
        MoveEffect::Damage,
        false,
        false,
        175,
        0,
    ),
    movement(
        MoveId::Rage,
        "Rage",
        2,
        Family::Beast,
        MoveEffect::Attack,
        true,
        false,
        25,
        60,
    ),
    movement(
        MoveId::SheepCharge,
        "Sheep Charge",
        1,
        Family::Beast,
        MoveEffect::Stun,
        false,
        false,
        150,
        2,
    ),
    movement(
        MoveId::SheepSong,
        "Sheep Song",
        2,
        Family::Beast,
        MoveEffect::Sleep,
        false,
        true,
        0,
        30,
    ),
    movement(
        MoveId::BubbleShower,
        "Bubble Shower",
        1,
        Family::Aquan,
        MoveEffect::MagicDamage,
        false,
        true,
        125,
        0,
    ),
    movement(
        MoveId::BubbleCurtain,
        "Bubble Curtain",
        1,
        Family::Aquan,
        MoveEffect::Defense,
        true,
        false,
        25,
        60,
    ),
    movement(
        MoveId::BigScissors,
        "Big Scissors",
        2,
        Family::Aquan,
        MoveEffect::Damage,
        false,
        false,
        250,
        0,
    ),
    movement(
        MoveId::ScissorGuard,
        "Scissor Guard",
        2,
        Family::Aquan,
        MoveEffect::Defense,
        true,
        false,
        50,
        60,
    ),
    movement(
        MoveId::MetallicBody,
        "Metallic Body",
        3,
        Family::Aquan,
        MoveEffect::Stoneskin,
        true,
        false,
        100,
        60,
    ),
    movement(
        MoveId::Helldive,
        "Helldive",
        1,
        Family::Bird,
        MoveEffect::Damage,
        false,
        false,
        175,
        0,
    ),
    movement(
        MoveId::Spore,
        "Spore",
        1,
        Family::Plantoid,
        MoveEffect::Paralyze,
        false,
        false,
        20,
        30,
    ),
    movement(
        MoveId::TailBlow,
        "Tail Blow",
        1,
        Family::Lizard,
        MoveEffect::Stun,
        false,
        false,
        150,
        2,
    ),
    movement(
        MoveId::CursedSphere,
        "Cursed Sphere",
        1,
        Family::Vermin,
        MoveEffect::MagicDamage,
        false,
        true,
        150,
        0,
    ),
    movement(
        MoveId::JetStream,
        "Jet Stream",
        1,
        Family::Bird,
        MoveEffect::Damage,
        false,
        false,
        225,
        0,
    ),
    movement(
        MoveId::ClawCyclone,
        "Claw Cyclone",
        1,
        Family::Beast,
        MoveEffect::Damage,
        false,
        true,
        200,
        0,
    ),
    movement(
        MoveId::Venom,
        "Venom",
        1,
        Family::Vermin,
        MoveEffect::Poison,
        false,
        true,
        20,
        60,
    ),
    movement(
        MoveId::Fireball,
        "Fireball",
        1,
        Family::Lizard,
        MoveEffect::MagicDamage,
        false,
        true,
        150,
        0,
    ),
    movement(
        MoveId::Blockhead,
        "Blockhead",
        1,
        Family::Lizard,
        MoveEffect::Damage,
        false,
        false,
        175,
        0,
    ),
    movement(
        MoveId::BrainCrush,
        "Brain Crush",
        1,
        Family::Lizard,
        MoveEffect::Silence,
        false,
        false,
        20,
        60,
    ),
    movement(
        MoveId::HeadButt,
        "Head Butt",
        1,
        Family::Plantoid,
        MoveEffect::Damage,
        false,
        false,
        175,
        0,
    ),
    movement(
        MoveId::DreamFlower,
        "Dream Flower",
        2,
        Family::Plantoid,
        MoveEffect::Sleep,
        false,
        true,
        0,
        30,
    ),
    movement(
        MoveId::WildOats,
        "Wild Oats",
        1,
        Family::Plantoid,
        MoveEffect::Damage,
        false,
        false,
        150,
        0,
    ),
    movement(
        MoveId::LeafDagger,
        "Leaf Dagger",
        1,
        Family::Plantoid,
        MoveEffect::Poison,
        false,
        false,
        20,
        60,
    ),
    movement(
        MoveId::Roar,
        "Roar",
        2,
        Family::Beast,
        MoveEffect::Paralyze,
        false,
        true,
        20,
        60,
    ),
    movement(
        MoveId::RazorFang,
        "Razor Fang",
        1,
        Family::Beast,
        MoveEffect::Damage,
        false,
        false,
        200,
        0,
    ),
    movement(
        MoveId::PowerAttack,
        "Power Attack",
        1,
        Family::Vermin,
        MoveEffect::Damage,
        false,
        false,
        175,
        0,
    ),
    movement(
        MoveId::RhinoAttack,
        "Rhino Attack",
        1,
        Family::Vermin,
        MoveEffect::Damage,
        false,
        false,
        200,
        0,
    ),
    movement(
        MoveId::Frogkick,
        "Frogkick",
        1,
        Family::Plantoid,
        MoveEffect::Damage,
        false,
        false,
        150,
        0,
    ),
    movement(
        MoveId::Queasyshroom,
        "Queasyshroom",
        2,
        Family::Plantoid,
        MoveEffect::Poison,
        false,
        false,
        20,
        60,
    ),
    movement(
        MoveId::Numbshroom,
        "Numbshroom",
        2,
        Family::Plantoid,
        MoveEffect::Paralyze,
        false,
        false,
        20,
        60,
    ),
    movement(
        MoveId::SilenceGas,
        "Silence Gas",
        3,
        Family::Plantoid,
        MoveEffect::Silence,
        false,
        true,
        20,
        60,
    ),
    movement(
        MoveId::DarkSpore,
        "Dark Spore",
        3,
        Family::Plantoid,
        MoveEffect::Blind,
        false,
        true,
        20,
        60,
    ),
    movement(
        MoveId::Needleshot,
        "Needleshot",
        1,
        Family::Plantoid,
        MoveEffect::Damage,
        false,
        false,
        175,
        0,
    ),
    movement(
        MoveId::RandomNeedles,
        "??? Needles",
        3,
        Family::Plantoid,
        MoveEffect::MagicDamage,
        false,
        true,
        300,
        0,
    ),
    movement(
        MoveId::Soporific,
        "Soporific",
        1,
        Family::Plantoid,
        MoveEffect::Sleep,
        false,
        true,
        0,
        30,
    ),
    movement(
        MoveId::Gloeosuccus,
        "Gloeosuccus",
        2,
        Family::Plantoid,
        MoveEffect::Slow,
        false,
        true,
        20,
        60,
    ),
    movement(
        MoveId::PalsyPollen,
        "Palsy Pollen",
        1,
        Family::Plantoid,
        MoveEffect::Paralyze,
        false,
        false,
        20,
        60,
    ),
    movement(
        MoveId::NumbingNoise,
        "Numbing Noise",
        1,
        Family::Lizard,
        MoveEffect::Stun,
        false,
        true,
        100,
        2,
    ),
    movement(
        MoveId::NimbleSnap,
        "Nimble Snap",
        1,
        Family::Lizard,
        MoveEffect::Damage,
        false,
        false,
        175,
        0,
    ),
    movement(
        MoveId::Cyclotail,
        "Cyclotail",
        1,
        Family::Lizard,
        MoveEffect::Damage,
        false,
        true,
        175,
        0,
    ),
    movement(
        MoveId::ToxicSpit,
        "Toxic Spit",
        2,
        Family::Lizard,
        MoveEffect::Poison,
        false,
        false,
        20,
        60,
    ),
    movement(
        MoveId::DoubleClaw,
        "Double Claw",
        1,
        Family::Vermin,
        MoveEffect::Damage,
        false,
        false,
        200,
        0,
    ),
    movement(
        MoveId::Grapple,
        "Grapple",
        1,
        Family::Vermin,
        MoveEffect::Damage,
        false,
        true,
        175,
        0,
    ),
    movement(
        MoveId::SpinningTop,
        "Spinning Top",
        1,
        Family::Vermin,
        MoveEffect::Damage,
        false,
        true,
        200,
        0,
    ),
    movement(
        MoveId::FilamentedHold,
        "Filamented Hold",
        2,
        Family::Vermin,
        MoveEffect::Slow,
        false,
        true,
        20,
        60,
    ),
    movement(
        MoveId::Sandblast,
        "Sandblast",
        2,
        Family::Vermin,
        MoveEffect::Blind,
        false,
        true,
        20,
        60,
    ),
    movement(
        MoveId::Sandpit,
        "Sandpit",
        1,
        Family::Vermin,
        MoveEffect::Bind,
        false,
        false,
        20,
        30,
    ),
    movement(
        MoveId::VenomSpray,
        "Venom Spray",
        2,
        Family::Vermin,
        MoveEffect::Poison,
        false,
        true,
        20,
        60,
    ),
    movement(
        MoveId::MandibularBite,
        "Mandibular Bite",
        1,
        Family::Vermin,
        MoveEffect::Damage,
        false,
        false,
        200,
        0,
    ),
    movement(
        MoveId::Intimidate,
        "Intimidate",
        2,
        Family::Bird,
        MoveEffect::Slow,
        false,
        true,
        20,
        60,
    ),
    movement(
        MoveId::RecoilDive,
        "Recoil Dive",
        1,
        Family::Bird,
        MoveEffect::Damage,
        false,
        false,
        175,
        0,
    ),
    movement(
        MoveId::WaterWall,
        "Water Wall",
        3,
        Family::Bird,
        MoveEffect::Defense,
        true,
        false,
        50,
        60,
    ),
];
impl MoveId {
    pub const READY: [Self; 53] = [
        Self::FootKick,
        Self::DustCloud,
        Self::WhirlClaws,
        Self::LambChop,
        Self::Rage,
        Self::SheepCharge,
        Self::SheepSong,
        Self::BubbleShower,
        Self::BubbleCurtain,
        Self::BigScissors,
        Self::ScissorGuard,
        Self::MetallicBody,
        Self::Spore,
        Self::TailBlow,
        Self::CursedSphere,
        Self::ClawCyclone,
        Self::Venom,
        Self::Fireball,
        Self::Blockhead,
        Self::BrainCrush,
        Self::HeadButt,
        Self::DreamFlower,
        Self::WildOats,
        Self::LeafDagger,
        Self::Roar,
        Self::RazorFang,
        Self::PowerAttack,
        Self::RhinoAttack,
        Self::Frogkick,
        Self::Queasyshroom,
        Self::Numbshroom,
        Self::SilenceGas,
        Self::DarkSpore,
        Self::Needleshot,
        Self::RandomNeedles,
        Self::Soporific,
        Self::Gloeosuccus,
        Self::PalsyPollen,
        Self::NumbingNoise,
        Self::NimbleSnap,
        Self::Cyclotail,
        Self::ToxicSpit,
        Self::DoubleClaw,
        Self::Grapple,
        Self::SpinningTop,
        Self::FilamentedHold,
        Self::Sandblast,
        Self::Sandpit,
        Self::VenomSpray,
        Self::MandibularBite,
        Self::Intimidate,
        Self::RecoilDive,
        Self::WaterWall,
    ];
    pub const EVERY: [Self; 55] = [
        Self::FootKick,
        Self::DustCloud,
        Self::WhirlClaws,
        Self::LambChop,
        Self::Rage,
        Self::SheepCharge,
        Self::SheepSong,
        Self::BubbleShower,
        Self::BubbleCurtain,
        Self::BigScissors,
        Self::ScissorGuard,
        Self::MetallicBody,
        Self::Helldive,
        Self::Spore,
        Self::TailBlow,
        Self::CursedSphere,
        Self::JetStream,
        Self::ClawCyclone,
        Self::Venom,
        Self::Fireball,
        Self::Blockhead,
        Self::BrainCrush,
        Self::HeadButt,
        Self::DreamFlower,
        Self::WildOats,
        Self::LeafDagger,
        Self::Roar,
        Self::RazorFang,
        Self::PowerAttack,
        Self::RhinoAttack,
        Self::Frogkick,
        Self::Queasyshroom,
        Self::Numbshroom,
        Self::SilenceGas,
        Self::DarkSpore,
        Self::Needleshot,
        Self::RandomNeedles,
        Self::Soporific,
        Self::Gloeosuccus,
        Self::PalsyPollen,
        Self::NumbingNoise,
        Self::NimbleSnap,
        Self::Cyclotail,
        Self::ToxicSpit,
        Self::DoubleClaw,
        Self::Grapple,
        Self::SpinningTop,
        Self::FilamentedHold,
        Self::Sandblast,
        Self::Sandpit,
        Self::VenomSpray,
        Self::MandibularBite,
        Self::Intimidate,
        Self::RecoilDive,
        Self::WaterWall,
    ];
    pub fn decode(n: u16) -> Result<Self, String> {
        Self::EVERY
            .into_iter()
            .find(|m| *m as u16 == n)
            .ok_or("Unknown Beastmaster pet move".into())
    }
    pub fn definition(self) -> &'static Move {
        &MOVES[self as usize - 100]
    }
    pub fn label(self) -> &'static str {
        self.definition().label
    }
    pub fn fingerprint(self) -> u64 {
        crate::area::fingerprint(move_row(*self.definition()).as_bytes())
    }
}
/// The pets of the jugs added after the first six: name, HP, HP a level and
/// damage, profile ids from [`JUG_PROFILES`] on. ENGINE-AUTHORED magnitudes on
/// the scale of the first six's, by the pet's job in LandSandBoat
/// (`mob_pools`); the better broth's pet is a step stronger.
const JUG_PETS: [(&str, u16, u16, u16); 23] = [
    ("Mayfly Familiar", 120, 9, 7),
    ("Shellbuster Orob", 130, 10, 8),
    ("Lizard Familiar", 120, 9, 7),
    ("Coldblood Como", 130, 10, 8),
    ("Flowerpot Bill", 130, 9, 7),
    ("Flowerpot Ben", 140, 10, 8),
    ("Tiger Familiar", 120, 9, 7),
    ("Saber Siravarde", 130, 10, 8),
    ("Beetle Familiar", 140, 10, 6),
    ("Panzer Galahad", 150, 11, 7),
    ("Funguar Familiar", 120, 9, 7),
    ("Homunculus", 130, 9, 7),
    ("Amigo Sabotender", 130, 10, 8),
    ("Flytrap Familiar", 110, 8, 6),
    ("Voracious Audrey", 120, 9, 7),
    ("Eft Familiar", 120, 9, 7),
    ("Ambusher Allie", 130, 10, 8),
    ("Mite Familiar", 120, 9, 8),
    ("Lifedrinker Lars", 130, 10, 9),
    ("Antlion Familiar", 120, 9, 8),
    ("Chopsuey Chucky", 130, 10, 9),
    ("Slippery Silas", 100, 8, 5),
    ("Turbid Toloi", 130, 10, 8),
];
pub const JUG_PROFILES: std::ops::RangeInclusive<u16> = 62..=84;
pub fn jug_profile(id: u16) -> Result<pets::Definition, String> {
    let (label, hp, hp_growth, damage) = id
        .checked_sub(*JUG_PROFILES.start())
        .and_then(|i| JUG_PETS.get(usize::from(i)))
        .copied()
        .ok_or("Unknown pet profile; preserve save")?;
    let row = format!("jug-pet {id} {label} {hp} {hp_growth} {damage}");
    Ok(pets::Definition {
        reference: pets::ProfileReference {
            id,
            revision: 1,
            fingerprint: crate::area::fingerprint(row.as_bytes()),
        },
        label,
        kind: Kind::Jug,
        hp,
        hp_growth,
        mp: 0,
        mp_growth: 0,
        damage,
        cycle: 240,
    })
}
pub fn jug_moves(j: JugId) -> &'static [MoveId] {
    match j {
        JugId::CarrotBroth | JugId::FamousCarrotBroth => {
            &[MoveId::FootKick, MoveId::DustCloud, MoveId::WhirlClaws]
        }
        JugId::HerbalBroth | JugId::SingingHerbalBroth => &[
            MoveId::LambChop,
            MoveId::Rage,
            MoveId::SheepCharge,
            MoveId::SheepSong,
        ],
        JugId::FishBroth | JugId::FishOilBroth => &[
            MoveId::BubbleShower,
            MoveId::BubbleCurtain,
            MoveId::BigScissors,
            MoveId::ScissorGuard,
            MoveId::MetallicBody,
        ],
        JugId::BugBroth | JugId::QuadavBugBroth => &[MoveId::CursedSphere, MoveId::Venom],
        JugId::CarrionBroth | JugId::ColdCarrionBroth => &[
            MoveId::TailBlow,
            MoveId::Fireball,
            MoveId::Blockhead,
            MoveId::BrainCrush,
        ],
        JugId::Humus | JugId::RichHumus | JugId::AlchemistWater => &[
            MoveId::HeadButt,
            MoveId::DreamFlower,
            MoveId::WildOats,
            MoveId::LeafDagger,
        ],
        JugId::MeatBroth | JugId::WarmMeatBroth => {
            &[MoveId::Roar, MoveId::RazorFang, MoveId::ClawCyclone]
        }
        JugId::TreeSap | JugId::ScarletSap => &[MoveId::PowerAttack, MoveId::RhinoAttack],
        JugId::SeedbedSoil => &[
            MoveId::Frogkick,
            MoveId::Spore,
            MoveId::Queasyshroom,
            MoveId::Numbshroom,
            MoveId::SilenceGas,
            MoveId::DarkSpore,
        ],
        JugId::SunWater => &[MoveId::Needleshot, MoveId::RandomNeedles],
        JugId::GrasshopperBroth | JugId::NoisyGrasshopperBroth => {
            &[MoveId::Soporific, MoveId::Gloeosuccus, MoveId::PalsyPollen]
        }
        JugId::MoleBroth | JugId::LivelyMoleBroth => &[
            MoveId::NumbingNoise,
            MoveId::NimbleSnap,
            MoveId::Cyclotail,
            MoveId::ToxicSpit,
        ],
        JugId::BloodBroth | JugId::ClearBloodBroth => &[
            MoveId::DoubleClaw,
            MoveId::Grapple,
            MoveId::SpinningTop,
            MoveId::FilamentedHold,
        ],
        JugId::AnticaBroth | JugId::FragrantAnticaBroth => &[
            MoveId::Sandblast,
            MoveId::Sandpit,
            MoveId::VenomSpray,
            MoveId::MandibularBite,
        ],
        JugId::WormyBroth => &[],
        JugId::AuroralBroth => &[MoveId::Intimidate, MoveId::RecoilDive, MoveId::WaterWall],
    }
}
const CHARM_ROWS: [(u32, Family); 36] = [
    (1, Family::Beast),
    (2, Family::Beast),
    (3, Family::Bird),
    (4, Family::Bird),
    (5, Family::Beast),
    (6, Family::Beast),
    (10, Family::Bird),
    (11, Family::Bird),
    (12, Family::Bird),
    (13, Family::Plantoid),
    (14, Family::Plantoid),
    (15, Family::Plantoid),
    (19, Family::Beast),
    (21, Family::Lizard),
    (22, Family::Vermin),
    (25, Family::Bird),
    (26, Family::Bird),
    (30, Family::Aquan),
    (32, Family::Bird),
    (33, Family::Bird),
    (34, Family::Plantoid),
    (35, Family::Plantoid),
    (85, Family::Beast),
    (86, Family::Beast),
    (87, Family::Beast),
    (88, Family::Beast),
    (3008, Family::Lizard),
    (3009, Family::Lizard),
    (3010, Family::Aquan),
    (3011, Family::Aquan),
    (3013, Family::Beast),
    (3014, Family::Beast),
    (3015, Family::Lizard),
    (3016, Family::Aquan),
    (2001, Family::Beast),
    (2002, Family::Beast),
];
pub fn charm_family(r: Reference) -> Option<Family> {
    if !matches!(r.revision, 1 | 2) || crate::enemies::builtin().ok()?.resolve(r).is_err() {
        return None;
    }
    CHARM_ROWS
        .iter()
        .find(|(id, _)| *id == r.id)
        .map(|(_, family)| *family)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharmSource {
    pub actor: u32,
    pub native: Reference,
    pub hp: u16,
    pub scene: u64,
    pub population: u64,
}
impl CharmSource {
    pub fn validate(self) -> Result<(), String> {
        let native = crate::enemies::builtin()?.actor(self.actor)?;
        if self.actor == 0
            || native.reference != self.native
            || charm_family(self.native).is_none()
            || self.hp == 0
            || self.hp > native.hp
            || self.scene == 0
            || self.population == 0
        {
            return Err("Charm source is not a reviewed living native animal".into());
        }
        Ok(())
    }
    pub fn admission(
        self,
        lifetime: u32,
        position: glam::Vec3,
        heading: f32,
    ) -> Result<pets::Admission, String> {
        self.validate()?;
        if lifetime == 0
            || lifetime > pets::MAX_LIFETIME
            || !position.is_finite()
            || !heading.is_finite()
        {
            return Err("Charm admission has invalid lifetime or pose".into());
        }
        let native = crate::enemies::builtin()?.resolve(self.native)?;
        Ok(pets::Admission {
            owner: Owner::Player,
            kind: Kind::Charmed,
            profile: pets::profile(1)?.reference,
            level: native.level,
            hp: self.hp,
            mp: 0,
            tp: 0,
            scene: self.scene,
            population: self.population,
            source_actor: self.actor,
            native: Some(self.native),
            lifetime,
            position,
            heading,
            placed: true,
        })
    }
}
pub fn charm_chance(c: Career, source: CharmSource, chr: u16, tamed: bool) -> u8 {
    let Ok(n) = crate::enemies::builtin().and_then(|b| b.resolve(source.native)) else {
        return 0;
    };
    if source.validate().is_err() || charm_level(c) == 0 {
        return 0;
    }
    (80 + 10 * (i32::from(charm_level(c)) - i32::from(n.level))
        + (i32::from(chr) - i32::from(n.level) * 2) / 4
        + if tamed { 10 } else { 0 })
    .clamp(5, 95) as u8
}
pub fn charm_duration(c: Career, source: CharmSource) -> u32 {
    let gap = crate::enemies::builtin()
        .ok()
        .and_then(|b| b.resolve(source.native).ok())
        .map_or(0, |n| i32::from(charm_level(c)) - i32::from(n.level));
    (180 + gap * 15).clamp(30, 600) as u32 * 60
}
fn jug_row(j: Jug) -> String {
    format!(
        "jug {} {} {} {} {} {} {} {} {}",
        j.id as u8,
        j.item,
        j.label.replace(' ', "_"),
        j.pet_label.replace(' ', "_"),
        j.profile,
        j.level,
        j.cap,
        j.lifetime / 60,
        j.family.key()
    )
}
fn food_row(f: Food) -> String {
    format!(
        "food {} {} {} {} {} {} {}",
        f.id as u8,
        f.item,
        f.label.replace(' ', "_"),
        f.level,
        f.heal,
        f.mnd,
        f.cleanse
    )
}
fn move_row(m: Move) -> String {
    format!(
        "move {} {} {} {} {:?} {} {} {} {} {} {}",
        m.id as u16,
        m.label.replace(' ', "_"),
        m.charges,
        m.family.key(),
        m.effect,
        u8::from(m.friendly),
        u8::from(m.area),
        m.power,
        m.duration / 60,
        m.windup,
        m.recovery
    )
}
fn validate_pet_catalog() -> Result<(), String> {
    let expected = std::iter::once("FFXI_BEASTMASTER_PETS 1".to_owned())
        .chain(JUGS.into_iter().map(jug_row))
        .chain(FOODS.into_iter().map(food_row))
        .chain(MOVES.into_iter().map(move_row))
        .chain(
            CHARM_ROWS
                .into_iter()
                .map(|(id, f)| format!("charm {id} revisions1-2 {}", f.key())),
        )
        .collect::<Vec<_>>();
    if !PET_SOURCE
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .eq(expected.iter().map(String::as_str))
    {
        return Err("Beastmaster pet catalog differs from runtime".into());
    }
    for j in JUGS {
        if pets::profile(j.profile)?.kind != Kind::Jug {
            return Err("Jug profile has wrong kind".into());
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UseContext {
    pub ready: bool,
    pub scene: u64,
    pub pet: pets::State,
    pub target: Option<Target>,
    pub source: Option<CharmSource>,
    pub jug: Option<JugId>,
    pub food: Option<FoodId>,
    pub shared_special_recast: u32,
    pub chr: u16,
    pub mnd: u16,
    pub roll: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovePayment {
    pub action: u16,
    pub target: Target,
    pub generation: u32,
    pub scene: u64,
    pub paid_tp: u16,
    pub effective_tp: u16,
    pub charges: u8,
    pub windup: u16,
    pub recovery: u16,
    pub fingerprint: u64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub success: bool,
    pub charm: Option<CharmSource>,
    pub charm_lifetime: u32,
    pub call: Option<JugId>,
    pub food: Option<FoodId>,
    pub heal: u16,
    pub cleanse: u16,
    pub familiar: bool,
    pub snarl: bool,
    pub tame: bool,
    pub howl: bool,
    pub killer: bool,
    pub pet_move: Option<MovePayment>,
    pub gauge: u8,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tick {
    pub heal: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    recasts: [u32; 10],
    fight: u32,
    order: u32,
    generation: u32,
    jug: Option<JugId>,
    jug_fingerprint: u64,
    level: u8,
    family: Family,
    charges: u8,
    charge_next: u32,
    familiar_generation: u32,
    familiar_remaining: u32,
    reward_generation: u32,
    reward_remaining: u32,
    reward_next: u16,
    reward_potency: u16,
    idle_next: u16,
    tame: Option<CharmSource>,
    tame_remaining: u32,
    howl_target: Option<Target>,
    howl_scene: u64,
    howl_remaining: u16,
    killer_remaining: u32,
    killer_family: Family,
    killer_generation: u32,
    payment: Option<MovePayment>,
    attack_power: u16,
    attack_ticks: u16,
    defense_power: u16,
    defense_ticks: u16,
    magic_power: u16,
    magic_ticks: u16,
    skin_pool: u16,
    skin_ticks: u16,
}
fn offensive(target: Target) -> bool {
    matches!(target,Target::Enemy(id)if id>0&&id!=u32::MAX)
        || matches!(target,Target::Friendly(Recipient::HostilePet{owner,generation})if owner>0&&generation>0)
}
impl State {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn recast(self, a: Ability) -> u32 {
        self.recasts[a.index()]
    }
    pub fn remaining(self, a: Ability) -> u32 {
        match a {
            Ability::Familiar => self.familiar_remaining,
            Ability::Reward => self.reward_remaining,
            Ability::Tame => self.tame_remaining,
            Ability::FeralHowl => u32::from(self.howl_remaining),
            Ability::KillerInstinct => self.killer_remaining,
            _ => 0,
        }
    }
    pub fn active(self, a: Ability) -> bool {
        self.remaining(a) > 0
    }
    pub fn pet_generation(self) -> Option<u32> {
        (self.generation > 0).then_some(self.generation)
    }
    pub fn jug(self) -> Option<JugId> {
        self.jug
    }
    pub fn family(self) -> Family {
        self.family
    }
    pub fn charges(self) -> u8 {
        self.charges
    }
    pub fn charge_remaining(self) -> u32 {
        self.charge_next
    }
    pub fn payment(self) -> Option<MovePayment> {
        self.payment
    }
    pub fn familiar_generation(self) -> Option<u32> {
        (self.familiar_generation > 0).then_some(self.familiar_generation)
    }
    pub fn clear_familiar(&mut self) -> bool {
        let changed = self.familiar_remaining > 0 || self.familiar_generation > 0;
        self.familiar_generation = 0;
        self.familiar_remaining = 0;
        changed
    }
    pub fn clear_payment(&mut self) {
        self.payment = None;
    }
    pub fn apply_move_effect(&mut self, id: MoveId) -> bool {
        if self.generation == 0
            || !self
                .payment
                .is_some_and(|p| p.action == id as u16 && p.generation == self.generation)
        {
            return false;
        }
        let d = id.definition();
        match id {
            MoveId::Rage => {
                self.attack_power = d.power;
                self.attack_ticks = d.duration as u16;
            }
            MoveId::ScissorGuard | MoveId::WaterWall => {
                self.defense_power = d.power;
                self.defense_ticks = d.duration as u16;
            }
            MoveId::BubbleCurtain => {
                self.magic_power = d.power;
                self.magic_ticks = d.duration as u16;
            }
            MoveId::MetallicBody => {
                self.skin_pool = d.power;
                self.skin_ticks = d.duration as u16;
            }
            _ => return false,
        }
        true
    }
    pub fn pet_attack_percent(self) -> u16 {
        100 + self.attack_power
    }
    pub fn pet_defense_percent(self) -> u16 {
        (100 + self.defense_power) * if self.attack_ticks > 0 { 50 } else { 100 } / 100
    }
    pub fn pet_magic_percent(self) -> u16 {
        10000 / (100 + self.magic_power)
    }
    pub fn absorb_pet_damage(&mut self, amount: u16) -> u16 {
        let absorbed = amount.min(self.skin_pool);
        self.skin_pool -= absorbed;
        if self.skin_pool == 0 {
            self.skin_ticks = 0;
        }
        amount - absorbed
    }
    pub fn move_remaining(self, id: MoveId) -> u16 {
        match id {
            MoveId::Rage => self.attack_ticks,
            MoveId::ScissorGuard | MoveId::WaterWall => self.defense_ticks,
            MoveId::BubbleCurtain => self.magic_ticks,
            MoveId::MetallicBody => self.skin_ticks,
            _ => 0,
        }
    }
    fn clear_buffs(&mut self) {
        self.attack_power = 0;
        self.attack_ticks = 0;
        self.defense_power = 0;
        self.defense_ticks = 0;
        self.magic_power = 0;
        self.magic_ticks = 0;
        self.skin_pool = 0;
        self.skin_ticks = 0;
    }
    pub fn bind_pet(&mut self, pet: pets::State, jug: Option<JugId>) -> Result<bool, String> {
        if !pet.alive()
            || !matches!(pet.kind(), Some(Kind::Charmed | Kind::Jug))
            || pet.owner() != Some(Owner::Player)
        {
            return Err("Cannot bind a Beastmaster pet receipt".into());
        }
        let family = match (pet.kind(), jug) {
            (Some(Kind::Jug), Some(j))
                if pet.profile_reference()
                    == Some(pets::profile(j.definition().profile)?.reference)
                    && pet.level() <= j.definition().cap.saturating_add(10).min(75) =>
            {
                j.definition().family
            }
            (Some(Kind::Charmed), None) => {
                charm_family(pet.native().ok_or("Charmed pet lacks native source")?)
                    .ok_or("Unreviewed Charm source")?
            }
            _ => return Err("Jug receipt differs from the actual pet".into()),
        };
        if self.generation == pet.generation() {
            return Ok(false);
        }
        self.clear_pet();
        self.generation = pet.generation();
        self.jug = jug;
        self.jug_fingerprint = jug.map_or(0, JugId::fingerprint);
        self.level = pet.level();
        self.family = family;
        self.charges = if jug.is_some() { 3 } else { 0 };
        Ok(true)
    }
    pub fn clear_pet(&mut self) {
        self.clear_buffs();
        self.generation = 0;
        self.jug = None;
        self.jug_fingerprint = 0;
        self.level = 0;
        self.family = Family::None;
        self.charges = 0;
        self.charge_next = 0;
        self.familiar_generation = 0;
        self.familiar_remaining = 0;
        self.reward_generation = 0;
        self.reward_remaining = 0;
        self.reward_next = 0;
        self.reward_potency = 0;
        self.idle_next = 0;
        self.payment = None;
        self.killer_remaining = 0;
        self.killer_family = Family::None;
        self.killer_generation = 0;
    }
    pub fn tamed(self, source: CharmSource) -> bool {
        self.tame.is_some_and(|s| {
            s.actor == source.actor
                && s.native == source.native
                && s.scene == source.scene
                && s.population == source.population
        }) && self.tame_remaining > 0
    }
    pub fn terror(self, scene: u64, target: Target) -> bool {
        self.howl_scene == scene && self.howl_target == Some(target) && self.howl_remaining > 0
    }
    /// A tamed monster stays tamed when the area's population grows or shrinks.
    pub fn rebind_population(&mut self, scene: u64, before: u64, after: u64) {
        if let Some(s) = &mut self.tame {
            if after != 0 && s.scene == scene && s.population == before {
                s.population = after;
            }
        }
    }
    /// Native-life cancellation keeps paid abilities/charges and PET benefits.
    pub(crate) fn retire_native_target(&mut self, scene: u64, population: u64, actor: u32) {
        if self.tame.is_some_and(|source| {
            source.scene == scene && source.population == population && source.actor == actor
        }) {
            self.tame = None;
            self.tame_remaining = 0;
        }
        if self.howl_scene == scene && self.howl_target == Some(Target::Enemy(actor)) {
            self.howl_target = None;
            self.howl_scene = 0;
            self.howl_remaining = 0;
        }
        if self
            .payment
            .is_some_and(|paid| paid.scene == scene && paid.target == Target::Enemy(actor))
        {
            self.clear_payment();
        }
    }
    pub fn killer_effect(self, enemy_family: Family) -> u8 {
        if self.killer_remaining > 0
            && self.killer_family.prey() == enemy_family
            && enemy_family != Family::None
        {
            15
        } else {
            0
        }
    }
    pub fn order_recast(self, command: pets::Command) -> u32 {
        if command == pets::Command::Attack {
            self.fight
        } else {
            self.order
        }
    }
    pub fn order_blocker(
        self,
        c: Career,
        command: pets::Command,
        pet: pets::State,
    ) -> Option<&'static str> {
        let level = match command {
            pets::Command::Attack => 1,
            pets::Command::Follow => 10,
            pets::Command::Stay => 15,
            pets::Command::Dismiss => 35,
        };
        if native_level(c) < level || !pet.alive() || self.generation != pet.generation() {
            Some("Earn the Beastmaster pet command")
        } else if self.order_recast(command) > 0 {
            Some("Pet command recovering")
        } else {
            None
        }
    }
    pub fn begin_order(&mut self, c: Career, command: pets::Command, pet: pets::State) -> bool {
        if self.order_blocker(c, command, pet).is_some() {
            return false;
        }
        if command == pets::Command::Attack {
            self.fight = 600
        } else {
            self.order = 300
        }
        true
    }
    pub fn blocker(
        self,
        c: Career,
        a: Ability,
        ctx: UseContext,
        m: Merits,
    ) -> Option<&'static str> {
        if !eligible(c, a, m) {
            return Some("Beastmaster level or earned merit required");
        }
        if !ctx.ready || ctx.roll >= 100 {
            return Some("Cannot use Beastmaster ability now");
        }
        if self.recast(a) > 0 {
            return Some("Beastmaster ability recovering");
        }
        let pet = ctx.pet;
        if a == Ability::Familiar && ctx.shared_special_recast > 0 {
            return Some("Shared special ability recovering");
        }
        if matches!(a, Ability::Charm | Ability::Gauge | Ability::Tame) {
            let Some(source) = ctx.source else {
                return Some("Select a reviewed ordinary animal");
            };
            if source.validate().is_err()
                || source.scene != ctx.scene
                || ctx.target != Some(Target::Enemy(source.actor))
            {
                return Some("Charm source binding changed");
            }
            if matches!(a, Ability::Charm | Ability::Tame) && pet.present() {
                return Some("Release the current pet first");
            }
        }
        if a == Ability::CallBeast {
            if pet.present() {
                return Some("Release the current pet first");
            }
            if ctx.scene == 0
                || ctx
                    .jug
                    .is_none_or(|j| native_level(c) < j.definition().level)
            {
                return Some("Equip an eligible jug");
            }
        }
        if matches!(
            a,
            Ability::Familiar
                | Ability::Reward
                | Ability::Sic
                | Ability::Snarl
                | Ability::KillerInstinct
        ) && (!pet.alive()
            || self.generation != pet.generation()
            || !matches!(pet.kind(), Some(Kind::Jug | Kind::Charmed)))
        {
            return Some("No matching living Beastmaster pet");
        }
        if a == Ability::Familiar && pet.familiar_remaining() > 0 {
            return Some("Pet already has Familiar");
        }
        if a == Ability::Reward {
            if ctx
                .food
                .is_none_or(|f| crate::melee_skills::career_level(c) < f.definition().level)
            {
                return Some("Equip eligible pet food");
            }
            let food = ctx.food.unwrap();
            let clean = pet_cleanse(pet, food.definition().cleanse);
            if pet.hp() == pet.caps().hp && clean == 0 {
                return Some("Pet needs no healing or eligible cleanse");
            }
        }
        if a == Ability::Snarl && pet.kind() != Some(Kind::Jug) {
            return Some("Snarl requires a called pet");
        }
        if a == Ability::Sic
            && (pet.kind() != Some(Kind::Charmed)
                || pet.blocked()
                || pet.pending().is_some()
                || pet.recovery() > 0
                || pet.tp() < 1000
                || ctx.scene != pet.scene()
                || ctx.target.is_none_or(|t| !offensive(t)))
        {
            return Some("Sic needs a ready charmed pet and hostile target");
        }
        if a == Ability::FeralHowl && (ctx.scene == 0 || ctx.target.is_none_or(|t| !offensive(t))) {
            return Some("Select a loaded hostile for Feral Howl");
        }
        None
    }
    pub fn begin(&mut self, c: Career, a: Ability, ctx: UseContext, m: Merits) -> Option<Outcome> {
        if self.blocker(c, a, ctx, m).is_some() {
            return None;
        }
        let m = earned_merits(c, m);
        let mut out = Outcome {
            success: true,
            ..Outcome::default()
        };
        self.recasts[a.index()] = recast_ticks(c, a, m);
        match a {
            Ability::Familiar => {
                self.familiar_generation = ctx.pet.generation();
                self.familiar_remaining = pets::FAMILIAR_DURATION;
                out.familiar = true;
            }
            Ability::Charm => {
                let source = ctx.source.unwrap();
                out.success = ctx.roll < charm_chance(c, source, ctx.chr, self.tamed(source));
                if out.success {
                    out.charm = Some(source);
                    out.charm_lifetime = charm_duration(c, source);
                }
                self.tame = None;
                self.tame_remaining = 0;
            }
            Ability::Gauge => {
                out.gauge = charm_chance(
                    c,
                    ctx.source.unwrap(),
                    ctx.chr,
                    self.tamed(ctx.source.unwrap()),
                )
            }
            Ability::CallBeast => out.call = ctx.jug,
            Ability::Reward => {
                let food = ctx.food.unwrap();
                out.food = Some(food);
                out.heal = food.healing(ctx.mnd).min(ctx.pet.caps().hp - ctx.pet.hp());
                out.cleanse = pet_cleanse(ctx.pet, food.definition().cleanse);
                if m.beast_healer > 0 {
                    self.reward_generation = ctx.pet.generation();
                    self.reward_remaining = 10800;
                    self.reward_next = REGEN_PULSE;
                    self.reward_potency = u16::from(m.beast_healer);
                }
            }
            Ability::Sic => {
                let moves = sic_moves(ctx.pet);
                let id = moves[usize::from(ctx.roll) % moves.len()];
                let payment = make_payment(ctx.pet, id, ctx.target.unwrap(), ctx.scene, 0);
                self.payment = Some(payment);
                out.pet_move = Some(payment);
            }
            Ability::Tame => {
                out.success = ctx.roll < 80;
                out.tame = out.success;
                if out.success {
                    self.tame = ctx.source;
                    self.tame_remaining = 1800;
                }
            }
            Ability::Snarl => out.snarl = true,
            Ability::FeralHowl => {
                out.success = ctx.roll < 80;
                out.howl = out.success;
                if out.success {
                    self.howl_target = ctx.target;
                    self.howl_scene = ctx.scene;
                    self.howl_remaining = 300;
                }
            }
            Ability::KillerInstinct => {
                self.killer_remaining = 3600;
                self.killer_family = self.family;
                self.killer_generation = ctx.pet.generation();
                out.killer = true;
            }
        }
        Some(out)
    }
    pub fn accept_sic(
        &mut self,
        c: Career,
        pet: pets::State,
        target: Target,
        scene: u64,
        roll: u8,
        m: Merits,
    ) -> Option<MovePayment> {
        self.begin(
            c,
            Ability::Sic,
            UseContext {
                ready: true,
                pet,
                target: Some(target),
                scene,
                roll,
                ..UseContext::default()
            },
            m,
        )?
        .pet_move
    }
    pub fn ready_blocker(
        self,
        c: Career,
        pet: pets::State,
        id: MoveId,
        target: Target,
        scene: u64,
        m: Merits,
    ) -> Option<&'static str> {
        if native_level(c) < 25 || c.main() != Some(Job::Beastmaster) || m.validate().is_err() {
            return Some("Ready requires main Beastmaster25");
        }
        let Some(j) = self.jug else {
            return Some("Ready requires a called pet");
        };
        if self.generation != pet.generation()
            || !pet.alive()
            || !pet.placed()
            || scene == 0
            || scene != pet.scene()
            || pet.kind() != Some(Kind::Jug)
            || !jug_moves(j).contains(&id)
        {
            return Some("Ready pet or move binding changed");
        }
        let d = id.definition();
        if self.charges < d.charges
            || pet.tp() < 1000
            || pet.blocked()
            || pet.committed()
            || self.payment.is_some()
        {
            return Some("Pet needs charges and 1000 TP");
        }
        if d.friendly {
            if pet.recipient()
                != Some(match target {
                    Target::Friendly(r) => r,
                    _ => return Some("Select this pet for its support move"),
                })
            {
                return Some("Select this pet for its support move");
            }
        } else if !offensive(target) {
            return Some("Select a hostile Ready target");
        }
        None
    }
    #[allow(clippy::too_many_arguments)]
    pub fn accept_ready(
        &mut self,
        c: Career,
        pet: pets::State,
        id: MoveId,
        target: Target,
        scene: u64,
        m: Merits,
    ) -> Option<MovePayment> {
        if self.ready_blocker(c, pet, id, target, scene, m).is_some() {
            return None;
        }
        let payment = make_payment(pet, id, target, scene, id.definition().charges);
        self.charges -= payment.charges;
        if self.charge_next == 0 {
            self.charge_next = charge_ticks(c, m);
        }
        self.payment = Some(payment);
        Some(payment)
    }
    pub fn tick(&mut self, c: Career, pet: pets::State, peace: bool, m: Merits) -> Tick {
        tick_buff(&mut self.attack_power, &mut self.attack_ticks);
        tick_buff(&mut self.defense_power, &mut self.defense_ticks);
        tick_buff(&mut self.magic_power, &mut self.magic_ticks);
        tick_buff(&mut self.skin_pool, &mut self.skin_ticks);
        for n in &mut self.recasts {
            *n = n.saturating_sub(1);
        }
        self.fight = self.fight.saturating_sub(1);
        self.order = self.order.saturating_sub(1);
        self.familiar_remaining = self.familiar_remaining.saturating_sub(1);
        if self.familiar_remaining == 0 {
            self.familiar_generation = 0;
        }
        self.tame_remaining = self.tame_remaining.saturating_sub(1);
        if self.tame_remaining == 0 {
            self.tame = None;
        }
        self.howl_remaining = self.howl_remaining.saturating_sub(1);
        if self.howl_remaining == 0 {
            self.howl_target = None;
            self.howl_scene = 0;
        }
        self.killer_remaining = self.killer_remaining.saturating_sub(1);
        if self.killer_remaining == 0 {
            self.killer_family = Family::None;
            self.killer_generation = 0;
        }
        let mut out = Tick::default();
        if self.generation == 0 || !pet.alive() || self.generation != pet.generation() {
            self.clear_pet();
            return out;
        }
        if self.jug.is_some() && self.charges < 3 {
            self.charge_next = self.charge_next.saturating_sub(1);
            if self.charge_next == 0 {
                self.charges += 1;
                if self.charges < 3 {
                    self.charge_next = charge_ticks(c, m);
                }
            }
        }
        if self.reward_remaining > 0 {
            self.reward_remaining -= 1;
            self.reward_next = self.reward_next.saturating_sub(1);
            if self.reward_next == 0 {
                out.heal = self.reward_potency;
                self.reward_next = REGEN_PULSE;
            }
            if self.reward_remaining == 0 {
                self.reward_generation = 0;
                self.reward_next = 0;
                self.reward_potency = 0;
            }
        }
        if peace && pet.pending().is_none() && pet.order() != pets::Order::Attack {
            if self.idle_next == 0 {
                self.idle_next = REGEN_PULSE;
            }
            self.idle_next -= 1;
            if self.idle_next == 0 {
                let percent = if pet.order() == pets::Order::Stay {
                    3
                } else {
                    1
                };
                out.heal = out
                    .heal
                    .saturating_add((u32::from(pet.caps().hp) * percent / 100).max(1) as u16);
            }
        } else {
            self.idle_next = 0;
        }
        out
    }
    pub fn arrive(&mut self) {
        if self.jug.is_none() {
            self.clear_pet();
        }
        self.clear_buffs();
        self.payment = None;
        self.familiar_generation = 0;
        self.familiar_remaining = 0;
        self.tame = None;
        self.tame_remaining = 0;
        self.howl_target = None;
        self.howl_scene = 0;
        self.howl_remaining = 0;
        self.killer_remaining = 0;
        self.killer_family = Family::None;
        self.killer_generation = 0;
        self.idle_next = 0;
    }
    pub fn reconcile(&mut self, c: Career, alive: bool, m: Merits, pet: pets::State) {
        if !eligible(c, Ability::Familiar, m) {
            self.clear_familiar();
        }
        if self.payment.is_some_and(|p| {
            pet.pending().is_none_or(|pending| {
                pending.action != p.action
                    || pending.generation != p.generation
                    || pending.target != p.target
            })
        }) {
            self.clear_payment();
        }
        if !alive
            || native_level(c) == 0
            || !pet.alive()
            || self.generation != pet.generation()
            || self.jug.is_some() && c.main() != Some(Job::Beastmaster)
        {
            self.clear_pet();
        }
        if !alive || native_level(c) == 0 {
            self.arrive();
        }
        if !eligible(c, Ability::FeralHowl, m) {
            self.howl_target = None;
            self.howl_scene = 0;
            self.howl_remaining = 0;
        }
        if !eligible(c, Ability::KillerInstinct, m) {
            self.killer_remaining = 0;
            self.killer_family = Family::None;
            self.killer_generation = 0;
        }
        if earned_merits(c, m).beast_healer == 0 {
            self.reward_generation = 0;
            self.reward_remaining = 0;
            self.reward_next = 0;
            self.reward_potency = 0;
        }
    }
    pub fn validate(
        self,
        c: Career,
        alive: bool,
        m: Merits,
        pet: pets::State,
    ) -> Result<(), String> {
        self.validate_record()?;
        m.validate()?;
        if !self.used() {
            if pet.familiar_remaining() > 0
                || pet
                    .profile_reference()
                    .is_some_and(|r| (6..20).contains(&r.id))
                || pet
                    .pending()
                    .is_some_and(|p| (100..200).contains(&p.action))
            {
                return Err("Beastmaster pet lacks its paid job receipt".into());
            }
            return Ok(());
        }
        if self.generation > 0
            && (!alive
                || native_level(c) == 0
                || !pet.alive()
                || pet.generation() != self.generation
                || pet.level() != self.level
                || !matches!(pet.kind(), Some(Kind::Charmed | Kind::Jug))
                || pet.owner() != Some(Owner::Player))
        {
            return Err("Beastmaster pet receipt lacks its actual living pet".into());
        }
        if let Some(j) = self.jug {
            if c.main() != Some(Job::Beastmaster)
                || pet.profile_reference() != Some(pets::profile(j.definition().profile)?.reference)
                || pet.level() > j.cap(c, m)
            {
                return Err("Jug cap/profile differs from its earned admission".into());
            }
        } else if self.generation > 0 && pet.native().and_then(charm_family) != Some(self.family) {
            return Err("Charm family differs from its native source".into());
        }
        for a in [
            Ability::Familiar,
            Ability::Reward,
            Ability::Tame,
            Ability::FeralHowl,
            Ability::KillerInstinct,
        ] {
            if self.remaining(a) > 0 && (!alive || !eligible(c, a, m)) {
                return Err("Beastmaster effect lacks its current eligible owner".into());
            }
        }
        if self.reward_potency > u16::from(earned_merits(c, m).beast_healer) {
            return Err("Reward regeneration lacks earned Beast Healer ranks".into());
        }
        if self.familiar_remaining > 0
            && (self.familiar_generation != pet.generation()
                || self.familiar_remaining != pet.familiar_remaining()
                || !eligible(c, Ability::Familiar, m))
        {
            return Err("Familiar pet modifier differs from its paid SP receipt".into());
        }
        if pet.familiar_remaining() > 0 && self.familiar_remaining != pet.familiar_remaining() {
            return Err("Pet Familiar lacks a matching Beastmaster receipt".into());
        }
        if let Some(p) = self.payment {
            let pending = pet
                .pending()
                .ok_or("Paid Beastmaster move lacks its pet channel")?;
            if pending.action != p.action
                || pending.target != p.target
                || pending.generation != p.generation
                || pending.scene != p.scene
                || pending.paid_tp != p.paid_tp
                || pending.paid_mp != 0
            {
                return Err("Beastmaster move differs from actual paid pet channel".into());
            }
        } else if pet
            .pending()
            .is_some_and(|p| (100..200).contains(&p.action))
        {
            return Err("Pet move lacks its Beastmaster paid receipt".into());
        }
        Ok(())
    }
    /// The special ability's shorter wait (`crate::ability_wait::rest`).
    pub(crate) fn rest_special(&mut self, less: u32) {
        crate::ability_wait::rest(
            &mut self.recasts[Ability::Familiar.index()],
            SPECIAL_RECAST,
            less,
        );
    }
    /// The session's ability wait: take `extra` more off the recasts of
    /// abilities whose effect is over. The last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        let before = *self;
        for a in Ability::EVERY {
            if a == Ability::Familiar || self.active(a) {
                continue;
            }
            crate::ability_wait::cut(&mut self.recasts[a.index()], extra);
        }
        // A recast that proves something else stays as it was.
        if self.validate_record().is_err() {
            *self = before;
        }
    }
    fn validate_record(self) -> Result<(), String> {
        for (power, ticks, maximum, pool) in [
            (self.attack_power, self.attack_ticks, 25, false),
            (self.defense_power, self.defense_ticks, 50, false),
            (self.magic_power, self.magic_ticks, 25, false),
            (self.skin_pool, self.skin_ticks, 100, true),
        ] {
            if (power == 0) != (ticks == 0)
                || ticks > 3600
                || power > maximum
                || !pool && power != 0 && power != maximum
            {
                return Err("Invalid source-bound pet move effect".into());
            }
        }
        if self
            .recasts
            .iter()
            .zip(DEFINITIONS)
            .any(|(n, d)| *n > d.recast)
            || self.fight > 600
            || self.order > 300
            || self.charges > 3
            || self.charge_next > CHARGE_TICKS
            || self.familiar_remaining > pets::FAMILIAR_DURATION
            || self.reward_remaining > 10800
            || self.reward_next > REGEN_PULSE
            || self.reward_potency > 5
            || self.idle_next > REGEN_PULSE
            || self.tame_remaining > 1800
            || self.howl_remaining > 300
            || self.killer_remaining > 3600
        {
            return Err("Beastmaster timer exceeds bounded policy".into());
        }
        if self.generation == 0 {
            let mut expected = self;
            expected.clear_pet();
            if expected != self {
                return Err("Absent Beastmaster pet retains generation-owned state".into());
            }
        } else if !(1..=75).contains(&self.level) || self.family == Family::None {
            return Err("Invalid Beastmaster pet receipt".into());
        }
        if let Some(j) = self.jug {
            if self.jug_fingerprint != j.fingerprint()
                || self.family != j.definition().family
                || self.charges < 3 && self.charge_next == 0
                || self.charges == 3 && self.charge_next != 0
            {
                return Err("Invalid called-pet charge/source receipt".into());
            }
        } else if self.jug_fingerprint != 0 || self.charges != 0 || self.charge_next != 0 {
            return Err("Charmed pet retains called-pet charges".into());
        }
        if (self.familiar_remaining == 0) != (self.familiar_generation == 0)
            || self.familiar_generation != 0 && self.familiar_generation != self.generation
            || self.familiar_remaining > 0
                && self.recast(Ability::Familiar)
                    != SPECIAL_RECAST - pets::FAMILIAR_DURATION + self.familiar_remaining
        {
            return Err("Invalid Familiar payment clock".into());
        }
        if (self.reward_remaining == 0) != (self.reward_generation == 0)
            || self.reward_generation != 0
                && (self.reward_generation != self.generation
                    || self.reward_next == 0
                    || self.reward_potency == 0)
            || self.reward_remaining == 0 && (self.reward_next != 0 || self.reward_potency != 0)
        {
            return Err("Invalid finite Reward regeneration".into());
        }
        if (self.tame_remaining == 0) != self.tame.is_none()
            || self.tame_remaining > self.recast(Ability::Tame)
        {
            return Err("Invalid Tame binding".into());
        }
        if let Some(source) = self.tame {
            source.validate()?;
        }
        if (self.howl_remaining == 0) != self.howl_target.is_none()
            || (self.howl_remaining == 0) != (self.howl_scene == 0)
            || self.howl_target.is_some_and(|t| !offensive(t))
            || u32::from(self.howl_remaining) > self.recast(Ability::FeralHowl)
        {
            return Err("Invalid Feral Howl target".into());
        }
        if (self.killer_remaining == 0) != (self.killer_generation == 0)
            || self.killer_remaining == 0 && self.killer_family != Family::None
            || self.killer_remaining > 0
                && (self.killer_generation != self.generation || self.killer_family == Family::None)
            || self.killer_remaining > self.recast(Ability::KillerInstinct)
        {
            return Err("Invalid Killer Instinct source".into());
        }
        if let Some(p) = self.payment {
            let d = MoveId::decode(p.action)?.definition();
            if p.generation != self.generation
                || p.scene == 0
                || p.paid_tp < 1000
                || p.paid_tp > 3000
                || p.effective_tp != p.paid_tp
                || p.charges > 3
                || p.windup != d.windup
                || p.recovery != d.recovery
                || p.fingerprint != MoveId::decode(p.action)?.fingerprint()
                || self.jug.is_some_and(|j| !jug_moves(j).contains(&d.id))
                || self.jug.is_some() && self.charges > 3 - p.charges
                || self.jug.is_some() && p.charges != d.charges
                || self.jug.is_none() && p.charges != 0
                || d.friendly
                    && !matches!(p.target,Target::Friendly(Recipient::PlayerPet{generation})if generation==self.generation)
                || !d.friendly && !offensive(p.target)
            {
                return Err("Invalid paid Beastmaster move receipt".into());
            }
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.used() {
            return b;
        }
        b[..4].copy_from_slice(b"BST1");
        put32(&mut b, 4, 1);
        put64(&mut b, 8, identity());
        for (i, n) in self.recasts.into_iter().enumerate() {
            put32(&mut b, 16 + i * 4, n);
        }
        put32(&mut b, 56, self.fight);
        put32(&mut b, 60, self.order);
        put32(&mut b, 64, self.generation);
        b[68] = self.jug.map_or(0, |j| j as u8);
        b[70] = self.level;
        b[71] = self.family as u8;
        b[72] = self.charges;
        put32(&mut b, 76, self.charge_next);
        put32(&mut b, 80, self.familiar_generation);
        put32(&mut b, 84, self.familiar_remaining);
        put32(&mut b, 88, self.reward_generation);
        put32(&mut b, 92, self.reward_remaining);
        put16(&mut b, 96, self.reward_next);
        put16(&mut b, 98, self.reward_potency);
        put16(&mut b, 100, self.idle_next);
        put16(&mut b, 126, self.attack_power);
        put16(&mut b, 128, self.attack_ticks);
        put16(&mut b, 130, self.defense_power);
        put16(&mut b, 132, self.defense_ticks);
        put16(&mut b, 134, self.magic_power);
        put16(&mut b, 162, self.magic_ticks);
        put16(&mut b, 244, self.skin_pool);
        put16(&mut b, 246, self.skin_ticks);
        if let Some(s) = self.tame {
            put32(&mut b, 104, s.actor);
            put64(&mut b, 108, s.scene);
            put64(&mut b, 116, s.population);
            put16(&mut b, 124, s.hp);
            b[220..236].copy_from_slice(&s.native.encode());
        }
        if let Some(t) = self.howl_target {
            encode_target(t, &mut b[136..152]);
        }
        put64(&mut b, 152, self.howl_scene);
        put16(&mut b, 160, self.howl_remaining);
        put32(&mut b, 164, self.killer_remaining);
        b[168] = self.killer_family as u8;
        put32(&mut b, 172, self.killer_generation);
        if let Some(p) = self.payment {
            put16(&mut b, 176, p.action);
            put16(&mut b, 178, p.paid_tp);
            put16(&mut b, 180, p.effective_tp);
            b[182] = p.charges;
            put16(&mut b, 184, p.windup);
            put16(&mut b, 186, p.recovery);
            put32(&mut b, 188, p.generation);
            put64(&mut b, 192, p.scene);
            encode_target(p.target, &mut b[200..216]);
            put64(&mut b, 248, p.fingerprint);
        }
        put32(&mut b, 216, self.tame_remaining);
        put64(&mut b, 236, self.jug_fingerprint);
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown BST1 extent".into());
        }
        if b.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"BST1" || get32(b, 4) != 1 || get64(b, 8) != identity() {
            return Err("Unknown BST1 policy/revision".into());
        }
        let mut s = Self {
            fight: get32(b, 56),
            order: get32(b, 60),
            generation: get32(b, 64),
            jug: if b[68] == 0 {
                None
            } else {
                Some(JugId::decode(b[68])?)
            },
            jug_fingerprint: get64(b, 236),
            level: b[70],
            family: Family::decode(b[71])?,
            charges: b[72],
            charge_next: get32(b, 76),
            familiar_generation: get32(b, 80),
            familiar_remaining: get32(b, 84),
            reward_generation: get32(b, 88),
            reward_remaining: get32(b, 92),
            reward_next: get16(b, 96),
            reward_potency: get16(b, 98),
            idle_next: get16(b, 100),
            tame_remaining: get32(b, 216),
            howl_scene: get64(b, 152),
            howl_remaining: get16(b, 160),
            killer_remaining: get32(b, 164),
            killer_family: Family::decode(b[168])?,
            killer_generation: get32(b, 172),
            attack_power: get16(b, 126),
            attack_ticks: get16(b, 128),
            defense_power: get16(b, 130),
            defense_ticks: get16(b, 132),
            magic_power: get16(b, 134),
            magic_ticks: get16(b, 162),
            skin_pool: get16(b, 244),
            skin_ticks: get16(b, 246),
            ..Self::default()
        };
        for (i, n) in s.recasts.iter_mut().enumerate() {
            *n = get32(b, 16 + i * 4);
        }
        if get32(b, 104) != 0 {
            s.tame = Some(CharmSource {
                actor: get32(b, 104),
                scene: get64(b, 108),
                population: get64(b, 116),
                hp: get16(b, 124),
                native: Reference::decode(&b[220..236])?.ok_or("Tame lacks native identity")?,
            });
        }
        if b[136] != 0 {
            s.howl_target = Some(decode_target(&b[136..152])?);
        }
        if get16(b, 176) != 0 {
            s.payment = Some(MovePayment {
                action: get16(b, 176),
                paid_tp: get16(b, 178),
                effective_tp: get16(b, 180),
                charges: b[182],
                windup: get16(b, 184),
                recovery: get16(b, 186),
                generation: get32(b, 188),
                scene: get64(b, 192),
                target: decode_target(&b[200..216])?,
                fingerprint: get64(b, 248),
            });
        }
        s.validate_record()?;
        if s.encode() != b {
            return Err("Noncanonical BST1 padding/flags".into());
        }
        Ok(s)
    }
}
fn make_payment(
    pet: pets::State,
    id: MoveId,
    target: Target,
    scene: u64,
    charges: u8,
) -> MovePayment {
    let d = id.definition();
    MovePayment {
        action: id as u16,
        target,
        generation: pet.generation(),
        scene,
        paid_tp: pet.tp(),
        effective_tp: pet.tp(),
        charges,
        windup: d.windup,
        recovery: d.recovery,
        fingerprint: id.fingerprint(),
    }
}
fn tick_buff(power: &mut u16, ticks: &mut u16) {
    *ticks = ticks.saturating_sub(1);
    if *ticks == 0 {
        *power = 0;
    }
}
fn sic_moves(pet: pets::State) -> &'static [MoveId] {
    match pet.native().map(|r| r.id) {
        Some(3 | 4 | 25 | 26 | 32 | 33) => &[MoveId::JetStream],
        Some(10..=12) => &[MoveId::Helldive],
        Some(13 | 14 | 15 | 34 | 35) => &[MoveId::Spore],
        Some(21 | 3008 | 3009 | 3015) => &[MoveId::TailBlow],
        Some(22) => &[MoveId::CursedSphere],
        Some(30 | 3010 | 3011 | 3016) => &[MoveId::BubbleShower, MoveId::BigScissors],
        Some(85..=88) => &[MoveId::ClawCyclone],
        _ => &[MoveId::FootKick, MoveId::WhirlClaws],
    }
}
fn pet_cleanse(pet: pets::State, mask: u16) -> u16 {
    [
        Status::Sleep,
        Status::Stun,
        Status::Silence,
        Status::Poison,
        Status::Paralyze,
        Status::Blind,
        Status::Bind,
        Status::Slow,
        Status::Petrify,
        Status::Virus,
        Status::Curse,
        Status::Plague,
    ]
    .into_iter()
    .filter(|s| mask & (1 << *s as u8) != 0 && pet.remaining(*s) > 0)
    .fold(0, |m, s| m | 1 << s as u8)
}
pub fn killer(c: Career, m: Merits, family: Family) -> u8 {
    let (threshold, trait_id) = match family {
        Family::Vermin => (10, id::VERMIN_KILLER),
        Family::Bird => (20, id::BIRD_KILLER),
        Family::Amorph => (30, id::AMORPH_KILLER),
        Family::Lizard => (40, id::LIZARD_KILLER),
        Family::Aquan => (50, id::AQUAN_KILLER),
        Family::Plantoid => (60, id::PLANTOID_KILLER),
        Family::Beast => (70, id::BEAST_KILLER),
        Family::None => return 0,
    };
    let level = native_level(c);
    if level >= threshold {
        // The authored 5% continued above 75 by the retail rise; the merits
        // add on top.
        post75_traits::scaled_percent(trait_id, Job::Beastmaster, level, 5)
            + earned_merits(c, m).killer_effects
    } else {
        0
    }
}
/// The authored 20% per tier; above 75 continued by the retail rise.
pub fn slow_resistance(c: Career) -> u8 {
    let level = native_level(c);
    let base = [15, 35, 55, 75].into_iter().filter(|n| level >= *n).count() as u8 * 20;
    post75_traits::scaled_percent(id::RESIST_SLOW, Job::Beastmaster, level, base)
}
pub fn wide_scan(c: Career) -> f32 {
    let n = [1, 20, 40, 60]
        .into_iter()
        .filter(|n| native_level(c) >= *n)
        .count();
    if n == 0 {
        0.
    } else {
        25. + n as f32 * 25.
    }
}
fn put16(b: &mut [u8], i: usize, n: u16) {
    b[i..i + 2].copy_from_slice(&n.to_le_bytes());
}
fn put32(b: &mut [u8], i: usize, n: u32) {
    b[i..i + 4].copy_from_slice(&n.to_le_bytes());
}
fn put64(b: &mut [u8], i: usize, n: u64) {
    b[i..i + 8].copy_from_slice(&n.to_le_bytes());
}
fn get16(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes(b[i..i + 2].try_into().unwrap())
}
fn get32(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
fn get64(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(b[i..i + 8].try_into().unwrap())
}
fn encode_target(t: Target, b: &mut [u8]) {
    match t {
        Target::Enemy(id) => {
            b[0] = 1;
            put32(b, 4, id)
        }
        Target::Friendly(Recipient::PlayerPet { generation }) => {
            b[0] = 2;
            put32(b, 8, generation)
        }
        Target::Friendly(Recipient::HostilePet { owner, generation }) => {
            b[0] = 3;
            put32(b, 4, owner);
            put32(b, 8, generation)
        }
        _ => {}
    }
}
fn decode_target(b: &[u8]) -> Result<Target, String> {
    let t = match b[0] {
        1 if get32(b, 4) > 0 => Target::Enemy(get32(b, 4)),
        2 if get32(b, 8) > 0 => Target::Friendly(Recipient::PlayerPet {
            generation: get32(b, 8),
        }),
        3 if get32(b, 4) > 0 && get32(b, 8) > 0 => Target::Friendly(Recipient::HostilePet {
            owner: get32(b, 4),
            generation: get32(b, 8),
        }),
        _ => return Err("Invalid typed Beastmaster target".into()),
    };
    let mut expected = [0; 16];
    encode_target(t, &mut expected);
    if expected != b {
        return Err("Noncanonical Beastmaster target".into());
    }
    Ok(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Levels 76-99: the retail tiers continue the families (75 holds).
    #[test]
    fn trait_tiers_continue_above_seventy_five() {
        let bst = |l| post75_traits::career_at(Job::Beastmaster, l);
        let none = Merits::default();
        for (family, level) in [
            (Family::Vermin, 76),
            (Family::Bird, 79),
            (Family::Amorph, 82),
            (Family::Lizard, 85),
            (Family::Aquan, 88),
            (Family::Plantoid, 91),
            (Family::Beast, 94),
        ] {
            // The authored 5% x10/8 (the merits still add on top).
            assert_eq!(killer(bst(75), none, family), 5, "{family:?}");
            assert_eq!(killer(bst(level - 1), none, family), 5, "{family:?}");
            assert_eq!(killer(bst(level), none, family), 6, "{family:?}");
        }
        assert_eq!(slow_resistance(bst(80)), 80);
        assert_eq!(slow_resistance(bst(81)), 96);
    }
    fn career(level: u8) -> Career {
        let mut c = Career::start_campaign_encounters(
            Job::Beastmaster,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        if level > 50 {
            c.unlock_first_limit_break().unwrap();
            c.unlock_mountains().unwrap();
            c.unlock_crests().unwrap();
            c.unlock_clouds().unwrap();
            c.unlock_stars().unwrap();
        }
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c
    }
    fn called(jug: JugId) -> (Career, State, pets::State) {
        let c = career(75);
        let mut state = State::default();
        let context = UseContext {
            ready: true,
            scene: 10,
            jug: Some(jug),
            ..UseContext::default()
        };
        assert_eq!(
            state
                .begin(c, Ability::CallBeast, context, Merits::default())
                .unwrap()
                .call,
            Some(jug)
        );
        let mut pet = pets::State::default();
        assert!(pet
            .admit(jug.admission(c, Merits::default(), 10, 20, 0).unwrap())
            .unwrap());
        assert!(pet.place(10, 20, glam::Vec3::ZERO, 0.));
        state.bind_pet(pet, Some(jug)).unwrap();
        (c, state, pet)
    }
    fn source() -> CharmSource {
        let actor = 0x01064006;
        let n = crate::enemies::builtin().unwrap().actor(actor).unwrap();
        CharmSource {
            actor,
            native: n.reference,
            hp: n.hp / 2,
            scene: 10,
            population: 20,
        }
    }
    fn stage_move(
        c: Career,
        state: &mut State,
        pet: &mut pets::State,
        id: MoveId,
        target: Target,
        m: Merits,
    ) -> MovePayment {
        let paid = state.accept_ready(c, *pet, id, target, 10, m).unwrap();
        assert!(pet.begin_action(
            paid.action,
            paid.target,
            paid.windup,
            paid.recovery,
            0,
            paid.paid_tp
        ));
        paid
    }
    #[test]
    fn beastmaster_sources_native_supplies_and_jug_caps_are_bounded() {
        validate_definition().unwrap();
        crate::beastmaster_rewards::validate_definition().unwrap();
        let c = career(75);
        let m = Merits {
            beast_affinity: 5,
            ..Merits::default()
        };
        assert_eq!(JugId::CarrotBroth.cap(c, Merits::default()), 35);
        assert_eq!(JugId::CarrotBroth.cap(c, m), 45);
        assert_eq!(JugId::FishOilBroth.cap(c, m), 75);
        assert!(JugId::FamousCarrotBroth
            .admission(career(42), m, 10, 20, 0)
            .is_err());
        for j in JugId::EVERY {
            let a = j.admission(c, m, 10, 20, 99).unwrap();
            assert!(a.level <= j.cap(c, m));
            assert_eq!(a.lifetime, j.definition().lifetime);
            assert_eq!(a.tp, 0);
            assert_eq!(JugId::from_item(j.native_id()), Some(j));
            assert_eq!(
                pets::profile(j.definition().profile).unwrap().kind,
                Kind::Jug
            );
        }
        assert_eq!(FoodId::Zeta.definition().level, 72);
        assert_eq!(FoodId::Roborant.definition().level, 1);
        assert!(FoodId::from_item(17022).is_none(), "no out-of-era Eta");
        assert_eq!(State::default().encode(), [0; RECORD_SIZE]);
        assert_eq!(State::decode(&[0; RECORD_SIZE]).unwrap(), State::default());
    }
    #[test]
    fn beastmaster_charm_attempts_pay_once_and_never_replace_source_hp() {
        let c = career(25);
        let source = source();
        let context = UseContext {
            ready: true,
            scene: 10,
            source: Some(source),
            target: Some(Target::Enemy(source.actor)),
            chr: 50,
            roll: 99,
            ..UseContext::default()
        };
        let mut state = State::default();
        let fail = state
            .begin(c, Ability::Charm, context, Merits::default())
            .unwrap();
        assert!(!fail.success);
        assert!(fail.charm.is_none());
        assert_eq!(state.recast(Ability::Charm), 900);
        let before = state;
        assert!(state
            .begin(c, Ability::Charm, context, Merits::default())
            .is_none());
        assert_eq!(state, before);
        let mut fresh = State::default();
        let success = fresh
            .begin(
                c,
                Ability::Charm,
                UseContext { roll: 0, ..context },
                Merits::default(),
            )
            .unwrap();
        let admitted = success
            .charm
            .unwrap()
            .admission(success.charm_lifetime, glam::Vec3::ZERO, 0.)
            .unwrap();
        assert_eq!(admitted.hp, source.hp);
        assert_eq!(admitted.native, Some(source.native));
        let mut pet = pets::State::default();
        pet.admit(admitted).unwrap();
        fresh.bind_pet(pet, None).unwrap();
        fresh.validate(c, true, Merits::default(), pet).unwrap();
        let mut wrong = source;
        wrong.actor += 1;
        assert!(wrong.validate().is_err());
        let before = State::default();
        let mut rejected = before;
        assert!(rejected
            .begin(
                c,
                Ability::Charm,
                UseContext {
                    scene: 11,
                    ..context
                },
                Merits::default()
            )
            .is_none());
        assert_eq!(rejected, before);
        fresh.arrive();
        assert_eq!(fresh.pet_generation(), None);
        assert_eq!(fresh.recast(Ability::Charm), 900);
    }
    #[test]
    fn beastmaster_ready_charges_tp_and_pending_receipt_continue_without_refund() {
        let (c, mut state, mut pet) = called(JugId::FishOilBroth);
        pet.grant_tp(1500);
        let paid = stage_move(
            c,
            &mut state,
            &mut pet,
            MoveId::BigScissors,
            Target::Enemy(17),
            Merits::default(),
        );
        assert_eq!(
            (paid.paid_tp, paid.charges, pet.tp(), state.charges()),
            (1500, 2, 0, 1)
        );
        state.validate(c, true, Merits::default(), pet).unwrap();
        let mut restored = State::decode(&state.encode()).unwrap();
        let mut restored_pet = pets::State::decode(&pet.encode()).unwrap();
        for _ in 0..7 {
            assert_eq!(
                state.tick(c, pet, false, Merits::default()),
                restored.tick(c, restored_pet, false, Merits::default())
            );
            assert_eq!(pet.tick(), restored_pet.tick());
        }
        assert_eq!((state, pet), (restored, restored_pet));
        pet.cancel_action();
        state.reconcile(c, true, Merits::default(), pet);
        assert!(state.payment().is_none());
        assert_eq!((pet.tp(), state.charges()), (0, 1));
        let remaining = state.charge_remaining();
        for _ in 0..remaining {
            state.tick(c, pet, false, Merits::default());
            pet.tick();
        }
        assert_eq!(
            (state.charges(), state.charge_remaining()),
            (2, CHARGE_TICKS)
        );
        let paid_clock = state.recast(Ability::CallBeast);
        state.arrive();
        pet.arrive();
        assert_eq!(state.charges(), 2);
        assert_eq!(state.recast(Ability::CallBeast), paid_clock);
        assert_eq!(state.pet_generation(), Some(pet.generation()));
        state.validate(c, true, Merits::default(), pet).unwrap();
    }
    #[test]
    fn beastmaster_ready_self_support_requires_payment_and_independent_buffs_work() {
        let (c, mut state, mut pet) = called(JugId::FishOilBroth);
        let own = Target::Friendly(pet.recipient().unwrap());
        let before = state;
        assert!(!state.apply_move_effect(MoveId::MetallicBody));
        assert_eq!(state, before);
        for id in [MoveId::ScissorGuard, MoveId::BubbleCurtain] {
            pet.grant_tp(1000);
            let before = state;
            assert!(state
                .accept_ready(c, pet, id, Target::Enemy(17), 10, Merits::default())
                .is_none());
            assert_eq!(state, before);
            stage_move(c, &mut state, &mut pet, id, own, Merits::default());
            for _ in 0..id.definition().windup {
                state.tick(c, pet, false, Merits::default());
                pet.tick();
            }
            assert!(pet.take_ready_action().is_some());
            assert!(state.apply_move_effect(id));
            state.clear_payment();
            for _ in 0..id.definition().recovery {
                state.tick(c, pet, false, Merits::default());
                pet.tick();
            }
        }
        assert_eq!(state.pet_defense_percent(), 150);
        assert_eq!(state.pet_magic_percent(), 80);
        assert_eq!(state.charges(), 0);
        let (_, mut skin, mut skin_pet) = called(JugId::FishOilBroth);
        skin_pet.grant_tp(1000);
        let skin_target = Target::Friendly(skin_pet.recipient().unwrap());
        stage_move(
            c,
            &mut skin,
            &mut skin_pet,
            MoveId::MetallicBody,
            skin_target,
            Merits::default(),
        );
        for _ in 0..30 {
            skin.tick(c, skin_pet, false, Merits::default());
            skin_pet.tick();
        }
        skin_pet.take_ready_action().unwrap();
        assert!(skin.apply_move_effect(MoveId::MetallicBody));
        skin.clear_payment();
        assert_eq!(skin.absorb_pet_damage(60), 0);
        assert_eq!(skin.absorb_pet_damage(60), 20);
        assert_eq!(skin.absorb_pet_damage(1), 1);
        assert_eq!(skin.move_remaining(MoveId::MetallicBody), 0);
        assert_eq!(State::decode(&skin.encode()).unwrap(), skin);
        let restored = State::decode(&state.encode()).unwrap();
        assert_eq!(restored, state);
        state.arrive();
        assert_eq!(
            (state.pet_defense_percent(), state.pet_magic_percent()),
            (100, 100)
        );
    }
    #[test]
    fn beastmaster_reward_and_stay_regeneration_use_actual_finite_health() {
        let (c, mut state, mut pet) = called(JugId::CarrotBroth);
        let m = Merits {
            beast_healer: 2,
            ..Merits::default()
        };
        pet.receive_damage(100);
        let hp = pet.hp();
        let ctx = UseContext {
            ready: true,
            scene: 10,
            pet,
            food: Some(FoodId::Alpha),
            mnd: 10,
            ..UseContext::default()
        };
        let out = state.begin(c, Ability::Reward, ctx, m).unwrap();
        assert_eq!(out.food, Some(FoodId::Alpha));
        assert_eq!(out.heal, 60);
        assert_eq!(pet.heal(out.heal), 60);
        let mut total = 0;
        for _ in 0..360 {
            let tick = state.tick(c, pet, false, m);
            total += pet.heal(tick.heal);
            pet.tick();
        }
        assert_eq!(total, 4);
        assert_eq!(pet.hp(), hp + 64);
        for _ in 360..10800 {
            let tick = state.tick(c, pet, false, m);
            pet.heal(tick.heal);
            pet.tick();
        }
        assert_eq!(state.remaining(Ability::Reward), 0);
        for _ in 0..180 {
            assert_eq!(state.tick(c, pet, false, m).heal, 0);
            pet.tick();
        }
        pet.receive_damage(100);
        pet.set_order(pets::Order::Stay);
        let start = pet.hp();
        for _ in 0..180 {
            let tick = state.tick(c, pet, true, m);
            pet.heal(tick.heal);
            pet.tick();
        }
        assert_eq!(
            pet.hp() - start,
            (u32::from(pet.caps().hp) * 3 / 100).max(1) as u16
        );
        pet.apply_status(Status::Poison, 1000, 3);
        let mut state = State::default();
        state.bind_pet(pet, Some(JugId::CarrotBroth)).unwrap();
        let out = state
            .begin(
                c,
                Ability::Reward,
                UseContext {
                    food: Some(FoodId::Roborant),
                    pet,
                    ..ctx
                },
                m,
            )
            .unwrap();
        assert_eq!(out.heal, 0);
        assert_eq!(out.cleanse, 1 << Status::Poison as u8);
    }
    #[test]
    fn beastmaster_familiar_has_exact_paid_clock_and_area_clamps_without_refund() {
        let (c, mut state, mut pet) = called(JugId::FishOilBroth);
        let context = UseContext {
            ready: true,
            scene: 10,
            pet,
            shared_special_recast: 1,
            ..UseContext::default()
        };
        let before = state;
        assert!(state
            .begin(c, Ability::Familiar, context, Merits::default())
            .is_none());
        assert_eq!(state, before);
        assert!(
            state
                .begin(
                    c,
                    Ability::Familiar,
                    UseContext {
                        shared_special_recast: 0,
                        ..context
                    },
                    Merits::default()
                )
                .unwrap()
                .familiar
        );
        let hp = pet.hp();
        assert!(pet.apply_familiar());
        assert_eq!(pet.hp(), hp);
        state.validate(c, true, Merits::default(), pet).unwrap();
        let mut restored = State::decode(&state.encode()).unwrap();
        let mut continued = pets::State::decode(&pet.encode()).unwrap();
        for _ in 0..17 {
            state.tick(c, pet, false, Merits::default());
            restored.tick(c, continued, false, Merits::default());
            pet.tick();
            continued.tick();
        }
        assert_eq!((state, pet), (restored, continued));
        state.validate(c, true, Merits::default(), pet).unwrap();
        let mut forged = state.encode();
        put32(&mut forged, 84, pets::FAMILIAR_DURATION);
        assert!(
            State::decode(&forged).is_err(),
            "an old paid clock cannot prove a refreshed Familiar"
        );
        let mut canceled = state;
        let mut canceled_pet = pet;
        let paid_clock = canceled.recast(Ability::Familiar);
        let pet_generation = canceled.pet_generation();
        assert!(canceled.clear_familiar());
        assert!(!canceled.clear_familiar());
        assert!(canceled_pet.clear_familiar());
        assert_eq!(canceled.recast(Ability::Familiar), paid_clock);
        assert_eq!(canceled.pet_generation(), pet_generation);
        canceled
            .validate(c, true, Merits::default(), canceled_pet)
            .unwrap();
        pet.heal(u16::MAX);
        let clock = state.recast(Ability::Familiar);
        state.arrive();
        pet.arrive();
        assert_eq!(pet.hp(), pet.caps().hp);
        assert_eq!(state.recast(Ability::Familiar), clock);
        assert_eq!(pet.familiar_remaining(), 0);
        state.validate(c, true, Merits::default(), pet).unwrap();
        let source = source();
        let mut charm = pets::State::default();
        charm
            .admit(source.admission(60, glam::Vec3::ZERO, 0.).unwrap())
            .unwrap();
        assert!(charm.apply_familiar());
        assert!(charm.extend_familiar_charm());
        assert_eq!(charm.lifetime(), CHARM_FAMILIAR_DURATION);
        assert!(!charm.extend_familiar_charm());
    }
    #[test]
    fn beastmaster_tame_howl_killer_and_traits_have_real_bounded_consumers() {
        let c = career(75);
        let source = source();
        let m = Merits {
            feral_howl: 1,
            killer_instinct: 1,
            killer_effects: 5,
            ..Merits::default()
        };
        let mut state = State::default();
        let ctx = UseContext {
            ready: true,
            scene: 10,
            source: Some(source),
            target: Some(Target::Enemy(source.actor)),
            roll: 0,
            ..UseContext::default()
        };
        assert!(state.begin(c, Ability::Tame, ctx, m).unwrap().tame);
        let mut hurt = source;
        hurt.hp -= 1;
        assert!(
            state.tamed(hurt),
            "Tame binds identity rather than stale HP"
        );
        assert!(state.begin(c, Ability::FeralHowl, ctx, m).unwrap().howl);
        assert!(state.terror(10, Target::Enemy(source.actor)));
        assert!(!state.terror(11, Target::Enemy(source.actor)));
        let (_, mut state, pet) = called(JugId::CarrotBroth);
        assert!(
            state
                .begin(c, Ability::KillerInstinct, UseContext { pet, ..ctx }, m)
                .unwrap()
                .killer
        );
        assert_eq!(state.killer_effect(Family::Lizard), 15);
        assert_eq!(state.killer_effect(Family::Bird), 0);
        assert_eq!(killer(c, m, Family::Beast), 10);
        assert_eq!(slow_resistance(c), 80);
        assert_eq!(wide_scan(c), 125.);
        assert_eq!(killer(career(9), m, Family::Vermin), 0);
        assert_eq!(slow_resistance(career(14)), 0);
    }
    #[test]
    fn beastmaster_codec_rejects_padding_catalog_generation_and_payment_forgery() {
        let (c, mut state, mut pet) = called(JugId::CarrotBroth);
        pet.grant_tp(1200);
        stage_move(
            c,
            &mut state,
            &mut pet,
            MoveId::FootKick,
            Target::Enemy(17),
            Merits::default(),
        );
        let bytes = state.encode();
        assert_eq!(State::decode(&bytes).unwrap(), state);
        for at in [4, 8, 69, 73, 102, 169, 183, 220, 236, 248] {
            let mut bad = bytes;
            bad[at] ^= 0x80;
            assert!(State::decode(&bad).is_err(), "accepted BST byte{at}");
        }
        let mut bad = bytes;
        put32(&mut bad, 64, 0);
        assert!(State::decode(&bad).is_err());
        let mut bad = bytes;
        bad[72] = 3;
        assert!(State::decode(&bad).is_err());
        let mut stale = pet;
        stale.cancel_action();
        state
            .validate(c, true, Merits::default(), stale)
            .unwrap_err();
        let before = state;
        pet.receive_damage(u16::MAX);
        state.reconcile(c, true, Merits::default(), pet);
        assert_eq!(state.pet_generation(), None);
        assert_eq!(
            state.recast(Ability::CallBeast),
            before.recast(Ability::CallBeast)
        );
    }
    #[test]
    fn beastmaster_sic_uses_reviewed_native_moves_and_actual_tp_with_no_called_charges() {
        let c = career(75);
        for (actor, expected) in [
            (0x01064006, MoveId::FootKick),
            (0x01064015, MoveId::JetStream),
            (0x010660ec, MoveId::Spore),
            (0x0106708a, MoveId::TailBlow),
            (0x0106701a, MoveId::CursedSphere),
            (0x0106f006, MoveId::ClawCyclone),
        ] {
            let n = crate::enemies::builtin().unwrap().actor(actor).unwrap();
            let source = CharmSource {
                actor,
                native: n.reference,
                hp: n.hp,
                scene: 10,
                population: 20,
            };
            let mut pet = pets::State::default();
            pet.admit(source.admission(10000, glam::Vec3::ZERO, 0.).unwrap())
                .unwrap();
            pet.grant_tp(1750);
            let mut state = State::default();
            state.bind_pet(pet, None).unwrap();
            let paid = state
                .accept_sic(c, pet, Target::Enemy(17), 10, 0, Merits::default())
                .unwrap();
            assert_eq!(
                (paid.action, paid.paid_tp, paid.charges),
                (expected as u16, 1750, 0)
            );
            assert_eq!(state.charges(), 0);
            assert_eq!(state.recast(Ability::Sic), 7200);
            assert!(pet.begin_action(
                paid.action,
                paid.target,
                paid.windup,
                paid.recovery,
                0,
                paid.paid_tp
            ));
            assert_eq!(pet.tp(), 0);
            state.validate(c, true, Merits::default(), pet).unwrap();
            assert_eq!(State::decode(&state.encode()).unwrap(), state);
        }
        let m = Merits {
            reward_recast: 5,
            call_beast_recast: 5,
            sic_recast: 0,
            ..Merits::default()
        };
        assert_eq!(recast_ticks(c, Ability::Reward, m), 4500);
        assert_eq!(recast_ticks(c, Ability::CallBeast, m), 15000);
        let m = Merits {
            sic_recast: 5,
            ..Merits::default()
        };
        assert_eq!(charge_ticks(c, m), 3000);
        assert_eq!(charge_ticks(career(74), m), 3600);
    }
}
